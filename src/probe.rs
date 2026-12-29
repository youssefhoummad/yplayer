// library.cpp ProbeJob: every file is read once by ffmpeg - `ffmpeg -hide_banner -nostdin -i <file>` - and the
// text ffmpeg prints is parsed. One run gives the format, the length, the picture's size and codec, the audio and
// subtitle tracks, whether there is a cover, the chapters, and the album / artist tags. Results are cached in
// probe-cache.json under "v3:" + size + modification time in milliseconds.
//
// Same as the reference: ffmpeg is looked for as VLCR_FFMPEG, then ffmpeg.exe beside the program, then PATH; a
// local file gets 15000 ms and a remote one 20000 ms before the process is killed, and quitting kills it too.
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

pub static QUITTING: AtomicBool = AtomicBool::new(false);

/// frames.cpp / converter.cpp ffmpeg(): the environment variable, then the program's own folder, then PATH.
pub fn ffmpeg() -> PathBuf {
    if let Ok(p) = std::env::var("VLCR_FFMPEG") {
        if !p.is_empty() {
            return PathBuf::from(p);
        }
    }
    let own = std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.to_path_buf())).unwrap_or_default();
    let name = if cfg!(target_os = "windows") { "ffmpeg.exe" } else { "ffmpeg" };
    let beside = own.join(name);
    if beside.exists() {
        return beside;
    }
    // Her layout, 27 December 2026: `ffmpeg.exe` beside the program, or a folder named `ffmpeg` holding it.
    let folder = own.join("ffmpeg").join(name);
    if folder.exists() {
        return folder;
    }
    // yPlayer's own layout: `yplayer.exe` alone in its folder, and the tools it needs in `yplayer-src` next to it
    let shipped = own.join("yplayer-src").join(name);
    if shipped.exists() {
        return shipped;
    }
    PathBuf::from("ffmpeg")
}

#[derive(Clone, Default, Debug)]
pub struct Track {
    pub codec: String,
    pub label: String,
    pub lang: String,
    pub channels: i32,
}

#[derive(Clone, Default, Debug)]
pub struct Chapter {
    pub start: f64,
    pub end: f64,
    pub title: String,
}

#[derive(Clone, Default, Debug)]
pub struct Info {
    pub format: String,
    pub duration: f64,
    pub width: i32,
    pub height: i32,
    pub vcodec: Option<String>,
    pub audio: Vec<Track>,
    pub subs: Vec<Track>,
    pub cover: bool,
    pub album: Option<String>,
    pub artist: Option<String>,
    pub chapters: Vec<Chapter>,
    /// the picture on the card: the file made by make_thumb(), empty when there is none
    pub thumb: Option<String>,
    /// #154 library.cpp hdrOf(): "pq" (HDR10, Dolby Vision's base layer), "hlg", or "" when the video is not HDR -
    /// read from ffmpeg's description of the video stream
    pub hdr: String,
}

impl Info {
    pub fn is_empty(&self) -> bool {
        self.format.is_empty()
    }
}

/// library.cpp cacheKey(): "v4:" + size + modification time in milliseconds, empty when there is no such file. The
/// reference's key is "v3:"; #154 needs the HDR flag in every entry, and the reference gets that with checkHdr(),
/// which looks at the files read before HDR was noted again - a new key does the same thing in one step.
pub fn cache_key(path: &std::path::Path) -> String {
    match std::fs::metadata(path) {
        Ok(meta) => {
            let mtime = meta
                .modified()
                .ok()
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .map(|d| d.as_millis())
                .unwrap_or(0);
            format!("v4:{}:{}", meta.len(), mtime)
        }
        Err(_) => String::new(),
    }
}

fn is_remote(src: &str) -> bool {
    let s = src.to_ascii_lowercase();
    s.starts_with("http://") || s.starts_with("https://") || s.starts_with("rtsp://") || s.starts_with("rtmp://") || s.starts_with("ftp://") || s.starts_with("mms://")
}

/// One file's facts through ffmpeg, for the comparison and for the fallback: the probe's own read and parse.
pub fn probe_path(path: &str) -> Option<Info> {
    let text = run_ffmpeg(path)?;
    let info = parse(&text);
    if info.is_empty() {
        None
    } else {
        Some(info)
    }
}

