// vlcplayer.cpp - libVLC 3 behind the interface.
//
// The reference hands libVLC no window handle: libVLC decodes straight into memory through the four vmem
// callbacks (format, lock, unlock, display) and the app draws the picture itself. Sound is not touched
// either - libVLC plays it on its own audio output. Both are kept here.
//
// libVLC is loaded at runtime (never linked): the folder "vlc" next to the program, or YPLAYER_VLC, as the
// reference does with VLCR_VLC. A machine without libVLC still starts; it just cannot play.
use std::ffi::{c_char, c_int, c_uint, c_void, CStr, CString};
use std::sync::{Arc, Mutex};

pub type Instance = *mut c_void;
pub type MediaPlayer = *mut c_void;

type LockCb = extern "C" fn(*mut c_void, *mut *mut c_void) -> *mut c_void;
type UnlockCb = extern "C" fn(*mut c_void, *mut c_void, *const *mut c_void);
type DisplayCb = extern "C" fn(*mut c_void, *mut c_void);
type FormatCb = extern "C" fn(*mut c_void, *mut c_char, *mut c_uint, *mut c_uint, *mut c_uint, *mut c_uint) -> c_uint;
type CleanupCb = extern "C" fn(*mut c_void);

const SLOTS: usize = 6; // the reference's ring: Picture SLOTS = 6

/// One picture the interface can draw.
pub struct Frame {
    pub width: u32,
    pub height: u32,
    /// the picture already in the order a texture wants it (BGRA -> RGBA done on libVLC's thread, not the UI's)
    pub pixels: Vec<egui::Color32>,
    pub generation: u64,
}

/// The four libVLC functions vlcplayer.cpp's trackOf() uses (qt/src/vlcplayer.cpp:576-591), kept in the shared state
/// because the format callback only receives the opaque pointer the callbacks were registered with.
#[derive(Clone, Copy)]
struct TrackFns {
    get_media: FnMpGetMedia,
    tracks_get: FnMediaTracksGet,
    tracks_release: FnMediaTracksRelease,
    media_release: FnMediaRelease,
}

/// vlcplayer.cpp's m_due entry: a frame libVLC handed over, and the refresh it belongs to (#140)
#[derive(Clone)]
struct Due {
    target: i64,
    at: i64,
}

struct Shared {
    /// the media player, so the format callback can ask libVLC about the media it is playing (0 when there is none)
    mp: usize,
    tracks: Option<TrackFns>,
    width: u32,
    height: u32,
    pitch: u32,
    /// the padded line count handed to libVLC (32-byte boundaries); `height` is the picture's own
    lines: u32,
    buffers: Vec<Vec<u8>>,
    /// The converted picture, reused: resized only when the dimensions change, filled on libVLC's callback thread
    /// so the UI thread is left with the upload and nothing else.
    pixels: Vec<egui::Color32>,
    /// The UI's context, so a delivered picture can ask for the one repaint it needs instead of the UI drawing at
    /// twice the frame rate to find out
    ctx: Option<egui::Context>,
    next: usize,
    latest: Option<(usize, u64)>,
    generation: u64,
    delivered: u64,
    /// vlcplayer.cpp g_chromaIn: the format libVLC handed us before we asked for RV32
    chroma: String,
    // #140: when the last picture arrived and the smoothed interval between them
    last_arrival: Option<std::time::Instant>,
    period: std::time::Duration,
    held: u64,
    /// vlcplayer.cpp m_due: the frames handed over, each with the refresh it belongs to, at most four
    due: std::collections::VecDeque<Due>,
    // vlcplayer.cpp m_ideal / m_period / m_prevIdeal / m_arrive / m_target / m_steady (#140): the presentation
    // time of the frames, smoothed over many of them, so each one lands on its own refresh
    ideal: i64,
    pace_period: i64,
    prev_ideal: i64,
    arrive: i64,
    target: i64,
    steady: i32,
    /// A card's picture wanted: the file it goes in. The first frame libVLC presents after this is set is the one
    /// copied out and written there, on a thread of its own - the picture callback must never wait on a disk (her
    /// report, 24 December 2026: with ffmpeg gone a new file showed no picture at all, because
    /// libvlc_video_take_snapshot answers false on a memory vout and the frame that had already arrived was thrown
    /// away).
    snap: Option<std::path::PathBuf>,
}

impl Shared {
    fn empty() -> Self {
        Self { mp: 0, tracks: None, width: 0, height: 0, pitch: 0, lines: 0, buffers: Vec::new(), pixels: Vec::new(), ctx: None, next: 0, latest: None, generation: 0, delivered: 0, chroma: String::new(), last_arrival: None, period: std::time::Duration::from_millis(40), held: 0, due: std::collections::VecDeque::new(), ideal: 0, pace_period: 0, prev_ideal: 0, arrive: 0, target: 0, steady: 0, snap: None }
    }
    /// vlcplayer.cpp onFormat: take the size libVLC asks for and give it the pool it writes into
    fn set_format(&mut self, width: u32, height: u32) {
        self.width = width;
        self.height = height;
        // RV32: 32-bit RGB, which is B,G,R,X in memory on a little-endian machine. libVLC asks for the row width
        // and the line count on 32-byte boundaries; a row that is not a multiple of 32 bytes is padded, and so is
        // the height (her finding, 2026-12-23). The padding is never read: the picture is width x height.
        self.pitch = (width * 4 + 31) & !31;
        self.lines = (height + 31) & !31;
        let size = (self.pitch as usize) * (self.lines as usize);
        self.buffers = (0..SLOTS).map(|_| vec![0u8; size]).collect();
        self.next = 0;
        self.latest = None;
        self.generation = 0;
    }
    /// vlcplayer.cpp:576-591 trackOf(): the size of the video track these frames belong to. libVLC offers the
    /// decoder's size, a few rows (and columns) bigger than the picture (1280x738 for a 1280x720 file), and then
    /// stretches the picture to whatever size is answered - so the frames are asked at the picture's own size and
    /// nothing is stretched and no rows are cut off below. A stream with several qualities has a track for each it
    /// has played, and libVLC's own "the video's size" is the first one's, hence the nearest to what it offered.
    fn track_of(&self, frame_w: u32, frame_h: u32) -> Option<(u32, u32)> {
        let fns = self.tracks?;
        if self.mp == 0 {
            return None;
        }
        unsafe {
            let mp = self.mp as MediaPlayer;
            let media = (fns.get_media)(mp);
            if media.is_null() {
                return None;
            }
            let mut tracks: *mut *mut MediaTrack = std::ptr::null_mut();
            let n = (fns.tracks_get)(media, &mut tracks);
            let mut best: Option<(u32, u32)> = None;
            let mut off = i64::MAX;
            if !tracks.is_null() {
                for i in 0..n as usize {
                    let t = *tracks.add(i);
                    if t.is_null() || (*t).track_type != 1 || (*t).video.is_null() {
                        continue;
                    }
                    let v = &*(*t).video;
                    let (dw, dh) = (frame_w as i64 - v.width as i64, frame_h as i64 - v.height as i64);
                    if v.width == 0 || v.height == 0 || dw < 0 || dh < 0 || dw >= 64 || dh >= 64 {
                        continue;
                    }
                    if best.is_none() || dw + dh < off {
                        best = Some((v.width, v.height));
                        off = dw + dh;
                    }
                }
                (fns.tracks_release)(tracks, n);
            }
            (fns.media_release)(media);
            best
        }
    }

    fn lock(&mut self) -> *mut c_void {
        if self.buffers.is_empty() {
            return std::ptr::null_mut();
        }
        let i = self.next % self.buffers.len();
        self.next = (i + 1) % self.buffers.len();
        self.buffers[i].as_mut_ptr() as *mut c_void
    }
    /// What the swizzle needs, read under a short lock: the buffer this picture belongs to, the layout, and the
    /// context that asks for the repaint. The conversion itself runs with the lock free - see `on_display`.
    fn plan(&self, picture: *mut c_void) -> Option<(usize, usize, usize, usize, usize, Option<egui::Context>)> {
        let i = self.buffers.iter().position(|b| b.as_ptr() as *mut c_void == picture)?;
        Some((i, self.width as usize, self.height as usize, self.pitch as usize, self.lines as usize, self.ctx.clone()))
    }

    /// The finished picture goes in under a short lock: one swap of the buffer, the counters, and the generation the
    /// interface thread watches. The buffer that comes back out is reused for the next picture.
    fn publish(&mut self, idx: usize, mut fresh: Vec<egui::Color32>) -> Vec<egui::Color32> {
        std::mem::swap(&mut self.pixels, &mut fresh);
        self.generation += 1;
        self.delivered += 1;
        // #140: the smoothed time between pictures, so a picture can be shown on the refresh nearest to it
        let now = std::time::Instant::now();
        if let Some(last) = self.last_arrival {
            let gap = now.duration_since(last);
            let ema = (self.period.as_secs_f32() * 0.85 + gap.as_secs_f32() * 0.15).clamp(0.001, 0.2);
            self.period = std::time::Duration::from_secs_f32(ema);
        }
        self.last_arrival = Some(now);
        self.latest = Some((idx, self.generation));
        fresh
    }

    /// vlcplayer.cpp:1042-1092 pace(): where this frame belongs on the refreshes of the screen; 0 when there is no
    /// grid (not on Windows, or not known yet), and the frame shows as it comes. Runs on libVLC's callback thread,
    /// where the reference runs it too.
    fn pace(&mut self) -> i64 {
        crate::vsync::touch();
        if std::env::var("YPLAYER_NO_PACE").is_ok() {
            return 0; // (testing, as the reference's VLCR_NO_PACE)
        }
        let now = crate::vsync::now_ns();
        let d = now - self.arrive;
        self.arrive = now;
        let guess = self.ideal + self.pace_period;
        let err = now - guess;
        if self.ideal == 0 || d <= 2_000_000 || d >= 250_000_000 || (self.steady > 8 && err.abs() > 12_000_000) {
            self.ideal = now;
            self.steady = 0;
            self.target = 0;
            if d <= 2_000_000 || d >= 250_000_000 {
                self.pace_period = 0;
            }
            return 0;
        }
        self.steady += 1;
        if self.steady <= 24 || self.pace_period == 0 {
            self.pace_period = if self.pace_period != 0 { self.pace_period + (d - self.pace_period) / (self.steady.min(8) as i64) } else { d };
            self.ideal = now;
            return 0;
        }
        self.ideal = guess + err / 32;
        self.pace_period += err / 512;
        let Some((last, vp)) = crate::vsync::grid() else {
            self.target = 0;
            return 0;
        };
        if vp <= 0 {
            self.target = 0;
            return 0;
        }
        let (lo, hi) = (vp + 4_000_000, 2 * vp + 5_000_000);
        if self.target != 0 {
            let n = (self.ideal - self.prev_ideal + vp / 2) / vp;
            let c = self.target + n * vp;
            let lead = c - self.ideal;
            if n >= 1 && lead >= lo && lead <= hi {
                self.prev_ideal = self.ideal;
                self.target = c;
                return c;
            }
        }
        let want = self.ideal + vp + 4_500_000;
        self.prev_ideal = self.ideal;
        self.target = last + if want > last { (want - last + vp - 1) / vp } else { 0 } * vp;
        self.target
    }

    /// The picture a card is waiting for, if one is, taken from the frame just published: the caller writes it.
    fn take_snap(&mut self) -> Option<(std::path::PathBuf, Vec<egui::Color32>, u32, u32)> {
        let path = self.snap.take()?;
        if self.pixels.is_empty() || self.width == 0 || self.height == 0 {
            return None;
        }
        Some((path, self.pixels.clone(), self.width, self.height))
    }
}

// ---- the callbacks libVLC calls on its own video thread ----
extern "C" fn on_format(opaque: *mut c_void, chroma: *mut c_char, w: *mut c_uint, h: *mut c_uint, pitches: *mut c_uint, lines: *mut c_uint) -> c_uint {
    unsafe {
        // libVLC passes the address of the opaque pointer here (libvlc_video_format_cb takes void **)
        let shared = &*((*(opaque as *mut *mut c_void)) as *const Arc<Mutex<Shared>>);
        let (asked_w, asked_h) = (*w, *h);
        if let Ok(mut s) = shared.lock() {
            // vlcplayer.cpp:984-987: libVLC offers the decoder's size, a few rows (and columns) bigger than the picture,
            // and then stretches the picture to whatever size is answered - the frames are asked at the picture's own
            // size (the video track's), so nothing is stretched and no rows are cut off below (#167)
            let (width, height) = s.track_of(asked_w, asked_h).unwrap_or((asked_w, asked_h));
            s.set_format(width, height);
            crate::log::line(&format!(
                "format: libVLC asked {asked_w}x{asked_h}, the video track is {width}x{height}, answering {width}x{height}, pitch {}, lines {}",
                s.pitch, s.lines
            ));
            // vlcplayer.cpp onFormat: g_chromaIn is the decoder's own output, read before we ask for RV32
            let mut got = [0u8; 4];
            for i in 0..4 {
                got[i] = *chroma.add(i) as u8;
            }
            s.chroma = String::from_utf8_lossy(&got).trim().to_string();
            let c = b"RV32\0";
            std::ptr::copy_nonoverlapping(c.as_ptr() as *const c_char, chroma, 5);
            // the size is answered too, not only the layout: that is what libVLC scales the picture to
            *w = width;
            *h = height;
            *pitches = s.pitch;
            *lines = s.lines;
            return width * height;
        }
        asked_w * asked_h
    }
}
extern "C" fn on_cleanup(_opaque: *mut c_void) {
    // (the reference's onCleanup is empty too: the pool goes with the player)
    // the pool goes with the player; nothing to free here (the reference's onCleanup is empty too)
}
extern "C" fn on_lock(opaque: *mut c_void, planes: *mut *mut c_void) -> *mut c_void {
    unsafe {
        let shared = &*(opaque as *const Arc<Mutex<Shared>>);
        let mut s = match shared.lock() {
            Ok(s) => s,
            Err(_) => return std::ptr::null_mut(),
        };
        let p = s.lock();
        if !planes.is_null() {
            *planes = p;
        }
        p
    }
}
extern "C" fn on_unlock(_opaque: *mut c_void, _picture: *mut c_void, _planes: *const *mut c_void) {}
thread_local! {
    /// The buffer the swizzle fills, kept by libVLC's picture thread so a picture costs no allocation.
    static SWIZZLE: std::cell::RefCell<Vec<egui::Color32>> = const { std::cell::RefCell::new(Vec::new()) };
}

