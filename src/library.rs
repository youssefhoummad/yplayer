// library.cpp - what the library knows: the folders it watches and the items in them.
//
// The reference reads Settings → media folders, expands each one down six levels (library.cpp:333-356) into one
// flat list of files, and the folder rows you see are worked out from that list when a view is drawn
// (Lib.js:98-120 browse()). Nothing here keeps a folder as an item of its own: the folder rows a view shows are
// made on the spot, from the paths of the files that are under them.
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Video,
    Audio,
    Folder, // only ever made by browse(): a folder row of the current view
}

#[derive(Clone)]
pub struct Item {
    pub name: String,
    pub path: PathBuf,
    pub kind: Kind,
    pub size: u64,
    /// library.cpp addOne(): when it came into the library (the batch's time), the "date added" the list sorts on
    pub added: i64,
    /// what the file's own tags say (probe.rs): None when it has none or they are not read yet
    pub title: Option<String>,
    pub artist: Option<String>,
    pub album: Option<String>,
    /// added by hand (dropped or picked) rather than found by a scan: library.cpp "manual"
    pub manual: bool,
    /// a folder row only: how many items are under it (Lib.js browse: f.items.length)
    pub count: usize,
    /// the picture on the card (library.cpp info["thumb"]), empty until ffmpeg has made one
    pub thumb: Option<String>,
}

impl Item {
    /// What the list's Title column shows: the file's name (ListRow.qml: it.name)
    pub fn display_title(&self) -> &str {
        &self.name
    }

    /// What the Artist / album column shows: "artist - album", whichever of the two exists
    pub fn artist_album(&self) -> String {
        match (self.artist.as_deref(), self.album.as_deref()) {
            (Some(a), Some(b)) => format!("{a} - {b}"),
            (Some(a), None) => a.to_string(),
            (None, Some(b)) => b.to_string(),
            (None, None) => String::new(),
        }
    }
}

/// Lib.js sortItems: the columns the list header sorts on
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum SortKey {
    Name,
    Album,
    Duration,
    Added,
}

/// What one page of Videos or Music holds (Lib.js browse): the folders under it, the files in it, and the
/// watched folders the library was built from.
pub struct Browse {
    pub folders: Vec<Item>,
    pub files: Vec<Item>,
    pub dir: Option<PathBuf>,
    pub roots: Vec<PathBuf>,
}

pub struct Library {
    pub folders: Vec<PathBuf>,
    pub items: Vec<Item>,
    pub sorted_desc: bool,
    pub sort_key: SortKey,
    pub durations: std::collections::HashMap<PathBuf, i64>,
    /// the folder the view is showing (Lib.js c.dir[view]); None: the watched folders themselves
    pub dir: Option<PathBuf>,
    /// library.cpp m_recent: what was played, newest first (the Recent view)
    pub recent: Vec<PathBuf>,
    /// the file that is playing (library.cpp m_playing): a scan never drops it
    pub playing: Option<PathBuf>,
    /// library.cpp m_positions: { src: seconds }, kept in library.json
    pub positions: std::collections::HashMap<String, f64>,
    /// library.cpp m_bookmarks (#120): { src: [{ t: seconds, name }] }, kept in library.json
    pub bookmarks: std::collections::HashMap<String, Vec<(f64, String)>>,
    /// library.cpp:60-61 g_cleanNames: "Clean up titles" (Settings → Interface), on by default
    pub clean_names: bool,
    /// library.cpp m_watched: the files that were played to their end
    pub watched: std::collections::HashSet<String>,
    /// what ffmpeg said about each file, by path: {"key": "v3:size:mtime", "info": {...}} as probe-cache.json
    pub probe_cache: std::collections::HashMap<String, (String, crate::probe::Info)>,
    /// library.cpp m_playlists: the user's playlists, in library.json as [{name, srcs, cover}]
    pub playlists: Vec<Playlist>,
    /// library.cpp m_names: the name shown for a source instead of its file name (a station's own name)
    pub names: std::collections::HashMap<String, String>,
}

/// library.cpp's playlist entry: a name, the sources in it, and a cover
#[derive(Clone, Default)]
pub struct Playlist {
    pub name: String,
    pub srcs: Vec<String>,
    pub cover: String,
}

// library.cpp:31 MEDIA_EXT, :32 AUDIO_RE, NOT_MEDIA and SUB_RE, the same lists in the same order
/// library.cpp PLAYLIST_RE: `\.(m3u8?|xspf|pls)$`, case-insensitive
pub fn is_playlist(path: &Path) -> bool {
    let e = ext_of(path);
    e == "m3u" || e == "m3u8" || e == "xspf" || e == "pls"
}

/// library.cpp isRemote(): a scheme:// prefix
pub fn is_remote(s: &str) -> bool {
    match s.find("://") {
        Some(i) if i > 0 => {
            let sch = &s[..i];
            sch.chars().next().map(|c| c.is_ascii_alphabetic()).unwrap_or(false)
                && sch.chars().all(|c| c.is_ascii_alphanumeric() || c == '+' || c == '.' || c == '-')
        }
        _ => false,
    }
}

/// library.cpp readPlaylist()'s result
pub struct PlaylistFile {
    pub name: String,
    pub srcs: Vec<String>,
    /// a .m3u8 with #EXT-X-... tags: an HLS stream, not a list
    pub hls: bool,
}

fn xml_unescape(s: &str) -> String {
    s.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&apos;", "'").replace("&amp;", "&")
}

/// Every `<tag>...</tag>` (case-insensitive) in `text`, the contents trimmed.
fn tags(text: &str, tag: &str) -> Vec<String> {
    // ASCII lowercasing, not Unicode: a text with İ (or any character whose lowercase is longer) made the
    // offsets in `low` stop matching `text`, and the slice below panicked on a character boundary
    // (her finding, 2026-12-23)
    let low = text.to_ascii_lowercase();
    let open = format!("<{}>", tag);
    let close = format!("</{}>", tag);
    let mut out = Vec::new();
    let mut at = 0;
    while let Some(a) = low[at..].find(&open) {
        let start = at + a + open.len();
        let Some(b) = low[start..].find(&close) else { break };
        out.push(text[start..start + b].trim().to_string());
        at = start + b + close.len();
    }
    out
}

/// library.cpp:360 readPlaylist(): .m3u/.m3u8 (one entry per line), .pls (FileN=...) and .xspf
/// (<location>...</location>); relative entries against the playlist's folder, missing local files skipped. A .m3u8
/// with #EXT-X-... tags is an HLS stream. None when the file is too big or cannot be read.
pub fn read_playlist(file: &Path) -> Option<PlaylistFile> {
    let meta = std::fs::metadata(file).ok()?;
    if meta.len() > (5 << 20) {
        return None;
    }
    let raw = std::fs::read(file).ok()?;
    let mut text = String::from_utf8_lossy(&raw).to_string();
    if text.starts_with('\u{feff}') {
        text.remove(0);
    }
    // #106: an old .m3u in Latin-1 / Windows-1252
    if text.contains('\u{fffd}') {
        text = raw.iter().map(|b| *b as char).collect();
    }
    let ext = ext_of(file);
    if ext.starts_with("m3u") && ["#EXT-X-TARGETDURATION", "#EXT-X-STREAM-INF", "#EXT-X-MEDIA-SEQUENCE"].iter().any(|t| text.contains(t)) {
        return Some(PlaylistFile { name: String::new(), srcs: Vec::new(), hls: true });
    }
    let mut entries: Vec<String> = Vec::new();
    let mut name = String::new();
    if ext == "xspf" {
        // <playlist ...><title>...</title> ... <trackList (ASCII lowercasing keeps the offsets usable, see tags())
        let low = text.to_ascii_lowercase();
        if let (Some(p), Some(t), Some(tl)) = (low.find("<playlist"), low.find("<title>"), low.find("<tracklist")) {
            if p < t && t < tl {
                if let Some(end) = low[t..].find("</title>") {
                    name = xml_unescape(&text[t + 7..t + end]).trim().to_string();
                }
            }
        }
        entries = tags(&text, "location").into_iter().map(|e| xml_unescape(&e)).collect();
    } else if ext == "pls" {
        for line in text.lines() {
            let l = line.trim();
            if !l.to_lowercase().starts_with("file") {
                continue;
            }
            let rest = &l[4..];
            let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
            if digits.is_empty() {
                continue;
            }
            let after = &rest[digits.len()..];
            if let Some(v) = after.trim_start().strip_prefix('=') {
                entries.push(v.trim().to_string());
            }
        }
    } else {
        for line in text.split('\n') {
            let l = line.trim_end_matches('\r').trim();
            if let Some(rest) = l.strip_prefix("#PLAYLIST:") {
                name = rest.trim().to_string();
            } else if !l.is_empty() && !l.starts_with('#') {
                entries.push(l.to_string());
            }
        }
    }
    let dir = file.parent().map(|p| p.to_path_buf()).unwrap_or_default();
    let mut srcs: Vec<String> = Vec::new();
    for e in entries {
        if e.to_lowercase().starts_with("file:") {
            // QUrl(p).toLocalFile()
            let mut p = e[5..].to_string();
            while p.starts_with("//") {
                p.remove(0);
                p.remove(0);
            }
            for x in Library::expand(&[PathBuf::from(p)], 0) {
                let t = pstr(&x);
                if is_media(&x) && !srcs.contains(&t) {
                    srcs.push(t);
                }
            }
        } else if is_remote(&e) {
            if !srcs.contains(&e) {
                srcs.push(e.clone());
            }
        } else {
            let p = dir.join(e.replace('\\', "/"));
            if p.exists() {
                for x in Library::expand(&[p], 0) {
                    let t = pstr(&x);
                    if is_media(&x) && !srcs.contains(&t) {
                        srcs.push(t);
                    }
                }
            }
        }
    }
    let name = if name.is_empty() { file.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default() } else { name };
    Some(PlaylistFile { name, srcs, hls: false })
}

