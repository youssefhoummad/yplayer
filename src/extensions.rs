// Extensions.cpp (#163): yPlayer's own extensions. A .velaext is a zip holding an extension.json that says what it adds:
// colour themes, SoundFonts, fonts, radio or TV stations, and links to channel lists. It holds no code, only that data.
// Installed under <data>/extensions/<id>; this module reads them, checks the manifest against its folder, keeps which
// ones are switched off, and collects what the enabled ones add.
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

use serde_json::{json, Value};

/// The reference release this port follows. `minVela` is checked against this, not against the port's own version
/// number: the catalog is written for the reference's releases (3.2.x), and comparing it with 0.9.46 would refuse
/// every extension the reference accepts. The title bar still shows the port's own version.
pub const REFERENCE_VERSION: &str = "3.2.52";

/// Extensions.cpp:19: what an extension may hold (no code, only data), and how much
const ALLOWED: &[&str] = &["json", "md", "txt", "png", "svg", "jpg", "sf2", "sf3", "ttf", "otf", "woff", "woff2", "m3u", "m3u8"];
const MAX_TOTAL: u64 = 400 << 20;
const MAX_FILE: u64 = 300 << 20;

/// Extensions.cpp:19: what an extension may hold, and how much (the sizes belong to installing, below)
const THEME_COLORS: &[&str] = &["bg", "bg2", "panel", "panel2", "panel3", "line", "track", "text", "text2", "muted", "dim", "edge", "stage", "floor"];

#[derive(Clone, Default)]
pub struct Ext {
    pub id: String,
    pub name: String,
    pub version: String,
    pub author: String,
    pub description: String,
    pub homepage: String,
    pub enabled: bool,
    /// themes, soundfonts, fonts, stations, channels — what it adds
    pub types: Vec<String>,
    pub dir: String,
    /// the checked `contributes` object
    pub contributes: Value,
}

pub struct Extensions {
    pub installed: Vec<Ext>,
    /// the ids switched off (state.json)
    pub off: Vec<String>,
}

fn root() -> PathBuf {
    crate::settings::data_dir().join("extensions")
}

