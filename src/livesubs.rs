//! Live subtitles (#132 of the reference): Whisper listens to what is playing and writes what is said as subtitles,
//! on this computer, with nothing sent anywhere. `livesubs.cpp` is the shape this follows: ffmpeg pulls the sound
//! from where playback is (16 kHz mono), a worker transcribes it a little ahead of playback piece by piece, and a seek
//! outside what is done starts the reader there again.
//!
//! What is deliberately the same as the reference, because it is what makes the text usable:
//! - the pieces: the first 8 s, then 15 s at a time, never more than 28 s in one go, and never more than 75 s ahead of
//!   playback (the pipe fills and ffmpeg pauses itself);
//! - a piece keeps only the sentences that end a second before its end; the rest (a sentence cut off) is read again
//!   with what follows, which is why the last line of a piece does not stutter or repeat;
//! - a segment is dropped when Whisper is not sure there was speech (`no_speech_probability` over 0.6) or when it is
//!   the model describing the sound ("[Music]", "(applause)");
//! - a jump backwards before the run began, or forwards past what is done with some room, restarts the reader there.
//!
//! The engine is the one the port already links for subtitle sync (`whisper-rs`, whisper.cpp): no second engine.
use std::io::Read;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

const RATE: usize = 16000;
/// livesubs.cpp: the piece sizes, in seconds
const FIRST: f64 = 8.0;
const CHUNK: f64 = 15.0;
const LONGEST: f64 = 28.0;
const AHEAD: f64 = 75.0;

/// One line of live subtitle, in the file's own time.
#[derive(Clone, Debug)]
pub struct Cue {
    pub start: f64,
    pub end: f64,
    pub text: String,
}

struct Shared {
    stop: AtomicBool,
    /// a seek asked for from the interface, as the f64 bits of the second to start at (-1 for none)
    jump: AtomicU64,
    /// where playback is, as the f64 bits of the second
    position: AtomicU64,
    cues: Mutex<Vec<Cue>>,
    /// what is done, in the file's time
    done: AtomicU64,
    /// the last thing the worker had to say about itself (the log line and the interface)
    note: Mutex<String>,
    /// where the last automatic jump went, so one slow piece does not ask for the same jump every frame
    last_jump: AtomicU64,
}

fn f64_of(bits: u64) -> f64 {
    f64::from_bits(bits)
}
fn bits_of(v: f64) -> u64 {
    v.to_bits()
}

/// A running reader: one thread, one ffmpeg, one Whisper context.
pub struct Live {
    shared: Arc<Shared>,
    thread: Option<std::thread::JoinHandle<()>>,
    child: Arc<Mutex<Option<Child>>>,
}

impl Live {
    /// Starts reading `src` from `from` seconds with the model at `model`. `lang` is a Whisper language code or
    /// "auto"; `translate` asks for English out of any language, as the reference's switch does.
    pub fn start(src: &str, from: f64, model: &str, lang: &str, translate: bool) -> Option<Live> {
        if !std::path::Path::new(model).is_file() {
            crate::log::line(&format!("live subs: no model at {model}"));
            return None;
        }
        let shared = Arc::new(Shared {
            stop: AtomicBool::new(false),
            jump: AtomicU64::new(bits_of(-1.0)),
            position: AtomicU64::new(bits_of(from)),
            cues: Mutex::new(Vec::new()),
            done: AtomicU64::new(bits_of(from)),
            note: Mutex::new(String::new()),
            last_jump: AtomicU64::new(bits_of(-100.0)),
        });
        let child: Arc<Mutex<Option<Child>>> = Arc::new(Mutex::new(None));
        let (s, c) = (shared.clone(), child.clone());
        let (src_owned, model_owned, lang_owned) = (src.to_string(), model.to_string(), lang.to_string());
        let thread = std::thread::Builder::new().name("live-subs".into()).spawn(move || {
            worker(s, c, &src_owned, from, &model_owned, &lang_owned, translate);
        }).ok()?;
        crate::log::line(&format!("live subs: reading {src} from {from:.1}s with {}", short_name(model)));
        Some(Live { shared, thread: Some(thread), child })
    }