const MEDIA_EXT: [&str; 67] = [
    "mp4", "m4v", "mkv", "webm", "mov", "qt", "avi", "wmv", "asf", "flv", "f4v", "mpg", "mpeg", "m2v", "m2p", "ts", "m2ts", "mts", "tod",
    "mod", "3gp", "3g2", "ogv", "ogm", "vob", "divx", "xvid", "mxf", "nut", "rm", "rmvb", "dv", "amv", "y4m", "ivf", "evo", "wtv", "tgv",
    "bik", "bk2", "smk", "roq", "vqa", "thp", "mve", "xmv", "iso", "mp3", "mp2", "mpa", "m4a", "m4b", "aac", "flac", "wav", "w64", "ogg",
    "oga", "opus", "spx", "wma", "ac3", "dts", "mka", "ape", "aiff", "wv",
];
const AUDIO_EXT: [&str; 35] = [
    "mp3", "mp2", "mpa", "m4a", "m4b", "aac", "flac", "wav", "w64", "ogg", "oga", "opus", "spx", "wma", "ac3", "dts", "mka", "ape", "aiff",
    "aif", "wv", "tta", "mpc", "tak", "shn", "amr", "au", "snd", "caf", "dsf", "dff", "ra", "voc", "mid", "midi",
];
const SUBTITLE_EXT: [&str; 6] = ["srt", "vtt", "ass", "ssa", "sub", "lrc"];

pub fn ext_of(path: &Path) -> String {
    path.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase()
}

/// library.cpp:30 NOT_MEDIA: TypeScript's leftovers are not media, whatever they are called
fn not_media(path: &Path) -> bool {
    let s = path.to_string_lossy().to_lowercase();
    if s.contains("/node_modules/") || s.contains("\\node_modules\\") {
        return true;
    }
    for ext in [".spec.ts", ".test.ts", ".config.ts", ".module.ts", ".service.ts", ".component.ts", ".type.ts", ".types.ts"] {
        if s.ends_with(ext) {
            return true;
        }
    }
    s.ends_with(".d.ts") || s.ends_with(".d.mts") || s.ends_with(".d.cts")
}

pub fn is_subtitle(path: &Path) -> bool {
    SUBTITLE_EXT.contains(&ext_of(path).as_str())
}

pub fn is_media(path: &Path) -> bool {
    MEDIA_EXT.contains(&ext_of(path).as_str())
}

pub fn is_audio(path: &Path) -> bool {
    AUDIO_EXT.contains(&ext_of(path).as_str())
}

// ---------- the path helpers of Lib.js:1-9 ----------
pub fn pstr(p: &Path) -> String {
    p.to_string_lossy().to_string()
}

fn norm(p: &str) -> String {
    p.trim_end_matches(['\\', '/']).to_string()
}

fn sep_of(p: &str) -> char {
    if p.contains('\\') {
        '\\'
    } else {
        '/'
    }
}

/// Lib.js under(): is p inside dir (and not dir itself)
pub fn under(p: &str, dir: &str) -> bool {
    let a = p.to_lowercase();
    let b = norm(dir).to_lowercase();
    a.starts_with(&format!("{b}\\")) || a.starts_with(&format!("{b}/"))
}

fn same_dir(a: &str, b: &str) -> bool {
    norm(a).to_lowercase() == norm(b).to_lowercase()
}

fn base_name(s: &str) -> String {
    norm(s).rsplit(['\\', '/']).next().unwrap_or(s).to_string()
}

/// library.cpp:60 `g_cleanNames`: the flag the scan reads while it builds names (set_clean_names keeps it in step)
static CLEAN_ON: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);

/// library.cpp:90-94 itemName(): the name the library shows. A DVD's own IFO takes the disc's folder name; a local
/// file that is not named "dvd…" is cleaned (src/clean.rs) while "Clean up titles" is on; a link keeps its name.
/// library.cpp:591 `edge`: what a name is not allowed to start or end with once a piece has been taken out of it, and
/// the whitespace runs the replacement leaves behind are collapsed the way QString::simplified does.
fn tidy_name(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut space = false;
    for c in s.chars() {
        if c.is_whitespace() {
            if !space && !out.is_empty() {
                out.push(' ');
            }
            space = true;
        } else {
            out.push(c);
            space = false;
        }
    }
    let edge = [' ', '-', '_', '.', ',', ':', ';', '|', '\u{00B7}', '\u{2013}', '\u{2014}'];
    out.trim_matches(|c| edge.contains(&c)).to_string()
}

pub fn item_name(src: &str, clean: bool) -> String {
    let low = src.to_lowercase();
    if low.ends_with("video_ts/video_ts.ifo") || low.ends_with("video_ts\\video_ts.ifo") {
        let parts: Vec<&str> = src.split(['\\', '/']).collect();
        return if parts.len() >= 3 { parts[parts.len() - 3].to_string() } else { "DVD".to_string() };
    }
    let base = base_name(src);
    if clean && !is_remote(src) && !low.starts_with("dvd") {
        crate::clean::clean_title(&base)
    } else {
        base
    }
}

/// Lib.js natCompare / keyCompare: names with numbers in their order (ep2 before ep11)
pub fn nat_cmp(a: &str, b: &str) -> std::cmp::Ordering {
    use std::cmp::Ordering;
    let cut = |s: &str| -> Vec<String> {
        let mut out = Vec::new();
        let mut cur = String::new();
        let mut digit = None;
        for c in s.chars() {
            let d = c.is_ascii_digit();
            match digit {
                Some(prev) if prev == d => cur.push(c),
                Some(_) => {
                    out.push(std::mem::take(&mut cur));
                    cur.push(c);
                    digit = Some(d);
                }
                None => {
                    cur.push(c);
                    digit = Some(d);
                }
            }
        }
        if !cur.is_empty() {
            out.push(cur);
        }
        out
    };
    let x = cut(a);
    let y = cut(b);
    let n = x.len().min(y.len());
    for i in 0..n {
        let (p, q) = (&x[i], &y[i]);
        let pd = p.chars().next().map(|c| c.is_ascii_digit()).unwrap_or(false);
        let qd = q.chars().next().map(|c| c.is_ascii_digit()).unwrap_or(false);
        let ord = if pd && qd {
            let pn: u128 = p.parse().unwrap_or(0);
            let qn: u128 = q.parse().unwrap_or(0);
            pn.cmp(&qn).then_with(|| p.len().cmp(&q.len())) // 2 < 11; 02 after 2
        } else {
            p.to_lowercase().cmp(&q.to_lowercase())
        };
        if ord != Ordering::Equal {
            return ord;
        }
    }
    // capitals only decide between equal names
    x.len().cmp(&y.len()).then_with(|| a.cmp(b))
}