/// Extensions.cpp:20: the manifest checked against its folder — what it adds is well formed and its files are there
fn check(m: &Value, dir: &Path) -> Result<Ext, String> {
    let s = |v: &Value, k: &str| v.get(k).and_then(|x| x.as_str()).unwrap_or("").to_string();
    let id = s(m, "id");
    if !valid_id(&id) {
        return Err("The extension has no valid id".to_string());
    }
    let name = s(m, "name");
    if name.trim().is_empty() {
        return Err("The extension has no name".to_string());
    }
    let version = if s(m, "version").is_empty() { "1.0".to_string() } else { s(m, "version") };
    let min = s(m, "minVela");
    if !min.is_empty() && compare_versions(REFERENCE_VERSION, &min) < 0 {
        return Err(crate::i18n::tr("This extension needs yPlayer %1 or newer").replace("%1", &min));
    }
    let c = m.get("contributes").cloned().unwrap_or(json!({}));
    let mut types: Vec<String> = Vec::new();
    let mut out = json!({});

    // a file of the contribution: a safe relative path with one of these suffixes, and it is there
    let file = |v: &Value, exts: &[&str]| -> Option<PathBuf> {
        let p = v.as_str().unwrap_or("");
        if !safe_path(p) {
            return None;
        }
        let suffix = Path::new(p).extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
        if !exts.contains(&suffix.as_str()) {
            return None;
        }
        let abs = dir.join(p);
        if abs.is_file() {
            Some(abs)
        } else {
            None
        }
    };

    let mut themes = Vec::new();
    for t in c.get("themes").and_then(|x| x.as_array()).cloned().unwrap_or_default() {
        let tid = if s(&t, "id").is_empty() { s(&t, "name") } else { s(&t, "id") };
        if tid.is_empty() || s(&t, "name").is_empty() {
            return Err("A theme has no name".to_string());
        }
        let base = s(&t, "base");
        if !base.is_empty() && base != "dark" && base != "light" && base != "black" {
            return Err("A theme's base must be dark, light or black".to_string());
        }
        let mut colors = serde_json::Map::new();
        if let Some(cs) = t.get("colors").and_then(|x| x.as_object()) {
            for (k, v) in cs {
                if !THEME_COLORS.contains(&k.as_str()) {
                    continue;
                }
                let val = v.as_str().unwrap_or("");
                if !is_color(val) || !val.starts_with('#') {
                    return Err(crate::i18n::tr("Theme %1: %2 is not a colour").replace("%1", &s(&t, "name")).replace("%2", k));
                }
                colors.insert(k.clone(), json!(val));
            }
        }
        let accent = s(&t, "accent");
        if !accent.is_empty() && !is_color(&accent) {
            return Err(crate::i18n::tr("Theme %1: the accent is not a colour").replace("%1", &s(&t, "name")));
        }
        themes.push(json!({ "key": format!("{id}/{tid}"), "name": s(&t, "name"),
                            "base": if base.is_empty() { "dark".to_string() } else { base },
                            "accent": accent, "colors": colors }));
    }
    if !themes.is_empty() {
        out["themes"] = json!(themes);
        types.push("themes".to_string());
    }

    let mut sfs = Vec::new();
    for f in c.get("soundfonts").and_then(|x| x.as_array()).cloned().unwrap_or_default() {
        let Some(abs) = file(f.get("file").unwrap_or(&Value::Null), &["sf2", "sf3"]) else {
            return Err(crate::i18n::tr("A SoundFont file is missing: %1").replace("%1", &s(&f, "file")));
        };
        let n = s(&f, "name");
        sfs.push(json!({ "name": if n.is_empty() { stem(&abs) } else { n }, "file": abs.to_string_lossy() }));
    }
    if !sfs.is_empty() {
        out["soundfonts"] = json!(sfs);
        types.push("soundfonts".to_string());
    }

    let mut fonts = Vec::new();
    for f in c.get("fonts").and_then(|x| x.as_array()).cloned().unwrap_or_default() {
        let Some(abs) = file(f.get("file").unwrap_or(&Value::Null), &["ttf", "otf", "woff", "woff2"]) else {
            return Err(crate::i18n::tr("A font file is missing: %1").replace("%1", &s(&f, "file")));
        };
        // (the reference reads the family name out of the font itself with QRawFont; `fonts::family_of` does the same
        // here, but an extension's font is not read that way yet, so an unnamed one falls back to its file's name)
        let n = s(&f, "name");
        fonts.push(json!({ "name": if n.is_empty() { stem(&abs) } else { n }, "file": abs.to_string_lossy() }));
    }
    if !fonts.is_empty() {
        out["fonts"] = json!(fonts);
        types.push("fonts".to_string());
    }

    let mut stations = Vec::new();
    for t in c.get("stations").and_then(|x| x.as_array()).cloned().unwrap_or_default() {
        let url = s(&t, "url");
        let scheme = url.split("://").next().unwrap_or("").to_lowercase();
        if !matches!(scheme.as_str(), "http" | "https" | "rtsp" | "rtmp" | "mms") || s(&t, "name").is_empty() {
            return Err("A station needs a name and an http(s) address".to_string());
        }
        stations.push(json!({ "name": s(&t, "name"), "url": url, "group": s(&t, "group") }));
    }
    if !stations.is_empty() {
        out["stations"] = json!(stations);
        types.push("stations".to_string());
    }

    // #165: links to channel lists (.m3u); the channels themselves are not in the extension
    let mut channels = Vec::new();
    for t in c.get("channels").and_then(|x| x.as_array()).cloned().unwrap_or_default() {
        let url = s(&t, "url");
        let scheme = url.split("://").next().unwrap_or("").to_lowercase();
        let host = url.split("://").nth(1).unwrap_or("").split('/').next().unwrap_or("");
        if !matches!(scheme.as_str(), "http" | "https") || host.is_empty() || s(&t, "name").is_empty() {
            return Err("A channel list needs a name and an http(s) address".to_string());
        }
        channels.push(json!({ "name": s(&t, "name"), "url": url }));
    }
    if !channels.is_empty() {
        out["channels"] = json!(channels);
        types.push("channels".to_string());
    }

    if types.is_empty() {
        return Err("The extension adds nothing yPlayer knows".to_string());
    }
    Ok(Ext {
        id,
        name,
        version,
        author: s(m, "author"),
        description: s(m, "description"),
        homepage: s(m, "homepage"),
        enabled: true,
        types,
        dir: dir.to_string_lossy().to_string(),
        contributes: out,
    })
}

