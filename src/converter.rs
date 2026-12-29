// qt/src/converter.cpp (#150): compressing or converting a file with the app's own FFmpeg. The arguments, the
// passes (a target size takes two: the first only measures), the output name next to the source and the progress
// lines are the reference's. The dialog that drives it is ui/convert.rs.
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};

/// what the dialog asks for (Converter::start's job map)
#[derive(Clone, Default)]
pub struct Job {
    pub src: String,
    /// "resolution" | "size" | "video" | "audio"
    pub mode: String,
    pub duration: f64,
    pub src_height: i32,
    pub fps: i32,
    pub format: String,
    pub height: i32,
    pub size_mb: f64,
}

/// Converter::estimate(): a short trial encode of a few seconds for each height, in the background, so the
/// resolution list can say about how large the file would be (two bits of 4 s, or the whole file when it is short)
#[derive(Default)]
pub struct Estimator {
    results: std::sync::Arc<std::sync::Mutex<Vec<(i32, u64)>>>,
    stop: std::sync::Arc<std::sync::atomic::AtomicBool>,
    file: PathBuf,
}

impl Estimator {
    /// `guess.estimate({}, [])`: the trial stops (the real job needs the processor)
    pub fn stop(&mut self) {
        self.stop.store(true, std::sync::atomic::Ordering::Relaxed);
    }

    /// Converter::estimate(job, heights): one height after another, the newest call killing the one before
    pub fn start(&mut self, src: &str, duration: f64, src_height: i32, fps: i32, heights: &[i32]) {
        self.stop();
        let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let results = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        self.stop = stop.clone();
        self.results = results.clone();
        // a fresh name for every run: the previous run may still be finishing its own child, and two trials
        // writing one file was the second half of her finding (2026-12-23)
        static RUN: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let n = RUN.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let file = std::env::temp_dir().join(format!("yplayer-estimate-{}-{n}.mkv", std::process::id()));
        self.file = file.clone();
        let src = src.to_string();
        let heights = heights.to_vec();
        std::thread::spawn(move || {
            for h in heights {
                if stop.load(std::sync::atomic::Ordering::Relaxed) {
                    break;
                }
                if let Some(bytes) = trial(&src, duration, src_height, fps, h, &file, &stop) {
                    if stop.load(std::sync::atomic::Ordering::Relaxed) {
                        break;
                    }
                    if let Ok(mut r) = results.lock() {
                        r.push((h, bytes));
                    }
                }
            }
            let _ = std::fs::remove_file(&file);
        });
    }

    /// the heights measured since the last look
    pub fn take(&mut self) -> Vec<(i32, u64)> {
        match self.results.lock() {
            Ok(mut r) => r.drain(..).collect(),
            Err(_) => Vec::new(),
        }
    }
}

/// one height's trial, and the size it implies for the whole file: the picture for the whole length, the sound
/// (AAC 160 kb/s) and a little for the container - the reference's own arithmetic
fn trial(src: &str, dur: f64, src_height: i32, fps: i32, h: i32, out: &Path, stop: &std::sync::atomic::AtomicBool) -> Option<u64> {
    if dur <= 0.0 {
        return None;
    }
    let bit = dur.min(4.0);
    let at: Vec<f64> = if dur > 12.0 { vec![dur * 0.3, dur * 0.7] } else { vec![0.0] };
    let mut a: Vec<String> = vec!["-hide_banner".into(), "-nostdin".into(), "-y".into()];
    for s in &at {
        a.extend(["-ss".into(), format!("{s:.2}"), "-t".into(), format!("{bit:.2}"), "-i".into(), src.to_string()]);
    }
    let mut chain = String::new();
    for i in 0..at.len() {
        chain.push_str(&format!("[{i}:v:0]"));
    }
    chain.push_str(&format!("concat=n={}:v=1:a=0", at.len()));
    if h > 0 && (src_height <= 0 || h < src_height) {
        chain.push_str(&format!(",scale=-2:{h}"));
    }
    if fps > 0 {
        chain.push_str(&format!(",fps={fps}"));
    }
    a.extend([
        "-filter_complex".into(),
        format!("{chain}[v]"),
        "-map".into(),
        "[v]".into(),
        "-c:v".into(),
        "libx264".into(),
        "-preset".into(),
        "medium".into(),
        "-pix_fmt".into(),
        "yuv420p".into(),
        "-crf".into(),
        "23".into(),
        "-an".into(),
        "-f".into(),
        "matroska".into(),
        out.to_string_lossy().to_string(),
    ]);
    // hidden: a GUI build has no console, and a console window flashing up for every child is what she saw
    // (her finding, 2026-12-23)
    let mut cmd = Command::new(crate::probe::ffmpeg());
    cmd.args(&a).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    let mut child = crate::proc::hidden(&mut cmd).spawn().ok()?;
    // waited for in short steps so a newer estimate can end this child instead of letting it run to the end
    // (her finding, 2026-12-23)
    let ok = loop {
        if stop.load(std::sync::atomic::Ordering::Relaxed) {
            let _ = child.kill();
            let _ = child.wait();
            return None;
        }
        match child.try_wait() {
            Ok(Some(s)) => break s,
            Ok(None) => std::thread::sleep(std::time::Duration::from_millis(50)),
            Err(_) => return None,
        }
    };
    if !ok.success() {
        return None;
    }
    let bytes = std::fs::metadata(out).ok()?.len();
    if bytes == 0 {
        return None;
    }
    Some((bytes as f64 / (bit * at.len() as f64) * dur + 160000.0 / 8.0 * dur + 20000.0) as u64)
}