impl Library {
    pub fn new() -> Self {
        Self {
            folders: Vec::new(),
            items: Vec::new(),
            sorted_desc: false,
            sort_key: SortKey::Name,
            durations: std::collections::HashMap::new(),
            dir: None,
            recent: Vec::new(),
            playing: None,
            positions: std::collections::HashMap::new(),
            bookmarks: std::collections::HashMap::new(),
            clean_names: true,
            watched: std::collections::HashSet::new(),
            probe_cache: std::collections::HashMap::new(),
            playlists: Vec::new(),
            names: std::collections::HashMap::new(),
        }
    }

    /// The sort column as the browser names it ("name", "album", "duration", "added")
    pub fn sort_key_name(&self) -> &'static str {
        match self.sort_key {
            SortKey::Name => "name",
            SortKey::Album => "album",
            SortKey::Duration => "duration",
            SortKey::Added => "added",
        }
    }

    /// library.cpp:95-100 setCleanNames(): the setting changes, so every item's name is read again - a name the user
    /// set himself stays (m_names)
    pub fn set_clean_names(&mut self, on: bool) {
        if on == self.clean_names {
            return;
        }
        self.clean_names = on;
        CLEAN_ON.store(on, std::sync::atomic::Ordering::Relaxed);
        for item in self.items.iter_mut() {
            let src = item.path.to_string_lossy().to_string();
            item.name = self.names.get(&src).cloned().unwrap_or_else(|| item_name(&src, on));
        }
    }

    pub fn set_sort_key(&mut self, name: &str) {
        self.sort_key = match name {
            "album" => SortKey::Album,
            "duration" => SortKey::Duration,
            "added" => SortKey::Added,
            _ => SortKey::Name,
        };
    }

    /// The folders to watch: Settings → media folders, plus YPLAYER_FOLDER (the reference's VLCR_FOLDER, for tests).
    pub fn set_folders(&mut self, from_settings: Vec<PathBuf>) {
        self.folders = from_settings;
        if let Ok(dir) = std::env::var("YPLAYER_FOLDER") {
            let path = PathBuf::from(dir);
            if !self.folders.contains(&path) {
                self.folders.push(path);
            }
        }
    }

    /// library.cpp:333-356 expand(): everything in a folder, down six levels, in the order the names go
    /// (numbers by their value). A folder that holds a VIDEO_TS is one DVD item instead of loose VOB files.
    pub fn expand(paths: &[PathBuf], depth: usize) -> Vec<PathBuf> {
        let mut out = Vec::new();
        for p in paths {
            let meta = match std::fs::metadata(p) {
                Ok(m) => m,
                Err(_) => continue,
            };
            if meta.is_dir() {
                let is_ts = p.file_name().map(|n| n.to_string_lossy().eq_ignore_ascii_case("VIDEO_TS")).unwrap_or(false);
                let mut ifo = None;
                for n in ["VIDEO_TS.IFO", "video_ts.ifo"] {
                    let candidate = if is_ts { p.join(n) } else { p.join("VIDEO_TS").join(n) };
                    if candidate.exists() {
                        ifo = Some(candidate);
                        break;
                    }
                }
                if let Some(ifo) = ifo {
                    out.push(ifo);
                    continue;
                }
                if depth < 6 {
                    let mut entries: Vec<PathBuf> = match std::fs::read_dir(p) {
                        Ok(e) => e.flatten().map(|e| e.path()).collect(),
                        Err(_) => continue,
                    };
                    entries.sort_by(|a, b| nat_cmp(&base_name(&pstr(a)), &base_name(&pstr(b))));
                    out.extend(Self::expand(&entries, depth + 1));
                }
            } else if meta.is_file() && !not_media(p) && (is_media(p) || depth == 0) {
                out.push(p.clone());
            }
        }
        out
    }

    /// library.cpp:449-463 scanFolders(): what is there is kept, what is new is added, what is gone is removed -
    /// the items are never thrown away and read again, and the file that is playing is never dropped.
    pub fn scan(&mut self) {
        crate::watchdog::mark(8);
        let batch = now_ms();
        let mut found: std::collections::HashSet<String> = std::collections::HashSet::new();
        let mut fresh: Vec<Item> = Vec::new();
        for folder in self.folders.clone() {
            for path in Self::expand(&[folder], 0) {
                if is_subtitle(&path) {
                    continue;
                }
                let key = pstr(&path);
                found.insert(key.clone());
                if !self.items.iter().any(|i| pstr(&i.path) == key) {
                    fresh.push(item_of(&path, false, batch));
                }
            }
        }
        self.items.extend(fresh);
        let playing = self.playing.as_ref().map(|p| pstr(p));
        self.items.retain(|i| {
            if i.manual {
                return true;
            }
            if Some(pstr(&i.path)) == playing {
                return true;
            }
            found.contains(&pstr(&i.path))
        });
        self.sort();
        crate::watchdog::done(0);
    }

    /// library.json in the app's data folder: the files added by hand, the recent list, the places and the
    /// watched marks (library.cpp:305-330)
    fn library_path() -> PathBuf {
        crate::settings::data_dir().join("library.json")
    }

    pub fn load_library(&mut self) {
        // library.cpp:295-298: on a first start, before library.json exists, the reference seeds its two example
        // playlists ("Cool Songs" and "Anime to Watch"), both empty, and writes them on the next save
        let Ok(text) = std::fs::read_to_string(Self::library_path()) else {
            self.playlists = vec![
                Playlist { name: "Cool Songs".to_string(), srcs: Vec::new(), cover: String::new() },
                Playlist { name: "Anime to Watch".to_string(), srcs: Vec::new(), cover: String::new() },
            ];
            crate::log::line(&format!("library: first start, seeded {} playlists", self.playlists.len()));
            return;
        };
        let value = match serde_json::from_str::<serde_json::Value>(&text) {
            Ok(v) => v,
            Err(_) => {
                crate::proc::keep_corrupt(&Self::library_path());
                return;
            }
        };
        if let Some(n) = value.get("names").and_then(|v| v.as_object()) {
            for (k, v) in n {
                if let Some(name) = v.as_str() {
                    self.names.insert(k.clone(), name.to_string());
                }
            }
        }
        if let Some(list) = value.get("library").and_then(|v| v.as_array()) {
            for entry in list {
                let Some(src) = entry.get("src").and_then(|v| v.as_str()) else { continue };
                let path = PathBuf::from(src);
                if self.items.iter().any(|i| i.path == path) {
                    continue;
                }
                let added = entry.get("added").and_then(|v| v.as_i64()).unwrap_or(0);
                let mut item = item_of(&path, true, added);
                if let Some(n) = self.names.get(src) {
                    item.name = n.clone();
                }
                self.items.push(item);
            }
        }
        let mut playlists_read = 0usize;
        if let Some(list) = value.get("playlists").and_then(|v| v.as_array()) {
            for entry in list {
                let name = entry.get("name").and_then(|v| v.as_str()).unwrap_or_default().to_string();
                let cover = entry.get("cover").and_then(|v| v.as_str()).unwrap_or_default().to_string();
                let srcs: Vec<String> = entry
                    .get("srcs")
                    .and_then(|v| v.as_array())
                    .map(|a| a.iter().filter_map(|v| v.as_str().map(|s| s.to_string())).collect())
                    .unwrap_or_default();
                self.playlists.push(Playlist { name, srcs, cover });
                playlists_read += 1;
            }
        }
        crate::log::line(&format!("library: {playlists_read} playlists read from library.json"));
        if let Some(list) = value.get("recent").and_then(|v| v.as_array()) {
            for entry in list {
                if let Some(src) = entry.as_str() {
                    self.recent.push(PathBuf::from(src));
                }
            }
        }
        if let Some(list) = value.get("watched").and_then(|v| v.as_array()) {
            for entry in list {
                if let Some(src) = entry.as_str() {
                    self.watched.insert(src.to_string());
                }
            }
        }
        if let Some(map) = value.get("bookmarks").and_then(|v| v.as_object()) {
            for (src, list) in map {
                if let Some(arr) = list.as_array() {
                    let marks: Vec<(f64, String)> = arr
                        .iter()
                        .filter_map(|m| {
                            let t = m.get("t").and_then(|v| v.as_f64())?;
                            let name = m.get("name").and_then(|v| v.as_str()).unwrap_or("").to_string();
                            Some((t, name))
                        })
                        .collect();
                    if !marks.is_empty() {
                        self.bookmarks.insert(src.clone(), marks);
                    }
                }
            }
        }
        if let Some(map) = value.get("positions").and_then(|v| v.as_object()) {
            for (src, secs) in map {
                if let Some(secs) = secs.as_f64() {
                    if secs > 0.0 {
                        self.positions.insert(src.clone(), secs);
                    }
                }
            }
        }
        crate::log::line(&format!(
            "library: {} items, {} recent, {} places, {} watched read from {:?}",
            self.items.len(),
            self.recent.len(),
            self.positions.len(),
            self.watched.len(),
            Self::library_path()
        ));
        self.sort();
    }

    /// library.cpp:629 createPlaylist: the sources are deduped, the playlist is appended, and a message says so
    pub fn create_playlist(&mut self, name: &str, srcs: Vec<String>, cover: &str) {
        let mut unique: Vec<String> = Vec::new();
        for s in srcs {
            if !unique.contains(&s) {
                unique.push(s);
            }
        }
        self.playlists.push(Playlist { name: name.to_string(), srcs: unique, cover: cover.to_string() });
        crate::log::line(&format!("library: playlist \"{name}\" created ({} playlists)", self.playlists.len()));
    }

    /// library.cpp:642 addToPlaylist: the sources are appended without duplicates, and the list is saved
    pub fn add_to_playlist(&mut self, i: usize, srcs: &[String]) {
        let Some(p) = self.playlists.get_mut(i) else { return };
        for s in srcs {
            if !p.srcs.contains(s) {
                p.srcs.push(s.clone());
            }
        }
        crate::log::line(&format!("library: added {} source(s) to playlist \"{}\"", srcs.len(), p.name));
    }

    /// library.cpp:647 removeFromPlaylist(): every occurrence of the source is taken out of the list
    pub fn remove_from_playlist(&mut self, i: usize, srcs: &[String]) {
        let Some(p) = self.playlists.get_mut(i) else { return };
        for s in srcs {
            p.srcs.retain(|x| x != s);
        }
        crate::log::line(&format!("library: {} source(s) removed from playlist \"{}\"", srcs.len(), p.name));
    }

    /// library.cpp:653 movePlaylistItem(): the source is taken out and put before or after the target; an empty
    /// target means the end of the list.
    pub fn move_playlist_item(&mut self, i: usize, src: &str, target: &str, after: bool) {
        let Some(p) = self.playlists.get_mut(i) else { return };
        if src == target {
            return;
        }
        let Some(at) = p.srcs.iter().position(|x| x == src) else { return };
        p.srcs.remove(at);
        let mut to = if target.is_empty() {
            p.srcs.len()
        } else {
            match p.srcs.iter().position(|x| x == target) {
                Some(t) => t + usize::from(after),
                None => p.srcs.len(),
            }
        };
        if to > p.srcs.len() {
            to = p.srcs.len();
        }
        p.srcs.insert(to, src.to_string());
        crate::log::line(&format!("library: moved a source in playlist \"{}\"", p.name));
    }

    pub fn save_library(&self) {
        let lib: Vec<serde_json::Value> = self
            .items
            .iter()
            .filter(|i| i.manual)
            .map(|i| serde_json::json!({ "src": i.path.to_string_lossy(), "added": i.added }))
            .collect();
        let recent: Vec<serde_json::Value> = self.recent.iter().take(50).map(|p| serde_json::json!(p.to_string_lossy())).collect();
        let watched: Vec<serde_json::Value> = self.watched.iter().map(|s| serde_json::json!(s)).collect();
        let mut positions = serde_json::Map::new();
        for (src, secs) in &self.positions {
            positions.insert(src.clone(), serde_json::json!(secs));
        }
        let playlists: Vec<serde_json::Value> = self
            .playlists
            .iter()
            .map(|p| serde_json::json!({ "name": p.name, "srcs": p.srcs, "cover": p.cover }))
            .collect();
        let obj = serde_json::json!({
            "library": lib,
            "playlists": playlists,
            "recent": recent,
            "watched": watched,
            "positions": serde_json::Value::Object(positions),
            "bookmarks": serde_json::Value::Object(
                self.bookmarks
                    .iter()
                    .map(|(src, list)| {
                        (
                            src.clone(),
                            serde_json::Value::Array(list.iter().map(|(t, name)| serde_json::json!({ "t": t, "name": name })).collect()),
                        )
                    })
                    .collect(),
            ),
            "names": serde_json::Value::Object(self.names.iter().map(|(k, v)| (k.clone(), serde_json::json!(v))).collect()),
        });
        let path = Self::library_path();
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        if let Err(e) = crate::proc::write_atomic(&path, &obj.to_string()) {
            crate::log::line(&format!("library: could not write {path:?}: {e}"));
        }
    }

    /// library.cpp:580 setPosition(): a place above 0 is kept, 0 takes the file out of the list
    /// library.cpp bookmarks(src) / setBookmarks(src, list) (#120)
    pub fn bookmarks_of(&self, src: &str) -> Vec<(f64, String)> {
        self.bookmarks.get(src).cloned().unwrap_or_default()
    }

    pub fn set_bookmarks(&mut self, src: &str, list: Vec<(f64, String)>) {
        if list.is_empty() {
            self.bookmarks.remove(src);
        } else {
            self.bookmarks.insert(src.to_string(), list);
        }
        self.save_library();
    }

    pub fn set_position(&mut self, src: &str, secs: f64) {
        if secs > 0.0 {
            self.positions.insert(src.to_string(), secs);
        } else {
            self.positions.remove(src);
        }
        self.save_library();
    }

    /// library.cpp:576 setWatched()
    pub fn set_watched(&mut self, srcs: &[String], on: bool) {
        for src in srcs {
            if on {
                self.watched.insert(src.clone());
            } else {
                self.watched.remove(src);
            }
        }
        self.save_library();
    }

    /// library.cpp:640 deletePlaylist(): the playlist goes, the file is written again
    pub fn delete_playlist(&mut self, i: usize) {
        if i >= self.playlists.len() {
            return;
        }
        self.playlists.remove(i);
        self.save_library();
    }

    /// library.cpp:638 renamePlaylist()
    pub fn rename_playlist(&mut self, i: usize, name: &str) {
        if let Some(p) = self.playlists.get_mut(i) {
            p.name = name.to_string();
            self.save_library();
        }
    }

    /// library.cpp:639 setPlaylistCover()
    pub fn set_playlist_cover(&mut self, i: usize, cover: &str) {
        if let Some(p) = self.playlists.get_mut(i) {
            p.cover = cover.to_string();
            self.save_library();
        }
    }

    /// library.cpp:686 readImage(): the picture itself as a `data:<type>;base64,…` URI, up to 8 MB
    pub fn read_image(file: &Path) -> String {
        let Ok(meta) = std::fs::metadata(file) else { return String::new() };
        if meta.len() > (8 << 20) {
            return String::new();
        }
        let Ok(bytes) = std::fs::read(file) else { return String::new() };
        let mime = match file.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase().as_str() {
            "png" => "image/png",
            "jpg" | "jpeg" => "image/jpeg",
            "webp" => "image/webp",
            "gif" => "image/gif",
            _ => "application/octet-stream",
        };
        format!("data:{mime};base64,{}", base64(&bytes))
    }

    /// library.cpp:663 exportPlaylist(): .xspf with escaped locations and durations, or a .m3u8
    pub fn export_playlist(&self, name: &str, srcs: &[String], file: &str) -> bool {
        let lower = file.to_ascii_lowercase();
        let mut out = String::new();
        if lower.ends_with(".xspf") {
            out.push_str("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<playlist version=\"1\" xmlns=\"http://xspf.org/ns/0/\">\n  <title>");
            out.push_str(&xml_escape(name));
            out.push_str("</title>\n  <trackList>\n");
            for s in srcs {
                let it = self.items.iter().find(|i| i.path.to_string_lossy() == *s);
                let title = it.map(|i| i.name.clone()).unwrap_or_else(|| {
                    Path::new(s).file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| s.clone())
                });
                let dur = it.map(|i| self.duration_of(&i.path)).unwrap_or(0);
                out.push_str("    <track><location>");
                out.push_str(&xml_escape(&location(s)));
                out.push_str("</location><title>");
                out.push_str(&xml_escape(&title));
                out.push_str("</title>");
                if dur > 0 {
                    out.push_str(&format!("<duration>{dur}</duration>"));
                }
                out.push_str("</track>\n");
            }
            out.push_str("  </trackList>\n</playlist>\n");
        } else {
            out.push_str("#EXTM3U\n#PLAYLIST:");
            out.push_str(name);
            out.push('\n');
            for s in srcs {
                let it = self.items.iter().find(|i| i.path.to_string_lossy() == *s);
                let title = it.map(|i| i.name.clone()).unwrap_or_else(|| {
                    Path::new(s).file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| s.clone())
                });
                let dur = it.map(|i| self.duration_of(&i.path)).unwrap_or(0);
                out.push_str(&format!("#EXTINF:{},{}\n{}\n", if dur > 0 { dur / 1000 } else { -1 }, title, s));
            }
        }
        std::fs::write(file, out).is_ok()
    }

    pub fn position(&self, src: &str) -> Option<f64> {
        self.positions.get(src).copied()
    }

    /// probe-cache.json in the app's data folder: what ffmpeg said about each file, kept between runs
    fn probe_cache_path() -> PathBuf {
        crate::settings::data_dir().join("probe-cache.json")
    }

    pub fn load_probe_cache(&mut self) {
        let Ok(text) = std::fs::read_to_string(Self::probe_cache_path()) else { return };
        let Ok(serde_json::Value::Object(obj)) = serde_json::from_str::<serde_json::Value>(&text) else { return };
        for (path, value) in obj {
            let key = value.get("key").and_then(|v| v.as_str()).unwrap_or("").to_string();
            let info = value.get("info").cloned().unwrap_or(serde_json::Value::Null);
            let text = |name: &str| info.get(name).and_then(|v| v.as_str()).map(|v| v.to_string());
            let tracks = |name: &str| -> Vec<crate::probe::Track> {
                info.get(name)
                    .and_then(|v| v.as_array())
                    .map(|a| {
                        a.iter()
                            .map(|t| crate::probe::Track {
                                codec: t.get("codec").and_then(|v| v.as_str()).unwrap_or("").to_string(),
                                label: t.get("label").and_then(|v| v.as_str()).unwrap_or("").to_string(),
                                lang: t.get("lang").and_then(|v| v.as_str()).unwrap_or("").to_string(),
                                channels: t.get("channels").and_then(|v| v.as_i64()).unwrap_or(0) as i32,
                            })
                            .collect()
                    })
                    .unwrap_or_default()
            };
            let info = crate::probe::Info {
                format: text("format").unwrap_or_default(),
                duration: info.get("duration").and_then(|v| v.as_f64()).unwrap_or(0.0),
                width: info.get("width").and_then(|v| v.as_i64()).unwrap_or(0) as i32,
                height: info.get("height").and_then(|v| v.as_i64()).unwrap_or(0) as i32,
                vcodec: text("vcodec"),
                album: text("album"),
                artist: text("artist"),
                cover: info.get("cover").and_then(|v| v.as_bool()).unwrap_or(false),
                thumb: text("thumb"),
                hdr: text("hdr").unwrap_or_default(),
                audio: tracks("audio"),
                subs: tracks("subs"),
                chapters: info
                    .get("chapters")
                    .and_then(|v| v.as_array())
                    .map(|a| {
                        a.iter()
                            .map(|c| crate::probe::Chapter {
                                start: c.get("start").and_then(|v| v.as_f64()).unwrap_or(0.0),
                                end: c.get("end").and_then(|v| v.as_f64()).unwrap_or(0.0),
                                title: c.get("title").and_then(|v| v.as_str()).unwrap_or("").to_string(),
                            })
                            .collect()
                    })
                    .unwrap_or_default(),
                ..Default::default()
            };
            self.probe_cache.insert(path, (key, info));
        }
        crate::log::line(&format!("probe: {} entries read from {:?}", self.probe_cache.len(), Self::probe_cache_path()));
    }

    pub fn save_probe_cache(&self) {
        let mut obj = serde_json::Map::new();
        for (path, (key, info)) in &self.probe_cache {
            let mut i = serde_json::Map::new();
            i.insert("format".into(), serde_json::json!(info.format));
            i.insert("duration".into(), serde_json::json!(info.duration));
            i.insert("width".into(), serde_json::json!(info.width));
            i.insert("height".into(), serde_json::json!(info.height));
            if let Some(v) = &info.vcodec {
                i.insert("vcodec".into(), serde_json::json!(v));
            }
            if let Some(v) = &info.album {
                i.insert("album".into(), serde_json::json!(v));
            }
            if let Some(v) = &info.artist {
                i.insert("artist".into(), serde_json::json!(v));
            }
            i.insert("cover".into(), serde_json::json!(info.cover));
            if let Some(v) = &info.thumb {
                i.insert("thumb".into(), serde_json::json!(v));
            }
            if !info.hdr.is_empty() {
                i.insert("hdr".into(), serde_json::json!(info.hdr));
            }
            // the tracks: Media information's Audio and Subtitles rows read them, and a cache without them showed "—"
            let tracks = |v: &[crate::probe::Track]| {
                serde_json::Value::Array(
                    v.iter()
                        .map(|t| serde_json::json!({ "codec": t.codec, "label": t.label, "lang": t.lang, "channels": t.channels }))
                        .collect(),
                )
            };
            i.insert("audio".into(), tracks(&info.audio));
            i.insert("subs".into(), tracks(&info.subs));
            i.insert(
                "chapters".into(),
                serde_json::Value::Array(info.chapters.iter().map(|c| serde_json::json!({ "start": c.start, "end": c.end, "title": c.title })).collect()),
            );
            let mut entry = serde_json::Map::new();
            entry.insert("key".into(), serde_json::json!(key));
            entry.insert("info".into(), serde_json::Value::Object(i));
            obj.insert(path.clone(), serde_json::Value::Object(entry));
        }
        let path = Self::probe_cache_path();
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        if let Err(e) = crate::proc::write_atomic(&path, &serde_json::Value::Object(obj).to_string()) {
            crate::log::line(&format!("probe: could not write {path:?}: {e}"));
        }
    }

    /// library.cpp:476: a cached result is used when its key still matches the file
    pub fn cached_info(&self, path: &Path) -> Option<crate::probe::Info> {
        let (key, info) = self.probe_cache.get(&path.to_string_lossy().to_string())?;
        if key.is_empty() || *key != crate::probe::cache_key(path) {
            return None;
        }
        Some(info.clone())
    }

    /// ProbeJob::run(): the result goes into the item and into the cache under the file's key
    pub fn apply_probe(&mut self, path: &str, key: String, info: crate::probe::Info) {
        if info.is_empty() {
            return;
        }
        let p = PathBuf::from(path);
        self.durations.insert(p.clone(), (info.duration * 1000.0) as i64);
        if !key.is_empty() {
            self.probe_cache.insert(path.to_string(), (key, info.clone()));
        }
        for item in &mut self.items {
            if item.path == p {
                item.artist = info.artist.clone();
                item.album = info.album.clone();
                item.thumb = info.thumb.clone();
            }
        }
    }

    /// A picture taken from the player itself, kept under the same name make_thumb() uses: the item shows it now, and
    /// probe-cache.json carries it so the next launch finds it without asking ffmpeg for anything.
    pub fn set_thumb(&mut self, src: &str, thumb: &str, duration: f64) {
        let p = PathBuf::from(src);
        for item in &mut self.items {
            if item.path == p {
                item.thumb = Some(thumb.to_string());
            }
        }
        let key = crate::probe::cache_key(&p);
        let mut info = self.probe_cache.get(src).map(|(_, i)| i.clone()).unwrap_or_default();
        info.thumb = Some(thumb.to_string());
        if info.duration <= 0.0 {
            info.duration = duration;
        }
        self.probe_cache.insert(src.to_string(), (key, info));
        self.save_probe_cache();
    }

    /// The cached results are put on the items as soon as a scan is done, before ffmpeg runs for anything
    pub fn apply_cached_probes(&mut self) {
        let cache = &self.probe_cache;
        let mut durations: Vec<(PathBuf, i64)> = Vec::new();
        for item in &mut self.items {
            if item.kind == Kind::Folder {
                continue;
            }
            let key = item.path.to_string_lossy().to_string();
            if let Some((cached_key, info)) = cache.get(&key) {
                if cached_key.is_empty() || *cached_key != crate::probe::cache_key(&item.path) {
                    continue;
                }
                item.artist = info.artist.clone();
                item.album = info.album.clone();
                item.thumb = info.thumb.clone();
                durations.push((item.path.clone(), (info.duration * 1000.0) as i64));
            }
        }
        for (path, ms) in durations {
            self.durations.insert(path, ms);
        }
    }

    /// Lib.js sortItems(): the column the header is sorting on, then the name; the date column starts with the
    /// newest (Lib.js:87 `added: b.added - a.added`) and a descending sort reverses whatever it was.
    fn sort_list(&self, list: &mut Vec<Item>) {
        let key = self.sort_key;
        let desc = self.sorted_desc;
        let durations = &self.durations;
        list.sort_by(|a, b| {
            let rank = |k: Kind| match k {
                Kind::Folder => 0,
                Kind::Video => 1,
                Kind::Audio => 2,
            };
            rank(a.kind).cmp(&rank(b.kind)).then_with(|| {
                let ord = match key {
                    // a file without an album sorts after every album that has one ('\uffff')
                    SortKey::Album => {
                        let x = a.album.as_deref().unwrap_or("\u{ffff}").to_lowercase();
                        let y = b.album.as_deref().unwrap_or("\u{ffff}").to_lowercase();
                        x.cmp(&y)
                    }
                    SortKey::Duration => {
                        let d = |i: &Item| durations.get(&i.path).copied().unwrap_or(0);
                        d(a).cmp(&d(b))
                    }
                    // the newest first, as the reference's own comparator does
                    SortKey::Added => b.added.cmp(&a.added),
                    SortKey::Name => std::cmp::Ordering::Equal,
                };
                let ord = if desc { ord.reverse() } else { ord };
                ord.then_with(|| {
                    let ord = nat_cmp(&a.name, &b.name);
                    if desc {
                        ord.reverse()
                    } else {
                        ord
                    }
                })
            })
        });
    }

    pub fn sort(&mut self) {
        let mut list = std::mem::take(&mut self.items);
        self.sort_list(&mut list);
        self.items = list;
    }

    /// Lib.js:155-163 (the crumbs of `page()`): while Videos or Music is browsing a folder, the chain is the view's
    /// own title, then the root's name when there is more than one root, then one name per folder under it.
    /// The directory behind each crumb of `folder_chain`, in the same order: the root first, then one per folder.
    /// Browser.qml:33-45 makes every crumb but the last clickable, and clicking one goes back to that folder.
    pub fn folder_chain_dirs(&self, view: &str) -> Vec<PathBuf> {
        let b = self.browse(view);
        let Some(dir) = &b.dir else { return Vec::new() };
        let ds = pstr(dir);
        let Some(root) = b.roots.iter().find(|r| same_dir(&pstr(r), &ds) || under(&ds, &pstr(r))) else {
            return Vec::new();
        };
        let rs = pstr(root);
        let mut out = vec![root.clone()];
        let mut cur = root.clone();
        let nr = norm(&rs);
        let nd = norm(&ds);
        let rest = nd.trim_start_matches(&nr);
        for seg in rest.split(['\\', '/']).filter(|x| !x.is_empty()) {
            cur = cur.join(seg);
            out.push(cur.clone());
        }
        out
    }

    pub fn folder_chain(&self, view: &str) -> Vec<String> {
        let b = self.browse(view);
        let Some(dir) = &b.dir else { return Vec::new() };
        let ds = pstr(dir);
        let Some(root) = b.roots.iter().find(|r| same_dir(&pstr(r), &ds) || under(&ds, &pstr(r))) else {
            return Vec::new();
        };
        let rs = pstr(root);
        let mut out = Vec::new();
        if b.roots.len() > 1 {
            out.push(base_name(&rs));
        }
        let nr = norm(&rs);
        let nd = norm(&ds);
        let rest = nd.trim_start_matches(&nr);
        for seg in rest.split(['\\', '/']).filter(|x| !x.is_empty()) {
            out.push(seg.to_string());
        }
        out
    }

    /// Lib.js:98-120 browse(): the folder browser of Videos and Music. The folders are worked out from the paths
    /// of the files under them, so a folder with no media in it never appears.
    pub fn browse(&self, view: &str) -> Browse {
        let want_audio = view == "music";
        let pool: Vec<&Item> = self.items.iter().filter(|i| (i.kind == Kind::Audio) == want_audio && i.kind != Kind::Folder).collect();
        let roots: Vec<PathBuf> = self
            .folders
            .iter()
            .filter(|f| pool.iter().any(|i| under(&pstr(&i.path), &pstr(f))))
            .cloned()
            .collect();
        let mut dir = self.dir.clone();
        if let Some(d) = &dir {
            let ds = pstr(d);
            if !roots.iter().any(|r| same_dir(&pstr(r), &ds) || under(&ds, &pstr(r))) {
                dir = None;
            }
        }
        if dir.is_none() && roots.len() == 1 {
            dir = Some(roots[0].clone());
        }
        let loose: Vec<&Item> = pool
            .iter()
            .copied()
            .filter(|i| !roots.iter().any(|r| under(&pstr(&i.path), &pstr(r))))
            .collect();
        let Some(dir) = dir else {
            let folders = roots.iter().map(|r| self.folder_row(r, &base_name(&pstr(r)), &pool)).collect();
            let mut files: Vec<Item> = self.sort_list_cloned(loose);
            files.shrink_to_fit();
            return Browse { folders, files, dir: None, roots };
        };
        let ds = pstr(&dir);
        let mut folders: Vec<(String, PathBuf)> = Vec::new();
        let mut files: Vec<&Item> = Vec::new();
        for it in &pool {
            let s = pstr(&it.path);
            if !under(&s, &ds) {
                continue;
            }
            let rest: Vec<&str> = s[ds.len() + 1..].split(['\\', '/']).collect();
            if rest.len() == 1 {
                files.push(it);
            } else {
                let child = format!("{}{}{}", norm(&ds), sep_of(&ds), rest[0]);
                if !folders.iter().any(|(_, p)| same_dir(&pstr(p), &child)) {
                    folders.push((rest[0].to_string(), PathBuf::from(child)));
                }
            }
        }
        folders.sort_by(|a, b| nat_cmp(&a.0, &b.0));
        let folder_items = folders.iter().map(|(name, path)| self.folder_row(path, name, &pool)).collect();
        let mut file_items = self.sort_list_cloned(files);
        if roots.len() == 1 && same_dir(&ds, &pstr(&roots[0])) {
            file_items.extend(self.sort_list_cloned(loose));
        }
        Browse { folders: folder_items, files: file_items, dir: Some(dir), roots }
    }

    fn sort_list_cloned(&self, list: Vec<&Item>) -> Vec<Item> {
        let mut out: Vec<Item> = list.into_iter().cloned().collect();
        self.sort_list(&mut out);
        out
    }

    /// One folder row of the current view: its name, how many items are under it (Lib.js browse `entry`)
    fn folder_row(&self, path: &Path, name: &str, pool: &[&Item]) -> Item {
        let ps = pstr(path);
        let count = pool.iter().filter(|i| under(&pstr(&i.path), &ps)).count();
        let thumb = pool.iter().find(|i| under(&pstr(&i.path), &ps) && i.thumb.is_some()).and_then(|i| i.thumb.clone());
        Item {
            name: name.to_string(),
            path: path.to_path_buf(),
            kind: Kind::Folder,
            size: 0,
            added: 0,
            title: None,
            artist: None,
            album: None,
            manual: false,
            count,
            thumb,
        }
    }

    /// Lib.js visibleItems(): Music is the sound files, Videos the rest, Network the remote ones, Recent what
    /// was played, and a search narrows whichever view it is in. Videos and Music show one folder at a time:
    /// the folders under it first, then the files in it.
    pub fn view(&self, view: &str, query: &str) -> Vec<Item> {
        let q = query.trim().to_lowercase();
        if !q.is_empty() {
            let pool: Vec<&Item> = self
                .items
                .iter()
                .filter(|i| match view {
                    "music" => i.kind == Kind::Audio,
                    "videos" => i.kind != Kind::Audio,
                    _ => true,
                })
                .collect();
            let hits: Vec<&Item> = pool.into_iter().filter(|i| i.name.to_lowercase().contains(&q)).collect();
            return self.sort_list_cloned(hits);
        }
        match view {
            "music" | "videos" => {
                let page = self.browse(view);
                let mut out = page.folders;
                out.extend(page.files);
                out
            }
            // Lib.js visibleItems(): the TV channels have their own view (ChannelsView.qml) and never list the
            // library; the playlists section lists the chosen playlist, not the library
            "network" | "tv" | "playlists" => Vec::new(),
            "recent" => {
                let mut list = Vec::new();
                for path in &self.recent {
                    if let Some(item) = self.items.iter().find(|i| &i.path == path) {
                        list.push(item);
                    }
                }
                list.into_iter().cloned().collect()
            }
            _ => {
                let mut out: Vec<Item> = self.items.clone();
                self.sort_list(&mut out);
                out
            }
        }
    }

    /// The items of the current view with no folder rows: what plays next and what Home lists (Lib.js:105-108)
    pub fn flat_view(&self, view: &str, query: &str) -> Vec<Item> {
        self.view(view, query).into_iter().filter(|i| i.kind != Kind::Folder).collect()
    }

    /// library.cpp addRecent(): what plays goes to the front of the recent list
    pub fn add_recent(&mut self, path: &Path) {
        self.recent.retain(|p| p != path);
        self.recent.insert(0, path.to_path_buf());
        self.recent.truncate(50);
    }

    /// Main.qml: library.expandMedia() - a folder brings the media files inside it, at any depth.
    pub fn expand_media(paths: &[PathBuf]) -> Vec<PathBuf> {
        Self::expand(paths, 0).into_iter().filter(|p| is_media(p) && !is_subtitle(p)).collect()
    }

    /// Main.qml: win.addSources() - what was dropped joins the library, then the first of it plays.
    /// Main.qml:326 importDlg's onAccepted - addSources(files, false, true): every playlist file is read, kept as a
    /// playlist when it is new (same name and same sources: not again), and its entries join the library. Returns
    /// the index of the playlist it added, and the messages the reference emits.
    pub fn import_playlists(&mut self, given: &[PathBuf]) -> (Option<usize>, Vec<String>) {
        // Main.qml:326 passes keepLists: true
        self.add_sources_full(given, false, true)
    }

    /// library.cpp:412 addSources(given, manual, keepLists): a playlist file is read and its entries are added -
    /// with keepLists the list itself is kept as a playlist too (Import playlist…), without it only the entries
    /// arrive (a file dropped on the window, Main.qml:1340).
    pub fn add_sources_full(&mut self, given: &[PathBuf], manual: bool, keep_lists: bool) -> (Option<usize>, Vec<String>) {
        let mut srcs: Vec<PathBuf> = Vec::new();
        let mut messages: Vec<String> = Vec::new();
        let mut added: Option<usize> = None;
        for s in given {
            let text = s.to_string_lossy().to_string();
            if not_media(s) {
                continue;
            }
            if is_remote(&text) {
                srcs.push(s.clone());
                continue;
            }
            if is_playlist(s) && s.is_file() {
                let Some(pl) = read_playlist(s) else {
                    messages.push(crate::i18n::fill("Could not read playlist: {}", &[&base_name(&text)]));
                    continue;
                };
                if pl.hls {
                    srcs.push(s.clone());
                    continue;
                }
                if pl.srcs.is_empty() {
                    messages.push(crate::i18n::fill("No playable files in {}", &[&base_name(&text)]));
                    continue;
                }
                let have = !keep_lists || self.playlists.iter().any(|p| p.name == pl.name && p.srcs == pl.srcs);
                if !have {
                    self.playlists.push(Playlist { name: pl.name.clone(), srcs: pl.srcs.clone(), cover: String::new() });
                    messages.push(crate::i18n::fill("Playlist \"{}\" imported", &[&pl.name]));
                    // Main.qml:326 opens playlists[before]: the FIRST list the dialog added, not the last
                    if added.is_none() {
                        added = Some(self.playlists.len() - 1);
                    }
                }
                srcs.extend(pl.srcs.iter().map(PathBuf::from));
                continue;
            }
            srcs.extend(Self::expand(std::slice::from_ref(s), 0));
        }
        // addOne(s, manual: false): a subtitle is not an item, and a file already in the library is left alone
        let batch = now_ms();
        let mut fresh = 0;
        for p in &srcs {
            if is_subtitle(p) || self.items.iter().any(|i| &i.path == p) {
                continue;
            }
            self.items.push(item_of(p, manual, batch));
            fresh += 1;
        }
        if fresh > 0 {
            self.sort();
        }
        self.save_library();
        (added, messages)
    }

    /// library.cpp:541-547 probed(): FFmpeg could not open the item. Unless it is the one playing, it leaves the
    /// library, so a file deleted on disk stops being drawn as soon as the probe says it is gone. Returns whether the
    /// item was removed (the playing one is kept, as the reference keeps it).
    pub fn remove_unplayable(&mut self, path: &str) -> bool {
        if self.playing.as_ref().map(|p| p.to_string_lossy() == path).unwrap_or(false) {
            return false;
        }
        let before = self.items.len();
        self.items.retain(|i| i.path.to_string_lossy() != path);
        if self.items.len() != before {
            self.save_library();
            return true;
        }
        false
    }

    /// library.cpp remove(): the items with these sources go (an extension's stations that are no longer there)
    pub fn remove_sources(&mut self, urls: &[String]) {
        self.items.retain(|i| {
            let p = i.path.to_string_lossy();
            !urls.iter().any(|u| *u == p)
        });
        self.save_library();
    }

    /// library.cpp:589-602 removeFromNames(): the text comes out of every name, the edges are tidied, and the count
    /// says how many really changed. The files keep their own names on disk - only the name this app shows changes,
    /// which is what the dialog promises.
    pub fn remove_from_names(&mut self, srcs: &[String], text: &str) -> usize {
        if text.is_empty() {
            return 0;
        }
        let mut n = 0;
        for src in srcs {
            let Some(i) = self.items.iter().position(|i| i.path.to_string_lossy() == *src) else { continue };
            let was = self.items[i].name.clone();
            let now = tidy_name(&was.replace(text, " "));
            if now.is_empty() || now == was {
                continue;
            }
            self.names.insert(src.clone(), now.clone());
            self.items[i].name = now;
            n += 1;
        }
        if n > 0 {
            self.save_library();
        }
        n
    }

    /// library.cpp:607-610 resetNames(): the file's own name again, for the sources that had been given one
    pub fn reset_names(&mut self, srcs: &[String]) {
        let mut any = false;
        for src in srcs {
            if self.names.remove(src).is_some() {
                any = true;
            }
            if let Some(i) = self.items.iter_mut().find(|i| i.path.to_string_lossy() == *src) {
                i.name = item_name(src, self.clean_names);
            }
        }
        if any {
            self.save_library();
        }
    }

    /// library.cpp:49 hasOwnName(): whether this source carries a name of its own rather than the file's
    pub fn has_own_name(&self, src: &str) -> bool {
        self.names.contains_key(src)
    }

    /// library.cpp rename(): the name shown for one source (a station's own name)
    pub fn rename_source(&mut self, url: &str, name: &str) {
        self.names.insert(url.to_string(), name.to_string());
        if let Some(i) = self.items.iter_mut().find(|i| i.path.to_string_lossy() == url) {
            i.name = name.to_string();
        }
        self.save_library();
    }

    pub fn add_sources(&mut self, paths: &[PathBuf]) {
        let batch = now_ms();
        for path in paths {
            if self.items.iter().any(|i| &i.path == path) {
                continue;
            }
            let mut item = item_of(path, true, batch);
            if let Some(n) = self.names.get(&path.to_string_lossy().to_string()) {
                item.name = n.clone();
            }
            self.items.push(item);
        }
        self.sort();
        self.save_library();
    }

    pub fn duration_of(&self, path: &Path) -> i64 {
        self.durations.get(path).copied().unwrap_or(0)
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }
}

fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

/// library.cpp addOne(): one item, from a path and when it came in
fn item_of(path: &Path, manual: bool, added: i64) -> Item {
    // library.cpp:405: every item's name goes through itemName(); the flag is applied again by set_clean_names when
    // the setting changes
    let src = path.to_string_lossy().to_string();
    let name = item_name(&src, CLEAN_ON.load(std::sync::atomic::Ordering::Relaxed));
    let meta = std::fs::metadata(path).ok();
    let size = meta.as_ref().map(|m| m.len()).unwrap_or(0);
    Item {
        name,
        path: path.to_path_buf(),
        kind: if is_audio(path) { Kind::Audio } else { Kind::Video },
        size,
        added,
        title: None,
        artist: None,
        album: None,
        manual,
        count: 0,
        thumb: None,
    }
}

/// Lib.js shortFmt: 0:08, 1:02:03
pub fn short_fmt(ms: i64) -> String {
    let s = (ms / 1000).max(0);
    if s >= 3600 {
        format!("{}:{:02}:{:02}", s / 3600, (s % 3600) / 60, s % 60)
    } else {
        format!("{}:{:02}", s / 60, s % 60)
    }
}

/// Lib.js sizeFmt / shortFmt, for the facts a card shows
/// What reveal() points the file manager at: the file itself when it is still there, and the deepest folder that
/// still exists when it is not - a file moved or deleted since it entered the library must still open the place it
/// used to be in, never nothing.
pub fn reveal_target(path: &std::path::Path) -> std::path::PathBuf {
    let mut target = path.to_path_buf();
    while !target.exists() {
        match target.parent() {
            Some(p) if p != target => target = p.to_path_buf(),
            _ => break,
        }
    }
    target
}