extern "C" fn on_display(opaque: *mut c_void, picture: *mut c_void) {
    unsafe {
        if picture.is_null() {
            return;
        }
        let shared = &*(opaque as *const Arc<Mutex<Shared>>);
        // The lock is taken twice and briefly: to read the layout, and to hand the finished picture over. The swizzle
        // between them - two million pixels at 1080p, about 22 ms - runs with the lock free. It used to run inside
        // the lock (0.8.287-0.8.313), and the interface thread, which takes the same lock three times an update, was
        // then blocked behind another thread's conversion: her log of 24 December 2026 shows "the picture callback
        // held the lock 22.8 ms" thirty times a second and the interface updating 16-19 times a second instead of 60.
        let (idx, w, h, pitch, lines, ctx) = {
            let waited = std::time::Instant::now();
            let s = match shared.lock() {
                Ok(s) => s,
                Err(_) => return,
            };
            let waited_ms = waited.elapsed().as_secs_f64() * 1000.0;
            if waited_ms > 20.0 {
                crate::log::line(&format!("lock: the picture callback waited {waited_ms:.1} ms"));
            }
            match s.plan(picture) {
                Some(p) => p,
                None => return,
            }
        };
        if w == 0 || h == 0 || pitch < w * 4 || lines < h {
            return;
        }
        let src = picture as *const u8;
        // the swizzle: RV32 arrives BGRA, a texture wants RGBA. The picture memory belongs to this callback until
        // on_unlock, so it is read here without the lock
        let fresh = SWIZZLE.with(|cell| {
            let mut dst = cell.borrow_mut();
            if dst.len() != w * h {
                dst.resize(w * h, egui::Color32::BLACK);
            }
            for y in 0..h {
                let row = std::slice::from_raw_parts(src.add(y * pitch), w * 4);
                let out = &mut dst[y * w..y * w + w];
                for x in 0..w {
                    let p = &row[x * 4..x * 4 + 4];
                    out[x] = egui::Color32::from_rgb(p[2], p[1], p[0]);
                }
            }
            std::mem::take(&mut *dst)
        });
        let held = std::time::Instant::now();
        let (back, snap) = match shared.lock() {
            Ok(mut s) => {
                let back = s.publish(idx, fresh);
                // vlcplayer.cpp onDisplay: the frame takes the refresh it belongs to, and waits its turn there
                let target = s.pace();
                s.due.push_back(Due { target, at: crate::vsync::now_ns() });
                while s.due.len() > 4 {
                    s.due.pop_front();
                }
                // the frame that was just presented is the picture a card was waiting for, if any: copied out here,
                // written by a thread of its own so libVLC's picture thread never waits on a disk
                let snap = s.take_snap();
                (back, snap)
            }
            Err(_) => return,
        };
        let held_ms = held.elapsed().as_secs_f64() * 1000.0;
        if held_ms > 20.0 {
            crate::log::line(&format!("lock: the picture callback held the lock {held_ms:.1} ms"));
        }
        SWIZZLE.with(|cell| *cell.borrow_mut() = back);
        if let Some((path, pixels, w, h)) = snap {
            // a PNG in the program's own thumbs folder: the card reads it back like any other picture, so nothing
            // outside this program is needed to make it
            std::thread::spawn(move || {
                let mut bytes = Vec::with_capacity(pixels.len() * 4);
                for c in &pixels {
                    let [r, g, b, a] = c.to_array();
                    bytes.extend_from_slice(&[r, g, b, a]);
                }
                match image::RgbaImage::from_raw(w, h, bytes) {
                    Some(img) => match img.save(&path) {
                        Ok(()) => {
                            let size = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
                            crate::log::line(&format!(
                                "thumb: {} written from the first presented frame, {w}x{h}, {size} bytes",
                                path.display()
                            ));
                        }
                        Err(e) => crate::log::line(&format!("thumb: {} could not be written: {e}", path.display())),
                    },
                    None => crate::log::line(&format!("thumb: {} - the frame was not {w}x{h}", path.display())),
                }
            });
        }
        // one repaint for this picture, asked from the thread that has it
        if let Some(ctx) = ctx {
            ctx.request_repaint();
        }
    }
}

type FnNew = unsafe extern "C" fn(c_int, *const *const c_char) -> Instance;
// libvlc_log_set: libVLC's own messages, so a muxer refusing to record says so instead of failing silently
type LogCb = unsafe extern "C" fn(*mut c_void, c_int, *const c_void, *const c_char, *mut c_void);
type FnLogSet = unsafe extern "C" fn(Instance, Option<LogCb>, *mut c_void);
unsafe extern "C" {
    fn vsnprintf(s: *mut c_char, n: usize, f: *const c_char, ap: *mut c_void) -> c_int;
}
/// vlcplayer.cpp's g_decoderDied / g_hwUsed: how often libVLC said the video decoder gave up, and how often a decoder
/// on the graphics card was started. The callback is installed on every run, as the reference installs its own: these
/// two counts are what tells a dead decoder from a film that simply has nothing to show (#171).
static DECODER_DIED: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(0);
static HW_USED: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(0);

/// the two counts, for the decoder guard
pub fn decoder_counts() -> (i32, i32) {
    (DECODER_DIED.load(std::sync::atomic::Ordering::Relaxed), HW_USED.load(std::sync::atomic::Ordering::Relaxed))
}

unsafe extern "C" fn vlc_log_cb(_data: *mut c_void, level: c_int, _ctx: *const c_void, fmt: *const c_char, ap: *mut c_void) {
    use std::sync::atomic::Ordering;
    if fmt.is_null() { return; }
    let mut buf = [0i8; 1024];
    let n = unsafe { vsnprintf(buf.as_mut_ptr(), buf.len(), fmt, ap) };
    if n <= 0 { return; }
    let text = unsafe { std::ffi::CStr::from_ptr(buf.as_ptr()) }.to_string_lossy().into_owned();
    // YPLAYER_VLC_LOG: every line libVLC says, for a diagnostic run (the reference's own "Save a log")
    if std::env::var("YPLAYER_VLC_LOG").is_ok() {
        crate::log::line(&format!("vlc[{level}]: {text}"));
    }
    // vlcplayer.cpp onLog(): the decoder's own refusals, and a decoder started on the graphics card
    if level >= 4
        && (text.contains("avcodec_send_packet critical error")
            || text.contains("avcodec_receive_frame critical error")
            || text.contains("Failed to map source surface"))
    {
        DECODER_DIED.fetch_add(1, Ordering::Relaxed);
    } else if text.contains("for hardware decoding") {
        HW_USED.fetch_add(1, Ordering::Relaxed);
    }
    // (the lines themselves only go to the log in a diagnostic run: libVLC is talkative, and this callback now runs
    // on every launch)
    if std::env::var("YPLAYER_VLC_LOG").is_ok() {
        crate::log::line(&format!("vlc[{level}]: {text}"));
    }
}
type FnRelease = unsafe extern "C" fn(Instance);
type FnVersion = unsafe extern "C" fn() -> *const c_char;
type FnMediaNewPath = unsafe extern "C" fn(Instance, *const c_char) -> *mut c_void;
type FnMediaNewLocation = unsafe extern "C" fn(Instance, *const c_char) -> *mut c_void;
type FnMediaRelease = unsafe extern "C" fn(*mut c_void);
type FnMediaAddOption = unsafe extern "C" fn(*mut c_void, *const c_char);
type FnMpNew = unsafe extern "C" fn(*mut c_void) -> MediaPlayer;
/// libvlc_media_new_callbacks: a stream the program feeds libVLC itself (vlcplayer.cpp:416, the FFmpeg path)
type FnMediaNewCallbacks = unsafe extern "C" fn(
    Instance,
    crate::tc_source::OpenCb,
    crate::tc_source::ReadCb,
    Option<unsafe extern "C" fn()>,
    crate::tc_source::CloseCb,
    *mut c_void,
) -> *mut c_void;
type FnMpRelease = unsafe extern "C" fn(MediaPlayer);
type FnMpPlay = unsafe extern "C" fn(MediaPlayer) -> c_int;
type FnMpSetPause = unsafe extern "C" fn(MediaPlayer, c_int);
type FnMpStop = unsafe extern "C" fn(MediaPlayer);
type FnMpGetTime = unsafe extern "C" fn(MediaPlayer) -> i64;
type FnMpSetTime = unsafe extern "C" fn(MediaPlayer, i64);
type FnMpGetLength = unsafe extern "C" fn(MediaPlayer) -> i64;
/// libvlc_video_take_snapshot: the picture on screen, written to a file (no ffmpeg needed)
type FnMpTakeSnapshot = unsafe extern "C" fn(MediaPlayer, c_uint, *const c_char, c_uint, c_uint) -> c_int;
type FnMpGetState = unsafe extern "C" fn(MediaPlayer) -> c_int;
type FnAudioVolume = unsafe extern "C" fn(MediaPlayer, c_int) -> c_int;
type FnAudioMute = unsafe extern "C" fn(MediaPlayer, c_int);
type FnSetRate = unsafe extern "C" fn(MediaPlayer, f32) -> c_int;
type FnSpuDelay = unsafe extern "C" fn(MediaPlayer, i64) -> c_int;
type FnAudioDelay = unsafe extern "C" fn(MediaPlayer, i64) -> c_int;
// vlcplayer.cpp:202-204: VLC's own 10-band equalizer, the same five calls the reference loads
type FnEqNew = unsafe extern "C" fn() -> *mut c_void;
type FnEqRelease = unsafe extern "C" fn(*mut c_void);
type FnEqSetPreamp = unsafe extern "C" fn(*mut c_void, f32) -> c_int;
type FnEqSetAmp = unsafe extern "C" fn(*mut c_void, f32, c_uint) -> c_int;
type FnMpSetEqualizer = unsafe extern "C" fn(MediaPlayer, *mut c_void) -> c_int;
// VlcPlayer::setStereo: vlcplayer.cpp:711-715 sets "stereo-mode" as an integer on the instance; the public call takes
// the same setting by name ("stereo" is the downmix, "auto" keeps the file's own channels)
type FnStereoMode = unsafe extern "C" fn(MediaPlayer, *const c_char) -> c_int;
// vlcplayer.cpp:129-142: libvlccore's own variables, which is how the reference sets "stereo-mode" (libVLC 3 exports
// no audio_set_stereo_mode - checked: the symbol is not in libvlc.so.5)
#[repr(C)]
#[derive(Clone, Copy)]
union VlcValue {
    b_bool: bool,
    i_int: i64,
    f_float: f32,
    psz_string: *mut c_char,
    p_address: *mut c_void,
    coords: VlcCoords,
}
/// vlc_value_t's `.c`: a point, which is how a DVD menu takes the mouse (vlcplayer.cpp:766-779).
#[repr(C)]
#[derive(Clone, Copy)]
struct VlcCoords {
    x: c_int,
    y: c_int,
}
type FnVarSetChecked = unsafe extern "C" fn(*mut c_void, *const c_char, c_int, VlcValue) -> c_int;
// vlcplayer.cpp:98/205 libvlc_media_player_navigate, and :130-142 var_Trigger for the input's own "menu-title"
type FnNavigate = unsafe extern "C" fn(MediaPlayer, c_uint);
type FnVarTrigger = unsafe extern "C" fn(*mut c_void, *const c_char) -> c_int;
// vlcplayer.cpp:205 libvlc_media_player_get_full_title_descriptions, and the title the input is on: what
// Engine.qml:178-182 reads for `dvdMenu` (a title's `menu`/`interactive` flags)
#[repr(C)]
pub struct TitleDesc {
    pub duration: i64,
    pub name: *const c_char,
    pub flags: u32,
}
type FnGetTitles = unsafe extern "C" fn(MediaPlayer, *mut *mut *mut TitleDesc) -> c_int;
type FnTitlesRelease = unsafe extern "C" fn(*mut *mut TitleDesc, c_uint);
type FnGetTitle = unsafe extern "C" fn(MediaPlayer) -> c_int;
// vlcplayer.cpp:761 setTitle(): libvlc_media_player_set_title
    type FnSetTitle = unsafe extern "C" fn(MediaPlayer, c_int);
// vlcplayer.cpp:658-670 holdChild() walks the media player's children through libvlccore; vlc_list_t is
// include/vlc_list.h: a count and an array of vlc_value_t whose p_address is the object, whose first field is the
// object's type name (vlc_object_t starts with it).
type FnListChildren = unsafe extern "C" fn(*mut c_void) -> *mut VlcList;
type FnObjHold = unsafe extern "C" fn(*mut c_void);
type FnObjRelease = unsafe extern "C" fn(*mut c_void);
type FnListRelease = unsafe extern "C" fn(*mut VlcList);
#[repr(C)]
struct VlcList { i_lead: i32, i_count: i32, p_values: *mut VlcValue }
const VAR_STRING: c_int = 0x40;
// vlcplayer.cpp:129: the reference's own enum, VAR_COORDS included
const VAR_COORDS: c_int = 0xA0;
type FnVarCreate = unsafe extern "C" fn(*mut c_void, *const c_char, c_int, ...) -> c_int;
const VAR_BOOL: c_int = 0x20;
const VAR_INTEGER: c_int = 0x30;
const VAR_FLOAT: c_int = 0x50;
type FnVideoCallbacks = unsafe extern "C" fn(MediaPlayer, LockCb, UnlockCb, DisplayCb, *mut c_void);
type FnVideoFormatCallbacks = unsafe extern "C" fn(MediaPlayer, FormatCb, CleanupCb, *mut c_void);
type FnVideoGetSize = unsafe extern "C" fn(MediaPlayer, c_uint, *mut c_uint, *mut c_uint) -> c_int;
type FnMediaParse = unsafe extern "C" fn(*mut c_void) -> c_int;
type FnMediaDuration = unsafe extern "C" fn(*mut c_void) -> i64;

/// libvlc_track_description_t: a track's id and its name, in a list.
#[repr(C)]
pub struct TrackDesc {
    pub id: c_int,
    pub name: *const c_char,
    pub next: *mut TrackDesc,
}
type FnTrackList = unsafe extern "C" fn(MediaPlayer) -> *mut TrackDesc;
type FnTrackListRelease = unsafe extern "C" fn(*mut TrackDesc);
type FnGetTrack = unsafe extern "C" fn(MediaPlayer) -> c_int;
type FnSetTrack = unsafe extern "C" fn(MediaPlayer, c_int) -> c_int;

