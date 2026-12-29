//! File facts from libVLC instead of the ffmpeg probe (her direction, 2026-12-24): the length, the picture size and
//! the codecs, read from libVLC's own parse - the same library the player already uses, without starting a process
//! per file. `libvlc_media_parse_with_options` is asynchronous: the answer comes as a MediaParsedChanged event, and
//! when it does not come within the timeout the caller falls back to ffmpeg. Nothing here touches the interface
//! thread, and nothing here blocks it.
use std::ffi::{c_char, c_int, c_uint, c_void, CString};
use std::sync::{mpsc, OnceLock};

use crate::probe::{Chapter, Info, Track};

type FnNew = unsafe extern "C" fn(c_int, *const *const c_char) -> *mut c_void;
type FnRelease = unsafe extern "C" fn(*mut c_void);
type FnMediaNewPath = unsafe extern "C" fn(*mut c_void, *const c_char) -> *mut c_void;
type FnMediaRelease = unsafe extern "C" fn(*mut c_void);
type FnParseWithOptions = unsafe extern "C" fn(*mut c_void, c_int, c_int) -> c_int;
type FnEventManager = unsafe extern "C" fn(*mut c_void) -> *mut c_void;
type FnEventAttach = unsafe extern "C" fn(*mut c_void, c_int, EventCb, *mut c_void) -> c_int;
type FnEventDetach = unsafe extern "C" fn(*mut c_void, c_int, EventCb, *mut c_void);
type FnDuration = unsafe extern "C" fn(*mut c_void) -> i64;
type FnTracksGet = unsafe extern "C" fn(*mut c_void, *mut *mut *mut MediaTrack) -> c_uint;
type FnTracksRelease = unsafe extern "C" fn(*mut *mut MediaTrack, c_uint);

type EventCb = unsafe extern "C" fn(*const VlcEvent, *mut c_void);

/// libvlc_event_t's first field is the type; that is all this module reads
#[repr(C)]
struct VlcEvent {
    kind: c_int,
}

/// libvlc_media_track_t, in the header's order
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

#[repr(C)]
pub struct VideoTrack {
    pub height: c_uint,
    pub width: c_uint,
}

/// libvlc_MediaParsedChanged: the media events are 0.. in libvlc_events.h (the player's start at 0x100)
const MEDIA_PARSED_CHANGED: c_int = 3;
/// libvlc_media_parse_local | libvlc_media_fetch_local: read the file here, and read its metadata too
const PARSE_LOCAL: c_int = 0x00 | 0x02;

struct Lib {
    _lib: libloading::Library,
    new_: FnNew,
    release: FnRelease,
    media_new_path: FnMediaNewPath,
    media_release: FnMediaRelease,
    parse: FnParseWithOptions,
    event_manager: FnEventManager,
    event_attach: FnEventAttach,
    event_detach: FnEventDetach,
    duration: FnDuration,
    tracks_get: FnTracksGet,
    tracks_release: FnTracksRelease,
}

fn lib() -> Option<&'static Lib> {
    static L: OnceLock<Option<Lib>> = OnceLock::new();
    L.get_or_init(|| unsafe {
        let (library, _path, _dir) = crate::vlc_player::load_library()?;
        macro_rules! sym {
            ($name:expr, $t:ty) => {{
                let s: libloading::Symbol<$t> = library.get($name).ok()?;
                *s
            }};
        }
        let new_: FnNew = sym!(b"libvlc_new\0", FnNew);
        let release: FnRelease = sym!(b"libvlc_release\0", FnRelease);
        let media_new_path: FnMediaNewPath = sym!(b"libvlc_media_new_path\0", FnMediaNewPath);
        let media_release: FnMediaRelease = sym!(b"libvlc_media_release\0", FnMediaRelease);
        let parse: FnParseWithOptions = sym!(b"libvlc_media_parse_with_options\0", FnParseWithOptions);
        let event_manager: FnEventManager = sym!(b"libvlc_media_event_manager\0", FnEventManager);
        let event_attach: FnEventAttach = sym!(b"libvlc_event_attach\0", FnEventAttach);
        let event_detach: FnEventDetach = sym!(b"libvlc_event_detach\0", FnEventDetach);
        let duration: FnDuration = sym!(b"libvlc_media_get_duration\0", FnDuration);
        let tracks_get: FnTracksGet = sym!(b"libvlc_media_tracks_get\0", FnTracksGet);
        let tracks_release: FnTracksRelease = sym!(b"libvlc_media_tracks_release\0", FnTracksRelease);
        Some(Lib { _lib: library, new_, release, media_new_path, media_release, parse, event_manager, event_attach, event_detach, duration, tracks_get, tracks_release })
    })
    .as_ref()
}

/// the instance the facts are read with: one for the whole program, quiet, with no video and no sound of its own
fn instance() -> Option<&'static usize> {
    static I: OnceLock<Option<usize>> = OnceLock::new();
    I.get_or_init(|| {
        let l = lib()?;
        let args: Vec<CString> = ["--no-video", "--no-audio", "--quiet", "--no-lua", "--no-osd"]
            .iter()
            .filter_map(|a| CString::new(*a).ok())
            .collect();
        let ptrs: Vec<*const c_char> = args.iter().map(|a| a.as_ptr()).collect();
        let inst = unsafe { (l.new_)(ptrs.len() as c_int, ptrs.as_ptr()) };
        if inst.is_null() {
            None
        } else {
            Some(inst as usize)
        }
    })
    .as_ref()
}