/// library.cpp reveal(): the file manager, with the file selected where the platform can do that
pub fn reveal(path: &std::path::Path) {
    // a stream has no folder: Main.qml:222-223 hides the row for a remote source, and this is the backstop for any
    // caller that reaches here anyway (the Convert dialog's own button, a stale menu)
    if is_remote(&path.to_string_lossy()) {
        crate::log::line(&format!("library: reveal skipped, remote source {}", path.display()));
        return;
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let target = reveal_target(path);
        let native = target.to_string_lossy().replace('/', "\\");
        // One raw argument, quoted by hand: Rust's own quoting wraps any argument holding a space in double quotes,
        // so `/select,C:\Users\X Y\a.mp4` arrived as `"/select,C:\Users\X Y\a.mp4"` and Explorer read the leading
        // quote as the start of the path - no switch, no target, no window. Her report: "Show in folder does nothing".
        let mut cmd = std::process::Command::new("explorer.exe");
        if target.is_file() {
            cmd.raw_arg(format!("/select,\"{native}\""));
        } else {
            cmd.raw_arg(format!("\"{native}\""));
        }
        // one line, so the next "it does not work" has something to read
        crate::log::line(&format!(
            "library: reveal spawn explorer.exe {} (exists={})",
            if target.is_file() { format!("/select,\"{native}\"") } else { format!("\"{native}\"") },
            target.exists()
        ));
        let _ = cmd.spawn();
    }
    #[cfg(not(windows))]
    {
        // library.cpp: QDesktopServices::openUrl(QUrl::fromLocalFile(QFileInfo(path).absolutePath()))
        let dir = path.parent().map(|d| d.to_path_buf()).unwrap_or_else(|| std::path::PathBuf::from("."));
        let _ = std::process::Command::new("xdg-open").arg(&dir).spawn();
        crate::log::line(&format!("library: reveal {}", dir.display()));
    }
}