type FnMpGetMedia = unsafe extern "C" fn(MediaPlayer) -> *mut c_void;
type FnMediaGetStats = unsafe extern "C" fn(*mut c_void, *mut MediaStats) -> c_int;
type FnMediaTracksGet = unsafe extern "C" fn(*mut c_void, *mut *mut *mut MediaTrack) -> c_uint;
type FnMediaTracksRelease = unsafe extern "C" fn(*mut *mut MediaTrack, c_uint);

/// libvlc_media_stats_t (libvlc_media.h:112), field for field: the counters libVLC keeps for the media that plays.
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct MediaStats {
    pub read_bytes: c_int,
    pub input_bitrate: f32,
    pub demux_read_bytes: c_int,
    pub demux_bitrate: f32,
    pub demux_corrupted: c_int,
    pub demux_discontinuity: c_int,
    pub decoded_video: c_int,
    pub decoded_audio: c_int,
    pub displayed_pictures: c_int,
    pub lost_pictures: c_int,
    pub played_abuffers: c_int,
    pub lost_abuffers: c_int,
    pub sent_packets: c_int,
    pub sent_bytes: c_int,
    pub send_bitrate: f32,
}

/// libvlc_video_track_t (libvlc_media.h:208): only the fields the statistics panel reads are declared; they are
/// the struct's first six members, so their offsets are libVLC's own.
#[repr(C)]
pub struct VideoTrack {
    pub height: c_uint,
    pub width: c_uint,
    pub sar_num: c_uint,
    pub sar_den: c_uint,
    pub frame_rate_num: c_uint,
    pub frame_rate_den: c_uint,
}

/// libvlc_media_track_t (libvlc_media.h:227). The C struct has an anonymous union of three track pointers here;
/// its first member is the video one, and all three are pointers, so one field has the union's size and offset.
#[repr(C)]
pub struct MediaTrack {
    pub codec: u32,
    pub original_fourcc: u32,
    pub id: c_int,
    pub track_type: c_int,
    pub profile: c_int,
    pub level: c_int,
    pub video: *mut VideoTrack,
    pub bitrate: c_uint,
    pub language: *const c_char,
    pub description: *const c_char,
}

/// vlcplayer.cpp stats(): everything the statistics panel shows, as of this moment. The panel subtracts two
/// readings a second apart for its per-second rates.
#[derive(Clone, Default)]
pub struct Stats {
    pub decoded: i64,
    pub displayed: i64,
    pub lost: i64,
    pub from_vlc: i64,
    pub to_window: i64,
    pub skipped: i64,
    pub corrupted: i64,
    pub lost_audio: i64,
    pub input_kbps: f64,
    pub codec: String,
    pub fps: f64,
    pub frame: (u32, u32),
    /// the video track's own i_width × i_height (libvlc_media_track_t), the file's coded size
    pub size: (u32, u32),
    pub chroma: String,
    pub hz: f64,
}

pub struct VlcPlayer {
    _lib: libloading::Library,
    new_: FnNew,
    release: FnRelease,
    version: FnVersion,
    media_new_path: FnMediaNewPath,
    media_new_location: FnMediaNewLocation,
    media_new_callbacks: Option<FnMediaNewCallbacks>,
    /// vlcplayer.cpp `m_tc`: the file plays through FFmpeg, so the time is the port's own clock
    tc: std::cell::Cell<bool>,
    tc_offset: std::cell::Cell<i64>,
    tc_length: std::cell::Cell<i64>,
    tc_played: std::cell::Cell<i64>,
    tc_clock: std::cell::Cell<Option<std::time::Instant>>,
    media_release: FnMediaRelease,
    media_add_option: FnMediaAddOption,
    mp_new: FnMpNew,
    mp_release: FnMpRelease,
    mp_play: FnMpPlay,
    mp_set_pause: FnMpSetPause,
    mp_stop: FnMpStop,
    mp_get_time: FnMpGetTime,
    mp_set_time: FnMpSetTime,
    mp_get_length: FnMpGetLength,
    mp_get_state: FnMpGetState,
    take_snapshot_fn: FnMpTakeSnapshot,
    audio_volume: FnAudioVolume,
    audio_mute: FnAudioMute,
    set_rate: FnSetRate,
    video_set_spu_delay: FnSpuDelay,
    audio_set_delay: FnAudioDelay,
    // the equalizer's five calls: loaded when the library has them, so a libVLC without it still runs the player
    eq_new: Option<FnEqNew>,
    eq_release: Option<FnEqRelease>,
    eq_set_preamp: Option<FnEqSetPreamp>,
    eq_set_amp: Option<FnEqSetAmp>,
    mp_set_equalizer: Option<FnMpSetEqualizer>,
    audio_set_stereo_mode: Option<FnStereoMode>,
    var_set_checked: Option<FnVarSetChecked>,
    var_create: Option<FnVarCreate>,
    /// libvlccore's object tree, for the input the record flag lives on (vlcplayer.cpp:658-670)
    list_children: Option<FnListChildren>,
    obj_hold: Option<FnObjHold>,
    obj_release: Option<FnObjRelease>,
    list_release: Option<FnListRelease>,
    /// vlcplayer.cpp:757-765 m_recording: the flag the reference keeps, so a second R stops instead of starting
    pub recording: bool,
    /// vlcplayer.cpp:442 m_dvd: what is open is a disc, so its menus and its titles are libVLC's
    pub dvd: bool,
    navigate: Option<FnNavigate>,
    var_trigger: Option<FnVarTrigger>,
    get_titles: Option<FnGetTitles>,
    titles_release: Option<FnTitlesRelease>,
    get_title: Option<FnGetTitle>,
    set_title: Option<FnSetTitle>,
    /// the folder a recording goes in, kept so a media that opens after the fact still inherits it
    record_path: Option<String>,
    video_callbacks: FnVideoCallbacks,
    video_format_callbacks: FnVideoFormatCallbacks,
    video_get_size: FnVideoGetSize,
    media_parse: FnMediaParse,
    media_duration: FnMediaDuration,
    audio_track_list: FnTrackList,
    audio_get_track: FnGetTrack,
    audio_set_track: FnSetTrack,
    spu_track_list: FnTrackList,
    spu_get_track: FnGetTrack,
    spu_set_track: FnSetTrack,
    track_list_release: FnTrackListRelease,
    mp_get_media: Option<FnMpGetMedia>,
    media_get_stats: Option<FnMediaGetStats>,
    media_tracks_get: Option<FnMediaTracksGet>,
    media_tracks_release: Option<FnMediaTracksRelease>,

    instance: Instance,
    player: MediaPlayer,
    shared: Arc<Mutex<Shared>>,
    shared_ptr: *const Arc<Mutex<Shared>>,
    /// The arguments libVLC's own FFmpeg stream was opened with (her finding, 2026-12-23). They are handed to
    /// `libvlc_media_new_callbacks` as the opaque libVLC keeps, so they must outlive the media - and no longer than
    /// that. They are freed in `stop()`, which is where the media player that holds the media is released.
    tc_pending: Vec<*mut c_void>,
    pub error: String,
    pub source: String,
    // vlcplayer.cpp m_volume / m_muted / m_rate: what the interface asked for, applied again to every new file
    volume: i32,
    muted: bool,
    rate: f64,
    /// vlcplayer.cpp m_spuDelay: the subtitle delay last sent to libVLC, in microseconds
    spu_delay_us: i64,
    /// vlcplayer.cpp audioDelayUs: the audio delay, in microseconds (Settings → Audio delay, J / Shift + J)
    audio_delay_us: i64,
    /// vlcplayer.cpp:143: the equalizer (NULL: off), kept across files
    eq: *mut c_void,
    /// vlcplayer.cpp:143 stereoMode: 1 is the downmix to stereo, 0 keeps the file's own channels
    stereo_downmix: bool,
    /// vlcplayer.h:199 `m_fastSeek`: kept here, put on every media player that opens
    fast_seek: bool,
    /// the options the file was opened with (":start-time=…", a DVD's, a soundfont's): a seek opens it again
    opts: Vec<String>,
    /// vlcplayer.cpp m_time: the last time libVLC reported, or where the file was opened. open() sets it to the
    /// start time, so a place that was resumed is never read back as 0 while libVLC is still opening the file.
    last_time: std::cell::Cell<i64>,
    seen: u64,
    last_shown: Option<std::time::Instant>,
    display_period: f32,
    // vlcplayer.cpp m_ideal / m_period / m_prevIdeal / m_arrive / m_target / m_steady (#140): the presentation
    // time of each picture, smoothed, and the refresh it is for
    ideal: i64,
    pace_period: i64,
    prev_ideal: i64,
    arrive: i64,
    target: i64,
    steady: i32,
    /// pictures the refresh grid released (or, without a grid, the fallback let through)
    paced: std::cell::Cell<u64>,
    /// the refresh target of the picture being paced, worked out once per generation (her finding, 2026-12-23:
    /// pace() recomputed it on every attempt)
    pace_target: std::cell::Cell<Option<(u64, i64)>>,
    /// pictures deferred since the last one shown, for the log line that shows the deferral and the repaint after it
    held_now: std::cell::Cell<u64>,
    /// when the current run of deferrals began: a picture that has waited longer than one refresh is shown anyway
    defer_since: Option<std::time::Instant>,
    // vlcplayer.cpp m_cropOn / m_bars / m_barSamples / m_lastBarSample / m_barsFrame (#137): the black bars inside
    // the picture, found in the frames themselves
    crop_on: bool,
    /// the bars that the sampled frames agree on, in the frame's pixels: top, bottom, left, right
    bars: Option<(i32, i32, i32, i32)>,
    /// the part of each sampled frame that is not a bar: left, top, right, bottom
    bar_samples: Vec<(i32, i32, i32, i32)>,
    last_bar_sample: i64,
    bars_frame: (u32, u32),
}

impl VlcPlayer {
    /// libVLC's own version, read from the library without creating an instance: AboutPage.qml:16 shows it whether or
    /// not anything has played yet, and this port creates libVLC only when something first opens. Loading the library
    /// is what `load_library` already does for the player, so this costs a dlopen and nothing else.
    pub fn loaded_version() -> Option<String> {
        let (lib, _path, _dir) = load_library()?;
        unsafe {
            let v: libloading::Symbol<FnVersion> = lib.get(b"libvlc_get_version\0").ok()?;
            Some(CStr::from_ptr(v()).to_string_lossy().into_owned())
        }
    }

    /// The reference's startLib(): find libVLC, load it, and start one instance with its options.
    pub fn new() -> Option<Self> {
        Self::new_with_args(Vec::new())
    }