/// Converter::formats(): what this FFmpeg can make — H.264+AAC for the video containers, and the audio encoders
pub fn formats() -> Vec<(&'static str, bool)> {
    let list = |what: &str| -> String {
        let mut cmd = Command::new(crate::probe::ffmpeg());
        cmd.args(["-hide_banner", what]);
        let out = crate::proc::hidden(&mut cmd).output();
        match out {
            Ok(o) => String::from_utf8_lossy(&o.stdout).to_string(),
            Err(_) => String::new(),
        }
    };
    let enc = list("-encoders");
    let mux = list("-muxers");
    // `^\s*[A-Z.]+\s+<name>\s`, the reference's own test
    let has = |text: &str, name: &str| {
        text.lines().any(|l| {
            let t = l.trim_start();
            let mut it = t.split_whitespace();
            let Some(kind) = it.next() else { return false };
            if kind.is_empty() || !kind.chars().all(|c| c.is_ascii_uppercase() || c == '.') {
                return false;
            }
            it.next() == Some(name)
        })
    };
    let h264 = has(&enc, "libx264");
    let aac = has(&enc, "aac");
    vec![
        ("mp4", h264 && aac && has(&mux, "mp4")),
        ("mkv", h264 && aac && has(&mux, "matroska")),
        ("mov", h264 && aac && has(&mux, "mov")),
        ("mp3", has(&enc, "libmp3lame") && has(&mux, "mp3")),
        ("m4a", aac && (has(&mux, "ipod") || has(&mux, "mp4"))),
        ("flac", has(&enc, "flac") && has(&mux, "flac")),
        ("wav", has(&enc, "pcm_s16le") && has(&mux, "wav")),
    ]
}

fn s(v: &str) -> String {
    v.to_string()
}

