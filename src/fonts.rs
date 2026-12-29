// FontSelect.qml: "your own fonts, a few defaults, then every font installed on this computer". The reference asks
// QFontDatabase::families() (subtitles.cpp:357); this port reads the same families out of the font files themselves -
// the name table of every .ttf/.otf/.ttc in the system's font folders - because it has no font database of its own.
use std::path::PathBuf;
use std::sync::{OnceLock, RwLock};

/// The families found so far. Filled by `start()` on its own thread: the first launch of a machine reads every font
/// file on it, and that must not hold up the first picture (0.8.98).
static FAMILIES: OnceLock<RwLock<Vec<(String, PathBuf)>>> = OnceLock::new();

fn list() -> &'static RwLock<Vec<(String, PathBuf)>> {
    FAMILIES.get_or_init(|| RwLock::new(Vec::new()))
}

/// FontSelect.qml:7 `defaults` - the reference's own list, in its order
pub const DEFAULTS: [&str; 9] = ["Segoe UI", "Inter", "Arial", "Verdana", "Tahoma", "Georgia", "Trebuchet MS", "Consolas", "Comic Sans MS"];

fn font_dirs() -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = Vec::new();
    #[cfg(windows)]
    {
        out.push(PathBuf::from("C:\\Windows\\Fonts"));
        if let Ok(p) = std::env::var("LOCALAPPDATA") {
            out.push(PathBuf::from(p).join("Microsoft\\Windows\\Fonts"));
        }
    }
    #[cfg(target_os = "macos")]
    {
        out.push(PathBuf::from("/System/Library/Fonts"));
        out.push(PathBuf::from("/Library/Fonts"));
        if let Some(h) = std::env::var_os("HOME") {
            out.push(PathBuf::from(h).join("Library/Fonts"));
        }
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        for p in ["/usr/share/fonts", "/usr/local/share/fonts", "/usr/share/X11/fonts", "/usr/local/lib/X11/fonts"] {
            out.push(PathBuf::from(p));
        }
        if let Some(h) = std::env::var_os("HOME") {
            out.push(PathBuf::from(&h).join(".fonts"));
            out.push(PathBuf::from(&h).join(".local/share/fonts"));
        }
    }
    out
}

fn walk(dir: &std::path::Path, out: &mut Vec<PathBuf>, depth: u32) {
    if depth > 4 {
        return;
    }
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for entry in rd.flatten() {
        let path = entry.path();
        if path.is_dir() {
            walk(&path, out, depth + 1);
        } else {
            let ext = path.extension().and_then(|e| e.to_str()).map(|e| e.to_ascii_lowercase());
            if matches!(ext.as_deref(), Some("ttf") | Some("otf") | Some("ttc")) {
                out.push(path);
            }
        }
    }
}

fn be16(b: &[u8], at: usize) -> u16 {
    if at + 2 > b.len() { return 0; }
    u16::from_be_bytes([b[at], b[at + 1]])
}

fn be32(b: &[u8], at: usize) -> u32 {
    if at + 4 > b.len() { return 0; }
    u32::from_be_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]])
}

/// The family name in a font file: the `name` table's Windows/English records, nameID 16 (typographic family) over
/// nameID 1 (family). A collection (.ttc) is read at its first face.
fn family_of(bytes: &[u8]) -> Option<String> {
    if bytes.len() < 16 {
        return None;
    }
    let off = if &bytes[0..4] == b"ttcf" { be32(bytes, 12) as usize } else { 0 };
    let num = be16(bytes, off + 4) as usize;
    for i in 0..num.min(512) {
        let rec = off + 12 + i * 16;
        if rec + 16 > bytes.len() {
            break;
        }
        if &bytes[rec..rec + 4] != b"name" {
            continue;
        }
        let table = be32(bytes, rec + 8) as usize;
        let count = be16(bytes, table + 2) as usize;
        let strings = table + be16(bytes, table + 4) as usize;
        let mut best: Option<(u16, String)> = None;
        for j in 0..count.min(4096) {
            let r = table + 6 + j * 12;
            if r + 12 > bytes.len() {
                break;
            }
            let platform = be16(bytes, r);
            let lang = be16(bytes, r + 4);
            let nameid = be16(bytes, r + 6);
            if nameid != 1 && nameid != 16 {
                continue;
            }
            // Windows, English (United States): UTF-16BE
            if platform != 3 || lang != 0x409 {
                continue;
            }
            let len = be16(bytes, r + 8) as usize;
            let soff = be16(bytes, r + 10) as usize;
            let s = strings + soff;
            if s + len > bytes.len() || len < 2 {
                continue;
            }
            let units: Vec<u16> = bytes[s..s + len].chunks_exact(2).map(|c| u16::from_be_bytes([c[0], c[1]])).collect();
            let text = String::from_utf16_lossy(&units).trim().to_string();
            if text.is_empty() {
                continue;
            }
            let score = if nameid == 16 { 2 } else { 1 };
            if best.as_ref().map(|(s, _)| *s < score).unwrap_or(true) {
                best = Some((score, text));
            }
        }
        return best.map(|(_, t)| t);
    }
    None
}