    /// Engine.qml:44 `startArgs`: the reference starts libVLC with its own options plus `extraArgs()`, the user's own
    /// from Settings → Playback → Extra VLC options. Those only reach libVLC at the start, which is why the reference
    /// says they apply after a restart.
    pub fn new_with_args(start_args: Vec<String>) -> Option<Self> {
        let (lib, path, dir) = load_library()?;
        unsafe {
            macro_rules! sym {
                ($name:expr, $t:ty) => {{
                    let s: libloading::Symbol<$t> = lib.get($name).ok()?;
                    *s
                }};
            }
            let new_: FnNew = sym!(b"libvlc_new\0", FnNew);
            let release: FnRelease = sym!(b"libvlc_release\0", FnRelease);
            let version: FnVersion = sym!(b"libvlc_get_version\0", FnVersion);
            let media_new_path: FnMediaNewPath = sym!(b"libvlc_media_new_path\0", FnMediaNewPath);
            let media_new_location: FnMediaNewLocation = sym!(b"libvlc_media_new_location\0", FnMediaNewLocation);
            let media_new_callbacks: Option<FnMediaNewCallbacks> = lib.get(b"libvlc_media_new_callbacks\0").ok().map(|s| *s);
            let media_release: FnMediaRelease = sym!(b"libvlc_media_release\0", FnMediaRelease);
            let media_add_option: FnMediaAddOption = sym!(b"libvlc_media_add_option\0", FnMediaAddOption);
            let mp_new: FnMpNew = sym!(b"libvlc_media_player_new_from_media\0", FnMpNew);
            let mp_release: FnMpRelease = sym!(b"libvlc_media_player_release\0", FnMpRelease);
            let mp_play: FnMpPlay = sym!(b"libvlc_media_player_play\0", FnMpPlay);
            let mp_set_pause: FnMpSetPause = sym!(b"libvlc_media_player_set_pause\0", FnMpSetPause);
            let mp_stop: FnMpStop = sym!(b"libvlc_media_player_stop\0", FnMpStop);
            let mp_get_time: FnMpGetTime = sym!(b"libvlc_media_player_get_time\0", FnMpGetTime);
            let mp_set_time: FnMpSetTime = sym!(b"libvlc_media_player_set_time\0", FnMpSetTime);
            let mp_get_length: FnMpGetLength = sym!(b"libvlc_media_player_get_length\0", FnMpGetLength);
            let mp_get_state: FnMpGetState = sym!(b"libvlc_media_player_get_state\0", FnMpGetState);
            let take_snapshot_fn: FnMpTakeSnapshot = sym!(b"libvlc_video_take_snapshot\0", FnMpTakeSnapshot);
            let audio_volume: FnAudioVolume = sym!(b"libvlc_audio_set_volume\0", FnAudioVolume);
            let audio_mute: FnAudioMute = sym!(b"libvlc_audio_set_mute\0", FnAudioMute);
            let set_rate: FnSetRate = sym!(b"libvlc_media_player_set_rate\0", FnSetRate);
            let video_set_spu_delay: FnSpuDelay = sym!(b"libvlc_video_set_spu_delay\0", FnSpuDelay);
            let audio_set_delay: FnAudioDelay = sym!(b"libvlc_audio_set_delay\0", FnAudioDelay);
            // these five are optional: a libVLC built without the equalizer keeps working, it just cannot use it
            let eq_new: Option<FnEqNew> = lib.get(b"libvlc_audio_equalizer_new\0").ok().map(|s| *s);
            let eq_release: Option<FnEqRelease> = lib.get(b"libvlc_audio_equalizer_release\0").ok().map(|s| *s);
            let eq_set_preamp: Option<FnEqSetPreamp> = lib.get(b"libvlc_audio_equalizer_set_preamp\0").ok().map(|s| *s);
            let eq_set_amp: Option<FnEqSetAmp> = lib.get(b"libvlc_audio_equalizer_set_amp_at_index\0").ok().map(|s| *s);
            let mp_set_equalizer: Option<FnMpSetEqualizer> = lib.get(b"libvlc_media_player_set_equalizer\0").ok().map(|s| *s);
            let audio_set_stereo_mode: Option<FnStereoMode> = lib.get(b"libvlc_audio_set_stereo_mode\0").ok().map(|s| *s);
            // libvlccore's variables: the same library the reference opens for setVar (vlcplayer.cpp:140-142).
            // Loaded from the folder libVLC itself came from, by its absolute path: a bare name here would go
            // through the platform's search order, which on Windows starts in the current directory - the folder
            // the user opened a video from (her finding 1, 2026-12-23).
            let core = core_library(&dir);
            let var_set_checked: Option<FnVarSetChecked> = core.as_ref().and_then(|c| c.get(b"var_SetChecked\0").ok().map(|s| *s));
            let var_create: Option<FnVarCreate> = core.as_ref().and_then(|c| c.get(b"var_Create\0").ok().map(|s| *s));
            let list_children: Option<FnListChildren> = core.as_ref().and_then(|c| c.get(b"vlc_list_children\0").ok().map(|s| *s));
            let navigate: Option<FnNavigate> = lib.get(b"libvlc_media_player_navigate\0").ok().map(|s| *s);
            let var_trigger: Option<FnVarTrigger> = core.as_ref().and_then(|c| c.get(b"var_Trigger\0").ok().map(|s| *s));
            let get_titles: Option<FnGetTitles> = lib.get(b"libvlc_media_player_get_full_title_descriptions\0").ok().map(|s| *s);
            let titles_release: Option<FnTitlesRelease> = lib.get(b"libvlc_title_descriptions_release\0").ok().map(|s| *s);
            let get_title: Option<FnGetTitle> = lib.get(b"libvlc_media_player_get_title\0").ok().map(|s| *s);
            let set_title: Option<FnSetTitle> = lib.get(b"libvlc_media_player_set_title\0").ok().map(|s| *s);
            let obj_hold: Option<FnObjHold> = core.as_ref().and_then(|c| c.get(b"vlc_object_hold\0").ok().map(|s| *s));
            let obj_release: Option<FnObjRelease> = core.as_ref().and_then(|c| c.get(b"vlc_object_release\0").ok().map(|s| *s));
            let list_release: Option<FnListRelease> = core.as_ref().and_then(|c| c.get(b"vlc_list_release\0").ok().map(|s| *s));
            let video_callbacks: FnVideoCallbacks = sym!(b"libvlc_video_set_callbacks\0", FnVideoCallbacks);
            let video_format_callbacks: FnVideoFormatCallbacks = sym!(b"libvlc_video_set_format_callbacks\0", FnVideoFormatCallbacks);
            let video_get_size: FnVideoGetSize = sym!(b"libvlc_video_get_size\0", FnVideoGetSize);
            let media_parse: FnMediaParse = sym!(b"libvlc_media_parse\0", FnMediaParse);
            let media_duration: FnMediaDuration = sym!(b"libvlc_media_get_duration\0", FnMediaDuration);
            let audio_track_list: FnTrackList = sym!(b"libvlc_audio_get_track_description\0", FnTrackList);
            let audio_get_track: FnGetTrack = sym!(b"libvlc_audio_get_track\0", FnGetTrack);
            let audio_set_track: FnSetTrack = sym!(b"libvlc_audio_set_track\0", FnSetTrack);
            let spu_track_list: FnTrackList = sym!(b"libvlc_video_get_spu_description\0", FnTrackList);
            let spu_get_track: FnGetTrack = sym!(b"libvlc_video_get_spu\0", FnGetTrack);
            let spu_set_track: FnSetTrack = sym!(b"libvlc_video_set_spu\0", FnSetTrack);
            let track_list_release: FnTrackListRelease = sym!(b"libvlc_track_description_list_release\0", FnTrackListRelease);
            // the statistics panel's calls (vlcplayer.cpp stats()): loaded when the library has them, so a libVLC
            // without them still runs the player, with the panel showing only the numbers Vela keeps itself
            let mp_get_media: Option<FnMpGetMedia> = lib.get(b"libvlc_media_player_get_media\0").ok().map(|s: libloading::Symbol<FnMpGetMedia>| *s);
            let media_get_stats: Option<FnMediaGetStats> = lib.get(b"libvlc_media_get_stats\0").ok().map(|s: libloading::Symbol<FnMediaGetStats>| *s);
            let media_tracks_get: Option<FnMediaTracksGet> = lib.get(b"libvlc_media_tracks_get\0").ok().map(|s: libloading::Symbol<FnMediaTracksGet>| *s);
            let media_tracks_release: Option<FnMediaTracksRelease> = lib.get(b"libvlc_media_tracks_release\0").ok().map(|s: libloading::Symbol<FnMediaTracksRelease>| *s);

            // the reference's instance options, in its order (startLib): quiet when no log is asked for
            let mut keep: Vec<String> = ["--no-video-title-show", "--no-sub-autodetect-file", "--quiet", "--no-osd", "--no-snapshot-preview", "--no-lua"]
                .iter()
                .map(|s| s.to_string())
                .collect();
            // #142 (Windows): libVLC's plugin cache only counts when every plugin's size and time match what it lists.
            // An installer gives the files new times, so libVLC ignored it and loaded all ~300 plugin DLLs at every
            // start - seconds after a fresh boot. On the first start of a version the cache is rebuilt and a note says so.
            // Engine.qml:44: `startArgs = [...] .concat(extraArgs())`, after the reference's own options
            for a in &start_args {
                keep.push(a.clone());
            }
            if std::env::var("YPLAYER_VLC_LOG").is_ok() || cfg!(feature = "rec-experiment") {
                keep.push("--verbose=2".to_string());
            }
            let cache_note = plugin_cache_note(&dir);
            if let Some(note) = &cache_note {
                keep.push("--reset-plugins-cache".to_string());
                let _ = note;
            }
            // an option string with an interior NUL cannot be handed to libVLC; it is dropped rather than a panic
            let opts: Vec<CString> = keep.iter().filter_map(|s| CString::new(s.as_str()).ok()).collect();
            let ptrs: Vec<*const c_char> = opts.iter().map(|c| c.as_ptr()).collect();
            let instance = new_(ptrs.len() as c_int, ptrs.as_ptr());
            if instance.is_null() {
                eprintln!("yPlayer: libVLC at {path} could not start (libvlc_new failed)");
                return None;
            }
            // installed on every run: the two counts it keeps (#171) are what tells a dead decoder from a film with
            // nothing to show, and the lines themselves are only written in a diagnostic run (see vlc_log_cb)
            if let Ok(set) = lib.get::<FnLogSet>(b"libvlc_log_set\0") {
                set(instance, Some(vlc_log_cb), std::ptr::null_mut());
            }
            // #142: the plugin DLLs are read now, in parallel, so the first open does not pay for them
            warm_plugins(&dir);
            if let Some(note) = &cache_note {
                let key = format!("{} {}", env!("CARGO_PKG_VERSION"), dir.display());
                let _ = std::fs::write(note, key);
            }
            let shared = Arc::new(Mutex::new(Shared::empty()));
            let shared_ptr = Box::into_raw(Box::new(shared.clone()));
            Some(Self {
                _lib: lib,
                new_,
                release,
                version,
                media_new_path,
                media_new_location,
                media_new_callbacks,
                tc: std::cell::Cell::new(false),
                tc_offset: std::cell::Cell::new(0),
                tc_length: std::cell::Cell::new(0),
                tc_played: std::cell::Cell::new(0),
                tc_clock: std::cell::Cell::new(None),
                media_release,
                media_add_option,
                mp_new,
                mp_release,
                mp_play,
                mp_set_pause,
                mp_stop,
                mp_get_time,
                mp_set_time,
                mp_get_length,
                mp_get_state,
                take_snapshot_fn,
                audio_volume,
                audio_mute,
                set_rate,
                video_set_spu_delay,
                audio_set_delay,
                eq_new,
                eq_release,
                eq_set_preamp,
                eq_set_amp,
                mp_set_equalizer,
                audio_set_stereo_mode,
                var_set_checked,
                var_create,
                list_children,
                obj_hold,
                obj_release,
                list_release,
                recording: false,
                dvd: false,
                navigate,
                var_trigger,
                get_titles,
                titles_release,
                get_title,
                set_title,
                record_path: None,
                video_callbacks,
                video_format_callbacks,
                video_get_size,
                media_parse,
                media_duration,
                audio_track_list,
                audio_get_track,
                audio_set_track,
                spu_track_list,
                spu_get_track,
                spu_set_track,
                track_list_release,
                mp_get_media,
                media_get_stats,
                media_tracks_get,
                media_tracks_release,
                instance,
                player: std::ptr::null_mut(),
                shared,
                shared_ptr,
                tc_pending: Vec::new(),
                error: String::new(),
                source: String::new(),
                volume: 100,
                muted: false,
                rate: 1.0,
                spu_delay_us: 0,
                audio_delay_us: 0,
                eq: std::ptr::null_mut(),
                stereo_downmix: false,
                fast_seek: false,
                opts: Vec::new(),
                last_time: std::cell::Cell::new(0),
                seen: 0,
                last_shown: None,
                display_period: 0.0,
                ideal: 0,
                pace_period: 0,
                prev_ideal: 0,
                arrive: 0,
                target: 0,
                steady: 0,
                paced: std::cell::Cell::new(0),
                pace_target: std::cell::Cell::new(None),
                held_now: std::cell::Cell::new(0),
                defer_since: None,
                crop_on: false,
                bars: None,
                bar_samples: Vec::new(),
                last_bar_sample: -1,
                bars_frame: (0, 0),
            })
        }
    }

    pub fn libvlc_version(&self) -> String {
        unsafe { CStr::from_ptr((self.version)()).to_string_lossy().into_owned() }
    }

    /// VlcPlayer::open(): a file or a URL, with where to begin and the media options (":soundfont=…")
    pub fn open(&mut self, src: &str, start_ms: i64, options: &[String]) {
        // vlcplayer.cpp:443: a media change ends a recording that is running. Every way this port changes the media goes
        // through here, so the stop belongs here rather than in the one caller that happens to open a library row.
        if self.recording {
            self.record(false, "");
            crate::log::line("record: stopped by a media change");
        }
        // Playback.qml:36-41 mrl(): an item that is a disc is opened as libVLC's own "dvd://" MRL - the .iso itself, or
        // the folder holding VIDEO_TS, plus "#<title>" when the item names one. Everything else opens as it stands.
        let dvd_mrl = crate::dvd::mrl(src);
        let src = dvd_mrl.as_str();
        // vlcplayer.cpp:442 `const bool dvd = src.startsWith("dvd:")`: what isDvd reports for the disc that is open
        self.dvd = crate::dvd::is_dvd(src);
        if self.dvd {
            crate::log::line(&format!("dvd: opening {src} as a disc (Playback.qml:36-41 dvdMrl)"));
        }
        self.opts = options.to_vec();
        // vlcplayer.cpp:395-399: ":vlcr-ffmpeg=<seconds>" is taken out of the options; its value is the length, and
        // the file is then played through FFmpeg's own stream
        let mut tc_len = -1.0f64;
        let mut plain: Vec<String> = Vec::with_capacity(options.len());
        for o in options {
            match o.strip_prefix(":vlcr-ffmpeg=") {
                Some(v) => tc_len = v.parse().unwrap_or(0.0),
                None => plain.push(o.clone()),
            }
        }
        let url = src.contains("://");
        let tc = tc_len >= 0.0 && !url;
        self.tc.set(tc);
        self.tc_offset.set(if tc { start_ms } else { 0 });
        self.tc_length.set(if tc { (tc_len * 1000.0) as i64 } else { 0 });
        self.tc_played.set(0);
        self.tc_clock.set(None);
        unsafe {
            self.stop();
            // vlcplayer.cpp:459-464 reopen(): the place it was asked to open at is what the clock reads until
            // libVLC has a time of its own. `stop()` above clears it, so it is set after the stop and not before -
            // set before, every reopen began with the clock at zero (her finding, 2026-12-24).
            self.last_time.set(start_ms);
            let c = match CString::new(src) {
                Ok(c) => c,
                Err(_) => return,
            };
            let media = if tc {
                // vlcplayer.cpp:408-416: the reference's own arguments, the length from the library
                let mut args: Vec<String> = vec!["-hide_banner".into(), "-loglevel".into(), "error".into(), "-nostdin".into()];
                if start_ms > 0 {
                    args.push("-ss".into());
                    args.push(format!("{:.3}", start_ms as f64 / 1000.0));
                    // the number FFmpeg is actually given, so a wrong position can be traced to one of the two
                    // places that could apply it (her finding, 2026-12-23)
                    crate::log::line(&format!("ffmpeg: starting at {:.3}s (-ss only, no start-time option)", start_ms as f64 / 1000.0));
                }
                // Copy when the file's own streams fit an mp4 untouched, and carry them as MPEG-TS: a fragmented mp4
                // over a pipe let the picture run ahead of the clock (33 s in one run of three, 2026-12-24), and the
                // reader's own pacing and `-re` both failed to hold it. MPEG-TS timestamps are the ones libVLC paces
                // by itself, so this is the container that has a chance. If it does not hold, this branch goes again.
                // Re-encode, as the reference does. A `-c copy` branch was built twice on 2026-12-24 and taken out
                // twice: as fragmented mp4 the picture ran ahead of the clock (33 s in one run of three), and as
                // MPEG-TS the picture decoded as garbage. The reader's own pacing and `-re` were both tried and
                // neither held it. See docs/differences.md before a third attempt.
                let codecs: Vec<String> = vec![
                    "-c:v".into(), "libx264".into(), "-preset".into(), "veryfast".into(), "-crf".into(), "20".into(),
                    "-pix_fmt".into(), "yuv420p".into(), "-c:a".into(), "aac".into(), "-b:a".into(), "192k".into(), "-ac".into(), "2".into(),
                ];
                // -re is an INPUT option, so it has to come before -i: a copied stream is otherwise read as fast as
                // the pipe takes it and libVLC plays the pictures ahead of the clock (the picture ran ~40 s in front
                // of the position in the first frame that shipped). Placed after -i it is an output option and
                // FFmpeg refused to start at all. 2026-12-24.
                args.extend([
                    "-i".to_string(),
                    src.to_string(),
                    "-map".into(),
                    "0:v:0?".into(),
                    "-map".into(),
                    "0:a:0?".into(),
                ]);
                args.extend(codecs);
                args.extend([
                    "-f".into(),
                    "mp4".into(),
                    "-movflags".into(),
                    "frag_keyframe+empty_moov+default_base_moof".into(),
                    "pipe:1".into(),
                ]);
                let opaque = Box::into_raw(Box::new(crate::tc_source::TcArgs { args })) as *mut c_void;
                self.tc_pending.push(opaque);
                match self.media_new_callbacks {
                    Some(new_cb) => {
                        crate::log::line(&format!("ffmpeg: playing {src} through its own stream"));
                        new_cb(self.instance, crate::tc_source::tc_open, crate::tc_source::tc_read, None, crate::tc_source::tc_close, opaque)
                    }
                    None => {
                        crate::log::line("ffmpeg: libvlc has no media_new_callbacks, the file plays itself");
                        (self.media_new_path)(self.instance, c.as_ptr())
                    }
                }
            } else if url {
                (self.media_new_location)(self.instance, c.as_ptr())
            } else {
                (self.media_new_path)(self.instance, c.as_ptr())
            };
            if media.is_null() {
                self.error = format!("cannot open {src}");
                return;
            }
            // vlcplayer.cpp:422: where to begin is a media option, so libVLC starts there instead of being moved
            // there after it has started. NOT on the FFmpeg path: there FFmpeg already gets -ss, and passing both
            // counted the seek twice - the picture landed at about double the place asked for (her finding,
            // 2026-12-23)
            if start_ms > 0 && !tc {
                let option = format!(":start-time={:.3}", start_ms as f64 / 1000.0);
                if let Ok(o) = CString::new(option) {
                    (self.media_add_option)(media, o.as_ptr());
                }
            }
            for o in &plain {
                if let Ok(o) = CString::new(o.as_str()) {
                    (self.media_add_option)(media, o.as_ptr());
                }
            }
            let mp = (self.mp_new)(media);
            (self.media_release)(media);
            if mp.is_null() {
                self.error = format!("cannot open {src}");
                return;
            }
            // the picture: vmem, before play, as the reference sets it. YPLAYER_NOVIDEO=1 leaves the callbacks off, so a
            // recording can be tested with the port's frame path detached (a probe, not a setting)
            if std::env::var("YPLAYER_NOVIDEO").is_err() {
                (self.video_callbacks)(mp, on_lock, on_unlock, on_display, self.shared_ptr as *mut c_void);
                (self.video_format_callbacks)(mp, on_format, on_cleanup, self.shared_ptr as *mut c_void);
            }
            self.player = mp;
            // vlcplayer.cpp trackOf(): the format callback needs the player to ask for the video track's own size
            if let (Some(get_media), Some(tracks_get), Some(tracks_release)) =
                (self.mp_get_media, self.media_tracks_get, self.media_tracks_release)
            {
                if let Ok(mut s) = self.shared.lock() {
                    s.mp = mp as usize;
                    s.tracks = Some(TrackFns { get_media, tracks_get, tracks_release, media_release: self.media_release });
                }
            }
            self.apply_record_path();
            // vlcplayer.cpp:439: the input inherits input-fast-seek from the media player
            if self.fast_seek {
                self.set_fast_seek(true);
            }
            self.source = src.to_string();
            self.seen = 0;
            // vlcplayer.cpp:436: the volume goes on the new media player before it plays, as the reference does
            (self.audio_volume)(mp, self.volume);
            if (self.mp_play)(mp) == -1 {
                self.error = format!("libVLC could not play {src}");
                return;
            }
            // vlcplayer.cpp:443-447: the mute and the rate are put on the input once play() has made it
            // vlcplayer.cpp:445: the audio delay, on the input play() has just made
            if self.audio_delay_us != 0 {
                (self.audio_set_delay)(mp, self.audio_delay_us);
            }
            // vlcplayer.cpp:437: the equalizer on the new input too (NULL is "off"), as the reference does
            if let Some(set) = self.mp_set_equalizer {
                set(mp, self.eq);
            }
            if let Some(set) = self.audio_set_stereo_mode {
                let mode = if self.stereo_downmix { b"stereo\0".as_ptr() } else { b"auto\0".as_ptr() } as *const c_char;
                set(mp, mode);
            }
            (self.audio_mute)(mp, i32::from(self.muted));
            if (self.rate - 1.0).abs() > f64::EPSILON {
                (self.set_rate)(mp, self.rate as f32);
            }
        }
    }