/// Converter::passes(): the arguments of the passes; a target size takes two, the first only measures
pub fn passes(job: &Job, out: &str) -> Vec<Vec<String>> {
    let head: Vec<String> = vec![s("-hide_banner"), s("-nostats"), s("-y"), s("-i"), job.src.clone(), s("-progress"), s("pipe:1")];
    let audio_fmt = matches!(job.format.as_str(), "mp3" | "m4a" | "flac" | "wav");
    if job.mode == "audio" || (job.mode == "size" && audio_fmt) {
        let mut a = head.clone();
        a.extend([s("-vn"), s("-sn"), s("-map"), s("0:a:0")]);
        let mut akbps = 0;
        if job.mode == "size" && job.duration > 0.0 {
            akbps = ((job.size_mb * 8.0 * 1024.0 * 1024.0 * 0.96 / job.duration / 1000.0) as i32).clamp(32, 320);
        }
        match job.format.as_str() {
            "mp3" => {
                a.extend([s("-c:a"), s("libmp3lame")]);
                if akbps > 0 {
                    a.extend([s("-b:a"), format!("{akbps}k")]);
                } else {
                    a.extend([s("-q:a"), s("2")]);
                }
                a.extend([s("-f"), s("mp3")]);
            }
            "m4a" => {
                a.extend([s("-c:a"), s("aac"), s("-b:a"), format!("{}k", if akbps > 0 { akbps.min(256) } else { 192 }), s("-f"), s("ipod")]);
            }
            "flac" => a.extend([s("-c:a"), s("flac"), s("-f"), s("flac")]),
            _ => a.extend([s("-c:a"), s("pcm_s16le"), s("-f"), s("wav")]),
        }
        a.push(out.to_string());
        return vec![a];
    }
    // video: H.264 + AAC; the frame rate and the height when chosen (never larger than the source)
    let mut v: Vec<String> = vec![
        s("-map"),
        s("0:v:0"),
        s("-map"),
        s("0:a:0?"),
        s("-sn"),
        s("-c:v"),
        s("libx264"),
        s("-preset"),
        s("medium"),
        s("-pix_fmt"),
        s("yuv420p"),
    ];
    let mut filters: Vec<String> = Vec::new();
    let mut kbps = 0;
    let mut audio_kbps = 160;
    let mut height = job.height;
    let mut fps = job.fps;
    if job.mode == "size" && job.duration > 0.0 {
        let total = job.size_mb * 8.0 * 1024.0 * 1024.0 * 0.94 / job.duration / 1000.0;
        audio_kbps = if total < 200.0 { 32 } else if total < 450.0 { 64 } else { 96 };
        kbps = (total as i32 - audio_kbps).max(50);
        if height <= 0 && kbps < 800 {
            height = 720;
        }
        if fps <= 0 && kbps < 300 && height == 720 {
            fps = 15;
        }
    }
    if height > 0 && (job.src_height <= 0 || height < job.src_height) {
        filters.push(format!("scale=-2:{height}"));
    }
    if fps > 0 {
        filters.push(format!("fps={fps}"));
    }
    if !filters.is_empty() {
        v.extend([s("-vf"), filters.join(",")]);
    }
    v.extend([s("-c:a"), s("aac"), s("-b:a"), format!("{audio_kbps}k")]);
    if audio_kbps < 64 {
        v.extend([s("-ac"), s("1")]);
    }
    let muxer = match job.format.as_str() {
        "mkv" => "matroska",
        "mov" => "mov",
        _ => "mp4",
    };
    let mut tail: Vec<String> = if muxer != "matroska" { vec![s("-movflags"), s("+faststart")] } else { Vec::new() };
    tail.extend([s("-f"), s(muxer)]);
    if job.mode == "size" && kbps > 0 {
        let log = std::env::temp_dir().join(format!("vela-2pass-{}", std::process::id()));
        let rate: Vec<String> = vec![s("-b:v"), format!("{kbps}k"), s("-passlogfile"), log.to_string_lossy().to_string()];
        let nul = if cfg!(windows) { "NUL" } else { "/dev/null" };
        let mut p1 = head.clone();
        p1.extend(v.clone());
        p1.extend(rate.clone());
        p1.extend([s("-pass"), s("1"), s("-an"), s("-f"), s("null"), s(nul)]);
        // the first pass: picture only, without "-map 0:a:0?"
        if let Some(i) = p1.iter().position(|x| x == "0:a:0?") {
            if i > 0 {
                p1.drain(i - 1..=i);
            }
        }
        let mut p2 = head;
        p2.extend(v);
        p2.extend(rate);
        p2.extend([s("-pass"), s("2")]);
        p2.extend(tail);
        p2.push(out.to_string());
        return vec![p1, p2];
    }
    let mut one = head;
    one.extend(v);
    one.extend([s("-crf"), s(if job.mode == "video" { "20" } else { "23" })]);
    one.extend(tail);
    one.push(out.to_string());
    vec![one]
}