/// ProbeJob::run(): start ffmpeg, wait for it with the timeout, kill it when the time is up or the app quits
fn run_ffmpeg(src: &str) -> Option<String> {
    let timeout = if is_remote(src) { 20_000 } else { 15_000 };
    let mut cmd = std::process::Command::new(ffmpeg());
    cmd.arg("-hide_banner")
        .arg("-nostdin")
        .arg("-i")
        .arg(src)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::piped());
    // no console window on Windows (proc.rs)
    let mut child = crate::proc::hidden(&mut cmd).spawn().ok()?;
    let start = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) => {}
            Err(_) => break,
        }
        if QUITTING.load(Ordering::Relaxed) || start.elapsed() > Duration::from_millis(timeout) {
            let _ = child.kill();
            let _ = child.wait();
            if QUITTING.load(Ordering::Relaxed) {
                return None;
            }
            break;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    let out = child.wait_with_output().ok()?;
    if QUITTING.load(Ordering::Relaxed) {
        return None;
    }
    Some(String::from_utf8_lossy(&out.stderr).to_string())
}

/// ProbeJob::run(): the picture of a card, made by ffmpeg the way library.cpp:196-220 makes it.
///
/// The name is a hash of the file's path, its modification time in milliseconds and "/3" (the reference's
/// `key = src + lastModified + "/3"`, hashed with MD5 there and with a plain 64-bit FNV here: the name is only a
/// cache name, the key is the same). A music file gives its own cover picture, copied as it is inside the file; a
/// video gives a frame at 20% of its length, never further than two minutes in, 320px wide, JPEG quality 5. A
/// music file without an embedded picture is read at 0 and scaled to 1000px, quality 3.
pub fn make_thumb(src: &str, info: &Info, dir: &std::path::Path) -> Option<String> {
    if info.vcodec.is_none() && !info.cover {
        return None;
    }
    let mtime = std::fs::metadata(src)
        .ok()
        .and_then(|m| m.modified().ok())
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_millis())
        .unwrap_or(0);
    let key = format!("{src}{mtime}/3");
    let base = dir.join(fnv_hex(key.as_bytes()));
    let mut file = base.with_extension("png");
    if !file.exists() {
        let jpg = base.with_extension("jpg");
        if jpg.exists() {
            file = jpg;
        }
    }
    let _ = std::fs::create_dir_all(dir);
    if !file.exists() && info.vcodec.is_none() {
        // the cover as it is in the file (JPEG or PNG, its own size): sharp on a big screen (#83)
        let args = [
            "-hide_banner", "-loglevel", "error", "-nostdin", "-i", src, "-map", "0:v:0", "-frames:v", "1", "-c:v", "copy", "-f",
            "image2pipe", "pipe:1",
        ];
        if let Some(img) = run_capture(&args, 20_000) {
            if img.len() > 64 {
                let png = img.starts_with(&[0x89, b'P', b'N', b'G']);
                file = if png { base.with_extension("png") } else { base.with_extension("jpg") };
                let _ = std::fs::write(&file, &img);
            }
        }
    }
    if !file.exists() {
        let dur = info.duration;
        let at = if info.vcodec.is_none() { 0.0 } else { (dur * 0.2).min(120.0) };
        let at_text = format!("{at:.2}");
        let scale = if at > 0.0 { "scale='min(320,iw)':-2" } else { "scale='min(1000,iw)':-2" };
        let quality = if at > 0.0 { "5" } else { "3" };
        let mut args: Vec<&str> = vec!["-hide_banner", "-loglevel", "error", "-nostdin"];
        if at > 0.0 {
            args.push("-ss");
            args.push(&at_text);
        }
        args.push("-i");
        args.push(src);
        args.extend(["-map", if at > 0.0 { "0:V:0?" } else { "0:v:0" }, "-frames:v", "1", "-vf", scale, "-f", "image2pipe", "-c:v", "mjpeg", "-q:v", quality, "pipe:1"]);
        if let Some(jpg) = run_capture(&args, 20_000) {
            if !jpg.is_empty() {
                let _ = std::fs::write(base.with_extension("jpg"), &jpg);
                file = base.with_extension("jpg");
            }
        }
    }
    match std::fs::metadata(&file) {
        Ok(m) if m.len() > 0 => Some(file.to_string_lossy().to_string()),
        _ => None,
    }
}