unsafe extern "C" fn on_parsed(_event: *const VlcEvent, opaque: *mut c_void) {
    if opaque.is_null() {
        return;
    }
    let tx = &*(opaque as *const mpsc::Sender<()>);
    let _ = tx.send(());
}

/// The four-character codec name libVLC carries, as the text the rest of the program uses ("h264", "aac", ...).
fn fourcc(code: u32) -> String {
    let b = code.to_le_bytes();
    let s: String = b.iter().take_while(|c| **c != 0).map(|c| *c as char).collect();
    let s = s.trim().to_string();
    match s.to_ascii_lowercase().as_str() {
        "h264" | "avc1" | "x264" => "h264".to_string(),
        "hevc" | "hvc1" | "hev1" => "hevc".to_string(),
        "mp4a" => "aac".to_string(),
        "mpga" | "mp3 " | "mp3" | ".mp3" => "mp3".to_string(),
        "vp09" | "vp9 " | "vp90" => "vp9".to_string(),
        "av01" => "av1".to_string(),
        "mp4v" | "xvid" | "divx" => "mpeg4".to_string(),
        other => other.to_string(),
    }
}

/// The facts libVLC can give for `path`, or None when it does not answer within `timeout_ms` (the caller then uses
/// ffmpeg). Never blocks longer than the timeout, and never on the interface thread: the library scan calls this
/// from its own workers.
pub fn facts(path: &str, timeout_ms: u64) -> Option<Info> {
    let l = lib()?;
    let inst = *instance()? as *mut c_void;
    let c = CString::new(path).ok()?;
    let media = unsafe { (l.media_new_path)(inst, c.as_ptr()) };
    if media.is_null() {
        return None;
    }
    let (tx, rx) = mpsc::channel::<()>();
    let tx = Box::new(tx);
    let opaque = Box::into_raw(tx) as *mut c_void;
    let em = unsafe { (l.event_manager)(media) };
    if em.is_null() {
        unsafe { (l.media_release)(media) };
        drop(unsafe { Box::from_raw(opaque as *mut mpsc::Sender<()>) });
        return None;
    }
    unsafe { (l.event_attach)(em, MEDIA_PARSED_CHANGED, on_parsed, opaque) };
    // the parse is asynchronous: the timeout is libVLC's own, and the wait below is one second longer than it
    let started = std::time::Instant::now();
    let rc = unsafe { (l.parse)(media, PARSE_LOCAL, timeout_ms as c_int) };
    let answered = rc == 0 && rx.recv_timeout(std::time::Duration::from_millis(timeout_ms + 1000)).is_ok();
    unsafe {
        (l.event_detach)(em, MEDIA_PARSED_CHANGED, on_parsed, opaque);
    }
    if !answered {
        // not answered: the media is left to libVLC rather than released while it may still be parsing (releasing it
        // under a running parse is not safe in libVLC 3). One media per timeout, and the caller falls back to ffmpeg.
        crate::log::line(&format!("facts: libVLC did not answer for {path} in {timeout_ms} ms, ffmpeg will be asked"));
        return None;
    }
    let ms = unsafe { (l.duration)(media) };
    let mut tracks: *mut *mut MediaTrack = std::ptr::null_mut();
    let n = unsafe { (l.tracks_get)(media, &mut tracks) };
    let mut info = Info { duration: (ms.max(0) as f64) / 1000.0, ..Default::default() };
    if !tracks.is_null() {
        for i in 0..n as usize {
            let t = unsafe { *tracks.add(i) };
            if t.is_null() {
                continue;
            }
            let t = unsafe { &*t };
            let name = fourcc(t.codec);
            // libvlc_track_audio = 0, libvlc_track_video = 1, libvlc_track_text = 2 (libvlc_media.h)
            match t.track_type {
                1 => {
                    info.vcodec = Some(name);
                    if !t.video.is_null() {
                        let v = unsafe { &*t.video };
                        info.width = v.width as i32;
                        info.height = v.height as i32;
                    }
                }
                0 => {
                    let lang = if t.language.is_null() {
                        String::new()
                    } else {
                        unsafe { std::ffi::CStr::from_ptr(t.language) }.to_string_lossy().to_string()
                    };
                    info.audio.push(Track { codec: name.clone(), label: name, lang, channels: 0 });
                }
                2 => {
                    let lang = if t.language.is_null() {
                        String::new()
                    } else {
                        unsafe { std::ffi::CStr::from_ptr(t.language) }.to_string_lossy().to_string()
                    };
                    info.subs.push(Track { codec: name.clone(), label: name, lang, channels: 0 });
                }
                _ => {}
            }
        }
        unsafe { (l.tracks_release)(tracks, n) };
    }
    info.format = path.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
    // chapters are not read here: libVLC 3 gives them through the player, not the parsed media
    let _ = Chapter { start: 0.0, end: 0.0, title: String::new() };
    unsafe { (l.media_release)(media) };
    drop(unsafe { Box::from_raw(opaque as *mut mpsc::Sender<()>) });
    let _ = started;
    Some(info)
}
