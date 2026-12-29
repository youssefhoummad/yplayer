// yPlayer, the libmpv experiment - step 1: open a file and play it with libmpv, the frames in an egui texture.
//
// A separate binary behind the `mpv-experiment` feature (Cargo.toml `required-features`), so the normal build never
// compiles it and nothing in the normal tree changes. libmpv is loaded at run time, the same way vlc_player.rs
// loads libVLC - no link step, no DLL in the normal build.
//
// The render path is the one the harness measured (/tmp/mpvh2.py): the software renderer (MPV_RENDER_API_TYPE_SW),
// `rgb0` at width*4 per row, `mpv_render_context_render` into our own buffer, then a copy into the texture. Audio,
// transport, chapters and the waveform are the later steps and are not in this one: `audio=no` on purpose.
use std::ffi::{c_char, c_int, c_void, CString};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use libloading::Library;

const INVALID: c_int = 0;
const API_TYPE: c_int = 1;
const SW_SIZE: c_int = 17;
const SW_FORMAT: c_int = 18;
const SW_STRIDE: c_int = 19;
const SW_POINTER: c_int = 20;

#[repr(C)]
struct RenderParam {
    kind: c_int,
    data: *mut c_void,
}

type MpvCreate = unsafe extern "C" fn() -> *mut c_void;
type MpvSetOptionString = unsafe extern "C" fn(*mut c_void, *const c_char, *const c_char) -> c_int;
type MpvInitialize = unsafe extern "C" fn(*mut c_void) -> c_int;
type MpvCommandString = unsafe extern "C" fn(*mut c_void, *const c_char) -> c_int;
type RenderCreate = unsafe extern "C" fn(*mut *mut c_void, *mut c_void, *mut RenderParam) -> c_int;
type RenderRender = unsafe extern "C" fn(*mut c_void, *mut RenderParam) -> c_int;
type RenderSetCb = unsafe extern "C" fn(*mut c_void, Option<unsafe extern "C" fn(*mut c_void)>, *mut c_void);
type MpvGetProperty = unsafe extern "C" fn(*mut c_void, *const c_char) -> *mut c_char;
type MpvFree = unsafe extern "C" fn(*mut c_void);
type MpvGetPropertyFmt = unsafe extern "C" fn(*mut c_void, *const c_char, c_int, *mut c_void) -> c_int;
// mpv_format: MPV_FORMAT_FLAG = 3, a C int in and out
const FORMAT_FLAG: c_int = 3;

unsafe extern "C" fn on_update(ctx: *mut c_void) {
    // libmpv calls this from its own thread: only a flag is set, the render itself happens on the UI thread
    let flag = unsafe { &*(ctx as *const AtomicBool) };
    flag.store(true, Ordering::Release);
}

struct Mpv {
    _lib: Library,
    handle: *mut c_void,
    rctx: *mut c_void,
    w: usize,
    h: usize,
    buf: Vec<u8>,
    dirty: Arc<AtomicBool>,
    src: String,
}