/// Extensions.cpp:29: an id is a lower-case letter or digit, then up to 63 of those or . _ -
fn valid_id(id: &str) -> bool {
    let b = id.as_bytes();
    if b.is_empty() || b.len() > 64 {
        return false;
    }
    let first = b[0] as char;
    if !(first.is_ascii_lowercase() || first.is_ascii_digit()) {
        return false;
    }
    if b.len() < 2 {
        return false;
    }
    b[1..].iter().all(|c| {
        let c = *c as char;
        c.is_ascii_lowercase() || c.is_ascii_digit() || c == '.' || c == '_' || c == '-'
    })
}

/// Extensions.cpp:28: a path inside the extension, never out of it
fn safe_path(p: &str) -> bool {
    if p.is_empty() || p.starts_with('/') || p.starts_with('\\') || p.contains(':') || p.contains('\\') {
        return false;
    }
    // `..` climbs out; a part ending in a dot or a space is the same climb on Windows, where "dir./x" and "dir /x"
    // name "dir"
    !p.split('/').any(|part| part == ".." || (part != "." && (part.ends_with('.') || part.ends_with(' '))))
}

/// QColor::isValidColorName, near enough for a manifest: #rgb, #rrggbb, #aarrggbb, or a plain name
fn is_color(v: &str) -> bool {
    if let Some(h) = v.strip_prefix('#') {
        return matches!(h.len(), 3 | 4 | 6 | 8) && h.chars().all(|c| c.is_ascii_hexdigit());
    }
    !v.is_empty() && v.chars().all(|c| c.is_ascii_alphabetic())
}

fn stem(p: &Path) -> String {
    p.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default()
}

/// Extensions.cpp:34 compareVersions(): dotted numbers, a missing part is 0
pub fn compare_versions(a: &str, b: &str) -> i32 {
    let x: Vec<&str> = a.split('.').collect();
    let y: Vec<&str> = b.split('.').collect();
    for i in 0..x.len().max(y.len()) {
        let p: i32 = x.get(i).and_then(|v| v.parse().ok()).unwrap_or(0);
        let q: i32 = y.get(i).and_then(|v| v.parse().ok()).unwrap_or(0);
        if p != q {
            return if p < q { -1 } else { 1 };
        }
    }
    0
}

impl Extensions {
    /// Extensions.cpp:40 load(): every folder under <data>/extensions with a manifest that passes check(), and the
    /// ones state.json holds as switched off
    pub fn load() -> Self {
        let mut e = Self { installed: Vec::new(), off: Vec::new() };
        if let Ok(text) = std::fs::read_to_string(root().join("state.json")) {
            if let Ok(v) = serde_json::from_str::<Value>(&text) {
                if let Some(off) = v.get("off").and_then(|x| x.as_object()) {
                    e.off = off.keys().cloned().collect();
                }
            }
        }
        let Ok(rd) = std::fs::read_dir(root()) else { return e };
        let mut dirs: Vec<PathBuf> = rd.filter_map(|d| d.ok().map(|d| d.path())).filter(|p| p.is_dir()).collect();
        dirs.sort();
        for dir in dirs {
            let name = dir.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
            if name.starts_with('.') {
                continue;
            }
            let Ok(text) = std::fs::read_to_string(dir.join("extension.json")) else { continue };
            let Ok(m) = serde_json::from_str::<Value>(&text) else { continue };
            let Ok(mut x) = check(&m, &dir) else { continue };
            if x.id != name {
                continue;
            }
            x.enabled = !e.off.contains(&x.id);
            e.installed.push(x);
        }
        e
    }