/// Every family found so far, each with the first file that carries it. Empty until the scan below has finished.
pub fn families() -> Vec<(String, PathBuf)> {
    list().read().map(|l| l.clone()).unwrap_or_default()
}

/// The scan: on its own thread, so the window and the first picture never wait for it. The result is written to the
/// data folder and read back next time, keyed by the size and time of every font file, so it is only rebuilt when the
/// machine's fonts change.
pub fn start() {
    std::thread::spawn(|| {
        let began = std::time::Instant::now();
        let mut files: Vec<PathBuf> = Vec::new();
        for d in font_dirs() {
            walk(&d, &mut files, 0);
        }
        // the key: every file's path, size and time. Stat only, no reading.
        let mut key: u64 = 0xcbf2_9ce4_8422_2325;
        let mut stamps: Vec<(String, u64, u64)> = Vec::with_capacity(files.len());
        for f in &files {
            let meta = std::fs::metadata(f).ok();
            let size = meta.as_ref().map(|m| m.len()).unwrap_or(0);
            let mtime = meta
                .as_ref()
                .and_then(|m| m.modified().ok())
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .map(|d| d.as_secs())
                .unwrap_or(0);
            stamps.push((f.to_string_lossy().to_string(), size, mtime));
        }
        stamps.sort();
        for (p, size, mtime) in &stamps {
            for b in p.as_bytes().iter().chain(size.to_le_bytes().iter()).chain(mtime.to_le_bytes().iter()) {
                key ^= *b as u64;
                key = key.wrapping_mul(0x1000_0000_01b3);
            }
        }
        let cache = crate::settings::data_dir().join("fonts-cache.tsv");
        let mut how = "scan";
        if let Ok(text) = std::fs::read_to_string(&cache) {
            let mut lines = text.lines();
            if lines.next().map(|l| l.trim() == key.to_string()).unwrap_or(false) {
                let found: Vec<(String, PathBuf)> = lines
                    .filter_map(|l| l.split_once('\t').map(|(n, p)| (n.to_string(), PathBuf::from(p))))
                    .collect();
                if !found.is_empty() {
                    if let Ok(mut l) = list().write() {
                        *l = found;
                    }
                    how = "cache";
                }
            }
        }
        if how == "scan" {
            let mut out: Vec<(String, PathBuf)> = Vec::new();
            for f in &files {
                let Ok(bytes) = std::fs::read(f) else { continue };
                let Some(name) = family_of(&bytes) else { continue };
                if !out.iter().any(|(n, _)| *n == name) {
                    out.push((name, f.clone()));
                }
            }
            out.sort_by(|a, b| a.0.to_lowercase().cmp(&b.0.to_lowercase()));
            let mut text = format!("{key}\n");
            for (n, p) in &out {
                text.push_str(&format!("{}\t{}\n", n, p.display()));
            }
            let dir = crate::settings::data_dir();
            let _ = std::fs::create_dir_all(&dir);
            let _ = std::fs::write(&cache, text);
            if let Ok(mut l) = list().write() {
                *l = out;
            }
        }
        let n = list().read().map(|l| l.len()).unwrap_or(0);
        crate::log::line(&format!("fonts: {n} families in {} ms ({how}, {} files)", began.elapsed().as_millis(), files.len()));
    });
}

