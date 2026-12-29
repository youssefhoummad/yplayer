// frames.cpp (#114, #seekPreview): the song's waveform, and the frames under the pointer on the timeline.
//
// The reference keeps both in one Frames object with thread pools, JPEG files in a cache and QML signals. This port
// has no QML and no thread pool of its own, so the same work is done here with std::thread: a read is started once,
// its result is polled while the interface draws, and the files land in the same kind of cache folder (the frames
// directory under the user data, keyed by the file's path and modified time).
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// frames.cpp:118 - 600 bars, mono 16-bit at 4000 Hz, blocks of 400 samples (0.1 s)
const WAVE_N: usize = 600;
const WAVE_RATE: usize = 4000;
const WAVE_BLOCK: usize = 400;

/// the frames directory, under the app's user data (VLCR_USER_DATA / YPLAYER_USER_DATA)
fn frames_dir() -> PathBuf {
    let base = std::env::var("YPLAYER_USER_DATA")
        .or_else(|_| std::env::var("VLCR_USER_DATA"))
        .map(PathBuf::from)
        .unwrap_or_else(|_| std::env::temp_dir());
    base.join("frames")
}

/// frames.cpp:39-46 cacheFile(): a folder per file (its path and modified time hashed), a name per moment and width
fn cache_file(src: &str, at: f64, w: u32) -> PathBuf {
    let mut key = src.to_string();
    if let Ok(meta) = std::fs::metadata(src) {
        if let Ok(t) = meta.modified() {
            if let Ok(d) = t.duration_since(std::time::UNIX_EPOCH) {
                key.push_str(&d.as_millis().to_string());
            }
        }
    }
    let hash = fnv1a(key.as_bytes());
    let dir = frames_dir().join(format!("{hash:016x}"));
    let _ = std::fs::create_dir_all(&dir);
    dir.join(format!("{}-{}.jpg", (at * 1000.0).round() as i64, w))
}