impl Mpv {
    fn open(src: &str) -> Result<Mpv, String> {
        // the extracted Ubuntu jammy libmpv the harness measured with; an env var keeps it out of the source
        // on Windows the DLL sits beside the exe (the package ships it); here it is the extracted Ubuntu build
        let default_lib = if cfg!(windows) {
            "libmpv-2.dll"
        } else {
            "/tmp/mpvroot/usr/lib/x86_64-linux-gnu/libmpv.so.1"
        };
        let path = std::env::var("YPLAYER_MPV_LIB").unwrap_or_else(|_| default_lib.to_string());
        unsafe {
            let lib = Library::new(&path).map_err(|e| format!("load {path}: {e}"))?;
            let create: libloading::Symbol<MpvCreate> =
                lib.get(b"mpv_create\0").map_err(|e| format!("mpv_create: {e}"))?;
            let set_opt: libloading::Symbol<MpvSetOptionString> = lib
                .get(b"mpv_set_option_string\0")
                .map_err(|e| format!("mpv_set_option_string: {e}"))?;
            let init: libloading::Symbol<MpvInitialize> =
                lib.get(b"mpv_initialize\0").map_err(|e| format!("mpv_initialize: {e}"))?;
            let cmd: libloading::Symbol<MpvCommandString> = lib
                .get(b"mpv_command_string\0")
                .map_err(|e| format!("mpv_command_string: {e}"))?;
            let rcreate: libloading::Symbol<RenderCreate> = lib
                .get(b"mpv_render_context_create\0")
                .map_err(|e| format!("mpv_render_context_create: {e}"))?;
            let rrender: libloading::Symbol<RenderRender> = lib
                .get(b"mpv_render_context_render\0")
                .map_err(|e| format!("mpv_render_context_render: {e}"))?;
            let rcb: libloading::Symbol<RenderSetCb> = lib
                .get(b"mpv_render_context_set_update_callback\0")
                .map_err(|e| format!("mpv_render_context_set_update_callback: {e}"))?;

            let handle = create();
            if handle.is_null() {
                return Err("mpv_create returned null".into());
            }
            for (k, v) in [
                ("vo", "libmpv"),
                ("hwdec", "no"),
                ("idle", "yes"),
                ("keep-open", "yes"),
            ] {
                let k = CString::new(k).unwrap();
                let v = CString::new(v).unwrap();
                let rc = set_opt(handle, k.as_ptr(), v.as_ptr());
                if rc < 0 {
                    return Err(format!("option {} failed: {rc}", k.to_string_lossy()));
                }
            }
            // step 2's measurement: the audio path writes a WAV instead of opening a device, the same way the
            // harness measured it (`ao=pcm`, `ao-pcm-file`). Unset, mpv opens the system device as it normally does.
            if let Ok(ao) = std::env::var("YPLAYER_MPV_AO") {
                let k = CString::new("ao").unwrap();
                let v = CString::new(ao).unwrap();
                let rc = set_opt(handle, k.as_ptr(), v.as_ptr());
                if rc < 0 {
                    return Err(format!("option ao failed: {rc}"));
                }
            }
            if let Ok(f) = std::env::var("YPLAYER_MPV_AO_PCM_FILE") {
                let k = CString::new("ao-pcm-file").unwrap();
                let v = CString::new(f).unwrap();
                let rc = set_opt(handle, k.as_ptr(), v.as_ptr());
                if rc < 0 {
                    return Err(format!("option ao-pcm-file failed: {rc}"));
                }
            }
            let rc = init(handle);
            if rc < 0 {
                return Err(format!("mpv_initialize failed: {rc}"));
            }
            // MPV_RENDER_API_TYPE_SW is the string "sw"
            let api = CString::new("sw").unwrap();
            let mut params = [
                RenderParam { kind: API_TYPE, data: api.as_ptr() as *mut c_void },
                RenderParam { kind: INVALID, data: std::ptr::null_mut() },
            ];
            let mut rctx: *mut c_void = std::ptr::null_mut();
            let rc = rcreate(&mut rctx, handle, params.as_mut_ptr());
            if rc < 0 {
                return Err(format!("mpv_render_context_create(sw) failed: {rc}"));
            }
            let dirty = Arc::new(AtomicBool::new(true));
            let flag = Arc::into_raw(dirty.clone()) as *mut c_void;
            rcb(rctx, Some(on_update), flag);

            let line = format!("loadfile \"{}\"", src.replace('"', "\\\""));
            let line = CString::new(line).unwrap();
            let rc = cmd(handle, line.as_ptr());
            if rc < 0 {
                return Err(format!("loadfile failed: {rc}"));
            }
            Ok(Mpv { _lib: lib, handle, rctx, w: 0, h: 0, buf: Vec::new(), dirty, src: src.to_string() })
        }
    }

    /// one command line, the form libmpv's own command string takes (`cycle pause`, `seek 5`, `add volume 5`)
    fn cmd(&self, line: &str) -> Result<(), String> {
        unsafe {
            let cmd: libloading::Symbol<MpvCommandString> = self
                ._lib
                .get(b"mpv_command_string\0")
                .map_err(|e| format!("mpv_command_string: {e}"))?;
            let line = CString::new(line).map_err(|e| format!("command: {e}"))?;
            let rc = cmd(self.handle, line.as_ptr());
            if rc < 0 {
                return Err(format!("command failed: {rc}"));
            }
        }
        self.dirty.store(true, Ordering::Release);
        Ok(())
    }