/// SubtitlesPage.qml:113-140: the fonts you added yourself. Each file is copied into the app's own data folder, so
/// the original can be deleted ("They are copied into the app, so you can delete the originals."), and the setting
/// holds one entry per font as `name<TAB>path` - the reference's `{ name, file }` in `customFonts`.
static CUSTOM: OnceLock<RwLock<Vec<(String, String)>>> = OnceLock::new();

fn custom_list() -> &'static RwLock<Vec<(String, String)>> {
    CUSTOM.get_or_init(|| {
        let raw = crate::settings::Settings::load().get_str_list("customFonts");
        let mut out: Vec<(String, String)> = Vec::new();
        for e in raw {
            if let Some((n, p)) = e.split_once('\t') {
                if !n.is_empty() && !p.is_empty() {
                    out.push((n.to_string(), p.to_string()));
                }
            }
        }
        RwLock::new(out)
    })
}

/// The fonts added from a file, in the order they were added (the reference lists them first, FontSelect.qml:9-15).
pub fn custom() -> Vec<(String, String)> {
    custom_list().read().map(|l| l.clone()).unwrap_or_default()
}

/// Keeps the cache in step with the setting the settings window writes. The caller writes `customFonts` too: it owns
/// the settings file.
pub fn set_custom(list: &[(String, String)]) {
    if let Ok(mut l) = custom_list().write() {
        *l = list.to_vec();
    }
}

/// subtitles.cpp's `addFonts`: copy each file into the app's data folder and read the family out of its own name
/// table. A file that is not a font, or cannot be copied, is left out of what comes back - the caller shows the
/// reference's "Not a valid font file: %1" for it.
pub fn add_files(paths: &[PathBuf]) -> Vec<(String, String)> {
    let dir = crate::settings::data_dir().join("fonts");
    let mut out: Vec<(String, String)> = Vec::new();
    for p in paths {
        let Ok(bytes) = std::fs::read(p) else { continue };
        let Some(name) = family_of(&bytes) else { continue };
        if std::fs::create_dir_all(&dir).is_err() {
            continue;
        }
        let Some(file_name) = p.file_name() else { continue };
        let dest = dir.join(file_name);
        if std::fs::copy(p, &dest).is_err() {
            continue;
        }
        out.push((name, dest.to_string_lossy().into_owned()));
    }
    out
}

/// The list without the font called `name`, and its copy deleted from the app's folder (the trash button on the
/// reference's row, SubtitlesPage.qml:127-129).
pub fn remove(name: &str) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = Vec::new();
    for (n, f) in custom() {
        if n.eq_ignore_ascii_case(name) {
            let _ = std::fs::remove_file(&f);
        } else {
            out.push((n, f));
        }
    }
    out
}

/// The file of a family, for drawing the subtitles in it: the fonts added from a file first, then the computer's own.
pub fn file_for(name: &str) -> Option<PathBuf> {
    if let Some((_, f)) = custom().into_iter().find(|(n, _)| n.eq_ignore_ascii_case(name)) {
        return Some(PathBuf::from(f));
    }
    list().read().ok()?.iter().find(|(n, _)| n.eq_ignore_ascii_case(name)).map(|(_, p)| p.clone())
}

/// FontSelect.qml:9-15: the reference's options - the fonts you added, the extension fonts, its own defaults, every
/// family on the computer, and the value in use - each once, in that order.
pub fn options(current: &str) -> Vec<(String, String)> {
    let mut seen: Vec<String> = Vec::new();
    let mut out: Vec<(String, String)> = Vec::new();
    let add = |name: &str, out: &mut Vec<(String, String)>, seen: &mut Vec<String>| {
        if !name.is_empty() && !seen.iter().any(|s| s.eq_ignore_ascii_case(name)) {
            seen.push(name.to_string());
            out.push((name.to_string(), name.to_string()));
        }
    };
    // FontSelect.qml:9-15: the fonts you added come before its own defaults
    for (name, _) in custom() {
        add(&name, &mut out, &mut seen);
    }
    for d in DEFAULTS {
        add(d, &mut out, &mut seen);
    }
    for (name, _) in families() {
        add(&name, &mut out, &mut seen);
    }
    add(current, &mut out, &mut seen);
    out
}