    pub fn stop(&mut self) {
        self.shared.stop.store(true, Ordering::Relaxed);
        if let Ok(mut g) = self.child.lock() {
            if let Some(c) = g.as_mut() {
                let _ = c.kill();
            }
        }
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
        crate::log::line("live subs: stopped");
    }

    /// Where playback is, so the reader stays a little ahead of it and no further.
    pub fn set_position(&self, sec: f64) {
        self.shared.position.store(bits_of(sec), Ordering::Relaxed);
        let done = f64_of(self.shared.done.load(Ordering::Relaxed));
        let began = f64_of(self.shared.position.load(Ordering::Relaxed));
        let _ = began;
        // livesubs.cpp setPosition: a jump forwards past what is done plus room, once and not again for a while
        let last = f64_of(self.shared.last_jump.load(Ordering::Relaxed));
        if sec > done + 8.0 && (sec - last).abs() > 5.0 && f64_of(self.shared.jump.load(Ordering::Relaxed)) < 0.0 {
            self.shared.last_jump.store(bits_of(sec), Ordering::Relaxed);
            self.seek(sec);
        }
    }

    pub fn seek(&self, sec: f64) {
        self.shared.jump.store(bits_of(sec.max(0.0)), Ordering::Relaxed);
        crate::log::line(&format!("live subs: the reader starts again at {sec:.1}s"));
    }

    /// The lines found so far, oldest first.
    pub fn cues(&self) -> Vec<Cue> {
        self.shared.cues.lock().map(|c| c.clone()).unwrap_or_default()
    }

    /// The line that belongs at `sec`, if any: the last one that has started and not finished.
    pub fn text_at(&self, sec: f64) -> Option<String> {
        let cues = self.shared.cues.lock().ok()?;
        cues.iter().rev().find(|c| sec >= c.start && sec <= c.end + 0.4).map(|c| c.text.clone())
    }

    pub fn note(&self) -> String {
        self.shared.note.lock().map(|n| n.clone()).unwrap_or_default()
    }
}

impl Drop for Live {
    fn drop(&mut self) {
        self.stop();
    }
}

/// Where the model file is looked for when the setting is empty: the port's data folder, as the reference's
/// `dataDir() + "/whisper/ggml-<id>.bin"`.
pub fn default_model() -> String {
    let base = std::env::var("XDG_DATA_HOME").map(std::path::PathBuf::from).unwrap_or_else(|_| {
        std::path::PathBuf::from(std::env::var("HOME").unwrap_or_default()).join(".local/share")
    });
    base.join("yPlayer/whisper/ggml-base.bin").to_string_lossy().into_owned()
}

fn short_name(path: &str) -> String {
    std::path::Path::new(path).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| path.to_string())
}