    /// a property read back as text: `time-pos`, `pause`, `volume`
    fn get(&self, name: &str) -> String {
        unsafe {
            let get: libloading::Symbol<MpvGetProperty> =
                match self._lib.get(b"mpv_get_property_string\0") {
                    Ok(g) => g,
                    Err(_) => return String::new(),
                };
            let free: libloading::Symbol<MpvFree> =
                match self._lib.get(b"mpv_free\0") {
                    Ok(f) => f,
                    Err(_) => return String::new(),
                };
            let name = match CString::new(name) {
                Ok(n) => n,
                Err(_) => return String::new(),
            };
            let p = get(self.handle, name.as_ptr());
            if p.is_null() {
                return String::new();
            }
            let out = std::ffi::CStr::from_ptr(p).to_string_lossy().into_owned();
            free(p as *mut c_void);
            out
        }
    }

    /// a flag property read as a flag, not as text: `mpv_get_property_string` returns an empty string for a false
    /// flag, which is why the pause line printed nothing before
    fn get_flag(&self, name: &str) -> Option<bool> {
        unsafe {
            let get: libloading::Symbol<MpvGetPropertyFmt> =
                self._lib.get(b"mpv_get_property\0").ok()?;
            let name = CString::new(name).ok()?;
            let mut out: c_int = -1;
            let rc = get(self.handle, name.as_ptr(), FORMAT_FLAG, &mut out as *mut c_int as *mut c_void);
            if rc < 0 {
                return None;
            }
            Some(out != 0)
        }
    }

    /// one rendered frame, sized to the window: the buffer is `rgb0`, so three of every four bytes are the colour
    fn render(&mut self, w: usize, h: usize) -> Result<Option<Vec<u8>>, String> {
        if w == 0 || h == 0 {
            return Ok(None);
        }
        let need = w * h * 4;
        if self.buf.len() != need {
            self.buf = vec![0u8; need];
            self.w = w;
            self.h = h;
            self.dirty.store(true, Ordering::Release);
        }
        if !self.dirty.swap(false, Ordering::AcqRel) {
            return Ok(None);
        }
        unsafe {
            let rrender: libloading::Symbol<RenderRender> = self
                ._lib
                .get(b"mpv_render_context_render\0")
                .map_err(|e| format!("mpv_render_context_render: {e}"))?;
            let mut size: [c_int; 2] = [w as c_int, h as c_int];
            let fmt = CString::new("rgb0").unwrap();
            let mut stride: usize = w * 4;
            let mut params = [
                RenderParam { kind: SW_SIZE, data: size.as_mut_ptr() as *mut c_void },
                RenderParam { kind: SW_FORMAT, data: fmt.as_ptr() as *mut c_void },
                RenderParam { kind: SW_STRIDE, data: &mut stride as *mut usize as *mut c_void },
                RenderParam { kind: SW_POINTER, data: self.buf.as_mut_ptr() as *mut c_void },
                RenderParam { kind: INVALID, data: std::ptr::null_mut() },
            ];
            let rc = rrender(self.rctx, params.as_mut_ptr());
            if rc < 0 {
                return Err(format!("mpv_render_context_render failed: {rc}"));
            }
        }
        let mut rgb = Vec::with_capacity(w * h * 3);
        for px in self.buf.chunks_exact(4) {
            rgb.extend_from_slice(&px[..3]);
        }
        Ok(Some(rgb))
    }
}

impl Drop for Mpv {
    fn drop(&mut self) {
        // the process is short-lived and the handle is owned by libmpv: nothing is torn down here beyond the flag
        let _ = &self.src;
    }
}