    /// Extensions.cpp:63 saveState(): the ids that are switched off
    fn save_state(&self) {
        let off: serde_json::Map<String, Value> = self.off.iter().map(|id| (id.clone(), json!(true))).collect();
        let _ = std::fs::create_dir_all(root());
        let _ = crate::proc::write_atomic(&root().join("state.json"), &serde_json::to_string(&json!({ "off": off })).unwrap_or_default());
    }

    pub fn set_enabled(&mut self, id: &str, on: bool) {
        if on {
            self.off.retain(|x| x != id);
        } else if !self.off.iter().any(|x| x == id) {
            self.off.push(id.to_string());
        }
        if let Some(x) = self.installed.iter_mut().find(|x| x.id == id) {
            x.enabled = on;
        }
        self.save_state();
    }

    /// Extensions.cpp: the folder goes, and with it its manifest
    pub fn remove(&mut self, id: &str) -> bool {
        let Some(i) = self.installed.iter().position(|x| x.id == id) else { return false };
        let dir = self.installed[i].dir.clone();
        let _ = std::fs::remove_dir_all(&dir);
        self.installed.remove(i);
        self.off.retain(|x| x != id);
        self.save_state();
        true
    }

    /// Extensions.cpp themes(): the colour themes of the enabled ones, keyed "<extension>/<theme>"
    pub fn themes(&self) -> Vec<ExtTheme> {
        themes_of(&self.installed)
    }

    /// Extensions.cpp collect("channels"): the channel lists of the enabled ones
    pub fn channels(&self) -> Vec<(String, String)> {
        let mut out = Vec::new();
        for x in self.installed.iter().filter(|x| x.enabled) {
            for c in x.contributes.get("channels").and_then(|v| v.as_array()).cloned().unwrap_or_default() {
                let name = c.get("name").and_then(|v| v.as_str()).unwrap_or("").to_string();
                let url = c.get("url").and_then(|v| v.as_str()).unwrap_or("").to_string();
                if !url.is_empty() {
                    out.push((name, url));
                }
            }
        }
        out
    }

    /// ChannelsView.qml:16 `Channels.syncExtensions(Extensions.channels)`: the same list as channels(), with the id of
    /// the extension that brought each one, so a list can be taken away again when its extension goes
    pub fn channels_with_ext(&self) -> Vec<(String, String, String)> {
        let mut out = Vec::new();
        for x in self.installed.iter().filter(|x| x.enabled) {
            for c in x.contributes.get("channels").and_then(|v| v.as_array()).cloned().unwrap_or_default() {
                let name = c.get("name").and_then(|v| v.as_str()).unwrap_or("").to_string();
                let url = c.get("url").and_then(|v| v.as_str()).unwrap_or("").to_string();
                if !url.is_empty() {
                    out.push((name, url, x.id.clone()));
                }
            }
        }
        out
    }

    /// Extensions.cpp browseUrl(): where more extensions are
    pub fn browse_url() -> &'static str {
        "https://github.com/stanotermans/vlcmediaplayerv2/tree/main/extensions"
    }
}

// ---------- installing (Extensions.cpp:140-263) ----------

/// Extensions.cpp:141 installFile(): a .velaext (a zip) or an extension.json in a folder being made, unpacked into
/// <data>/extensions/.new, checked, and then renamed into place. Nothing in it can run: only the listed suffixes are
/// taken and no path may leave the folder.
pub struct Installed {
    pub id: String,
    pub name: String,
    pub version: String,
    pub updated: bool,
}