fn worker(shared: Arc<Shared>, child: Arc<Mutex<Option<Child>>>, src: &str, from: f64, model: &str, lang: &str, translate: bool) {
    let mut params = whisper_rs::WhisperContextParameters::default();
    params.use_gpu(false); // this build has the processor only, as the reference's non-Apple build does
    let ctx = match whisper_rs::WhisperContext::new_with_params(model, params) {
        Ok(c) => c,
        Err(e) => {
            crate::log::line(&format!("live subs: the model could not be loaded: {e}"));
            if let Ok(mut n) = shared.note.lock() {
                *n = format!("live subs: the model could not be loaded: {e}");
            }
            return;
        }
    };
    let mut state = match ctx.create_state() {
        Ok(s) => s,
        Err(e) => {
            crate::log::line(&format!("live subs: whisper could not start: {e}"));
            return;
        }
    };
    let threads = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4);
    let n_threads = (threads / 2).clamp(2, 6) as i32;
    crate::log::line(&format!("live subs: whisper with {n_threads} threads of {threads}, language {lang}{}", if translate { ", translated to English" } else { "" }));

    let ffmpeg = crate::probe::ffmpeg();
    let mut buf: Vec<f32> = Vec::new();
    let mut buf_start = from;
    let mut want = FIRST;
    let mut eof = false;
    let mut reader: Option<Box<dyn Read + Send>> = None;
    let mut pending: Vec<u8> = Vec::new();

    let open = |at: f64, child: &Arc<Mutex<Option<Child>>>| -> Option<Box<dyn Read + Send>> {
        let mut c = Command::new(&ffmpeg);
        c.args(["-hide_banner", "-loglevel", "error", "-nostdin", "-ss", &format!("{at:.3}"), "-i", src])
            .args(["-vn", "-sn", "-dn", "-ac", "1", "-ar", "16000", "-f", "s16le", "-"])
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .stdin(Stdio::null());
        match c.spawn() {
            Ok(mut p) => {
                let out = p.stdout.take().map(|o| Box::new(o) as Box<dyn Read + Send>);
                if let Ok(mut g) = child.lock() {
                    *g = Some(p);
                }
                out
            }
            Err(e) => {
                crate::log::line(&format!("live subs: ffmpeg did not start ({}): {e}", ffmpeg.display()));
                None
            }
        }
    };
    reader = open(from, &child);
    if reader.is_none() {
        return;
    }
    crate::log::line(&format!("live subs: ffmpeg {} from {from:.1}s", ffmpeg.display()));

    while !shared.stop.load(Ordering::Relaxed) {
        // a seek: start the reader there again
        let j = f64_of(shared.jump.swap(bits_of(-1.0), Ordering::Relaxed));
        if j >= 0.0 {
            if let Ok(mut g) = child.lock() {
                if let Some(mut c) = g.take() {
                    let _ = c.kill();
                    let _ = c.wait();
                }
            }
            buf.clear();
            pending.clear();
            buf_start = j;
            want = FIRST;
            eof = false;
            shared.done.store(bits_of(j), Ordering::Relaxed);
            reader = open(j, &child);
            if reader.is_none() {
                return;
            }
            continue;
        }
        // read what ffmpeg has
        if !eof {
            let mut got = vec![0u8; 64 * 1024];
            match reader.as_mut().and_then(|r| r.read(&mut got).ok()) {
                Some(0) | None => {
                    // the end of the sound, or ffmpeg went away
                    let exited = child.lock().map(|mut g| g.as_mut().map(|c| c.try_wait().ok().flatten().is_some()).unwrap_or(true)).unwrap_or(true);
                    if exited {
                        eof = true;
                        crate::log::line("live subs: ffmpeg finished the sound");
                    } else {
                        std::thread::sleep(std::time::Duration::from_millis(100));
                    }
                }
                Some(n) => {
                    let mut b = std::mem::take(&mut pending);
                    b.extend_from_slice(&got[..n]);
                    let whole = b.len() / 2;
                    let samples = unsafe { std::slice::from_raw_parts(b.as_ptr() as *const i16, whole) };
                    buf.reserve(whole);
                    for s in samples {
                        buf.push(*s as f32 / 32768.0);
                    }
                    pending = b[whole * 2..].to_vec();
                }
            }
        }
        let len = buf.len() as f64 / RATE as f64;
        if len < want && !(eof && len > 0.5) {
            if eof {
                std::thread::sleep(std::time::Duration::from_millis(150));
            }
            continue;
        }
        // far enough ahead of playback: wait, as the reference does (ffmpeg pauses itself once the pipe is full)
        let pos = f64_of(shared.position.load(Ordering::Relaxed));
        if buf_start > pos + AHEAD {
            std::thread::sleep(std::time::Duration::from_millis(200));
            continue;
        }
        let mut p = whisper_rs::FullParams::new(whisper_rs::SamplingStrategy::Greedy { best_of: 1 });
        p.set_n_threads(n_threads);
        p.set_language(Some(lang));
        p.set_translate(translate);
        p.set_no_context(true);
        p.set_suppress_blank(true);
        p.set_print_progress(false);
        p.set_print_realtime(false);
        p.set_print_timestamps(false);
        p.set_print_special(false);
        // livesubs.cpp: abort_callback - a stop or a seek ends the pass at once, so a piece read for a place we have
        // left is never turned into lines
        {
            let sh = shared.clone();
            p.set_abort_callback_safe(move || {
                sh.stop.load(Ordering::Relaxed) || f64_of(sh.jump.load(Ordering::Relaxed)) >= 0.0
            });
        }
        if let Err(e) = state.full(p, &buf) {
            crate::log::line(&format!("live subs: whisper refused the piece: {e}"));
            continue;
        }
        crate::log::line(&format!("live subs: {} s of sound from {:.1}s, {} segments", len, buf_start, state.full_n_segments()));
        // the pass was cut short by a seek: its lines belong to a place we have left
        if f64_of(shared.jump.load(Ordering::Relaxed)) >= 0.0 || shared.stop.load(Ordering::Relaxed) {
            continue;
        }
        // the sentences, with the reference's two filters
        let mut segs: Vec<(f64, f64, String)> = Vec::new();
        for seg in state.as_iter() {
            let text = seg.to_str_lossy().map(|s| s.trim().to_string()).unwrap_or_default();
            if text.is_empty() || seg.no_speech_probability() > 0.6 {
                continue;
            }
            if text.starts_with('[') || text.starts_with('(') {
                continue;
            }
            segs.push((seg.start_timestamp() as f64 / 100.0, seg.end_timestamp() as f64 / 100.0, text));
        }
        // keep only what ends a second before the end of the piece; the rest is read again with what follows
        let mut cut = len;
        let mut keep = segs.len();
        if !eof && len < LONGEST {
            keep = 0;
            for (i, s) in segs.iter().enumerate() {
                if s.1 <= len - 1.0 {
                    keep = i + 1;
                }
            }
            if keep < segs.len() {
                if keep == 0 {
                    want = len + 5.0;
                    continue;
                }
                cut = segs[keep - 1].1;
            }
        }
        if keep > 0 {
            let mut out: Vec<Cue> = Vec::new();
            for s in segs.iter().take(keep) {
                out.push(Cue { start: buf_start + s.0, end: buf_start + s.1.min(cut), text: s.2.clone() });
            }
            if let Ok(mut cues) = shared.cues.lock() {
                let n = cues.len();
                for c in &out {
                    crate::log::line(&format!("live subs: {:.1}s -> {:.1}s  {}", c.start, c.end, c.text));
                    cues.push(c.clone());
                }
                let over = cues.len().saturating_sub(400);
                if over > 0 {
                    cues.drain(0..over);
                }
                let _ = n;
            }
        }
        let drop = ((cut * RATE as f64) as usize).min(buf.len());
        buf.drain(0..drop);
        buf_start += drop as f64 / RATE as f64;
        shared.done.store(bits_of(buf_start), Ordering::Relaxed);
        want = CHUNK;
        if eof && buf.is_empty() {
            crate::log::line("live subs: the sound is done");
            std::thread::sleep(std::time::Duration::from_millis(300));
        }
    }
    if let Ok(mut g) = child.lock() {
        if let Some(mut c) = g.take() {
            let _ = c.kill();
            let _ = c.wait();
        }
    }
}