/// per-second peak of a PCM WAV, read straight from the file mpv's `ao=pcm` wrote: 16-bit little-endian frames
fn read_peaks(path: &str) -> Option<Vec<f32>> {
    let bytes = std::fs::read(path).ok()?;
    let at = bytes.windows(4).position(|w| w == b"data")?;
    let data = &bytes[at + 8..];
    // the sink writes 44100 frames a second, two channels, 16-bit: one frame is four bytes
    let per_sec = 44100usize;
    let mut peaks: Vec<f32> = Vec::new();
    for (i, frame) in data.chunks_exact(4).enumerate() {
        let l = i16::from_le_bytes([frame[0], frame[1]]) as f32 / 32768.0;
        let r2 = i16::from_le_bytes([frame[2], frame[3]]) as f32 / 32768.0;
        let v = l.abs().max(r2.abs());
        let sec = i / per_sec;
        if peaks.len() <= sec {
            peaks.push(v);
        } else {
            peaks[sec] = peaks[sec].max(v);
        }
    }
    Some(peaks)
}

struct App {
    mpv: Mpv,
    tex: Option<egui::TextureHandle>,
    err: Option<String>,
    /// a seek waiting for its frame: when it was asked for, and the time-pos that means it landed. The number this
    /// prints is the measurement she asked for - how long an `exact` seek takes on a 4K file with a 10 s GOP.
    seek_t: Option<(std::time::Instant, f64)>,
    /// step 5: the peaks of the decoded audio, once the PCM file mpv wrote has been read
    peaks: Option<Vec<f32>>,
    peaks_done: bool,
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _f: &mut eframe::Frame) {
        egui::CentralPanel::default().frame(egui::Frame::NONE.fill(egui::Color32::BLACK)).show(ctx, |ui| {
            let r = ui.max_rect();
            let (w, h) = (r.width().max(1.0) as usize, r.height().max(1.0) as usize);
            match self.mpv.render(w, h) {
                Ok(Some(rgb)) => {
                    let img = egui::ColorImage::from_rgb([w, h], &rgb);
                    match &mut self.tex {
                        Some(t) => t.set(img, egui::TextureOptions::LINEAR),
                        None => self.tex = Some(ctx.load_texture("mpv", img, egui::TextureOptions::LINEAR)),
                    }
                }
                Ok(None) => {}
                Err(e) => self.err = Some(e),
            }
            if let Some(t) = &self.tex {
                ui.painter().image(
                    t.id(),
                    r,
                    egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                    egui::Color32::WHITE,
                );
            }
            // step 3: the transport, through libmpv's own commands, and the three properties read back
            // step 5: the waveform. mpv's PCM sink writes the decoded audio to a WAV (YPLAYER_MPV_AO_PCM_FILE);
            // once playback has ended the file is read and a per-second peak is taken from it
            if !self.peaks_done {
                if let Ok(pcm) = std::env::var("YPLAYER_MPV_AO_PCM_FILE") {
                    if self.mpv.get_flag("eof-reached") == Some(true) {
                        self.peaks_done = true;
                        self.peaks = read_peaks(&pcm);
                    }
                }
            }
            if let Some((t0, target)) = self.seek_t {
                if let Ok(p) = self.mpv.get("time-pos").parse::<f64>() {
                    if p >= target - 0.001 {
                        eprintln!("exact seek landed at {p:.3} (asked {target:.3}): {} ms", t0.elapsed().as_millis());
                        self.seek_t = None;
                    }
                }
            }
            let paused = match self.mpv.get_flag("pause") {
                Some(true) => "yes".to_string(),
                Some(false) => "no".to_string(),
                None => "?".to_string(),
            };
            let pos = self.mpv.get("time-pos");
            let vol = self.mpv.get("volume");
            let line = format!("time-pos {pos}   pause {paused}   volume {vol}");
            // step 4: the chapters as libmpv reports them - `chapter-list` comes back as JSON, so it is read as
            // JSON rather than cut up with a string search
            let raw = self.mpv.get("chapter-list");
            let cur_ch = self.mpv.get("chapter");
            let mut ch_line = format!("chapters: {raw}");
            if let Ok(v) = serde_json::from_str::<serde_json::Value>(&raw) {
                if let Some(a) = v.as_array() {
                    let titles: Vec<String> = a
                        .iter()
                        .map(|c| {
                            let t = c.get("title").and_then(|t| t.as_str()).unwrap_or("(untitled)");
                            let tm = c.get("time").and_then(|t| t.as_f64()).unwrap_or(0.0);
                            format!("{t} @ {tm:.1}")
                        })
                        .collect();
                    ch_line = format!("chapter {cur_ch} of {}: {}", a.len(), titles.join(" | "));
                }
            }
            ui.painter().text(
                r.left_top() + egui::vec2(12.0, r.height() - 28.0),
                egui::Align2::LEFT_TOP,
                line,
                egui::FontId::monospace(18.0),
                egui::Color32::YELLOW,
            );
            if let Some(peaks) = &self.peaks {
                // one bar per second, the tallest bar 1.0: the strip sits along the top of the picture
                let n = peaks.len().max(1);
                let bw = r.width() / n as f32;
                for (i, pk) in peaks.iter().enumerate() {
                    let h = (pk.clamp(0.0, 1.0)) * 60.0;
                    let x = r.left() + i as f32 * bw;
                    let bar = egui::Rect::from_min_max(
                        egui::pos2(x + 1.0, r.top() + 70.0 - h),
                        egui::pos2(x + bw - 1.0, r.top() + 70.0),
                    );
                    ui.painter().rect_filled(bar, 1.0, egui::Color32::from_rgb(0, 220, 160));
                }
                let label = format!("waveform: {} s, peak {:.2}", peaks.len(), peaks.iter().cloned().fold(0.0f32, f32::max));
                ui.painter().text(
                    r.left_top() + egui::vec2(12.0, r.height() - 78.0),
                    egui::Align2::LEFT_TOP,
                    label,
                    egui::FontId::monospace(18.0),
                    egui::Color32::from_rgb(0, 220, 160),
                );
            }
            ui.painter().text(
                r.left_top() + egui::vec2(12.0, r.height() - 54.0),
                egui::Align2::LEFT_TOP,
                ch_line,
                egui::FontId::monospace(18.0),
                egui::Color32::from_rgb(120, 255, 120),
            );
            if let Some(e) = &self.err {
                ui.painter().text(
                    r.left_top() + egui::vec2(12.0, 12.0),
                    egui::Align2::LEFT_TOP,
                    e,
                    egui::FontId::monospace(14.0),
                    egui::Color32::RED,
                );
            }
        });
        // step 3: the keyboard the reference gives the picture - Space, the two arrows, volume up/down
        let (space, right, left, up, down) = ctx.input(|i| {
            (
                i.key_pressed(egui::Key::Space),
                i.key_pressed(egui::Key::ArrowRight),
                i.key_pressed(egui::Key::ArrowLeft),
                i.key_pressed(egui::Key::ArrowUp),
                i.key_pressed(egui::Key::ArrowDown),
            )
        });
        let mut err = None;
        if space {
            err = self.mpv.cmd("cycle pause").err().or(err);
        }
        if right {
            let from: f64 = self.mpv.get("time-pos").parse().unwrap_or(0.0);
            err = self.mpv.cmd("seek 5 exact").err().or(err);
            self.seek_t = Some((std::time::Instant::now(), from + 5.0));
        }
        if left {
            err = self.mpv.cmd("seek -5 exact").err().or(err);
        }
        if up {
            err = self.mpv.cmd("add volume 5").err().or(err);
        }
        if down {
            err = self.mpv.cmd("add volume -5").err().or(err);
        }
        if let Some(e) = err {
            self.err = Some(e);
        }
        // libmpv's update callback sets a flag; the window has to ask for the next frame itself
        ctx.request_repaint_after(std::time::Duration::from_millis(16));
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let src = std::env::args().nth(1).ok_or("usage: yplayer-mpv <file>")?;
    let mpv = Mpv::open(&src)?;
    let title = format!("yPlayer v{}+mpv-test", env!("CARGO_PKG_VERSION"));
    let opts = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_title(title).with_inner_size([960.0, 600.0]),
        ..Default::default()
    };
    eframe::run_native(
        "yplayer-mpv",
        opts,
        Box::new(move |_cc| Ok(Box::new(App { mpv, tex: None, err: None, seek_t: None, peaks: None, peaks_done: false }))),
    )?;
    Ok(())
}