fn fail<T>(e: &str) -> Result<T, String> {
    Err(e.to_string())
}

impl Extensions {
    pub fn install_file(&mut self, path: &Path) -> Result<Installed, String> {
        if !path.is_file() {
            return fail("File not found");
        }
        let tmp = root().join(".new");
        let _ = std::fs::remove_dir_all(&tmp);
        let _ = std::fs::create_dir_all(&tmp);
        let is_manifest = path.file_name().map(|n| n.to_string_lossy().eq_ignore_ascii_case("extension.json")).unwrap_or(false);
        if is_manifest {
            // a folder that is being made: its files as they are, under the same rules
            let dir = path.parent().unwrap_or(Path::new("."));
            let mut total: u64 = 0;
            let mut stack = vec![dir.to_path_buf()];
            while let Some(d) = stack.pop() {
                let Ok(rd) = std::fs::read_dir(&d) else { continue };
                for e in rd.flatten() {
                    let p = e.path();
                    // a link is not followed: it could point anywhere on the disk, and its target is not the
                    // extension's to install
                    if std::fs::symlink_metadata(&p).map(|m| m.file_type().is_symlink()).unwrap_or(false) {
                        continue;
                    }
                    if p.is_dir() {
                        stack.push(p);
                        continue;
                    }
                    let rel = match p.strip_prefix(dir) {
                        Ok(r) => r.to_string_lossy().to_string(),
                        Err(_) => continue,
                    };
                    if rel.starts_with('.') || !ALLOWED.contains(&suffix(&rel).as_str()) {
                        continue;
                    }
                    let size = std::fs::metadata(&p).map(|m| m.len()).unwrap_or(0);
                    total += size;
                    if total > MAX_TOTAL {
                        let _ = std::fs::remove_dir_all(&tmp);
                        return fail("The extension is too big");
                    }
                    let out = tmp.join(&rel);
                    if let Some(d) = out.parent() {
                        let _ = std::fs::create_dir_all(d);
                    }
                    let _ = std::fs::copy(&p, &out);
                }
            }
        } else {
            let Ok(file) = std::fs::File::open(path) else { return fail("Not a yPlayer extension (.velaext)") };
            let Ok(mut zip) = zip::ZipArchive::new(file) else {
                let _ = std::fs::remove_dir_all(&tmp);
                return fail("Not a yPlayer extension (.velaext)");
            };
            let mut total: u64 = 0;
            for i in 0..zip.len() {
                let Ok(entry) = zip.by_index(i) else {
                    let _ = std::fs::remove_dir_all(&tmp);
                    return fail("Not a yPlayer extension (.velaext)");
                };
                if entry.is_dir() {
                    continue;
                }
                let name = entry.name().map(|n| n.to_string()).unwrap_or_default();
                // QZipReader's isSymLink: the unix mode's S_IFLNK
                let symlink = entry.unix_mode().map(|m| m & 0o170000 == 0o120000).unwrap_or(false);
                if !safe_path(&name) || symlink {
                    let _ = std::fs::remove_dir_all(&tmp);
                    return fail("The extension holds a file outside its folder");
                }
                if !ALLOWED.contains(&suffix(&name).as_str()) {
                    continue; // (anything else is left out)
                }
                let size = entry.size();
                total += size;
                if size > MAX_FILE || total > MAX_TOTAL {
                    let _ = std::fs::remove_dir_all(&tmp);
                    return fail("The extension is too big");
                }
                let out = tmp.join(&name);
                if let Some(d) = out.parent() {
                    let _ = std::fs::create_dir_all(d);
                }
                // the declared size is the archive's own claim; read through a cap so a lying header cannot
                // fill memory (her finding 4, 2026-12-23)
                let mut buf = Vec::with_capacity(size.min(MAX_FILE) as usize);
                use std::io::Read;
                if entry.take(MAX_FILE + 1).read_to_end(&mut buf).is_err() || buf.len() as u64 > MAX_FILE || std::fs::write(&out, &buf).is_err() {
                    let _ = std::fs::remove_dir_all(&tmp);
                    return fail("Could not write the extension");
                }
            }
        }
        let manifest = tmp.join("extension.json");
        let Ok(text) = std::fs::read_to_string(&manifest) else {
            let _ = std::fs::remove_dir_all(&tmp);
            return fail("Not a yPlayer extension: extension.json is missing");
        };
        let Ok(m) = serde_json::from_str::<Value>(&text) else {
            let _ = std::fs::remove_dir_all(&tmp);
            return fail("extension.json is not valid JSON");
        };
        let x = match check(&m, &tmp) {
            Ok(x) => x,
            Err(e) => {
                let _ = std::fs::remove_dir_all(&tmp);
                return Err(e);
            }
        };
        let dest = root().join(&x.id);
        let updated = dest.exists();
        let _ = std::fs::remove_dir_all(&dest);
        if std::fs::rename(&tmp, &dest).is_err() {
            let _ = std::fs::remove_dir_all(&tmp);
            return fail("Could not install the extension");
        }
        self.off.retain(|o| o != &x.id);
        self.save_state();
        *self = Extensions::load();
        Ok(Installed { id: x.id, name: x.name, version: x.version, updated })
    }
}