/// frames.cpp / converter.cpp run(): ffmpeg with its output on a pipe, killed on the timeout or on quitting
fn run_capture(args: &[&str], timeout_ms: u64) -> Option<Vec<u8>> {
    let mut cmd = std::process::Command::new(ffmpeg());
    cmd.args(args)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null());
    let mut child = crate::proc::hidden(&mut cmd).spawn().ok()?;
    let start = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) => {}
            Err(_) => break,
        }
        if QUITTING.load(Ordering::Relaxed) || start.elapsed() > Duration::from_millis(timeout_ms) {
            let _ = child.kill();
            let _ = child.wait();
            if QUITTING.load(Ordering::Relaxed) {
                return None;
            }
            break;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    let out = child.wait_with_output().ok()?;
    if QUITTING.load(Ordering::Relaxed) {
        return None;
    }
    Some(out.stdout)
}

/// the cache name of a key: 64-bit FNV-1a in hex (the reference uses MD5 of the same key)
pub(crate) fn fnv_hex(bytes: &[u8]) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for b in bytes {
        hash ^= *b as u64;
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    format!("{hash:016x}")
}

/// ProbeJob::parse(): the same lines the reference reads out of ffmpeg's own text
pub fn parse(text: &str) -> Info {
    // library.cpp parse(): the same expressions over ffmpeg's own text
    //   head    Input #0, (.+?), from
    //   dur     Duration: (\d+):(\d+):([\d.]+)
    //   stream  ^\s*Stream #(\d+):\d+(?:\[[^\]]*\])?(?:\(([^)]*)\))?: (Video|Audio|Subtitle|Data|Attachment): ([^\s,]+)(.*)$
    //   tag     ^\s{4}(album|artist|album_artist)\s*:\s*(.+)$
    //   title   ^\s+title\s*:\s*(.+)$
    //   chap    ^\s*Chapter #\d+:\d+: start (-?[\d.]+), end (-?[\d.]+)
    let mut info = Info::default();
    let mut found = false;
    let mut tags: Vec<(String, String)> = Vec::new();
    let mut streams: Vec<Stream> = Vec::new();
    let mut chapters: Vec<Chapter> = Vec::new();
    let mut in_streams = false;
    let mut current: Option<(bool, usize)> = None; // (a chapter, its index)
    for line in text.lines() {
        if !found {
            if let Some((_, rest)) = line.split_once("Input #0, ") {
                if let Some((format, _)) = rest.split_once(", from ") {
                    info.format = format.to_string();
                    found = true;
                    continue;
                }
            }
        }
        if let Some(rest) = line.split_once("Duration: ").map(|(_, r)| r) {
            if info.duration == 0.0 {
                let parts: Vec<&str> = rest.split(':').collect();
                if parts.len() >= 3 {
                    let h: f64 = parts[0].trim().parse().unwrap_or(0.0);
                    let m: f64 = parts[1].trim().parse().unwrap_or(0.0);
                    let s: f64 = parts[2].split_whitespace().next().unwrap_or("0").trim_end_matches(',').parse().unwrap_or(0.0);
                    info.duration = h * 3600.0 + m * 60.0 + s;
                }
            }
        }
        // the tags: four spaces in, before the streams
        if !in_streams {
            let trimmed = line.trim_start_matches(' ');
            let indent = line.len() - trimmed.len();
            if indent == 4 {
                if let Some((key, value)) = trimmed.split_once(':') {
                    let key = key.trim().to_ascii_lowercase();
                    if matches!(key.as_str(), "album" | "artist" | "album_artist") && !tags.iter().any(|(k, _)| *k == key) {
                        tags.push((key, value.trim().to_string()));
                    }
                }
            }
        }
        if let Some(stream) = stream_of(line) {
            in_streams = true;
            if stream.index != 0 {
                current = None;
                continue;
            }
            streams.push(stream);
            current = Some((false, streams.len() - 1));
            continue;
        }
        if let Some((start_s, end_s)) = chapter_of(line) {
            chapters.push(Chapter { start: start_s.max(0.0), end: end_s, title: String::new() });
            current = Some((true, chapters.len() - 1));
            continue;
        }
        if line.trim_start().starts_with("Input #") || line.trim_start().starts_with("Output #") {
            current = None;
            continue;
        }
        if let Some((is_chapter, idx)) = current {
            let trimmed = line.trim();
            if let Some(title) = trimmed.strip_prefix("title") {
                let title = title.trim_start_matches([':', ' ']).trim().to_string();
                if !title.is_empty() {
                    if is_chapter {
                        if chapters[idx].title.is_empty() {
                            chapters[idx].title = title;
                        }
                    } else if streams[idx].title.is_empty() {
                        streams[idx].title = title;
                    }
                }
            }
        }
    }
    if !found {
        return Info::default();
    }
    let mut video: Option<&Stream> = None;
    for s in &streams {
        let attached = s.rest.contains("attached pic");
        if s.kind == "video" && attached {
            info.cover = true;
        }
        if s.kind == "video" && !attached && video.is_none() {
            video = Some(s);
        }
        let label = if !s.title.is_empty() { s.title.clone() } else { s.lang.clone() };
        if s.kind == "audio" {
            info.audio.push(Track {
                codec: s.codec.clone(),
                label: if label.is_empty() { format!("Track {}", info.audio.len() + 1) } else { label },
                lang: s.lang.clone(),
                channels: channels_of(&s.rest),
            });
        } else if s.kind == "subtitle" {
            info.subs.push(Track {
                codec: s.codec.clone(),
                label: if label.is_empty() { format!("Subtitle {}", info.subs.len() + 1) } else { label },
                lang: s.lang.clone(),
                channels: 0,
            });
        }
    }
    if let Some(v) = video {
        info.vcodec = Some(v.codec.clone());
        if let Some((w, h)) = size_of(&v.rest) {
            info.width = w;
            info.height = h;
        }
        // library.cpp hdrOf(): "yuv420p10le(tv, bt2020nc/bt2020/smpte2084)" is PQ, "arib-std-b67" is HLG
        info.hdr = if v.rest.contains("smpte2084") {
            "pq".to_string()
        } else if v.rest.contains("arib-std-b67") {
            "hlg".to_string()
        } else {
            String::new()
        };
    }
    // the tags: artist, or album_artist when there is no artist
    info.album = tags.iter().find(|(k, _)| k == "album").map(|(_, v)| v.clone());
    info.artist = tags
        .iter()
        .find(|(k, _)| k == "artist")
        .or_else(|| tags.iter().find(|(k, _)| k == "album_artist"))
        .map(|(_, v)| v.clone());
    if chapters.len() > 1 {
        info.chapters = chapters;
    }
    info
}