/// the ", NNNxNNN" of an FFmpeg stream line: 2 to 5 digits on each side, right after a comma and a space
fn comma_size(line: &str) -> Option<i32> {
    let b = line.as_bytes();
    let mut i = 0;
    while i + 4 < b.len() {
        if b[i] == b',' && b[i + 1] == b' ' {
            let w0 = i + 2;
            let mut j = w0;
            while j < b.len() && b[j].is_ascii_digit() { j += 1; }
            let wl = j - w0;
            if (2..=5).contains(&wl) && j < b.len() && b[j] == b'x' {
                let h0 = j + 1;
                let mut k = h0;
                while k < b.len() && b[k].is_ascii_digit() { k += 1; }
                if (2..=5).contains(&(k - h0)) {
                    if let Ok(h) = line[h0..k].parse::<i32>() { return Some(h); }
                }
            }
        }
        i += 1;
    }
    None
}

/// Converter::probe(): the length and the height of a file the library has not looked at yet, from FFmpeg's own text
pub fn probe(file: &Path) -> (f64, i32, bool) {
    let mut cmd = Command::new(crate::probe::ffmpeg());
    cmd.args(["-hide_banner", "-nostdin", "-i"]).arg(file);
    let out = crate::proc::hidden(&mut cmd).output();
    let info = match out {
        Ok(o) => String::from_utf8_lossy(&o.stderr).to_string(),
        Err(_) => return (0.0, 0, false),
    };
    let mut duration = 0.0;
    let mut height = 0;
    let mut video = false;
    let mut audio = false;
    for line in info.lines() {
        if let Some(i) = line.find("Duration: ") {
            let rest = &line[i + 10..];
            let parts: Vec<&str> = rest.split(&[',', ':'][..]).collect();
            if parts.len() >= 3 {
                let h: f64 = parts[0].trim().parse().unwrap_or(0.0);
                let m: f64 = parts[1].trim().parse().unwrap_or(0.0);
                let sec: f64 = parts[2].trim().parse().unwrap_or(0.0);
                duration = h * 3600.0 + m * 60.0 + sec;
            }
        }
        if line.contains("Video:") && !line.contains("attached pic") {
            // the first real picture: its size is the ", NNNxNNN" of the stream line - Converter::probe's regex
            // ", (\\d{2,5})x(\\d{2,5})" - and only the first one counts (the reference breaks out here)
            if let Some(h) = comma_size(line) {
                height = h;
            }
            video = true;
            break;
        }
        if line.contains("Audio:") {
            audio = true;
        }
    }
    (duration, height, video || !audio)
}

/// The output name next to the source, never over a file: "Film (compressed).mp4", "Film (2).mp3"
pub fn output_path(src: &Path, format: &str, mode: &str) -> PathBuf {
    let dir = src.parent().unwrap_or(Path::new("."));
    let stem = src.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "output".into());
    let base = if mode == "resolution" || mode == "size" { format!("{stem} (compressed)") } else { stem };
    let mut out = dir.join(format!("{base}.{format}"));
    let mut n = 2;
    while out.exists() || out == src {
        out = dir.join(format!("{base} ({n}).{format}"));
        n += 1;
    }
    out
}

/// Converter: the job itself — the passes one after the other, the progress from "-progress pipe:1", and a stop that
/// removes what was half made
pub struct Converter {
    child: Option<Child>,
    passes: Vec<Vec<String>>,
    pass: usize,
    pub progress: f32,
    pub output: PathBuf,
    pub error: String,
    pub done: bool,
    cancelled: bool,
    log: String,
    progress_share: Option<std::sync::Arc<std::sync::Mutex<f32>>>,
    stderr_reader: Option<std::thread::JoinHandle<String>>,
}

impl Default for Converter {
    fn default() -> Self {
        Self { child: None, passes: Vec::new(), pass: 0, progress: 0.0, output: PathBuf::new(), error: String::new(), done: false, cancelled: false, log: String::new(), progress_share: None, stderr_reader: None }
    }
}

impl Converter {
    pub fn busy(&self) -> bool {
        self.child.is_some()
    }