fn suffix(p: &str) -> String {
    Path::new(p).extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default()
}

/// Extensions.cpp:243 catalogUrl(): where the list of extensions is (VLCR_EXT_CATALOG for a test index)
pub fn catalog_url() -> String {
    std::env::var("VLCR_EXT_CATALOG")
        .unwrap_or_else(|_| "https://raw.githubusercontent.com/stanotermans/vlcmediaplayerv2/main/extensions/index.json".to_string())
}

#[derive(Clone, Default)]
pub struct CatalogEntry {
    pub id: String,
    pub name: String,
    pub version: String,
    pub author: String,
    pub description: String,
    pub download: String,
    pub sha256: String,
    pub size: u64,
    pub types: Vec<String>,
}

/// the catalog and its state, shared with the worker that fetches it
struct CatalogShared {
    /// "", "loading", "ok", or the error
    state: String,
    entries: Vec<CatalogEntry>,
    /// the id being downloaded
    downloading: String,
    /// the last download's answer: (ok, id, error)
    done: Option<(bool, String, String)>,
    /// true when the catalog was fetched from an address rather than read from a file on this machine: a list we
    /// did not write ourselves must not be able to point the download at a local path or a network share
    /// (her finding 3, 2026-12-23)
    remote: bool,
}

fn catalog_state() -> &'static Mutex<CatalogShared> {
    static C: OnceLock<Mutex<CatalogShared>> = OnceLock::new();
    C.get_or_init(|| {
        Mutex::new(CatalogShared { state: String::new(), entries: Vec::new(), downloading: String::new(), done: None, remote: false })
    })
}

pub fn catalog() -> (String, Vec<CatalogEntry>, String, Option<(bool, String, String)>) {
    let s = catalog_state().lock().unwrap_or_else(|e| e.into_inner());
    (s.state.clone(), s.entries.clone(), s.downloading.clone(), s.done.clone())
}

pub fn clear_done() {
    if let Ok(mut s) = catalog_state().lock() {
        s.done = None;
    }
}