pub fn size_fmt(bytes: u64) -> String {
    // Lib.js sizeFmt: KB under a MiB, MB with one decimal under 10 MiB and none above it, GB with two
    let b = bytes as f64;
    if b <= 0.0 {
        return "\u{2014}".into();
    }
    if b < 1048576.0 {
        return format!("{} KB", fixed((b / 1024.0).max(1.0), 0));
    }
    if b < 1073741824.0 {
        let mib = b / 1048576.0;
        return format!("{} MB", fixed(mib, if b < 10485760.0 { 1 } else { 0 }));
    }
    format!("{} GB", fixed(b / 1073741824.0, 2))
}

/// JavaScript's toFixed: round half away from zero, which `{:.N}` does not (it rounds half to even)
fn fixed(v: f64, d: usize) -> String {
    let m = 10f64.powi(d as i32);
    let r = (v * m + 0.5).floor() / m;
    format!("{:.*}", d, r)
}

/// library.cpp:666's `esc`: the four XML characters
fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// QUrl::fromLocalFile(...).toString(FullyEncoded) for a local path: file:/// with the bytes that are not
/// unreserved percent-encoded, the slashes kept
fn location(src: &str) -> String {
    if src.contains("://") {
        return src.to_string();
    }
    let mut out = String::from("file://");
    for b in src.as_bytes() {
        match *b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' | b'/' | b':' => out.push(*b as char),
            other => out.push_str(&format!("%{other:02X}")),
        }
    }
    out
}