    pub fn play(&mut self) {
        if self.player.is_null() {
            return;
        }
        unsafe { (self.mp_set_pause)(self.player, 0) }
    }

    pub fn pause(&mut self) {
        if self.player.is_null() {
            return;
        }
        unsafe { (self.mp_set_pause)(self.player, 1) }
    }

    pub fn set_paused(&mut self, paused: bool) {
        if paused {
            self.pause()
        } else {
            self.play()
        }
    }

    /// vlcplayer.cpp:486-503: never into the last 300 ms (libVLC has nothing to show there), and a file that
    /// has ended is opened again at the place asked for.
    pub fn seek(&mut self, ms: i64) {
        if self.player.is_null() {
            return;
        }
        // vlcplayer.cpp:489-493: through FFmpeg the stream starts again at the moment asked for, paused if it was
        if self.tc.get() {
            let paused = self.state() != 3;
            let l = self.tc_length.get();
            let at = if l > 0 { ms.min(l - 300) } else { ms }.max(0);
            crate::log::line(&format!("seek: asked {ms} ms, FFmpeg path starts at {at} ms"));
            let src = self.source.clone();
            let opts = self.opts.clone();
            self.open(&src, at, &opts);
            if paused && !self.player.is_null() {
                unsafe { (self.mp_set_pause)(self.player, 1) };
            }
            return;
        }
        let length = self.length();
        let ms = ms.max(0);
        let ms = if length > 0 { ms.min(length - 300) } else { ms };
        if self.state() == 6 {
            let src = self.source.clone();
            let opts = self.opts.clone();
            self.open(&src, ms, &opts);
            return;
        }
        unsafe { (self.mp_set_time)(self.player, ms) }
    }

    /// vlcplayer.cpp poll(): libVLC's own time once it has one; before that the place the file was opened at
    pub fn time(&self) -> i64 {
        if self.player.is_null() {
            return 0;
        }
        // vlcplayer.cpp:597-605: a piped fragmented MP4 has no time of its own, so the clock is the port's
        if self.tc.get() {
            let st = self.state();
            if st == 3 {
                match self.tc_clock.get() {
                    Some(start) => {
                        let rate = self.rate;
                        self.tc_played.set(self.tc_played.get() + (start.elapsed().as_secs_f64() * rate * 1000.0) as i64);
                        self.tc_clock.set(Some(std::time::Instant::now()));
                    }
                    None => self.tc_clock.set(Some(std::time::Instant::now())),
                }
            } else {
                self.tc_clock.set(None);
            }
            let mut t = self.tc_offset.get() + self.tc_played.get();
            let l = self.tc_length.get();
            if l > 0 && t > l {
                t = l;
            }
            return t;
        }
        crate::watchdog::mark(1);
        let t = unsafe { (self.mp_get_time)(self.player) };
        crate::watchdog::done(0);
        // vlcplayer.cpp:597-605: libVLC answers 0, not -1, while a reopened media has no time of its own yet, and
        // taking that 0 threw away the place the file was opened at - every reopen began with the clock at
        // 00:00:00 while the picture went on from where it was (her finding, 2026-12-24). A time of 0 only counts
        // when the file really is at its start.
        if t > 0 && self.state() != 6 && t != self.last_time.get() {
            self.last_time.set(t);
        }
        self.last_time.get()
    }

    pub fn length(&self) -> i64 {
        if self.player.is_null() {
            return 0;
        }
        if self.tc.get() {
            let l = self.tc_length.get();
            return if l > 0 { l } else { -1 };
        }
        unsafe { (self.mp_get_length)(self.player) }
    }

    /// vlcplayer.cpp:481-484 setKnownLength(): the length the library found later, once
    pub fn set_known_length(&self, seconds: f64) {
        if !self.tc.get() || self.tc_length.get() > 0 || seconds <= 0.0 {
            return;
        }
        self.tc_length.set((seconds * 1000.0) as i64);
    }

    /// libVLC's state: 3 playing, 4 paused, 5 stopped, 6 ended, 7 error
    pub fn state(&self) -> i32 {
        if self.player.is_null() {
            return 5;
        }
        crate::watchdog::mark(2);
        let st = unsafe { (self.mp_get_state)(self.player) };
        crate::watchdog::done(0);
        st
    }

    pub fn playing(&self) -> bool {
        self.state() == 3
    }

    pub fn set_volume(&mut self, v: i32) {
        let was = self.volume;
        self.volume = v.clamp(0, 200);
        if !self.player.is_null() {
            unsafe { (self.audio_volume)(self.player, self.volume); }
        }
        // the level libVLC was handed, written when it changes and not on every frame
        if self.volume != was {
            crate::log::line(&format!("volume: libVLC level {} (was {})", self.volume, was));
        }
    }

    /// PixelCat.qml:12's `SoundEffect`: a short sound of its own, on a media player of its own so the film goes on
    /// playing untouched, at `volume` 0…1 (the reference's `Math.min(1, cat.volume) * 0.5`). The player is let go
    /// after the sound: the file is a second and a half at most.
    pub fn play_effect(&self, path: &str, volume: f32) {
        if self.instance.is_null() {
            return;
        }
        let Ok(c) = std::ffi::CString::new(path) else { return };
        let level = (volume.clamp(0.0, 1.0) * 100.0).round() as i32;
        unsafe {
            let media = (self.media_new_path)(self.instance, c.as_ptr());
            if media.is_null() {
                return;
            }
            let mp = (self.mp_new)(media);
            (self.media_release)(media);
            if mp.is_null() {
                return;
            }
            (self.audio_volume)(mp, level);
            let rc = (self.mp_play)(mp);
            crate::log::line(&format!("meow: {path} played at {level}% (libVLC said {rc})"));
            let stop = self.mp_stop;
            let release = self.mp_release;
            let addr = mp as usize;
            std::thread::spawn(move || {
                std::thread::sleep(std::time::Duration::from_millis(1500));
                let mp = addr as MediaPlayer;
                stop(mp);
                release(mp);
            });
        }
    }

    pub fn set_muted(&mut self, muted: bool) {
        self.muted = muted;
        if !self.player.is_null() {
            unsafe { (self.audio_mute)(self.player, i32::from(muted)) }
        }
    }

    pub fn set_rate(&mut self, rate: f64) {
        self.rate = rate.clamp(0.25, 4.0);
        if !self.player.is_null() {
            unsafe { (self.set_rate)(self.player, self.rate as f32); }
        }
    }

    /// vlcplayer.cpp audioTracks(): the tracks libVLC lists for the file, with the names it gives them
    pub fn audio_tracks(&self) -> Vec<(i32, String)> {
        self.track_list(self.audio_track_list, false)
    }

    /// vlcplayer.cpp spuTracks(): the subtitle tracks, without libVLC's own "Disable" entry (id -1)
    pub fn spu_tracks(&self) -> Vec<(i32, String)> {
        self.track_list(self.spu_track_list, true)
    }

    /// The file's own subtitle tracks that are pictures rather than text (PGS, VobSub, DVB, XSUB). Subtitles.qml:13
    /// tests the probe's codec with `/pgs|dvd_sub|dvb_sub|xsub/`; this port asks the media's own track list, because
    /// libVLC's spu description carries a name and a language but no codec. The ids are the media tracks' own `i_id`,
    /// which is what `set_spu` takes.
    pub fn spu_bitmap_ids(&self) -> Vec<i32> {
        let mut out = Vec::new();
        let (Some(get_media), Some(tracks_get), Some(tracks_release)) =
            (self.mp_get_media, self.media_tracks_get, self.media_tracks_release)
        else {
            return out;
        };
        if self.player.is_null() {
            return out;
        }
        unsafe {
            let md = get_media(self.player);
            if md.is_null() {
                return out;
            }
            let mut tracks: *mut *mut MediaTrack = std::ptr::null_mut();
            let n = tracks_get(md, &mut tracks);
            if !tracks.is_null() {
                for i in 0..n as usize {
                    let tr = *tracks.add(i);
                    if tr.is_null() || (*tr).track_type != 2 {
                        continue;
                    }
                    let cc = (*tr).codec.to_le_bytes();
                    let name = String::from_utf8_lossy(&cc).trim().to_ascii_lowercase();
                    // libVLC names them "bdpg" (PGS), "spu " (DVD), "dvbs", "xsub", "dsub"; the reference's own test
                    // is `/pgs|dvd_sub|dvb_sub|xsub/` against the probe's codec name (Subtitles.qml:13)
                    if ["bdpg", "pgs", "dvd", "spu", "dvb", "xsub", "dsub"].iter().any(|k| name.starts_with(k)) {
                        out.push((*tr).id);
                    }
                    crate::log::line(&format!("subtitle track {}: codec {:?}, bitmap {}", (*tr).id, name, out.last() == Some(&(*tr).id)));
                }
                tracks_release(tracks, n);
            }
            (self.media_release)(md);
        }
        out
    }

    fn track_list(&self, f: FnTrackList, skip_negative: bool) -> Vec<(i32, String)> {
        let mut out = Vec::new();
        if self.player.is_null() {
            return out;
        }
        unsafe {
            let list = f(self.player);
            let mut t = list;
            while !t.is_null() {
                let d = &*t;
                if !(skip_negative && d.id < 0) {
                    let name = if d.name.is_null() { String::new() } else { CStr::from_ptr(d.name).to_string_lossy().into_owned() };
                    out.push((d.id, name));
                }
                t = d.next;
            }
            if !list.is_null() {
                (self.track_list_release)(list);
            }
        }
        out
    }

    pub fn audio_track(&self) -> i32 {
        if self.player.is_null() { -1 } else { unsafe { (self.audio_get_track)(self.player) } }
    }

    pub fn set_audio_track(&mut self, id: i32) {
        if !self.player.is_null() {
            unsafe { (self.audio_set_track)(self.player, id); }
        }
    }

    pub fn spu_track(&self) -> i32 {
        if self.player.is_null() { -1 } else { unsafe { (self.spu_get_track)(self.player) } }
    }