/// `Ok` when the text is the catalog's own JSON, `Err` when it is not: a malformed index must reach the page as its
/// error line and a "Try again", the same as an unreachable one - an empty catalog that looks like a fetched one hides
/// the failure (0.8.226).
fn parse_catalog(text: &str) -> Result<Vec<CatalogEntry>, ()> {
    let Ok(v) = serde_json::from_str::<Value>(text) else { return Err(()) };
    if v.get("extensions").and_then(|x| x.as_array()).is_none() {
        return Err(());
    }
    v.get("extensions")
        .and_then(|x| x.as_array())
        .map(|a| {
            a.iter()
                .map(|e| {
                    let g = |k: &str| e.get(k).and_then(|x| x.as_str()).unwrap_or("").to_string();
                    CatalogEntry {
                        id: g("id"),
                        name: g("name"),
                        version: g("version"),
                        author: g("author"),
                        description: g("description"),
                        download: g("download"),
                        sha256: g("sha256").to_lowercase(),
                        size: e.get("size").and_then(|x| x.as_u64()).unwrap_or(0),
                        types: e.get("types").and_then(|x| x.as_array()).map(|t| t.iter().filter_map(|x| x.as_str().map(|s| s.to_string())).collect()).unwrap_or_default(),
                    }
                })
                .collect()
        })
        .ok_or(())
}

/// Extensions.cpp:236 fetchCatalog(): a local index.json (the reference's own way of testing) or the URL
pub fn fetch_catalog(ctx: &egui::Context) {
    {
        let mut s = catalog_state().lock().unwrap_or_else(|e| e.into_inner());
        s.state = "loading".to_string();
    }
    let ctx = ctx.clone();
    std::thread::spawn(move || {
        let url = catalog_url();
        let from_remote = url.starts_with("http://") || url.starts_with("https://");
        let text = if url.starts_with("file://") {
            std::fs::read_to_string(&url[7..]).ok()
        } else if !url.contains("://") || Path::new(&url).exists() {
            std::fs::read_to_string(&url).ok()
        } else {
            let agent = ureq::AgentBuilder::new().timeout(std::time::Duration::from_secs(20)).build();
            match agent.get(&url).call() {
                Ok(r) => {
                    use std::io::Read;
                    let mut buf = Vec::new();
                    r.into_reader().take(16 << 20).read_to_end(&mut buf).ok().map(|_| String::from_utf8_lossy(&buf).to_string())
                }
                Err(_) => None,
            }
        };
        let mut s = catalog_state().lock().unwrap_or_else(|e| e.into_inner());
        s.remote = from_remote;
        match text {
            Some(t) => match parse_catalog(&t) {
                Ok(entries) => {
                    s.entries = entries;
                    s.state = "ok".to_string();
                }
                Err(()) => {
                    s.entries = Vec::new();
                    s.state = "The list of extensions could not be loaded".to_string();
                }
            },
            None => s.state = "The list of extensions could not be loaded".to_string(),
        }
        drop(s);
        ctx.request_repaint();
    });
}

