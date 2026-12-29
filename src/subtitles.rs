// Subtitles.qml + subtitles.cpp: the subtitle tracks of what plays, their cues at the current moment, and the
// styling from Settings → Subtitles. Stage 1: a .srt next to the video, read through the app's own ffmpeg as
// WebVTT (subtitles.cpp load()), parsed into cues (Subtitles.qml parseVTT) and drawn by SubtitleView.qml.
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver};

/// One cue: from `s` to `e` seconds, with its text (one entry per line)
#[derive(Clone, Debug)]
pub struct Cue {
    pub s: f64,
    pub e: f64,
    pub lines: Vec<String>,
}

/// subtitles.cpp SUB_EXT: the subtitle files the reference looks for
const SUB_EXT: &[&str] = &["srt", "vtt", "ass", "ssa", "sub", "lrc"];

/// subtitles.cpp siblings(): the files next to `src` whose name starts with its base name. Stage 1 reads the
/// .srt ones; the rest come with the next stage.
pub fn siblings(src: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let Some(dir) = src.parent() else { return out };
    let Some(stem) = src.file_stem().map(|s| s.to_string_lossy().to_lowercase()) else { return out };
    if let Ok(entries) = std::fs::read_dir(dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            let Some(ext) = path.extension().map(|e| e.to_string_lossy().to_lowercase()) else { continue };
            if !SUB_EXT.contains(&ext.as_str()) {
                continue;
            }
            let name = path.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
            if name.starts_with(&stem) {
                out.push(path);
            }
        }
    }
    out.sort();
    out
}

/// Subtitles.qml parseTime(): "hh:mm:ss,mmm", "mm:ss.mmm" or "ss" -> seconds
fn parse_time(text: &str) -> f64 {
    let cleaned = text.trim().replace(',', ".");
    let parts: Vec<f64> = cleaned.split(':').filter_map(|p| p.trim().parse::<f64>().ok()).collect();
    match parts.len() {
        3 => parts[0] * 3600.0 + parts[1] * 60.0 + parts[2],
        2 => parts[0] * 60.0 + parts[1],
        1 => parts[0],
        _ => 0.0,
    }
}

/// Subtitles.qml parseVTT(): WebVTT -> cues. <i>, <b> and <u> are dropped with the other tags for now (the
/// reference keeps them as styled text; egui's own text is one style per run) - noted in docs/differences.md.
pub fn parse_vtt(text: &str) -> Vec<Cue> {
    let mut cues = Vec::new();
    let normalized = text.replace('\r', "");
    for block in normalized.split("\n\n") {
        let lines: Vec<&str> = block.lines().collect();
        let Some(i) = lines.iter().position(|l| l.contains("-->")) else { continue };
        let times: Vec<&str> = lines[i].split("-->").collect();
        if times.len() < 2 {
            continue;
        }
        let s = parse_time(times[0]);
        let e = parse_time(times[1].trim().split_whitespace().next().unwrap_or(""));
        let body: Vec<String> = lines[i + 1..]
            .iter()
            .map(|l| strip_tags(l))
            .filter(|l| !l.trim().is_empty())
            .collect();
        if body.is_empty() || e <= s {
            continue;
        }
        cues.push(Cue { s, e, lines: body });
    }
    cues
}

/// SubRip -> the same cues as parse_vtt (her direction, 2026-12-24): .srt is a number line, a `00:00:01,000 -->
/// 00:00:04,000` line (comma for the decimal point, sometimes with position data after it), then the text until a
/// blank line. Read here rather than through ffmpeg, so no process is started for a subtitle file.
pub fn parse_srt(text: &str) -> Vec<Cue> {
    let mut cues = Vec::new();
    let normalized = text.replace('\r', "");
    for block in normalized.split("\n\n") {
        let lines: Vec<&str> = block.lines().collect();
        let Some(i) = lines.iter().position(|l| l.contains("-->")) else { continue };
        let times: Vec<&str> = lines[i].split("-->").collect();
        if times.len() < 2 {
            continue;
        }
        let s = parse_time(times[0].replace(',', ".").as_str());
        let end = times[1].trim().split_whitespace().next().unwrap_or("").replace(',', ".");
        let e = parse_time(&end);
        let body: Vec<String> = lines[i + 1..]
            .iter()
            .map(|l| strip_tags(l))
            .filter(|l| !l.trim().is_empty())
            .collect();
        if body.is_empty() || e <= s {
            continue;
        }
        cues.push(Cue { s, e, lines: body });
    }
    cues
}