    pub fn set_spu(&mut self, id: i32) {
        if !self.player.is_null() {
            unsafe { (self.spu_set_track)(self.player, id); }
        }
    }

    /// VlcPlayer::setAudioDelay: milliseconds in, microseconds to libVLC, kept for the next file
    pub fn set_audio_delay(&mut self, ms: f64) {
        self.audio_delay_us = (ms * 1000.0).round() as i64;
        if !self.player.is_null() {
            unsafe { (self.audio_set_delay)(self.player, self.audio_delay_us); }
        }
    }

    /// VlcPlayer::setEqualizer (vlcplayer.cpp:690-695): `bands` is [preamp, the ten bands] in dB, or None for off.
    /// The equalizer object is kept across files (vlcplayer.cpp:143) and put on the running player at once.
    pub fn set_equalizer(&mut self, bands: Option<[f32; 11]>) -> bool {
        let (Some(new), Some(set)) = (self.eq_new, self.mp_set_equalizer) else { return false };
        unsafe {
            if let Some(old) = self.eq_release {
                if !self.eq.is_null() {
                    old(self.eq);
                }
            }
            self.eq = match bands {
                Some(b) => {
                    let e = new();
                    if e.is_null() {
                        return false;
                    }
                    if let Some(p) = self.eq_set_preamp {
                        p(e, b[0]);
                    }
                    if let Some(a) = self.eq_set_amp {
                        for i in 0..10 {
                            a(e, b[i + 1], i as c_uint);
                        }
                    }
                    e
                }
                None => std::ptr::null_mut(),
            };
            if !self.player.is_null() {
                set(self.player, self.eq);
            }
        }
        true
    }

    /// VlcPlayer::setStereo (vlcplayer.cpp:711-717): `downmix` keeps the reference's meaning - true is stereo, false
    /// keeps the file's own channels - and it is put on the player that is running, as applyStereo() does.
    /// vlcplayer.h:126 setFastSeek() and vlcplayer.cpp:439: a boolean variable on the media player itself
    /// ("input-fast-seek"), which the input inherits when it opens. Applied to the current player, and again to every
    /// player that opens after it.
    pub fn set_fast_seek(&mut self, on: bool) -> bool {
        self.fast_seek = on;
        if self.player.is_null() {
            return false;
        }
        if let (Some(set), Some(create)) = (self.var_set_checked, self.var_create) {
            unsafe {
                let v = VlcValue { i_int: i64::from(on) };
                let name = b"input-fast-seek\0".as_ptr() as *const c_char;
                if set(self.player as *mut c_void, name, VAR_BOOL, v) != 0 {
                    create(self.player as *mut c_void, name, VAR_BOOL);
                    set(self.player as *mut c_void, name, VAR_BOOL, v);
                }
            }
            crate::log::line(&format!("fastSeek: {} (input-fast-seek on the media player)", if on { "on" } else { "off" }));
            return true;
        }
        crate::log::line("fastSeek: libvlccore's variables are not available, so it is kept for the next player only");
        false
    }

    /// vlcplayer.cpp:658-670 holdChild(): the media player's children, held, the one whose type name is `want`.
    fn hold_child(&self, want: &str) -> *mut c_void {
        let (Some(list_children), Some(hold)) = (self.list_children, self.obj_hold) else {
            crate::log::line("hold_child: libvlccore's list functions are missing");
            return std::ptr::null_mut();
        };
        if self.player.is_null() { return std::ptr::null_mut(); }
        unsafe {
            let l = list_children(self.player as *mut c_void);
            if l.is_null() {
                crate::log::line("hold_child: vlc_list_children gave no list");
                return std::ptr::null_mut();
            }
            crate::log::line(&format!("hold_child: {} children", (*l).i_count));
            let mut found: *mut c_void = std::ptr::null_mut();
            for i in 0..(*l).i_count as isize {
                let o = (*(*l).p_values.add(i as usize)).p_address;
                if o.is_null() { continue; }
                let t = *(o as *mut *const c_char);
                let name = if t.is_null() { String::new() } else { std::ffi::CStr::from_ptr(t).to_string_lossy().into_owned() };
                if found.is_null() && name == want {
                    hold(o);
                    found = o;
                    crate::log::line(&format!("hold_child: matched {name:?}"));
                }
                // no release per child here: `vlc_list_release` releases every object the list holds as well as the
                // list itself, so releasing each one here released them twice - the reference frees the list with
                // libc's free() instead (`vlcplayer.cpp:791` `core.free_(l->p_values); core.free_(l)`), which is why
                // its per-child release is balanced and this one was not. Measured 0.9.49: writing the audio filters'
                // values on the audio output crashed the process every time, and this double release is why.
            }
            if let Some(rel) = self.list_release { rel(l); }
            found
        }
    }

    /// vlcplayer.cpp:84 `bool isDvd() const { return m_dvd; }`
    pub fn is_dvd(&self) -> bool {
        self.dvd
    }

    /// vlcplayer.cpp:759-765 titles(): each title's duration, name and flags (bit 1 `menu`, bit 2 `interactive`).
    pub fn titles(&self) -> Vec<(i64, String, u32)> {
        let Some(get) = self.get_titles else { return Vec::new() };
        if self.player.is_null() { return Vec::new(); }
        let mut out = Vec::new();
        unsafe {
            let mut list: *mut *mut TitleDesc = std::ptr::null_mut();
            let n = get(self.player, &mut list);
            if n > 0 && !list.is_null() {
                for i in 0..n as usize {
                    let t = *list.add(i);
                    if t.is_null() { continue; }
                    let name = if (*t).name.is_null() { String::new() } else { std::ffi::CStr::from_ptr((*t).name).to_string_lossy().into_owned() };
                    out.push(((*t).duration, name, (*t).flags));
                }
                if let Some(rel) = self.titles_release { rel(list, n as c_uint); }
            }
        }
        out
    }

    /// vlcplayer.cpp:761 `setTitle(int i)`: the title the disc plays.
    pub fn set_title(&self, i: i32) {
        if let Some(set) = self.set_title {
            if !self.player.is_null() {
                unsafe { set(self.player, i as c_int) };
            }
        }
    }

    /// `player.title`: the title the input is on, -1 when there is none.
    pub fn current_title(&self) -> i32 {
        match self.get_title {
            Some(get) if !self.player.is_null() => unsafe { get(self.player) },
            _ => -1,
        }
    }

    /// Engine.qml:178-182 `dvdMenu`: a disc is open, the input is on a title, and that title is the disc's menu or an
    /// interactive one (title 0 counts as the menu).
    pub fn dvd_menu_active(&self) -> bool {
        if !self.dvd { return false; }
        let Some(get) = self.get_title else { return false };
        if self.player.is_null() { return false; }
        let title = unsafe { get(self.player) };
        if title < 0 { return false; }
        if title == 0 { return true; }
        let t = self.titles();
        t.get(title as usize).map(|(_, _, flags)| flags & 0x3 != 0).unwrap_or(false)
    }

    /// vlcplayer.cpp:747 `navigate(int mode)`: libvlc_media_player_navigate. Engine.qml:185 is the map the reference
    /// uses - Enter 0, ArrowUp 1, ArrowDown 2, ArrowLeft 3, ArrowRight 4.
    pub fn navigate(&self, mode: u32) {
        if let Some(nav) = self.navigate {
            if !self.player.is_null() {
                unsafe { nav(self.player, mode as c_uint) };
            }
        }
    }

    /// vlcplayer.cpp:749-753 dvdMenu(): the disc's menu, like VLC's Menu button - trigger the input's "menu-title".
    /// Not navigate(): the reference does not use the navigate call for the menu itself.
    pub fn dvd_menu(&mut self) -> bool {
        let Some(trigger) = self.var_trigger else { return false };
        let input = self.hold_child("input");
        if input.is_null() {
            crate::log::line("dvd: no input object, so no menu to show");
            return false;
        }
        let ok = unsafe {
            let name = b"menu-title\0".as_ptr() as *const c_char;
            trigger(input, name) == 0
        };
        if let Some(rel) = self.obj_release { unsafe { rel(input) }; }
        crate::log::line(&format!("dvd: menu-title triggered -> {ok}"));
        ok
    }

    /// vlcplayer.cpp:766-779 dvdMouse(): the point goes to every "video output" child as "mouse-moved", and as
    /// "mouse-clicked" too when it is a click. The count of outputs it reached is the reference's return value.
    pub fn dvd_mouse(&mut self, x: i32, y: i32, click: bool) -> i32 {
        let (Some(set), Some(create)) = (self.var_set_checked, self.var_create) else { return 0 };
        let (Some(list_children), Some(hold)) = (self.list_children, self.obj_hold) else { return 0 };
        if self.player.is_null() { return 0; }
        let v = VlcValue { coords: VlcCoords { x: x as c_int, y: y as c_int } };
        let mut n = 0;
        unsafe {
            let l = list_children(self.player as *mut c_void);
            if l.is_null() { return 0; }
            for i in 0..(*l).i_count as isize {
                let o = (*(*l).p_values.add(i as usize)).p_address;
                if o.is_null() { continue; }
                let t = *(o as *mut *const c_char);
                let name = if t.is_null() { String::new() } else { std::ffi::CStr::from_ptr(t).to_string_lossy().into_owned() };
                if name == "video output" {
                    hold(o);
                    for var in [b"mouse-moved\0".as_slice(), b"mouse-clicked\0".as_slice()] {
                        if var.starts_with(b"mouse-clicked") && !click { continue; }
                        let c = std::ffi::CString::new(&var[..var.len() - 1]).unwrap_or_default();
                        if set(o, c.as_ptr(), VAR_COORDS, v) != 0 {
                            create(o, c.as_ptr(), VAR_COORDS);
                            set(o, c.as_ptr(), VAR_COORDS, v);
                        }
                    }
                    if let Some(rel) = self.obj_release { rel(o); }
                    n += 1;
                } else if let Some(rel) = self.obj_release { rel(o); }
            }
            if let Some(rel) = self.list_release { rel(l); }
        }
        n
    }

    /// True when the file is playing through this port's own FFmpeg pipe (`:vlcr-ffmpeg=`), which libVLC reaches
    /// through an imem demux. Recording there produces no streams and has taken the app down, so Record refuses.
    pub fn plays_through_imem(&self) -> bool {
        self.tc.get()
    }

    /// `input-record-path` on the media player. vlcplayer.cpp:759 sets it when R is pressed, but libVLC's input reads
    /// that variable as the input is created, so this port also puts it on the player the moment a media opens - the
    /// one step of this feature that is plumbing rather than the reference's own line (logged in docs/differences.md).
    pub fn set_record_path(&mut self, folder: &str) {
        self.record_path = Some(folder.to_string());
        if std::env::var("YPLAYER_REC_NO_EARLY_PATH").is_err() {
            self.apply_record_path();
        }
    }

    fn apply_record_path(&self) {
        let (Some(set), Some(create)) = (self.var_set_checked, self.var_create) else { return };
        let Some(dir) = self.record_path.as_ref().filter(|d| !d.is_empty()) else { return };
        if self.player.is_null() {
            return;
        }
        let c = std::ffi::CString::new(dir.as_str()).unwrap_or_default();
        unsafe {
            let name = b"input-record-path\0".as_ptr() as *const c_char;
            let v = VlcValue { psz_string: c.as_ptr() as *mut c_char };
            if set(self.player as *mut c_void, name, VAR_STRING, v) != 0 {
                create(self.player as *mut c_void, name, VAR_STRING);
                set(self.player as *mut c_void, name, VAR_STRING, v);
            }
        }
    }

    /// vlcplayer.cpp:757-765 record(): the folder on the media player as `input-record-path`, then the input's own
    /// `record` flag, in that order. False where the reference returns false - no player, or libVLC refused.
    pub fn record(&mut self, on: bool, folder: &str) -> bool {
        if self.player.is_null() {
            return false;
        }
        let (Some(set), Some(create)) = (self.var_set_checked, self.var_create) else { return false };
        if on && !folder.is_empty() {
            let dir = std::ffi::CString::new(folder).unwrap_or_default();
            unsafe {
                let name = b"input-record-path\0".as_ptr() as *const c_char;
                let v = VlcValue { psz_string: dir.as_ptr() as *mut c_char };
                if set(self.player as *mut c_void, name, VAR_STRING, v) != 0 {
                    create(self.player as *mut c_void, name, VAR_STRING);
                    set(self.player as *mut c_void, name, VAR_STRING, v);
                }
            }
        }
        let input = self.hold_child("input");
        if input.is_null() {
            crate::log::line("record: no input object, so nothing to set the flag on");
            return false;
        }
        let ok = unsafe {
            let name = b"record\0".as_ptr() as *const c_char;
            let r = set(input, name, VAR_BOOL, VlcValue { b_bool: on });
            if let Some(rel) = self.obj_release { rel(input); }
            r == 0
        };
        if ok {
            self.recording = on;
        }
        crate::log::line(&format!("record: {} folder={:?} -> {}", if on { "start" } else { "stop" }, folder, if ok { "ok" } else { "refused" }));
        ok
    }

    pub fn set_stereo(&mut self, downmix: bool) -> bool {
        self.stereo_downmix = downmix;
        // vlcplayer.cpp:140-142 and 711-715: the integer on the instance's own object, created if it is not there yet
        if let (Some(set), false) = (self.var_set_checked, self.instance.is_null()) {
            let v = VlcValue { i_int: i64::from(downmix) };
            let name = b"stereo-mode\0".as_ptr() as *const c_char;
            unsafe {
                let obj = *(self.instance as *const *mut c_void); // vlcplayer.cpp:714 `*(void **)inst`
                if set(obj, name, VAR_INTEGER, v) != 0 {
                    if let Some(create) = self.var_create {
                        create(obj, name, VAR_INTEGER);
                    }
                    set(obj, name, VAR_INTEGER, v);
                }
            }
            // vlcplayer.cpp:834-839 applyStereo(): the same integer on the running audio output as well. VLC takes the
            // mode from the instance for the next decoder, but the output already open keeps its own copy - set only on
            // the instance, the setting changes nothing until the file is reopened (measured 0.9.48: a 5.1 file still
            // reached PulseAudio as 2 channels with the surround setting on)
            let child = self.hold_child("audio output");
            if !child.is_null() {
                unsafe {
                    if set(child, name, VAR_INTEGER, v) != 0 {
                        if let Some(create) = self.var_create {
                            create(child, name, VAR_INTEGER);
                        }
                        set(child, name, VAR_INTEGER, v);
                    }
                }
                if let Some(rel) = self.obj_release {
                    unsafe { rel(child) };
                }
            }
            return true;
        }
        // older libraries: the public call by name, when it exists (VLC 4)
        let Some(set) = self.audio_set_stereo_mode else { return false };
        if self.player.is_null() {
            return true;
        }
        let mode = if downmix { b"stereo\0".as_ptr() } else { b"auto\0".as_ptr() } as *const c_char;
        unsafe { set(self.player, mode) == 0 }
    }