/// One line of ffmpeg's stream list: "Stream #0:1(eng): Audio: aac, 48000 Hz, stereo, fltp (default)"
struct Stream {
    index: i32,
    kind: String,
    codec: String,
    rest: String,
    lang: String,
    title: String,
}

fn stream_of(line: &str) -> Option<Stream> {
    let rest = line.trim_start().strip_prefix("Stream #")?;
    let (index_text, after) = rest.split_once(':')?;
    let index: i32 = index_text.trim().parse().ok()?;
    // after: "1(eng): Audio: aac, 48000 Hz, …"  (an optional [0x1] and an optional (lang) may come first)
    // the stream number inside the input: "0:0[0x1](und): …" - the second number first
    let mut text = after;
    let digits = text.len() - text.trim_start_matches(|c: char| c.is_ascii_digit()).len();
    text = &text[digits..];
    if let Some(close) = text.find(']') {
        if text.starts_with('[') {
            text = &text[close + 1..];
        }
    }
    let mut lang = String::new();
    if let Some(close) = text.find(')') {
        if text.starts_with('(') {
            let l = &text[1..close];
            lang = if l == "und" { String::new() } else { l.to_string() };
            text = &text[close + 1..];
        }
    }
    let text = text.strip_prefix(": ")?;
    let (kind, tail) = text.split_once(": ")?;
    let kind = kind.trim().to_ascii_lowercase();
    let codec = tail.split(|c: char| c == ',' || c == ' ').next().unwrap_or("").trim().to_ascii_lowercase();
    Some(Stream { index, kind, codec, rest: tail.trim().to_string(), lang, title: String::new() })
}