/// Windows-1256 above 0x7F, exactly as ffmpeg's own decoder maps it: the table was produced by asking ffmpeg for
/// this same range (`-sub_charenc windows-1256` on a file holding bytes 0x80..0xFF) and read back, so the two
/// decoders cannot disagree. Old Arabic .srt files are the reason it exists (her direction, 2026-12-24).
const CP1256: [char; 128] = ['\u{20AC}', '\u{067E}', '\u{201A}', '\u{0192}', '\u{201E}', '\u{2026}', '\u{2020}', '\u{2021}', '\u{02C6}', '\u{2030}', '\u{0679}', '\u{2039}', '\u{0152}', '\u{0686}', '\u{0698}', '\u{0688}', '\u{06AF}', '\u{2018}', '\u{2019}', '\u{201C}', '\u{201D}', '\u{2022}', '\u{2013}', '\u{2014}', '\u{06A9}', '\u{2122}', '\u{0691}', '\u{203A}', '\u{0153}', '\u{200C}', '\u{200D}', '\u{06BA}', '\u{00A0}', '\u{060C}', '\u{00A2}', '\u{00A3}', '\u{00A4}', '\u{00A5}', '\u{00A6}', '\u{00A7}', '\u{00A8}', '\u{00A9}', '\u{06BE}', '\u{00AB}', '\u{00AC}', '\u{00AD}', '\u{00AE}', '\u{00AF}', '\u{00B0}', '\u{00B1}', '\u{00B2}', '\u{00B3}', '\u{00B4}', '\u{00B5}', '\u{00B6}', '\u{00B7}', '\u{00B8}', '\u{00B9}', '\u{061B}', '\u{00BB}', '\u{00BC}', '\u{00BD}', '\u{00BE}', '\u{061F}', '\u{06C1}', '\u{0621}', '\u{0622}', '\u{0623}', '\u{0624}', '\u{0625}', '\u{0626}', '\u{0627}', '\u{0628}', '\u{0629}', '\u{062A}', '\u{062B}', '\u{062C}', '\u{062D}', '\u{062E}', '\u{062F}', '\u{0630}', '\u{0631}', '\u{0632}', '\u{0633}', '\u{0634}', '\u{0635}', '\u{0636}', '\u{00D7}', '\u{0637}', '\u{0638}', '\u{0639}', '\u{063A}', '\u{0640}', '\u{0641}', '\u{0642}', '\u{0643}', '\u{00E0}', '\u{0644}', '\u{00E2}', '\u{0645}', '\u{0646}', '\u{0647}', '\u{0648}', '\u{00E7}', '\u{00E8}', '\u{00E9}', '\u{00EA}', '\u{00EB}', '\u{0649}', '\u{064A}', '\u{00EE}', '\u{00EF}', '\u{064B}', '\u{064C}', '\u{064D}', '\u{064E}', '\u{00F4}', '\u{064F}', '\u{0650}', '\u{00F7}', '\u{0651}', '\u{00F9}', '\u{0652}', '\u{00FB}', '\u{00FC}', '\u{200E}', '\u{200F}', '\u{06D2}'];

/// Decode as Windows-1256. Used only after UTF-8 has failed, and only taken when the result actually holds Arabic
/// letters - otherwise the file is not an Arabic subtitle and ffmpeg is asked instead.
fn decode_cp1256(bytes: &[u8]) -> Option<String> {
    let mut out = String::with_capacity(bytes.len());
    for b in bytes {
        if *b < 0x80 {
            out.push(*b as char);
        } else {
            out.push(CP1256[(*b - 0x80) as usize]);
        }
    }
    let arabic = out.chars().filter(|c| ('\u{0600}'..='\u{06FF}').contains(c)).count();
    if arabic >= 4 {
        Some(out)
    } else {
        None
    }
}