// ---------- the models (livesubs.cpp:75-84: whisper.cpp's own sizes and SHA-1) ----------

/// One model whisper.cpp publishes: its id, what the list calls it, its size in MB and its SHA-1.
pub struct ModelInfo {
    pub id: &'static str,
    pub label: &'static str,
    pub mb: u32,
    pub sha1: &'static str,
}

pub const MODELS: &[ModelInfo] = &[
    ModelInfo { id: "tiny", label: "Tiny (fastest)", mb: 75, sha1: "bd577a113a864445d4c299885e0cb97d4ba92b5f" },
    ModelInfo { id: "tiny.en", label: "Tiny, English only (fastest)", mb: 75, sha1: "c78c86eb1a8faa96b3217d909a6bc0d5b3a13b7e" },
    ModelInfo { id: "base", label: "Base (recommended)", mb: 142, sha1: "465707469ff3a37a2b9b8d8f89f2f99de7299dac" },
    ModelInfo { id: "small", label: "Small (better, slower)", mb: 466, sha1: "55356645c2b361a969dfd0ef2c5a50d530afd8d5" },
    ModelInfo { id: "large-v3-turbo-q5_0", label: "Large v3 Turbo (best, needs a fast computer)", mb: 547, sha1: "e050f7970618a659205450ad97eb95a18d69c9ee" },
];

/// Where a model lives: the user's own settings folder, never beside the program
/// (`%APPDATA%\yPlayer\whisper\ggml-<id>.bin` on Windows, `~/.local/share/yPlayer/whisper/` elsewhere).
pub fn model_path(id: &str) -> std::path::PathBuf {
    crate::settings::data_dir().join("whisper").join(format!("ggml-{id}.bin"))
}