    /// Converter::start(): the output worked out, the passes started; Err carries the reason it did not start
    pub fn start(&mut self, job: &Job, formats: &[(&'static str, bool)]) -> Result<PathBuf, String> {
        if self.child.is_some() {
            return Err(String::new());
        }
        if !formats.iter().any(|(f, ok)| *f == job.format && *ok) {
            return Err("This format can't be made here".into());
        }
        let src = PathBuf::from(&job.src);
        let out = output_path(&src, &job.format, &job.mode);
        self.passes = passes(job, &out.to_string_lossy());
        self.pass = 0;
        self.progress = 0.0;
        self.output = out.clone();
        self.error.clear();
        self.log.clear();
        self.done = false;
        self.cancelled = false;
        self.run_pass(job.duration);
        Ok(out)
    }

    fn run_pass(&mut self, duration: f64) {
        let args = self.passes[self.pass].clone();
        let mut cmd = Command::new(crate::probe::ffmpeg());
        cmd.args(&args);
        cmd.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
        match cmd.spawn() {
            Ok(mut child) => {
                // the progress lines, read as they come (out_time_us is how far it is)
                let progress = std::sync::Arc::new(std::sync::Mutex::new(0.0f32));
                let stderr = child.stderr.take();
                let out = child.stdout.take();
                let share = progress.clone();
                let pass = self.pass;
                let n = self.passes.len() as f32;
                let reader = std::thread::spawn(move || {
                    let mut log = String::new();
                    if let Some(err) = stderr {
                        let mut r = BufReader::new(err);
                        let mut line = String::new();
                        while r.read_line(&mut line).unwrap_or(0) > 0 {
                            log.push_str(&line);
                            if log.len() > 4000 {
                                // never in the middle of a character: cutting an Arabic letter in half panicked
                                // the reader thread (her finding, 2026-12-23)
                                let mut cut = log.len() - 4000;
                                while !log.is_char_boundary(cut) {
                                    cut += 1;
                                }
                                log = log[cut..].to_string();
                            }
                            line.clear();
                        }
                    }
                    log
                });
                if let Some(out) = out {
                    let share2 = share.clone();
                    std::thread::spawn(move || {
                        let mut r = BufReader::new(out);
                        let mut line = String::new();
                        while r.read_line(&mut line).unwrap_or(0) > 0 {
                            let us = line.strip_prefix("out_time_us=").or_else(|| line.strip_prefix("out_time_ms="));
                            if let Some(v) = us {
                                if duration > 0.0 {
                                    if let Ok(us) = v.trim().parse::<f64>() {
                                        let part = (us / 1e6 / duration).clamp(0.0, 1.0) as f32;
                                        if let Ok(mut p) = share2.lock() {
                                            *p = (pass as f32 + part) / n;
                                        }
                                    }
                                }
                            }
                            line.clear();
                        }
                    });
                }
                self.progress_share = Some(progress);
                self.child = Some(child);
                self.stderr_reader = Some(reader);
            }
            Err(e) => {
                self.error = format!("FFmpeg could not start: {e}");
                self.done = true;
            }
        }
    }

    /// Called every frame: reads the progress, finishes a pass, starts the next or ends the job
    pub fn poll(&mut self, duration: f64) {
        if let Some(share) = &self.progress_share {
            if let Ok(p) = share.lock() {
                self.progress = *p;
            }
        }
        let Some(child) = self.child.as_mut() else { return };
        match child.try_wait() {
            Ok(Some(status)) => {
                self.child = None;
                let log = self.stderr_reader.take().map(|r| r.join().unwrap_or_default()).unwrap_or_default();
                self.progress_share = None;
                if self.cancelled {
                    let _ = std::fs::remove_file(&self.output);
                    self.error = "Cancelled".into();
                    self.done = true;
                    return;
                }
                if !status.success() {
                    let _ = std::fs::remove_file(&self.output);
                    let last = log.lines().filter(|l| !l.trim().is_empty()).last().unwrap_or("FFmpeg stopped").trim().to_string();
                    self.error = last;
                    self.done = true;
                    return;
                }
                self.pass += 1;
                if self.pass < self.passes.len() {
                    self.run_pass(duration);
                    return;
                }
                self.progress = 1.0;
                self.done = true;
            }
            Ok(None) => {}
            Err(e) => {
                self.error = e.to_string();
                self.done = true;
            }
        }
    }

    /// Converter::cancel(): the process killed and the half-made file removed
    pub fn cancel(&mut self) {
        if let Some(child) = self.child.as_mut() {
            self.cancelled = true;
            let _ = child.kill();
        }
    }
}