/// "Chapter #0:0: start 0.000000, end 12.000000"
fn chapter_of(line: &str) -> Option<(f64, f64)> {
    let rest = line.trim_start().strip_prefix("Chapter #")?;
    let start = rest.split("start ").nth(1)?.split(',').next()?.trim().parse().ok()?;
    let end = rest.split("end ").nth(1)?.trim().parse().ok()?;
    Some((start, end))
}

fn size_of(rest: &str) -> Option<(i32, i32)> {
    let bytes = rest.as_bytes();
    let mut i = 0;
    while i + 3 < bytes.len() {
        if bytes[i].is_ascii_digit() {
            let start = i;
            while i < bytes.len() && bytes[i].is_ascii_digit() {
                i += 1;
            }
            let w_len = i - start;
            if (2..=5).contains(&w_len) && i < bytes.len() && bytes[i] == b'x' {
                let h_start = i + 1;
                let mut j = h_start;
                while j < bytes.len() && bytes[j].is_ascii_digit() {
                    j += 1;
                }
                let h_len = j - h_start;
                if (2..=5).contains(&h_len) {
                    let w: i32 = rest[start..i].parse().ok()?;
                    let h: i32 = rest[h_start..j].parse().ok()?;
                    return Some((w, h));
                }
            }
            continue;
        }
        i += 1;
    }
    None
}

fn channels_of(rest: &str) -> i32 {
    // "48000 Hz, stereo, fltp" - the reference maps the word to a count
    for (name, n) in [
        ("mono", 1),
        ("stereo", 2),
        ("2.1", 3),
        ("3.0", 3),
        ("quad", 4),
        ("4.0", 4),
        ("4.1", 5),
        ("5.0", 5),
        ("5.1", 6),
        ("6.0", 6),
        ("6.1", 7),
        ("7.0", 7),
        ("7.1", 8),
    ] {
        if rest.contains(name) {
            return n;
        }
    }
    0
}

/// The thread pool the reference gets from QThreadPool: a queue of files and as many workers as the machine has
pub struct Probes {
    queue: Arc<(Mutex<Vec<String>>, Condvar)>,
    pub results: std::sync::mpsc::Receiver<(String, String, Info)>, // path, cache key, info
}