/// the tags of a cue line: ASS overrides ({\...}), then every <...> tag
fn strip_tags(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut depth = 0i32;
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '{' if chars.peek() == Some(&'\\') => {
                depth += 1;
                // the override runs to its closing brace
                for c2 in chars.by_ref() {
                    if c2 == '}' {
                        depth -= 1;
                        break;
                    }
                }
                let _ = depth;
            }
            '<' => {
                for c2 in chars.by_ref() {
                    if c2 == '>' {
                        break;
                    }
                }
            }
            _ => out.push(c),
        }
    }
    out.trim().to_string()
}

/// subtitles.cpp load(): a text subtitle becomes WebVTT through the app's own ffmpeg (never PATH), read here on
/// a thread so the picture never waits for it.
pub fn load_async(path: PathBuf, encoding: String) -> Receiver<Vec<Cue>> {
    let (tx, rx) = channel();
    std::thread::spawn(move || {
        let mut cues = Vec::new();
        let ext = path.extension().map(|e| e.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
        if ext == "vtt" {
            if let Ok(text) = std::fs::read_to_string(&path) {
                cues = parse_vtt(&text);
            }
        } else if ext == "srt" {
            // read here, not through ffmpeg (her direction, 2026-12-24). UTF-8 first, which is what almost every
            // .srt is; anything else goes to ffmpeg with the character set, because that decoder is the one this
            // program already trusts for the old Arabic files (Windows-1256).
            match std::fs::read(&path) {
                Ok(bytes) => match std::str::from_utf8(&bytes) {
                    Ok(text) => {
                        crate::log::line(&format!("subtitles: reading {} here, as UTF-8", path.display()));
                        cues = parse_srt(&text);
                    }
                    Err(_) => match decode_cp1256(&bytes) {
                        // an old Arabic file: read here too, with the table ffmpeg itself uses
                        Some(text) => {
                            crate::log::line(&format!("subtitles: reading {} here, as Windows-1256", path.display()));
                            cues = parse_srt(&text);
                        }
                        None => {
                            crate::log::line(&format!("subtitles: {} is neither UTF-8 nor Arabic Windows-1256, ffmpeg will read it", path.display()));
                            cues = through_ffmpeg(&path, &encoding);
                        }
                    },
                },
                Err(_) => {}
            }
        } else {
            cues = through_ffmpeg(&path, &encoding);
        }
        crate::log::line(&format!("subtitles: {} cue(s) from {}", cues.len(), path.display()));
        let _ = tx.send(cues);
    });
    rx
}

/// The old way, kept for the formats and encodings this program does not read itself: ffmpeg turns the file into
/// WebVTT with the character set from Settings, and the same parser reads that.
fn through_ffmpeg(path: &std::path::Path, encoding: &str) -> Vec<Cue> {
    let mut cues = Vec::new();
    {
        {
            let mut cmd = std::process::Command::new(crate::probe::ffmpeg());
            // subtitles.cpp decodeText() (#158): the reference decodes the file itself with the character set from
            // Settings → Subtitles, falling back to UTF-8 and then the system's own. Here the reader is FFmpeg, so
            // the same choice goes to it as the input's charset; "auto" leaves FFmpeg to its own detection.
            if let Some(cs) = charset_name(&encoding) {
                cmd.args(["-sub_charenc", cs]);
                crate::log::line(&format!("subtitles: reading {} as {cs}", path.display()));
            }
            cmd.args(["-hide_banner", "-loglevel", "error", "-nostdin", "-i"]).arg(&path).args(["-f", "webvtt", "pipe:1"]);
            // no console window on Windows (proc.rs)
            let output = crate::proc::hidden(&mut cmd).output();
            if let Ok(out) = output {
                let text = String::from_utf8_lossy(&out.stdout).to_string();
                cues = parse_vtt(&text);
            }
        }
    }
    cues
}

/// SubtitleView.qml: the cue at `at` seconds, with the delay and the extra seconds of each cue
pub fn lines_at(cues: &[Cue], at: f64, delay: f64, dur: f64, speed: f64) -> Option<Vec<String>> {
    // Subtitles.qml:266-268 `now`: `const t = player.time / 1000 - delay, sp = speed || 1`, then every cue whose
    // `t >= c.s / sp && t <= c.e / sp + dur`, its lines joined with a newline (SubtitleView.qml splits on them)
    let t = at - delay;
    let sp = if speed == 0.0 { 1.0 } else { speed };
    let mut out: Vec<String> = Vec::new();
    for c in cues.iter().filter(|c| t >= c.s / sp && t <= c.e / sp + dur) {
        out.extend(c.lines.iter().cloned());
    }
    if out.is_empty() { None } else { Some(out) }
}

// Subtitles.cpp langCodes(): subtitle languages as two-letter codes. Codes, three-letter codes (eng, dut/nld, ger/deu)
// and language names, in English or in the language itself, are all accepted; "en, nl" gives ["en", "nl"].
const SUB_LANGS: &[&str] = &[
    "en", "nl", "de", "fr", "es", "it", "pt", "pt-BR", "pt-PT", "ar", "bg", "ca", "cs", "da", "el", "et", "fa", "fi", "he", "hi", "hr",
    "hu", "id", "is", "ja", "ko", "lt", "lv", "ms", "no", "pl", "ro", "ru", "sk", "sl", "sr", "sv", "th", "tr", "uk", "vi", "zh-CN", "zh-TW",
];

const ISO3: &[(&str, &str)] = &[
    ("eng", "en"), ("dut", "nl"), ("nld", "nl"), ("ger", "de"), ("deu", "de"), ("fre", "fr"), ("fra", "fr"),
    ("spa", "es"), ("ita", "it"), ("por", "pt"), ("ara", "ar"), ("chi", "zh-CN"), ("zho", "zh-CN"), ("jpn", "ja"), ("kor", "ko"), ("rus", "ru"),
    ("pol", "pl"), ("tur", "tr"), ("swe", "sv"), ("dan", "da"), ("nor", "no"), ("fin", "fi"), ("gre", "el"), ("ell", "el"), ("heb", "he"),
    ("hin", "hi"), ("cze", "cs"), ("ces", "cs"), ("hun", "hu"), ("rum", "ro"), ("ron", "ro"), ("ukr", "uk"), ("vie", "vi"), ("tha", "th"),
    ("ind", "id"), ("may", "ms"), ("msa", "ms"), ("bul", "bg"), ("hrv", "hr"), ("srp", "sr"), ("slo", "sk"), ("slk", "sk"),
];

/// QLocale::languageToString and nativeLanguageName, written out: this port has no Qt locale data. The reference
/// builds this from QLocale at the first call; the names are the same ones, plus its own extra aliases below.
const LANG_NAMES: &[(&str, &str)] = &[
    ("english", "en"), ("nederlands", "nl"), ("dutch", "nl"), ("deutsch", "de"), ("german", "de"), ("français", "fr"), ("french", "fr"),
    ("español", "es"), ("spanish", "es"), ("italiano", "it"), ("italian", "it"), ("português", "pt"), ("portuguese", "pt"),
    ("arabic", "ar"), ("العربية", "ar"), ("bulgarian", "bg"), ("български", "bg"), ("catalan", "ca"), ("català", "ca"),
    ("czech", "cs"), ("čeština", "cs"), ("danish", "da"), ("dansk", "da"), ("greek", "el"), ("ελληνικά", "el"),
    ("estonian", "et"), ("eesti", "et"), ("persian", "fa"), ("farsi", "fa"), ("فارسی", "fa"), ("finnish", "fi"), ("suomi", "fi"),
    ("hebrew", "he"), ("עברית", "he"), ("hindi", "hi"), ("हिन्दी", "hi"), ("croatian", "hr"), ("hrvatski", "hr"),
    ("hungarian", "hu"), ("magyar", "hu"), ("indonesian", "id"), ("bahasa indonesia", "id"), ("icelandic", "is"), ("íslenska", "is"),
    ("japanese", "ja"), ("日本語", "ja"), ("korean", "ko"), ("한국어", "ko"), ("lithuanian", "lt"), ("lietuvių", "lt"),
    ("latvian", "lv"), ("latviešu", "lv"), ("malay", "ms"), ("bahasa melayu", "ms"), ("norwegian", "no"), ("norsk bokmål", "no"),
    ("polish", "pl"), ("polski", "pl"), ("romanian", "ro"), ("română", "ro"), ("russian", "ru"), ("русский", "ru"),
    ("slovak", "sk"), ("slovenčina", "sk"), ("slovenian", "sl"), ("slovenščina", "sl"), ("serbian", "sr"), ("српски", "sr"),
    ("swedish", "sv"), ("svenska", "sv"), ("thai", "th"), ("ไทย", "th"), ("turkish", "tr"), ("türkçe", "tr"),
    ("ukrainian", "uk"), ("українська", "uk"), ("vietnamese", "vi"), ("tiếng việt", "vi"), ("chinese", "zh-CN"), ("中文", "zh-CN"),
    ("flemish", "nl"), ("vlaams", "nl"), ("brazilian", "pt-BR"), ("brazilian portuguese", "pt-BR"), ("engels", "en"),
    ("duits", "de"), ("frans", "fr"), ("spaans", "es"), ("italiaans", "it"), ("portugees", "pt"), ("pools", "pl"),
];

/// The English name of a two-letter code, for the one place this port has to read a language back out of libVLC's own
/// track description ("Track 1 - [French]"): the first English name LANG_NAMES gives that code.
pub fn lang_name(code: &str) -> Option<&'static str> {
    let two: String = code.chars().take(2).collect();
    LANG_NAMES.iter().find(|(name, c)| *c == two && name.is_ascii()).map(|(name, _)| *name)
}