fn fnv1a(bytes: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in bytes {
        h ^= *b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

// ---- the waveform ---------------------------------------------------------------------------------------------

/// frames.cpp:119-178: FFmpeg decodes the first audio track to mono 16-bit at 4000 Hz; the RMS of 600 equal parts
/// becomes one byte each, taken to the power 0.7 against the loudest part so quiet parts stay visible.
pub fn read_wave(src: &str) -> Vec<u8> {
    // hidden: no console window may flash up for the child (her finding, 2026-12-23)
    let mut cmd = Command::new(crate::probe::ffmpeg());
    cmd.args(["-hide_banner", "-loglevel", "error", "-nostdin", "-i", src, "-map", "0:a:0", "-vn", "-sn", "-ac", "1", "-ar"])
        .arg(WAVE_RATE.to_string())
        .args(["-c:a", "pcm_s16le", "-f", "s16le", "pipe:1"])
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    let out = crate::proc::hidden(&mut cmd).output();
    let Ok(out) = out else { return Vec::new() };
    let buf = out.stdout;
    let n = buf.len() / 2;
    if n < WAVE_RATE / 2 {
        return Vec::new();
    }
    // the sum of squares of each block of 400 samples
    let mut blocks: Vec<f64> = Vec::with_capacity(n / WAVE_BLOCK + 2);
    for i in 0..n {
        let v = i16::from_le_bytes([buf[2 * i], buf[2 * i + 1]]) as f64;
        if i % WAVE_BLOCK == 0 {
            blocks.push(0.0);
        }
        if let Some(last) = blocks.last_mut() {
            *last += v * v;
        }
    }
    let nb = blocks.len();
    let mut rms = vec![0.0_f64; WAVE_N];
    let mut top = 0.0_f64;
    for (i, slot) in rms.iter_mut().enumerate() {
        let a = i * nb / WAVE_N;
        let b = (a + 1).max((i + 1) * nb / WAVE_N);
        let mut s = 0.0;
        let mut c: usize = 0;
        for k in a..b.min(nb) {
            s += blocks[k];
            c += if k == nb - 1 && n % WAVE_BLOCK != 0 { n % WAVE_BLOCK } else { WAVE_BLOCK };
        }
        if c > 0 {
            *slot = (s / c as f64).sqrt();
        }
        top = top.max(*slot);
    }
    if top <= 0.0 {
        top = 1.0;
    }
    rms.iter().map(|v| (255.0 * (v / top).powf(0.7)).round().clamp(0.0, 255.0) as u8).collect()
}

/// One background read at a time, keyed by the file it belongs to.
#[derive(Default)]
pub struct Wave {
    src: String,
    bars: Vec<u8>,
    want: Option<String>,
    rx: Option<std::sync::mpsc::Receiver<(String, Vec<u8>)>>,
}

impl Wave {
    /// Playback.qml:120-121 `waveWant` + `frames.waveform(want, dur)`: ask for the song that plays, once.
    pub fn want(&mut self, src: &str, duration: f64) {
        if src.is_empty() || duration <= 0.0 {
            if !self.src.is_empty() {
                self.src.clear();
                self.bars.clear();
            }
            return;
        }
        if self.src == src || self.want.as_deref() == Some(src) {
            return;
        }
        self.want = Some(src.to_string());
        self.src = src.to_string();
        self.bars.clear();
        let (tx, rx) = std::sync::mpsc::channel();
        let path = src.to_string();
        std::thread::spawn(move || {
            let bars = read_wave(&path);
            let _ = tx.send((path, bars));
        });
        self.rx = Some(rx);
    }

    /// True when the bars for the song that plays are ready (the caller asks for a repaint then).
    pub fn poll(&mut self) -> bool {
        let Some(rx) = &self.rx else { return false };
        match rx.try_recv() {
            Ok((src, bars)) => {
                self.rx = None;
                self.want = None;
                if src == self.src {
                    self.bars = bars;
                    return !self.bars.is_empty();
                }
                false
            }
            Err(_) => false,
        }
    }

    /// The bars for `src`, when they are the ones that were read.
    pub fn bars(&self, src: &str) -> Option<&[u8]> {
        if self.src == src && !self.bars.is_empty() {
            Some(&self.bars)
        } else {
            None
        }
    }

    pub fn busy(&self) -> bool {
        self.rx.is_some()
    }
}

// ---- the storyboard and the exact frame ---------------------------------------------------------------

/// One frame grabbed at a moment, 240 wide for the storyboard and 320 for the exact frame (frames.cpp:48-63).
pub fn grab(src: &str, at: f64, w: u32) -> Option<PathBuf> {
    let file = cache_file(src, at, w);
    if std::fs::metadata(&file).map(|m| m.len() > 0).unwrap_or(false) {
        return Some(file);
    }
    let mut cmd = Command::new(crate::probe::ffmpeg());
    cmd.args(["-hide_banner", "-loglevel", "error", "-nostdin", "-ss", &format!("{at:.2}"), "-i", src])
        .args(["-map", "0:V:0?", "-frames:v", "1", "-vf", &format!("scale='min({w},iw)':-2")])
        .args(["-f", "image2pipe", "-c:v", "mjpeg", "-q:v", "5"])
        .arg(&file)
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    let out = crate::proc::hidden(&mut cmd).output();
    let ok = out.map(|o| o.status.success()).unwrap_or(false);
    if ok && std::fs::metadata(&file).map(|m| m.len() > 0).unwrap_or(false) {
        Some(file)
    } else {
        let _ = std::fs::remove_file(&file);
        None
    }
}

/// frames.cpp:65-101 storyboard(): 24 to 160 frames across the file (one every 3 s), made coarse to fine - every 64th
/// first, then every 32nd, and so on - so the whole timeline is covered quickly, 3 at a time (1 above 1440p).
#[derive(Default)]
pub struct Board {
    pub src: String,
    pub step: f64,
    pub frames: Vec<Option<PathBuf>>,
    want: Option<(String, f64, usize)>,
    rx: Option<std::sync::mpsc::Receiver<(usize, Option<PathBuf>)>>,
    /// how many pictures the workers have answered, failed ones included: without this a board with one failed
    /// picture (or an empty one) never reported itself finished, and the 120 ms tick ran for the life of the
    /// program (her finding, 2026-12-23)
    answered: usize,
}

impl Board {
    pub fn want(&mut self, src: &str, duration: f64, big: bool) {
        if self.want.as_ref().map(|(s, _, _)| s.as_str()) == Some(src) || (self.src == src && !self.frames.is_empty()) {
            return;
        }
        self.frames.clear();
        self.src.clear();
        self.want = None;
        self.rx = None;
        self.answered = 0;
        if src.is_empty() || duration <= 0.0 {
            return;
        }
        let n = ((duration / 3.0).round() as i64).clamp(24, 160) as usize;
        let step = duration / n as f64;
        self.src = src.to_string();
        self.step = step;
        self.frames = vec![None; n];
        self.want = Some((src.to_string(), duration, n));
        let (tx, rx) = std::sync::mpsc::channel();
        self.rx = Some(rx);
        let path = src.to_string();
        let workers = if big { 1 } else { 3 };
        // coarse to fine, handed out one index at a time to `workers` threads
        let mut order: Vec<usize> = Vec::with_capacity(n);
        let mut seen = vec![false; n];
        let mut gap = 64;
        while gap >= 1 {
            let mut i = 0;
            while i < n {
                if !seen[i] {
                    seen[i] = true;
                    order.push(i);
                }
                i += gap;
            }
            gap >>= 1;
        }
        let next = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        for _ in 0..workers {
            let tx = tx.clone();
            let path = path.clone();
            let next = next.clone();
            let order = order.clone();
            std::thread::spawn(move || loop {
                let j = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                if j >= order.len() {
                    return;
                }
                let i = order[j];
                let at = (duration - 0.3).min((i as f64 + 0.5) * step);
                let got = grab(&path, at, 240);
                if tx.send((i, got)).is_err() {
                    return;
                }
            });
        }
    }

    /// Collects what the workers have made; true when a new frame arrived.
    pub fn poll(&mut self) -> bool {
        let mut any = false;
        loop {
            let Some(rx) = &self.rx else { break };
            match rx.try_recv() {
                Ok((i, got)) => {
                    if i < self.frames.len() {
                        self.frames[i] = got;
                        self.answered += 1;
                        any = true;
                    }
                }
                Err(_) => break,
            }
        }
        if any {
            return true;
        }
        false
    }

    pub fn done(&self) -> bool {
        // nothing to make is finished; so is a board whose workers have all answered, failed pictures included
        self.frames.is_empty() || self.answered >= self.frames.len()
    }

    /// frames.cpp:103-111 nearest(): the closest frame that has been made, searching outwards from the moment.
    pub fn nearest(&self, at: f64) -> Option<&Path> {
        let n = self.frames.len();
        if n == 0 || self.step <= 0.0 {
            return None;
        }
        let i0 = ((at / self.step) as i64).clamp(0, n as i64 - 1) as usize;
        for r in 0..n {
            if i0 >= r && self.frames[i0 - r].is_some() {
                return self.frames[i0 - r].as_deref();
            }
            if i0 + r < n && self.frames[i0 + r].is_some() {
                return self.frames[i0 + r].as_deref();
            }
        }
        None
    }
}

/// frames.cpp:108-115 frame(): the exact frame under the pointer, only the newest request matters.
#[derive(Default)]
pub struct Exact {
    want: Option<(String, f64)>,
    rx: Option<std::sync::mpsc::Receiver<(String, f64, Option<PathBuf>)>>,
    pub got: Option<(String, f64, PathBuf)>,
}

impl Exact {
    pub fn want(&mut self, src: &str, at: f64) {
        if let Some((s, a)) = &self.want {
            if s == src && (a - at).abs() < 0.01 {
                return;
            }
        }
        if let Some((s, a, _)) = &self.got {
            if s == src && (a - at).abs() < 0.01 {
                return;
            }
        }
        self.want = Some((src.to_string(), at));
        let (tx, rx) = std::sync::mpsc::channel();
        let path = src.to_string();
        std::thread::spawn(move || {
            let got = grab(&path, at, 320);
            let _ = tx.send((path, at, got));
        });
        self.rx = Some(rx);
    }

    pub fn poll(&mut self) -> bool {
        let Some(rx) = &self.rx else { return false };
        match rx.try_recv() {
            Ok((src, at, got)) => {
                self.rx = None;
                self.want = None;
                if let Some(file) = got {
                    self.got = Some((src, at, file));
                    return true;
                }
                false
            }
            Err(_) => false,
        }
    }

    /// The exact frame for this moment, if it has been made.
    pub fn at(&self, src: &str, at: f64) -> Option<&Path> {
        match &self.got {
            Some((s, a, f)) if s == src && (a - at).abs() < 0.05 => Some(f),
            _ => None,
        }
    }
}