/// Extensions.cpp:251 installFromCatalog(): https or a local file only, the checksum when the catalog gives one,
/// then the same installFile()
pub fn install_from_catalog(ctx: &egui::Context, id: &str) {
    let (_, entries, _, _) = catalog();
    let Some(e) = entries.iter().find(|e| e.id == id).cloned() else { return };
    // Where the catalog came from decides what its download may point at. A remote catalog gets https and nothing
    // else: no file://, no bare path, and so no UNC path that would make Windows authenticate to another machine.
    // A catalog read from a file on this machine keeps the reference's rule - https or a local file - because a
    // share the user put there himself is legitimate (her finding 3, 2026-12-23).
    // a poisoned lock still holds the truth about where the catalog came from; assuming "local" here would let a
    // remote catalog point its download at a file:// or http:// link
    let remote_catalog = catalog_state().lock().map(|s| s.remote).unwrap_or_else(|e| e.into_inner().remote);
    let is_https = e.download.starts_with("https://");
    let is_local = !remote_catalog
        && (e.download.starts_with("file://") || (!e.download.contains("://") && Path::new(&e.download).is_file()));
    if !is_https && !is_local {
        if let Ok(mut s) = catalog_state().lock() {
            s.done = Some((false, id.to_string(), "This extension can't be downloaded".to_string()));
        }
        return;
    }
    {
        let mut s = catalog_state().lock().unwrap_or_else(|e| e.into_inner());
        s.downloading = id.to_string();
        s.done = None;
    }
    let ctx = ctx.clone();
    let id = id.to_string();
    std::thread::spawn(move || {
        let data: Option<Vec<u8>> = if let Some(p) = e.download.strip_prefix("file://") {
            std::fs::read(p).ok()
        } else if !e.download.contains("://") {
            std::fs::read(&e.download).ok()
        } else {
            let agent = ureq::AgentBuilder::new().timeout(std::time::Duration::from_secs(60)).build();
            match agent.get(&e.download).call() {
                Ok(r) => {
                    use std::io::Read;
                    let mut buf = Vec::new();
                    r.into_reader().take(MAX_TOTAL).read_to_end(&mut buf).ok().map(|_| buf)
                }
                Err(_) => None,
            }
        };
        let mut result = (false, id.clone(), String::new());
        match data {
            None => result.2 = "File not found".to_string(),
            Some(bytes) => {
                if e.sha256.is_empty() {
                    // the index published no checksum: the install goes ahead (the add-ons index has none at all),
                    // and the row said so before the button was pressed
                    crate::log::line(&format!("extensions: {} has no checksum in the index, installed without verification", e.id));
                }
                if !e.sha256.is_empty() {
                    use sha2::{Digest, Sha256};
                    let got = Sha256::digest(&bytes);
                    let hex: String = got.iter().map(|b| format!("{b:02x}")).collect();
                    if !hex.eq_ignore_ascii_case(e.sha256.trim()) {
                        result.2 = "The download is damaged (its checksum doesn't match)".to_string();
                    }
                }
                if result.2.is_empty() {
                    let file = root().join(".download.velaext");
                    let _ = std::fs::create_dir_all(root());
                    if std::fs::write(&file, &bytes).is_err() {
                        result.2 = "Could not write the extension".to_string();
                    } else {
                        let mut ex = Extensions::load();
                        match ex.install_file(&file) {
                            Ok(_) => result.0 = true,
                            Err(err) => result.2 = err,
                        }
                        let _ = std::fs::remove_file(&file);
                    }
                }
            }
        }
        {
            let mut s = catalog_state().lock().unwrap_or_else(|e| e.into_inner());
            s.downloading.clear();
            s.done = Some(result);
        }
        ctx.request_repaint();
    });
}

/// Extensions.cpp collect("themes"): one entry per theme of the enabled extensions
#[derive(Clone, Default)]
pub struct ExtTheme {
    pub key: String,
    pub name: String,
    pub base: String,
    pub accent: String,
    pub colors: Vec<(String, String)>,
}

/// Extensions.cpp collect("soundfonts"): one entry per SoundFont of the enabled extensions
#[derive(Clone, Default)]
pub struct ExtSoundfont {
    pub name: String,
    pub file: String,
}

pub fn soundfonts_of(exts: &[Ext]) -> Vec<ExtSoundfont> {
    let mut out = Vec::new();
    for x in exts.iter().filter(|x| x.enabled) {
        for f in x.contributes.get("soundfonts").and_then(|v| v.as_array()).cloned().unwrap_or_default() {
            let g = |k: &str| f.get(k).and_then(|v| v.as_str()).unwrap_or("").to_string();
            out.push(ExtSoundfont { name: g("name"), file: g("file") });
        }
    }
    out
}

pub fn themes_of(exts: &[Ext]) -> Vec<ExtTheme> {
    let mut out = Vec::new();
    for x in exts.iter().filter(|x| x.enabled) {
        for t in x.contributes.get("themes").and_then(|v| v.as_array()).cloned().unwrap_or_default() {
            let g = |k: &str| t.get(k).and_then(|v| v.as_str()).unwrap_or("").to_string();
            let colors = t
                .get("colors")
                .and_then(|v| v.as_object())
                .map(|o| o.iter().map(|(k, v)| (k.clone(), v.as_str().unwrap_or("").to_string())).collect())
                .unwrap_or_default();
            out.push(ExtTheme { key: g("key"), name: g("name"), base: g("base"), accent: g("accent"), colors });
        }
    }
    out
}