pub fn has_model(id: &str) -> bool {
    MODELS.iter().any(|m| m.id == id) && model_path(id).is_file()
}

/// What a download is doing, for the interface to show.
#[derive(Default, Clone)]
pub struct Progress {
    pub id: String,
    pub got: u64,
    pub total: u64,
    pub state: String,
}

/// Fetches a model the way livesubs.cpp does: into `<name>.part`, hashed as it arrives, renamed only when the SHA-1
/// matches; a cancel removes the part file and nothing else. Returns the error text, or an empty string on success.
pub fn download(id: &str, progress: Arc<Mutex<Progress>>, cancel: Arc<AtomicBool>) -> Result<(), String> {
    let Some(m) = MODELS.iter().find(|m| m.id == id) else { return Err("no such model".into()) };
    let path = model_path(id);
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let part = path.with_extension("bin.part");
    let url = format!("https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-{id}.bin");
    {
        let mut p = progress.lock().unwrap_or_else(|e| e.into_inner());
        p.id = id.to_string();
        p.got = 0;
        p.total = m.mb as u64 * 1024 * 1024;
        p.state = "connect".into();
    }
    crate::log::line(&format!("live subs: downloading {url} ({} MB) to {}", m.mb, path.display()));
    let agent = ureq::AgentBuilder::new().timeout(std::time::Duration::from_secs(60)).build();
    let resp = match agent.get(&url).call() {
        Ok(r) => r,
        Err(e) => {
            let _ = std::fs::remove_file(&part);
            return Err(format!("{e}"));
        }
    };
    let mut file = match std::fs::File::create(&part) {
        Ok(f) => f,
        Err(e) => return Err(format!("cannot write {}: {e}", part.display())),
    };
    let mut sha = Sha1::new();
    let mut got: u64 = 0;
    let mut reader = std::io::BufReader::new(resp.into_reader());
    let mut buf = vec![0u8; 256 * 1024];
    loop {
        if cancel.load(Ordering::Relaxed) {
            drop(file);
            let _ = std::fs::remove_file(&part);
            let mut p = progress.lock().unwrap_or_else(|e| e.into_inner());
            p.state = "cancelled".into();
            return Err("cancelled".into());
        }
        use std::io::Read as _;
        let n = match reader.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => n,
            Err(e) => {
                drop(file);
                let _ = std::fs::remove_file(&part);
                return Err(format!("{e}"));
            }
        };
        use std::io::Write as _;
        if let Err(e) = file.write_all(&buf[..n]) {
            drop(file);
            let _ = std::fs::remove_file(&part);
            return Err(format!("cannot write {}: {e}", part.display()));
        }
        sha.update(&buf[..n]);
        got += n as u64;
        let mut p = progress.lock().unwrap_or_else(|e| e.into_inner());
        p.got = got;
        p.state = "load".into();
        drop(p);
    }
    drop(file);
    let hex = sha.finish_hex();
    if hex != m.sha1 {
        let _ = std::fs::remove_file(&part);
        return Err(format!("the download was damaged (checksum {hex}, expected {})", m.sha1));
    }
    if let Err(e) = std::fs::rename(&part, &path) {
        let _ = std::fs::remove_file(&part);
        return Err(format!("cannot write {}: {e}", path.display()));
    }
    {
        let mut p = progress.lock().unwrap_or_else(|e| e.into_inner());
        p.state = "done".into();
        p.got = got;
        p.total = got;
    }
    crate::log::line(&format!("live subs: model {id} is at {}", path.display()));
    Ok(())
}

/// SHA-1 (FIPS 180-4), for the models' checksums: small, and one dependency fewer than a crate for it.
struct Sha1 {
    h: [u32; 5],
    buf: Vec<u8>,
    len: u64,
}