/// base64 for readImage(): the picture goes into library.json as a data URI, as the reference stores it
/// The bytes of an image source: a `data:<type>;base64,…` URI (what library.cpp:686 readImage() stores and what the
/// reference's Image loads by itself) or a plain file path. The cover of a playlist is stored as the data URI, as the
/// reference stores it, so a cover keeps showing after the file it came from is moved or deleted.
pub fn image_bytes(src: &str) -> Option<Vec<u8>> {
    if let Some(rest) = src.strip_prefix("data:") {
        let payload = rest.split_once(',').map(|(_, p)| p).unwrap_or("");
        return Some(base64_decode(payload));
    }
    std::fs::read(src).ok()
}

/// The inverse of `base64`: the decoder for the data URIs above. Padding and the standard alphabet only, which is what
/// `base64` writes.
pub fn base64_decode(s: &str) -> Vec<u8> {
    let val = |c: u8| -> Option<u32> {
        match c {
            b'A'..=b'Z' => Some((c - b'A') as u32),
            b'a'..=b'z' => Some((c - b'a') as u32 + 26),
            b'0'..=b'9' => Some((c - b'0') as u32 + 52),
            b'+' => Some(62),
            b'/' => Some(63),
            _ => None,
        }
    };
    let mut out = Vec::with_capacity(s.len() / 4 * 3);
    let mut acc: u32 = 0;
    let mut bits = 0;
    for b in s.bytes() {
        let Some(v) = val(b) else { continue };
        acc = (acc << 6) | v;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
        }
    }
    out
}