impl Probes {
    /// `thumbs`: where the pictures go (library.cpp's `dataDir() + "/thumbs"`), or None when they are turned off
    pub fn start(thumbs: Option<PathBuf>) -> Self {
        let queue = Arc::new((Mutex::new(Vec::<String>::new()), Condvar::new()));
        let (tx, rx) = std::sync::mpsc::channel();
        let workers = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4).min(8);
        let thumbs = Arc::new(thumbs);
        for _ in 0..workers {
            let queue = queue.clone();
            let tx = tx.clone();
            let thumbs = thumbs.clone();
            std::thread::spawn(move || loop {
                let job = {
                    let (lock, cv) = &*queue;
                    let mut q = lock.lock().unwrap_or_else(|e| e.into_inner());
                    loop {
                        if let Some(path) = q.pop() {
                            break Some(path);
                        }
                        let (guard, _) = cv.wait_timeout(q, Duration::from_millis(200)).unwrap_or_else(|e| e.into_inner());
                        q = guard;
                        if QUITTING.load(Ordering::Relaxed) {
                            break None;
                        }
                    }
                };
                let Some(path) = job else { return };
                if QUITTING.load(Ordering::Relaxed) {
                    return;
                }
                let key = cache_key(std::path::Path::new(&path));
                // libVLC first (her direction, 2026-12-24): its own parse answers in a few milliseconds where the
                // ffmpeg probe takes a hundred, and it needs no process. ffmpeg is asked when libVLC has nothing
                // useful to say - no length, or no codecs at all, which is what a stream without a duration in its
                // header gives - and the log says which path answered.
                let mut info = match crate::vlc_facts::facts(&path, 5000) {
                    Some(mut i) if i.duration > 0.0 && (i.vcodec.is_some() || !i.audio.is_empty()) => {
                        crate::log::line(&format!("facts: libVLC answered for {path}"));
                        // libVLC 3 does not give the chapters (vlc_facts.rs:221), and the reference reads them from the
                        // ffmpeg text (library.cpp:140). So the one fact it cannot answer is asked of ffmpeg, and only
                        // when the file is local: this is the reference's own source for chapters, not a second design.
                        // The same goes for a music file's own picture and its channel count: libVLC answers neither,
                        // and without the cover a song has no picture on its card and none behind the mini player
                        // (measured 0.9.50: an mp3 with a 600x600 attached picture came out `cover: false`, so no
                        // thumbnail was ever made).
                        let audio_only = i.vcodec.is_none();
                        if (i.chapters.is_empty() || audio_only) && !is_remote(&path) {
                            if let Some(text) = run_ffmpeg(&path) {
                                let ff = parse(&text);
                                if i.chapters.is_empty() {
                                    i.chapters = ff.chapters;
                                }
                                if audio_only {
                                    i.cover = ff.cover;
                                    if ff.audio.len() == i.audio.len() {
                                        for (a, b) in i.audio.iter_mut().zip(ff.audio.iter()) {
                                            if a.channels == 0 {
                                                a.channels = b.channels;
                                            }
                                        }
                                    }
                                }
                            }
                        }
                        i
                    }
                    _ => {
                        crate::log::line(&format!("facts: ffmpeg asked for {path}"));
                        match run_ffmpeg(&path) {
                            Some(text) => parse(&text),
                            None => Info::default(),
                        }
                    }
                };
                if !info.is_empty() {
                    if let Some(dir) = thumbs.as_ref().as_ref() {
                        info.thumb = make_thumb(&path, &info, dir);
                    }
                }
                if tx.send((path, key, info)).is_err() {
                    return;
                }
            });
        }
        Self { queue, results: rx }
    }

    pub fn push(&self, path: String) {
        let (lock, cv) = &*self.queue;
        lock.lock().unwrap_or_else(|e| e.into_inner()).push(path);
        cv.notify_one();
    }
}

#[cfg(test)]
mod cover_tests {
    use super::*;

    /// A music file with its cover: ffmpeg's own text for /tmp/song_cover.mp3 (attached pic on stream 0:1).
    #[test]
    fn an_attached_picture_is_a_cover() {
        let text = "Input #0, mp3, from '/tmp/song_cover.mp3':\n  Metadata:\n    title           : Song\n    artist          : Artist\n  Duration: 00:00:40.00, start: 0.025056, bitrate: 128 kb/s\n  Stream #0:0: Audio: mp3 (mp3float), 44100 Hz, mono, fltp, 128 kb/s, start 0.025057\n  Stream #0:1: Video: png, rgb24(pc, gbr/unknown/unknown), 600x600 [SAR 1:1 DAR 1:1], 90k tbr, 90k tbn, start 0.025056 (attached pic)\n    Metadata:\n      title           : Album cover\n      comment         : Cover (front)\n";
        let info = parse(text);
        assert!(info.cover, "the attached picture is the cover");
        assert_eq!(info.format, "mp3");
        assert_eq!(info.audio.len(), 1);
        assert_eq!(info.audio[0].channels, 1, "mono");
    }
}

#[cfg(test)]
mod probe_debug {
    #[test]
    #[ignore]
    fn dump_the_mp3_probe() {
        let text = super::run_ffmpeg("/tmp/names/song_cover.mp3").unwrap_or_default();
        eprintln!("=== raw text ({} bytes) ===", text.len());
        for l in text.lines().filter(|l| l.contains("Stream")) { eprintln!("LINE: {l}"); }
        let info = super::parse(&text);
        eprintln!("parsed: cover={} w={} h={} audio={:?}", info.cover, info.width, info.height, info.audio.len());
    }
}