impl Sha1 {
    fn new() -> Sha1 {
        Sha1 { h: [0x67452301, 0xEFCDAB89, 0x98BADCFE, 0x10325476, 0xC3D2E1F0], buf: Vec::new(), len: 0 }
    }
    fn update(&mut self, data: &[u8]) {
        self.len += data.len() as u64;
        self.buf.extend_from_slice(data);
        while self.buf.len() >= 64 {
            let block: Vec<u8> = self.buf.drain(0..64).collect();
            self.block(&block);
        }
    }
    fn block(&mut self, b: &[u8]) {
        let mut w = [0u32; 80];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([b[i * 4], b[i * 4 + 1], b[i * 4 + 2], b[i * 4 + 3]]);
        }
        for i in 16..80 {
            w[i] = (w[i - 3] ^ w[i - 8] ^ w[i - 14] ^ w[i - 16]).rotate_left(1);
        }
        let (mut a, mut b2, mut c, mut d, mut e) = (self.h[0], self.h[1], self.h[2], self.h[3], self.h[4]);
        for i in 0..80 {
            let (f, k) = match i {
                0..=19 => ((b2 & c) | ((!b2) & d), 0x5A827999u32),
                20..=39 => (b2 ^ c ^ d, 0x6ED9EBA1),
                40..=59 => ((b2 & c) | (b2 & d) | (c & d), 0x8F1BBCDC),
                _ => (b2 ^ c ^ d, 0xCA62C1D6),
            };
            let t = a.rotate_left(5).wrapping_add(f).wrapping_add(e).wrapping_add(k).wrapping_add(w[i]);
            e = d;
            d = c;
            c = b2.rotate_left(30);
            b2 = a;
            a = t;
        }
        self.h[0] = self.h[0].wrapping_add(a);
        self.h[1] = self.h[1].wrapping_add(b2);
        self.h[2] = self.h[2].wrapping_add(c);
        self.h[3] = self.h[3].wrapping_add(d);
        self.h[4] = self.h[4].wrapping_add(e);
    }
    fn finish_hex(mut self) -> String {
        let bits = self.len * 8;
        self.buf.push(0x80);
        while self.buf.len() % 64 != 56 {
            self.buf.push(0);
        }
        let b = bits.to_be_bytes();
        self.buf.extend_from_slice(&b);
        let blocks: Vec<Vec<u8>> = self.buf.chunks(64).map(|c| c.to_vec()).collect();
        for blk in blocks {
            self.block(&blk);
        }
        self.h.iter().map(|v| format!("{v:08x}")).collect()
    }
}

#[cfg(test)]
mod download_tests {
    /// The real thing: fetch a model, check its SHA-1 and land it where the reader looks. `cargo test -- --ignored`
    /// (75 MB, so it is not part of the ordinary run).
    #[test]
    #[ignore]
    fn downloads_tiny_and_checks_its_hash() {
        use std::sync::atomic::AtomicBool;
        use std::sync::{Arc, Mutex};
        let p = Arc::new(Mutex::new(super::Progress::default()));
        let c = Arc::new(AtomicBool::new(false));
        let r = super::download("tiny", p.clone(), c);
        println!("download: {r:?}, progress {:?}", p.lock().unwrap().state);
        assert!(r.is_ok(), "{r:?}");
        assert!(super::has_model("tiny"));
        let path = super::model_path("tiny");
        println!("model at {}", path.display());
        let len = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
        println!("size {len} bytes");
        assert!(len > 70 * 1024 * 1024);
        // and the reader can load it
        let ctx = whisper_rs::WhisperContext::new_with_params(path.to_str().unwrap(), whisper_rs::WhisperContextParameters::default());
        assert!(ctx.is_ok(), "the model did not load: {:?}", ctx.err().map(|e| e.to_string()));
    }
}

#[cfg(test)]
mod sha1_tests {
    #[test]
    fn known_vectors() {
        let mut s = super::Sha1::new();
        s.update(b"abc");
        assert_eq!(s.finish_hex(), "a9993e364706816aba3e25717850c26c9cd0d89d");
        let mut s = super::Sha1::new();
        s.update(b"");
        assert_eq!(s.finish_hex(), "da39a3ee5e6b4b0d3255bfef95601890afd80709");
        let mut s = super::Sha1::new();
        for _ in 0..1000 {
            s.update(b"The quick brown fox jumps over the lazy dog");
        }
        assert_eq!(s.finish_hex().len(), 40);
    }
}