fn base64(bytes: &[u8]) -> String {
    const T: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity((bytes.len() + 2) / 3 * 4);
    for chunk in bytes.chunks(3) {
        let b = [chunk[0], *chunk.get(1).unwrap_or(&0), *chunk.get(2).unwrap_or(&0)];
        let n = ((b[0] as u32) << 16) | ((b[1] as u32) << 8) | b[2] as u32;
        out.push(T[(n >> 18) as usize & 63] as char);
        out.push(T[(n >> 12) as usize & 63] as char);
        out.push(if chunk.len() > 1 { T[(n >> 6) as usize & 63] as char } else { '=' });
        out.push(if chunk.len() > 2 { T[n as usize & 63] as char } else { '=' });
    }
    out
}

#[cfg(test)]
mod reveal_tests {
    use super::*;

    fn tmp() -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("yplayer-reveal-{}-{}", std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn a_file_that_is_there_is_the_target() {
        let d = tmp();
        let f = d.join("clip with a space.mp4");
        std::fs::write(&f, b"x").unwrap();
        assert_eq!(reveal_target(&f), f);
    }

    #[test]
    fn a_file_under_an_arabic_folder_is_the_target() {
        let d = tmp();
        let dir = d.join("موسيقى هادئة");
        std::fs::create_dir_all(&dir).unwrap();
        let f = dir.join("أغنية الصباح.mp4");
        std::fs::write(&f, b"x").unwrap();
        assert_eq!(reveal_target(&f), f);
    }

    #[test]
    fn a_deleted_file_falls_back_to_its_folder() {
        let d = tmp();
        let dir = d.join("clips with spaces");
        std::fs::create_dir_all(&dir).unwrap();
        let f = dir.join("gone.mp4");
        assert!(!f.exists());
        assert_eq!(reveal_target(&f), dir);
    }

    #[test]
    fn a_whole_missing_branch_falls_back_to_what_is_left() {
        let d = tmp();
        let f = d.join("no such folder").join("gone.mp4");
        assert_eq!(reveal_target(&f), d);
    }
}