/// Subtitles.cpp:170 langCodes(): "English, Nederlands, ger" → ["en", "nl", "de"].
pub fn lang_codes(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for raw in text.split(|c| c == ',' || c == ';' || c == '/') {
        let w = raw.trim().to_lowercase();
        if w.is_empty() {
            continue;
        }
        let mut code = String::new();
        let b = w.as_bytes();
        let is_alpha = |s: &str| !s.is_empty() && s.bytes().all(|c| c.is_ascii_lowercase());
        if (b.len() == 2 && is_alpha(&w)) || (b.len() == 5 && b[2] == b'-' && is_alpha(&w[..2]) && is_alpha(&w[3..])) {
            code = if b.len() > 2 { format!("{}-{}", &w[..2], w[3..].to_uppercase()) } else { w.clone() };
        } else if let Some((_, c)) = ISO3.iter().find(|(k, _)| *k == w) {
            code = (*c).to_string();
        } else if let Some((_, c)) = LANG_NAMES.iter().find(|(k, _)| *k == w) {
            code = (*c).to_string();
        }
        let _ = SUB_LANGS;
        if !code.is_empty() && !out.contains(&code) {
            out.push(code);
        }
    }
    out
}

/// subtitles.cpp readLyrics(): a .lrc file's text, up to 1 MB, or nothing. (The reference decodes with its own
/// encoding guess; here the text is read as UTF-8, then as Latin-1 when that fails, so a file in either opens.)
pub fn read_lrc(path: &Path) -> Option<String> {
    let is_lrc = path.extension().map(|e| e.eq_ignore_ascii_case("lrc")).unwrap_or(false);
    if !is_lrc {
        return None;
    }
    let meta = std::fs::metadata(path).ok()?;
    if meta.len() > (1 << 20) {
        return None;
    }
    let raw = std::fs::read(path).ok()?;
    Some(match String::from_utf8(raw.clone()) {
        Ok(t) => t,
        Err(_) => raw.iter().map(|b| *b as char).collect(),
    })
}