    /// vlcplayer.cpp's applyFx(): the audio filters read their settings from the **audio output** object's own
    /// variables (`setVar(a, "compressor-threshold", VAR_FLOAT, ...)`), not from the media's options. Returns how many
    /// of the values were accepted.
    pub fn set_fx_vars_on_aout(&self, vals: &[(&str, f32)]) -> usize {
        let Some(set) = self.var_set_checked else { return 0 };
        let a = self.hold_child("audio output");
        if a.is_null() {
            crate::log::line("fx-aout: no audio output child");
            return 0;
        }
        let mut ok = 0usize;
        for (name, v) in vals {
            let c = match std::ffi::CString::new(*name) { Ok(c) => c, Err(_) => continue };
            unsafe {
                let val = VlcValue { f_float: *v };
                let mut r = set(a, c.as_ptr(), VAR_FLOAT, val);
                if r != 0 {
                    if let Some(create) = self.var_create { create(a, c.as_ptr(), VAR_FLOAT); }
                    r = set(a, c.as_ptr(), VAR_FLOAT, val);
                }
                if r == 0 { ok += 1; }
            }
        }
        if let Some(rel) = self.obj_release { unsafe { rel(a) }; }
        crate::log::line(&format!("fx-aout: {ok} of {} values set on the audio output", vals.len()));
        ok
    }

    /// VlcPlayer::setSpuDelay: the delay in microseconds, and only when it changed and a subtitle track is on
    pub fn set_spu_delay(&mut self, seconds: f64) {
        let us = (seconds * 1e6).round() as i64;
        if us == self.spu_delay_us {
            return;
        }
        self.spu_delay_us = us;
        if !self.player.is_null() && self.spu_track() >= 0 {
            unsafe { (self.video_set_spu_delay)(self.player, us); }
        }
    }

    pub fn video_size(&self) -> (u32, u32) {
        // vlcplayer.cpp's videoSizeChanged comes from the video output's own format, which is what onFormat was told
        // when libVLC handed us the picture. That is the size the picture really has: libvlc_video_get_size answers 0
        // for a source the adaptive module feeds (an HLS playlist), which is why the quality badge never appeared for
        // a stream. The libVLC call stays as the fallback for a source with no picture of its own yet.
        {
            let sh = self.shared.lock().unwrap_or_else(|e| e.into_inner());
            if sh.width > 0 && sh.height > 0 {
                return (sh.width, sh.height);
            }
        }
        if self.player.is_null() {
            return (0, 0);
        }
        let (mut w, mut h) = (0 as c_uint, 0 as c_uint);
        unsafe { (self.video_get_size)(self.player, 0, &mut w, &mut h) };
        (w, h)
    }

    /// The length of a file in milliseconds, read by libVLC itself (library.cpp asks the same of each file).
    pub fn duration_of(&self, path: &str) -> i64 {
        unsafe {
            let c = match CString::new(path) {
                Ok(c) => c,
                Err(_) => return 0,
            };
            let media = (self.media_new_path)(self.instance, c.as_ptr());
            if media.is_null() {
                return 0;
            }
            (self.media_parse)(media);
            let ms = (self.media_duration)(media);
            (self.media_release)(media);
            ms
        }
    }

    /// #140: the screen's own refresh interval, as the interface measures it (0: unknown, no pacing)
    pub fn set_display_period(&mut self, seconds: f32) {
        self.display_period = seconds.clamp(0.0, 0.05);
    }

    /// #171 in the reference: how many pictures libVLC delivered, and how many went to the screen.
    /// vlcplayer.cpp stats(): libVLC's own counts for the media that plays, plus the numbers Vela keeps. The panel
    /// takes two readings a second apart and subtracts them for its per-second rates.
    pub fn stats(&self) -> Stats {
        let (delivered, shown, held, _paced) = self.counters();
        let mut st = Stats { from_vlc: delivered as i64, to_window: shown as i64, skipped: held as i64, ..Default::default() };
        if let Ok(s) = self.shared.lock() {
            st.frame = (s.width, s.height);
            st.chroma = s.chroma.clone();
        }
        // vlcplayer.cpp: the refresh the grid settled on, in Hz
        if let Some((_last, vp)) = crate::vsync::grid() {
            if vp > 0 {
                st.hz = 1e9 / vp as f64;
            }
        }
        let (Some(get_media), Some(get_stats), Some(tracks_get), Some(tracks_release)) =
            (self.mp_get_media, self.media_get_stats, self.media_tracks_get, self.media_tracks_release)
        else {
            return st;
        };
        unsafe {
            // the player can be gone (a file that failed to open leaves it null) while the statistics panel is
            // still open: asking libVLC about a null player crashed the program (her finding, 2026-12-23)
            if self.player.is_null() {
                return st;
            }
            let md = get_media(self.player);
            if md.is_null() {
                return st;
            }
            let mut s: MediaStats = std::mem::zeroed();
            if get_stats(md, &mut s) != 0 {
                st.decoded = s.decoded_video as i64;
                st.displayed = s.displayed_pictures as i64;
                st.lost = s.lost_pictures as i64;
                st.corrupted = s.demux_corrupted as i64;
                st.lost_audio = s.lost_abuffers as i64;
                // libVLC's rate is bytes per millisecond; the panel shows kb/s
                st.input_kbps = s.input_bitrate as f64 * 8000.0;
            }
            let mut tracks: *mut *mut MediaTrack = std::ptr::null_mut();
            let n = tracks_get(md, &mut tracks);
            if !tracks.is_null() {
                for i in 0..n as usize {
                    let tr = *tracks.add(i);
                    if tr.is_null() || (*tr).track_type != 1 {
                        continue;
                    }
                    let cc = (*tr).codec.to_le_bytes();
                    st.codec = String::from_utf8_lossy(&cc).trim().to_string();
                    let v = (*tr).video;
                    if !v.is_null() {
                        if (*v).frame_rate_den != 0 {
                            st.fps = (*v).frame_rate_num as f64 / (*v).frame_rate_den as f64;
                        }
                        st.size = ((*v).width, (*v).height);
                    }
                    break;
                }
                tracks_release(tracks, n);
            }
            (self.media_release)(md);
        }
        st
    }

    /// (delivered, shown, held, paced): paced is how many pictures the grid released at their refresh, so a log
    /// shows whether the pacing runs at all - `held` alone cannot tell that
    /// The UI's context, so the thread that receives a picture can ask for the repaint that shows it. Called once a
    /// frame from `MainWindow::update`; the clone is a few words.
    pub fn attach_ctx(&mut self, ctx: &egui::Context) {
        let shared = self.shared.clone();
        let mut guard = match shared.lock() {
            Ok(g) => g,
            Err(_) => return,
        };
        guard.ctx = Some(ctx.clone());
    }

    pub fn counters(&self) -> (u64, u64, u64, u64) {
        match self.shared.lock() {
            Ok(s) => (s.delivered, self.seen, s.held, self.paced.get()),
            Err(_) => (0, 0, 0, self.paced.get()),
        }
    }

    /// The picture libVLC has on screen, written to `path`. Used when no thumbnail could be made: ffmpeg absent means
    /// no picture on the card for a file it has never seen, and the frame the player already holds costs nothing.
    /// Asks for a card's picture: the next frame libVLC presents is written to `path` (see Shared::snap). The
    /// snapshot call itself is not used - it answers false on a memory vout, and this player sets up one of those.
    pub fn want_snapshot(&self, path: std::path::PathBuf) {
        if let Ok(mut s) = self.shared.lock() {
            s.snap = Some(path);
        }
    }

    pub fn take_snapshot(&self, path: &std::path::Path) -> bool {
        if self.player.is_null() {
            return false;
        }
        let Ok(c) = std::ffi::CString::new(path.to_string_lossy().as_bytes()) else {
            return false;
        };
        unsafe { (self.take_snapshot_fn)(self.player, 0, c.as_ptr(), 0, 0) == 0 }
    }

    pub fn stop(&mut self) {
        if !self.player.is_null() {
            unsafe {
                (self.mp_stop)(self.player);
                (self.mp_release)(self.player);
            }
            self.player = std::ptr::null_mut();
            self.last_time.set(0);
            if let Ok(mut s) = self.shared.lock() {
                s.mp = 0;
                s.tracks = None;
                s.snap = None;
            }
        }
        // The six picture buffers and the converted copy are only as large as the last file needed, and at 4K they
        // are about 200 MB that stayed taken for the rest of the session. Nothing can arrive once the player is
        // released, so they are handed back here (her finding, 2026-12-23).
        if let Ok(mut s) = self.shared.lock() {
            s.buffers = Vec::new();
            s.pixels = Vec::new();
            s.width = 0;
            s.height = 0;
            s.pitch = 0;
            s.lines = 0;
            s.latest = None;
        }
        self.last_shown = None;
        self.pace_target.set(None);
        self.held_now.set(0);
        self.defer_since = None;
        // The media player was the last holder of the media, so the arguments the FFmpeg stream was opened with can
        // go now. Every open goes through stop() first, so this list holds at most one entry per open in flight.
        for p in self.tc_pending.drain(..) {
            if !p.is_null() {
                drop(unsafe { Box::from_raw(p as *mut crate::tc_source::TcArgs) });
            }
        }
    }

    /// vlcplayer.cpp m_last: the last picture libVLC wrote, copied out without waiting for a refresh and without
    /// counting as shown. Playback.qml's snapshot() saves this one.
    pub fn last_frame(&self) -> Option<Frame> {
        let shared = self.shared.clone();
        let s = shared.lock().ok()?;
        let (_, generation) = s.latest?;
        Some(Frame { width: s.width, height: s.height, pixels: s.pixels.clone(), generation })
    }

    pub fn frame(&mut self) -> Option<Frame> {
        let shared = self.shared.clone();
        // diagnostic (0.8.313): how long this thread waited for the picture lock, which the callback thread holds
        // while it converts a picture
        let waited = std::time::Instant::now();
        let mut s = shared.lock().ok()?;
        let waited_ms = waited.elapsed().as_secs_f64() * 1000.0;
        if waited_ms > 20.0 {
            crate::log::line(&format!("lock: frame waited {waited_ms:.1} ms for the picture lock"));
        }
        let (idx, generation) = s.latest?;
        if generation == self.seen {
            return None;
        }
        // #140 / #171: vlcplayer.cpp deliver(). Each frame was given the refresh it belongs to when libVLC handed
        // it over (pace(), on the callback thread); here the picture the window is making takes the frames whose
        // refresh it is for - the newest of them shows - and asks for the next picture at the next refresh while any
        // are still waiting (onSwap()).
        let no_pace = std::env::var("YPLAYER_NO_PACE").is_ok();
        let grid = if no_pace { None } else { crate::vsync::grid() };
        let now = crate::vsync::now_ns();
        let mut took = 0u64;
        match grid {
            Some((last, vp)) if vp > 0 => {
                // (the picture made now shows on the next refresh; frames are matched to it with half a refresh to
                // spare, their refresh having been worked out from an earlier measure of the refreshes)
                let next = last + ((now + 300_000 - last) / vp + 1) * vp;
                loop {
                    let Some(f) = s.due.front().cloned() else { break };
                    // (#171: a frame never waits longer than a quarter of a second, whatever was worked out for it)
                    let old = now - f.at > 250_000_000;
                    if f.target == 0 || f.target <= next + vp / 2 || old {
                        s.due.pop_front();
                        took += 1;
                    } else {
                        break;
                    }
                }
                // onSwap(): while frames come in and their refreshes are known, the window draws at every refresh -
                // not only when a frame arrives, or two frames would land in one picture and one of them never show
                if now - s.arrive < 300_000_000 {
                    if let Some(ctx) = s.ctx.clone() {
                        ctx.request_repaint_after(std::time::Duration::from_nanos(vp as u64));
                    }
                }
            }
            _ => {
                // (where the refreshes are not known: one frame for each picture the window makes; more than three
                // waiting and the oldest go, #171)
                while s.due.len() > 3 {
                    s.due.pop_front();
                }
                if s.due.pop_front().is_some() {
                    took = 1;
                }
            }
        }
        if took > 1 {
            s.held += took - 1;
        }
        if took == 0 {
            return None;
        }
        // (testing: the frame's refresh against the moment it is shown, so the pacing can be measured off the log)
        if std::env::var("YPLAYER_PACE_LOG").is_ok() {
            if let Some((last, vp)) = grid {
                let off = (now - (last + ((now - last + vp / 2) / vp) * vp)) as f64 / 1e6;
                crate::log::line(&format!("pacelog: off {off:.2} ms, took {took}, due {}, delivered {}", s.due.len(), s.delivered));
            }
        }
        self.seen = generation;
        // #137: vlcplayer.cpp show() -> sampleBars(): the picture is looked at here, where it is handed over. Only
        // that path needs the raw bytes, so the buffer is copied only while the bars are being sampled.
        let (w, h, pitch) = (s.width, s.height, s.pitch);
        // autoCrop reads the picture where it lies instead of copying the whole buffer first: the guard borrows the
        // Arc, not the player, so the sampling can run inside it (her finding, 2026-12-23)
        if self.crop_on && idx < s.buffers.len() {
            self.sample_bars(w, h, pitch, &s.buffers[idx]);
        }
        // The last copy, and the measurement that says to leave it (2026-12-24): one copy of the converted picture
        // costs ~0.22 ms at 1080p on this box (0.47-0.49 ms per drawn frame with one copy, 0.69-0.72 ms with two,
        // and 0.18 ms for an 8.3 MB memcpy on its own) - under one percent of a 30 fps frame. Removing it means
        // either an allocation per frame or passing an Arc back and forth through the upload, in a hot path, for
        // that. It stays.
        let pixels = s.pixels.clone();
        // one-time diagnostic (2026-12-24): which rows of the buffer libVLC actually filled, so a size libVLC asks
        // for that is larger than the file can be told apart from padding
        if generation == 1 {
            let (wu, hu) = (w as usize, h as usize);
            let (mut first, mut last) = (hu, 0usize);
            for y in 0..hu {
                let mut any = false;
                for x in 0..wu {
                    let c = pixels[y * wu + x];
                    if c.r() > 8 || c.g() > 8 || c.b() > 8 { any = true; break; }
                }
                if any {
                    if first == hu { first = y; }
                    last = y;
                }
            }
            crate::log::line(&format!("frame rows: {wu}x{hu}, first row with picture {first}, last row with picture {last}"));
        }
        Some(Frame { width: w, height: h, pixels, generation })
    }

    /// vlcplayer.cpp setAutoCropOn() / resetBars(): switching the setting clears what was found, so the frames that
    /// come after it are the only ones that count.
    pub fn set_auto_crop_on(&mut self, on: bool) {
        if on == self.crop_on {
            return;
        }
        self.crop_on = on;
        self.bar_samples.clear();
        self.last_bar_sample = -1;
        self.bars = None;
    }

    /// vlcplayer.cpp autoCrop(): the bars in the picture's pixels. A bar of less than 1 % is noise or an encoder's
    /// edge, and the numbers are even, like the picture. This port's frame is the picture (libVLC hands over the
    /// decoder's own size), so the frame's pixels are the picture's - the reference can have a frame of another size.
    pub fn auto_crop(&self) -> (i32, i32, i32, i32) {
        let (fw, fh) = self.bars_frame;
        let Some((t, b, l, r)) = self.bars else { return (0, 0, 0, 0) };
        if fw == 0 || fh == 0 {
            return (0, 0, 0, 0);
        }
        let side = |px: i32, of: i32| -> i32 { if px * 100 < of { 0 } else { px & !1 } };
        (side(t, fh as i32), side(fh as i32 - 1 - b, fh as i32), side(l, fw as i32), side(fw as i32 - 1 - r, fw as i32))
    }

    /// vlcplayer.cpp sampleBars(): one frame a second of playing time, and the bars are what the frames from at
    /// least three moments agree on (the union of their content, so a later bright scene can only make a bar
    /// smaller). The last 30 are kept.
    fn sample_bars(&mut self, w: u32, h: u32, pitch: u32, data: &[u8]) {
        if !self.crop_on {
            return;
        }
        let t = self.time();
        if self.last_bar_sample >= 0 && (t - self.last_bar_sample).abs() < 1000 {
            return;
        }
        self.last_bar_sample = t;
        let Some(c) = content_of(data, w, h, pitch) else { return };
        if (w, h) != self.bars_frame {
            self.bar_samples.clear();
            self.bars_frame = (w, h);
        }
        self.bar_samples.push(c);
        if self.bar_samples.len() < 3 {
            return;
        }
        let mut u = self.bar_samples[0];
        for s in &self.bar_samples {
            u = (u.0.min(s.0), u.1.min(s.1), u.2.max(s.2), u.3.max(s.3));
        }
        if self.bar_samples.len() > 30 {
            self.bar_samples.remove(0);
        }
        let bars = (u.1, u.3, u.0, u.2);
        if self.bars != Some(bars) {
            self.bars = Some(bars);
            // (the content the frames agree on: left, top, right, bottom - the bars are the rest)
            crate::log::line(&format!("autocrop: content l={} t={} r={} b={}", u.0, u.1, u.2, u.3));
        }
    }
}

/// vlcplayer.cpp contentOf() (#137): the part of the frame that is not a black bar. A row (or a column) is a bar when
/// at most 1 % of it - every second pixel - is not black. None when the frame is black nearly everywhere (a fade, a
/// dark scene) or when only a small part of it shows (a logo or a title on black): real bars always leave more than
/// half. The reference reads the Y plane and calls a pixel bright above 32 on the video range (16…235); this port's
/// frame is RV32, so the luma is worked out from R, G and B here and compared with the same 32.
fn content_of(data: &[u8], w: u32, h: u32, pitch: u32) -> Option<(i32, i32, i32, i32)> {
    let (wi, hi) = (w as i32, h as i32);
    if wi < 4 || hi < 4 {
        return None;
    }
    let luma = |x: i32, y: i32| -> u32 {
        if x < 0 || y < 0 || x >= wi || y >= hi {
            return 255;
        }
        let o = (y as u32 * pitch + x as u32 * 4) as usize;
        let p = &data[o..o + 3];
        (77 * p[2] as u32 + 150 * p[1] as u32 + 29 * p[0] as u32) >> 8
    };
    let dark = |x0: i32, y0: i32, dx: i32, dy: i32, n: i32| -> bool {
        let (mut bright, mut seen, mut i) = (0, 0, 0);
        while i < n {
            if luma(x0 + dx * i, y0 + dy * i) > 32 {
                bright += 1;
            }
            seen += 1;
            i += 2;
        }
        bright * 100 <= seen
    };
    let (mut t, mut b, mut l, mut r) = (0, hi - 1, 0, wi - 1);
    while t < hi / 2 && dark(0, t, 1, 0, wi) {
        t += 1;
    }
    while b > hi / 2 && dark(0, b, 1, 0, wi) {
        b -= 1;
    }
    while l < wi / 2 && dark(l, t, 0, 1, b - t + 1) {
        l += 1;
    }
    while r > wi / 2 && dark(r, t, 0, 1, b - t + 1) {
        r -= 1;
    }
    let (cw, ch) = (r - l + 1, b - t + 1);
    if cw * 2 < wi || ch * 2 < hi {
        return None;
    }
    Some((l, t, r, b))
}

impl Drop for VlcPlayer {
    fn drop(&mut self) {
        self.stop();
        unsafe {
            (self.release)(self.instance);
            drop(Box::from_raw(self.shared_ptr as *mut Arc<Mutex<Shared>>));
        }
        let _ = (self.new_, self.media_release, self.mp_release, self.media_add_option, self.media_new_path, self.media_new_location);
    }
}

/// Where libVLC is looked for: YPLAYER_VLC, then next to the program (and its "vlc" and "lib" folders),
/// then the system's own. The reference does the same with VLCR_VLC.
pub(crate) fn load_library() -> Option<(libloading::Library, String, std::path::PathBuf)> {
    let mut dirs: Vec<std::path::PathBuf> = Vec::new();
    if let Ok(dir) = std::env::var("YPLAYER_VLC") {
        dirs.push(dir.into());
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            // Her layout, 27 December 2026: `yplayer.exe`, `ffmpeg.exe` and `Vlc/` side by side in one folder. The
            // copy that travels with the program is looked for first, in the two spellings, and only then the VLC
            // installed on the machine.
            dirs.push(dir.join("Vlc"));
            dirs.push(dir.join("vlc"));
            dirs.push(dir.to_path_buf());
            dirs.push(dir.join("lib"));
            dirs.push(dir.join("vlc").join("lib"));
        }
    }
    // The installed VLC, by the paths an installer puts it in. A list of known absolute folders is not a search:
    // nothing here can be steered by a file sitting next to the video the user opened (her finding 2, 2026-12-23).
    #[cfg(target_os = "windows")]
    for var in ["ProgramFiles", "ProgramFiles(x86)"] {
        if let Ok(pf) = std::env::var(var) {
            dirs.push(std::path::PathBuf::from(pf).join("VideoLAN").join("VLC"));
        }
    }
    #[cfg(target_os = "macos")]
    dirs.push(std::path::PathBuf::from("/Applications/VLC.app/Contents/MacOS/lib"));
    #[cfg(all(unix, not(target_os = "macos")))]
    for d in ["/usr/lib/x86_64-linux-gnu", "/usr/lib/aarch64-linux-gnu", "/usr/lib", "/usr/lib64", "/usr/local/lib", "/usr/local/lib64", "/opt/vlc/lib"] {
        dirs.push(std::path::PathBuf::from(d));
    }
    #[cfg(target_os = "windows")]
    const NAMES: [&str; 1] = ["libvlc.dll"];
    #[cfg(target_os = "macos")]
    const NAMES: [&str; 2] = ["libvlc.dylib", "libvlc.5.dylib"];
    #[cfg(all(unix, not(target_os = "macos")))]
    const NAMES: [&str; 3] = ["libvlc.so.5", "libvlc.so", "libvlc.so.12"];
    for dir in &dirs {
        for name in NAMES {
            let path = dir.join(name);
            if !path.is_file() {
                continue;
            }
            // absolute from here on: libloading with a path that carries a separator never searches
            let path = path.canonicalize().unwrap_or(path);
            // libVLC finds its plugins next to libvlccore: "plugins" in that folder, or "vlc/plugins"
            for plugins in [dir.join("plugins"), dir.join("vlc").join("plugins")] {
                if plugins.is_dir() && std::env::var_os("VLC_PLUGIN_PATH").is_none() {
                    std::env::set_var("VLC_PLUGIN_PATH", &plugins);
                    break;
                }
            }
            // Windows: libvlccore.dll is loaded first, with the DLL's own folder searched, as main.cpp does
            #[cfg(target_os = "windows")]
            {
                use libloading::os::windows::{Library as WLibrary, LOAD_WITH_ALTERED_SEARCH_PATH};
                let core = dir.join("libvlccore.dll");
                if core.exists() {
                    if let Ok(lib) = unsafe { WLibrary::load_with_flags(&core, LOAD_WITH_ALTERED_SEARCH_PATH) } {
                        std::mem::forget(lib); // stays loaded for the life of the app
                    }
                }
                if let Ok(lib) = unsafe { WLibrary::load_with_flags(&path, LOAD_WITH_ALTERED_SEARCH_PATH) } {
                    return Some((lib.into(), path.display().to_string(), dir.clone()));
                }
            }
            #[cfg(not(target_os = "windows"))]
            if let Ok(lib) = unsafe { libloading::Library::new(&path) } {
                return Some((lib, path.display().to_string(), dir.clone()));
            }
        }
    }
    // No bare-name load on Windows: the Windows search order starts in the current directory, which is wherever the
    // user opened the video from, so a libvlc.dll sitting there would be loaded instead (her finding 1 and 2).
    // On Unix and macOS the loader never searches the current directory, so the plain name stays as the last resort
    // it always was - without it a VLC installed somewhere unusual (a custom prefix, LD_LIBRARY_PATH) is not found
    // at all, and a distro package is already covered by the folders listed above.
    #[cfg(not(target_os = "windows"))]
    for name in NAMES {
        if let Ok(lib) = unsafe { libloading::Library::new(name) } {
            return Some((lib, name.to_string(), std::path::PathBuf::from(".")));
        }
    }
    None
}

/// libvlccore from the same folder as libVLC, by absolute path only. On Windows it is loaded first and with the
/// DLL's own folder searched, so its own dependencies resolve there (the reference's main.cpp does the same).
fn core_library(dir: &std::path::Path) -> Option<libloading::Library> {
    #[cfg(target_os = "windows")]
    const CORES: [&str; 1] = ["libvlccore.dll"];
    #[cfg(target_os = "macos")]
    const CORES: [&str; 1] = ["libvlccore.dylib"];
    #[cfg(all(unix, not(target_os = "macos")))]
    const CORES: [&str; 3] = ["libvlccore.so.9", "libvlccore.so", "libvlccore.so.12"];
    for name in CORES {
        let path = dir.join(name);
        if !path.is_file() {
            continue;
        }
        let path = path.canonicalize().unwrap_or(path);
        #[cfg(target_os = "windows")]
        {
            use libloading::os::windows::{Library as WLibrary, LOAD_WITH_ALTERED_SEARCH_PATH};
            if let Ok(lib) = unsafe { WLibrary::load_with_flags(&path, LOAD_WITH_ALTERED_SEARCH_PATH) } {
                return Some(lib.into());
            }
        }
        #[cfg(not(target_os = "windows"))]
        if let Ok(lib) = unsafe { libloading::Library::new(&path) } {
            return Some(lib);
        }
    }
    None
}

/// #142: the note next to the plugins that says the cache was rebuilt for this version and this folder.
/// Somewhere the app may not write there is no note and no rebuild: the cache is used as it is.
fn plugin_cache_note(dir: &std::path::Path) -> Option<std::path::PathBuf> {
    if !cfg!(target_os = "windows") {
        return None;
    }
    let plugins = plugin_dir(dir)?;
    let note = plugins.join("yplayer-cache.txt");
    let key = format!("{} {}", env!("CARGO_PKG_VERSION"), dir.display());
    if let Ok(text) = std::fs::read_to_string(&note) {
        if text.trim() == key {
            return None; // the cache is this version's: use it as it is
        }
    }
    Some(note)
}

/// main.cpp (#142): read libVLC's plugin files once, in parallel, so the moment they are needed they are in memory.
fn warm_plugins(dir: &std::path::Path) {
    if !cfg!(target_os = "windows") {
        return;
    }
    let plugins = match plugin_dir(dir) {
        Some(p) => p,
        None => return,
    };
    const WARM: [&str; 16] = [
        "codec/libd3d11va_plugin.dll",
        "codec/libdxva2_plugin.dll",
        "video_chroma/libi420_nv12_plugin.dll",
        "codec/libavcodec_plugin.dll",
        "demux/libmkv_plugin.dll",
        "demux/libmp4_plugin.dll",
        "demux/libes_plugin.dll",
        "packetizer/libpacketizer_h264_plugin.dll",
        "packetizer/libpacketizer_hevc_plugin.dll",
        "audio_output/libmmdevice_plugin.dll",
        "video_output/libvmem_plugin.dll",
        "video_chroma/libswscale_plugin.dll",
        "access/libfilesystem_plugin.dll",
        "codec/libsubsdec_plugin.dll",
        "audio_filter/libscaletempo_plugin.dll",
        "demux/libavi_plugin.dll",
    ];
    std::thread::spawn(move || {
        let mut buf = vec![0u8; 1 << 20];
        for name in WARM {
            if let Ok(mut f) = std::fs::File::open(plugins.join(name)) {
                use std::io::Read;
                while matches!(f.read(&mut buf), Ok(n) if n > 0) {}
            }
        }
    });
}

// libVLC is thread-safe; the raw pointers inside are libVLC's own objects
unsafe impl Send for VlcPlayer {}

/// The plugins folder of the libVLC that was found: next to it, or in its "vlc" folder.
fn plugin_dir(dir: &std::path::Path) -> Option<std::path::PathBuf> {
    for p in [dir.join("plugins"), dir.join("vlc").join("plugins")] {
        if p.is_dir() {
            return Some(p);
        }
    }
    None
}