/// the .lrc file next to the file, if there is one (Subtitles.qml: `subs.siblings(src)` filtered to `.lrc`)
pub fn sibling_lrc(src: &Path) -> Option<PathBuf> {
    siblings(src).into_iter().find(|p| p.extension().map(|e| e.eq_ignore_ascii_case("lrc")).unwrap_or(false))
}

/// Subtitles.qml parseLRC(): "[mm:ss.xx] text" lines; a line may carry several time tags; [offset:±ms] shifts
/// everything; <mm:ss.xx> word tags are dropped. Synced when any line carried a time, otherwise plain lines.
pub fn parse_lrc(text: &str) -> (bool, Vec<(Option<f64>, String)>) {
    let mut offset = 0.0f64;
    let mut timed: Vec<(Option<f64>, String)> = Vec::new();
    let mut plain: Vec<(Option<f64>, String)> = Vec::new();
    for raw in text.replace('\r', "").split('\n') {
        let low = raw.trim_start().to_lowercase();
        if low.starts_with("[offset:") {
            if let Some(end) = low.find(']') {
                let v = low["[offset:".len()..end].trim().replace(' ', "");
                if let Ok(ms) = v.parse::<f64>() {
                    offset = ms / 1000.0;
                    continue;
                }
            }
        }
        // every [mm:ss] or [mm:ss.xx] tag on the line
        let mut times: Vec<f64> = Vec::new();
        let bytes: Vec<char> = raw.chars().collect();
        let mut i = 0;
        while i < bytes.len() {
            if bytes[i] == '[' {
                if let Some(close) = bytes[i..].iter().position(|c| *c == ']') {
                    let inner: String = bytes[i + 1..i + close].iter().collect();
                    if let Some((m, s)) = inner.split_once(':') {
                        if m.chars().all(|c| c.is_ascii_digit()) && !m.is_empty() && s.chars().all(|c| c.is_ascii_digit() || c == '.' || c == ':') {
                            let sec = s.replace(':', ".");
                            if let Ok(sec) = sec.parse::<f64>() {
                                if let Ok(min) = m.parse::<f64>() {
                                    times.push((min * 60.0 + sec - offset).max(0.0));
                                }
                            }
                        }
                    }
                    i += close + 1;
                    continue;
                }
            }
            i += 1;
        }
        // the body: the tags and any <mm:ss.xx> word tags taken out
        let mut body = String::new();
        let mut skip_angle = false;
        for c in raw.chars() {
            match c {
                '[' => skip_angle = true,
                ']' => skip_angle = false,
                '<' => {
                    // a word tag looks like <mm:ss.xx>; anything else stays
                    continue;
                }
                '>' => continue,
                _ => {
                    if !skip_angle {
                        body.push(c);
                    }
                }
            }
        }
        let body = body.trim().to_string();
        if !times.is_empty() {
            for t in times {
                timed.push((Some(t), body.clone()));
            }
        } else if !body.is_empty() {
            plain.push((None, body));
        }
    }
    if !timed.is_empty() {
        timed.sort_by(|a, b| a.0.unwrap_or(0.0).partial_cmp(&b.0.unwrap_or(0.0)).unwrap_or(std::cmp::Ordering::Equal));
        (true, timed)
    } else {
        (false, plain)
    }
}

/// Subtitles.qml lineAt(): the index of the line that is sung at `at` seconds, or -1 before the first one
pub fn lyric_index(lines: &[(Option<f64>, String)], at: f64) -> i32 {
    let mut idx: i32 = -1;
    for (i, (t, _)) in lines.iter().enumerate() {
        match t {
            Some(t) if *t <= at => idx = i as i32,
            _ => {}
        }
    }
    idx
}


/// subtitles.cpp:123-135: the character set the file is read with. "auto" and "" leave it to the reader's own
/// detection (UTF-8 when the file is, else the system's), "utf8" and "latin1" are named, and a number is a Windows
/// code page - the same eleven choices the reference's Select offers.
pub fn charset_name(encoding: &str) -> Option<&'static str> {
    Some(match encoding {
        "utf8" => "UTF-8",
        "latin1" => "ISO-8859-1",
        "1250" => "windows-1250",
        "1251" => "windows-1251",
        "1252" => "windows-1252",
        "1253" => "windows-1253",
        "1254" => "windows-1254",
        "1255" => "windows-1255",
        "1256" => "windows-1256",
        "1257" => "windows-1257",
        "1258" => "windows-1258",
        _ => return None,
    })
}
