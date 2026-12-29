// Channels.cpp: the TV channel lists (.m3u), by group, with a search and favourites. The lists are not part of the
// library: they are read on their own and kept in channels.json beside the settings.
use std::path::{Path, PathBuf};

use serde_json::json;

#[derive(Clone, Default)]
pub struct Channel {
    pub name: String,
    pub url: String,
    pub logo: String,
    /// the first group of `groups`, which is the one the column lists it under
    pub group: String,
    pub groups: Vec<String>,
    pub radio: bool,
    pub user_agent: String,
    pub referrer: String,
}

#[derive(Clone, Default)]
pub struct List {
    pub id: String,
    pub name: String,
    /// the link or the file the list is read from
    pub source: String,
    pub channels: Vec<Channel>,
    pub error: String,
    /// when the list was last read (ms since the epoch), the reference's `updated`
    pub updated: i64,
    pub busy: bool,
    /// ChannelsView.qml:16 / channels.cpp:235: the id of the extension whose channel list this is, empty for a list
    /// added by hand - which is what keeps a hand-added list safe when an extension goes away
    pub ext: String,
}

#[derive(Default)]
pub struct Channels {
    pub lists: Vec<List>,
    /// the list on screen, or "fav" for the favourites
    pub list: String,
    pub group: String,
    pub query: String,
    pub favourites: Vec<String>,
}

fn is_web(s: &str) -> bool {
    let l = s.to_lowercase();
    l.starts_with("http://") || l.starts_with("https://") || l.starts_with("rtmp://") || l.starts_with("rtsp://") || l.starts_with("udp://")
}

/// An address that would be read from this machine or from a share rather than fetched: `file:`, a UNC path, or a
/// protocol-relative `//host/path`.
fn points_inside(u: &str) -> bool {
    let l = u.trim_start().to_lowercase();
    l.starts_with("file:") || l.starts_with("\\\\") || l.starts_with("//")
}

fn is_stream(url: &str) -> bool {
    match url.find("://") {
        Some(i) if i > 0 => {
            let s = url[..i].to_lowercase();
            matches!(s.as_str(), "http" | "https" | "rtmp" | "rtsp" | "rtp" | "udp" | "mms" | "mmsh" | "ftp" | "srt" | "rist" | "file")
        }
        _ => false,
    }
}

/// Channels.cpp:59-129 parse(): `#EXTINF:-1 tvg-logo="…" group-title="News;Public",Name`, then maybe `#EXTGRP` or
/// `#EXTVLCOPT`, then the address. The two refusals are the reference's own words for a web page and a single stream.
pub fn parse(raw: &str) -> (Vec<Channel>, String) {
    parse_from(raw, false)
}

/// The same, told where the list came from. A list fetched from an address is not one we wrote: an entry that
/// points at this machine or at a network share (`file:`, `\\server\x`, `//server/x`) is dropped before it can be
/// handed to Windows, which would read the file or authenticate to that server (her finding 3, 2026-12-23). A list
/// read from a file the user chose keeps those entries, because a share he put there himself is his to use.
pub fn parse_from(raw: &str, remote: bool) -> (Vec<Channel>, String) {
    let mut out: Vec<Channel> = Vec::new();
    let mut seen: Vec<String> = Vec::new();
    let text = raw.trim_start_matches('\u{feff}');
    let head = text.chars().take(4000).collect::<String>();
    let head = head.trim_start();
    if head.starts_with('<') || head.starts_with('{') {
        return (out, "This is a web page, not a channel list. Use the link to the .m3u file itself".to_string());
    }
    if text.contains("#EXT-X-TARGETDURATION") || text.contains("#EXT-X-STREAM-INF") {
        return (out, "This is a single stream, not a channel list. Open it with \u{201c}Open network stream\u{201d}".to_string());
    }
    let mut c = Channel::default();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let low = line.to_lowercase();
        if low.starts_with("#extinf:") {
            c = Channel::default();
            let mut logo = String::new();
            let mut group = String::new();
            // key="value", a comma inside the quotes belongs to the value, up to the comma before the name
            let bytes = line.as_bytes();
            let mut i = 8usize;
            while i < bytes.len() && bytes[i] != b',' {
                if bytes[i] != b'"' {
                    i += 1;
                    continue;
                }
                let end = match line[i + 1..].find('"') {
                    Some(e) => i + 1 + e,
                    None => {
                        i += 1;
                        continue;
                    }
                };
                let mut k = i as i64 - 1;
                if k >= 0 && bytes[k as usize] == b'=' {
                    k -= 1;
                }
                let stop = k + 1;
                while k >= 0 && !(bytes[k as usize] as char).is_whitespace() {
                    k -= 1;
                }
                let key = line[(k + 1) as usize..stop as usize].to_lowercase();
                let val = line[i + 1..end].trim().to_string();
                match key.as_str() {
                    "tvg-logo" | "logo" => logo = val,
                    "group-title" => group = val,
                    "tvg-name" => {
                        if c.name.is_empty() {
                            c.name = val
                        }
                    }
                    "http-user-agent" | "user-agent" => c.user_agent = val,
                    "http-referrer" => c.referrer = val,
                    "radio" => c.radio = val.eq_ignore_ascii_case("true"),
                    _ => {}
                }
                i = end + 1;
            }
            if i < bytes.len() {
                let name = line[i + 1..].trim().to_string();
                if !name.is_empty() {
                    c.name = name;
                }
            }
            if is_web(&logo) {
                c.logo = logo;
            }
            for g in group.split(';') {
                let g = g.trim();
                if !g.is_empty() && !c.groups.iter().any(|x| x == g) {
                    c.groups.push(g.to_string());
                }
            }
        } else if low.starts_with("#extgrp:") {
            let g = line[8..].trim().to_string();
            if c.groups.is_empty() && !g.is_empty() {
                c.groups.push(g);
            }
        } else if low.starts_with("#extvlcopt:") {
            // (only these two: a list must not set other options of libVLC)
            let o = line[11..].trim();
            if let Some(v) = o.strip_prefix("http-user-agent=") {
                c.user_agent = v.to_string();
            } else if let Some(v) = o.strip_prefix("http-referrer=") {
                c.referrer = v.to_string();
            }
        } else if !line.starts_with('#') {
            let mut url = line.to_string();
            // Kodi's way: address|User-Agent=…&Referer=…
            if let Some(bar) = url.find('|') {
                let tail = url[bar + 1..].to_string();
                for p in tail.split('&') {
                    let mut kv = p.splitn(2, '=');
                    let k = kv.next().unwrap_or("").to_lowercase();
                    let v = kv.next().unwrap_or("").to_string();
                    if k == "user-agent" {
                        c.user_agent = v;
                    } else if k == "referer" || k == "referrer" {
                        c.referrer = v;
                    }
                }
                url.truncate(bar);
            }
            if is_stream(&url) && !(remote && points_inside(&url)) && !seen.contains(&url) {
                seen.push(url.clone());
                c.url = url;
                if c.name.is_empty() {
                    c.name = c.url.split("://").nth(1).unwrap_or("").split('/').next().unwrap_or("").to_string();
                }
                c.group = c.groups.first().cloned().unwrap_or_default();
                out.push(c);
            }
            c = Channel::default();
        }
    }
    if out.is_empty() {
        return (out, "No channels found in this list".to_string());
    }
    (out, String::new())
}

/// channels.cpp:16: a list over this is "The channel list is too big", and a link is read again after a day
const MAX_LIST: u64 = 64 << 20;
const DAY: i64 = 24 * 3600 * 1000;

/// channels.cpp:41: the fetched copy of a list, under the data directory, so the last good copy shows offline
/// channels.cpp:21 idOf(): an id made from the url, so the same list always gets the same id. The reference uses the
/// first 16 hex of its SHA-1; this is FNV-1a 64 in hex, which is the same idea without a hash dependency.
fn ext_id(source: &str) -> String {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in source.as_bytes() {
        h ^= *b as u64;
        h = h.wrapping_mul(0x100_0000_01b3);
    }
    format!("x{h:016x}")
}

fn cache_path(id: &str) -> PathBuf {
    crate::settings::data_dir().join("channels").join(id)
}

fn now_ms() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0)
}

/// Channels.cpp:177-190 refresh() of a link: 30 s, the VLC user agent (what fetches the streams too; some services
/// refuse browsers), a 64 MB cap, and the reference's own words for a failure (never the reply's text, which holds
/// the link with the user name and password of a paid service).
fn fetch(url: &str) -> Result<String, String> {
    use std::io::Read;
    let agent = ureq::AgentBuilder::new().timeout(std::time::Duration::from_secs(30)).build();
    let resp = match agent.get(url).set("User-Agent", "VLC/3.0.24 LibVLC/3.0.24").call() {
        Ok(r) => r,
        Err(ureq::Error::Status(code, _)) => {
            return Err(format!("The channel list could not be loaded (the server answered {code})"))
        }
        Err(_) => return Err("The channel list could not be loaded. Check the link and your connection".to_string()),
    };
    let mut buf: Vec<u8> = Vec::new();
    if resp.into_reader().take(MAX_LIST + 1).read_to_end(&mut buf).is_err() {
        return Err("The channel list could not be loaded. Check the link and your connection".to_string());
    }
    if buf.len() as u64 > MAX_LIST {
        return Err("The channel list is too big".to_string());
    }
    Ok(String::from_utf8_lossy(&buf).to_string())
}

fn path() -> PathBuf {
    crate::settings::data_dir().join("channels.json")
}

impl Channels {
    pub fn load() -> Self {
        let mut s = Self::default();
        let Ok(text) = std::fs::read_to_string(path()) else { return s };
        let v = match serde_json::from_str::<serde_json::Value>(&text) {
            Ok(v) => v,
            Err(_) => {
                crate::proc::keep_corrupt(&path());
                return s;
            }
        };
        if let Some(fs) = v.get("favourites").and_then(|x| x.as_array()) {
            s.favourites = fs.iter().filter_map(|x| x.as_str().map(|t| t.to_string())).collect();
        }
        if let Some(l) = v.get("list").and_then(|x| x.as_str()) {
            s.list = l.to_string();
        }
        if let Some(ls) = v.get("lists").and_then(|x| x.as_array()) {
            for l in ls {
                let source = l.get("source").and_then(|x| x.as_str()).unwrap_or("").to_string();
                if source.is_empty() {
                    continue;
                }
                let mut list = List {
                    ext: l.get("ext").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                    id: l.get("id").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                    name: l.get("name").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                    source: source.clone(),
                    updated: l.get("updated").and_then(|x| x.as_i64()).unwrap_or(0),
                    ..Default::default()
                };
                // channels.cpp:254 show(): the fetched copy is what shows, not the source
                if let Ok(text) = std::fs::read_to_string(cache_path(&list.id)) {
                    let (ch, err) = parse_from(&text, is_web(&list.source));
                    list.channels = ch;
                    list.error = err;
                }
                s.lists.push(list);
            }
        }
        if s.list.is_empty() {
            s.list = s.lists.first().map(|l| l.id.clone()).unwrap_or_default();
        }
        s
    }

    pub fn save(&self) {
        let ls: Vec<serde_json::Value> = self
            .lists
            .iter()
            // `ext` is saved too: without it a list an extension brought comes back after a restart looking like one
            // added by hand, and the extension could never take it away again (channels.cpp:28 reads it back)
            .map(|l| json!({ "id": l.id, "name": l.name, "source": l.source, "updated": l.updated, "ext": l.ext }))
            .collect();
        let v = json!({ "lists": ls, "favourites": self.favourites, "list": self.list });
        let _ = crate::proc::write_atomic(&path(), &serde_json::to_string(&v).unwrap_or_default());
    }

    pub fn add_file(&mut self, p: &Path) -> bool {
        let source = p.to_string_lossy().to_string();
        if self.lists.iter().any(|l| l.source == source) {
            self.list = self.lists.iter().find(|l| l.source == source).map(|l| l.id.clone()).unwrap_or_default();
            return true;
        }
        let Ok(text) = std::fs::read_to_string(p) else { return false };
        let (channels, error) = parse(&text);
        if channels.is_empty() && !error.is_empty() {
            return false;
        }
        let id = format!("l{}", self.lists.len() + 1);
        let name = p.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| source.clone());
        let cp = cache_path(&id);
        if let Some(d) = cp.parent() {
            let _ = std::fs::create_dir_all(d);
        }
        let _ = std::fs::write(&cp, &text);
        self.lists.push(List { id: id.clone(), name, source, channels, error, updated: now_ms(), busy: false, ext: String::new() });
        self.list = id;
        self.save();
        true
    }

    /// the list on screen, or None when the favourites are (ChannelsView.qml's `info`)
    pub fn current(&self) -> Option<&List> {
        self.lists.iter().find(|l| l.id == self.list)
    }

    /// Channels.cpp:167 refresh(id): the list's error is cleared, the source is read again, and the outcome goes
    /// through received(). A link is fetched; a file is read, over 64 MB is too big and an unopenable one is missing.
    pub fn refresh(&mut self) -> bool {
        let Some(i) = self.lists.iter().position(|l| l.id == self.list) else { return false };
        if self.lists[i].busy {
            return false;
        }
        self.lists[i].busy = true;
        self.lists[i].error.clear();
        let source = self.lists[i].source.clone();
        let res = if is_web(&source) {
            fetch(&source)
        } else {
            let size = std::fs::metadata(&source).map(|m| m.len()).unwrap_or(0);
            if size > MAX_LIST {
                Err("The channel list is too big".to_string())
            } else {
                std::fs::read_to_string(&source).map_err(|_| "File not found".to_string())
            }
        };
        self.received(res)
    }

    /// Channels.cpp:198 received(): an error leaves the list as it was ("the last good copy stays"); a good read is
    /// written to the cache, stamped, parsed, and becomes what shows.
    fn received(&mut self, res: Result<String, String>) -> bool {
        let Some(i) = self.lists.iter().position(|l| l.id == self.list) else { return false };
        self.lists[i].busy = false;
        let text = match res {
            Err(e) => {
                self.lists[i].error = e;
                return false;
            }
            Ok(t) => t,
        };
        let remote = is_web(&self.lists[i].source);
        let (channels, error) = parse_from(&text, remote);
        if !error.is_empty() {
            self.lists[i].error = error;
            return false;
        }
        let cp = cache_path(&self.lists[i].id);
        if let Some(d) = cp.parent() {
            let _ = std::fs::create_dir_all(d);
        }
        let _ = std::fs::write(&cp, &text);
        self.lists[i].updated = now_ms();
        self.lists[i].channels = channels;
        self.lists[i].error.clear();
        self.save();
        true
    }

    /// Channels.cpp:249 setList(): the list shows at once, and a list that was never read or is a day old is read
    /// again while the last copy shows.
    /// ChannelsView.qml:16/19 -> channels.cpp:228-240 syncExtensions(): the extension lists are added if they are not
    /// there yet (a list you added yourself under the same url is left alone), and the ones whose extension is gone are
    /// taken away again. Only lists carrying an extension id are ever removed here.
    pub fn sync_extensions(&mut self, want: &[(String, String, String)]) -> bool {
        let mut changed = false;
        let mut ids: Vec<String> = Vec::new();
        for (name, url, ext) in want {
            let id = ext_id(url);
            ids.push(id.clone());
            // "(there, or you added it yourself)": the reference finds a hand-added list by the same id, because its
            // id is made from the url for every list. This port gives hand-added lists an `l{n}` id, so the url itself
            // is checked too - otherwise the same list added by hand and by an extension would appear twice.
            if self.lists.iter().any(|l| l.id == id || l.source == *url) {
                continue;
            }
            self.lists.push(List {
                id,
                name: name.clone(),
                source: url.clone(),
                channels: Vec::new(),
                error: String::new(),
                updated: 0,
                busy: false,
                ext: ext.clone(),
            });
            changed = true;
        }
        let before = self.lists.len();
        self.lists.retain(|l| l.ext.is_empty() || ids.contains(&l.id));
        if self.lists.len() != before {
            changed = true;
        }
        if changed {
            self.save();
        }
        changed
    }

    pub fn set_list(&mut self, id: String) {
        self.list = id;
        self.group.clear();
        let Some(i) = self.lists.iter().position(|l| l.id == self.list) else { return };
        if self.lists[i].channels.is_empty() || now_ms() - self.lists[i].updated > DAY {
            self.refresh();
        }
    }

    /// Channels.cpp remove(id): the list goes, and the one on screen becomes the first that is left
    pub fn remove_current(&mut self) -> bool {
        let Some(i) = self.lists.iter().position(|l| l.id == self.list) else { return false };
        self.lists.remove(i);
        self.list = self.lists.first().map(|l| l.id.clone()).unwrap_or_default();
        self.group.clear();
        self.save();
        true
    }

    /// Channels.cpp:163 rename(): the trimmed name, an empty one ignored, the file written again
    pub fn rename(&mut self, id: &str, name: &str) -> bool {
        let n = name.trim();
        if n.is_empty() {
            return false;
        }
        let Some(i) = self.lists.iter().position(|l| l.id == id) else { return false };
        self.lists[i].name = n.to_string();
        self.save();
        true
    }

    /// Channels.cpp:140 add(): a file or a link, with an optional name. A link is read through `fetch()` - the same
    /// reader "Load this list again" uses - and a file at once; a list that cannot be read is not kept.
    pub fn add(&mut self, given: &str, name: &str) -> Result<String, String> {
        let mut source = given.trim().to_string();
        if source.to_ascii_lowercase().starts_with("file:") {
            source = source[5..].trim_start_matches("//").to_string();
        }
        if !is_web(&source) {
            let p = std::path::PathBuf::from(&source);
            if !p.is_file() {
                return Err("Enter the link to an .m3u list, or choose a file".to_string());
            }
            source = p.to_string_lossy().to_string();
        } else if url_host(&source).is_empty() {
            return Err("Enter the link to an .m3u list, or choose a file".to_string());
        }
        if let Some(l) = self.lists.iter().find(|l| l.source == source) {
            let id = l.id.clone();
            if !name.trim().is_empty() {
                self.rename(&id, name);
            }
            self.set_list(id.clone());
            return Ok(id);
        }
        let id = format!("l{}", self.lists.len() + 1);
        let label = if !name.trim().is_empty() {
            name.trim().to_string()
        } else if is_web(&source) {
            url_host(&source)
        } else {
            std::path::Path::new(&source).file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| source.clone())
        };
        // channels.cpp:148-156: a fresh list is read at once, and one that cannot be read is not kept
        let text = if is_web(&source) {
            fetch(&source)?
        } else {
            std::fs::read_to_string(&source).map_err(|_| "File not found".to_string())?
        };
        let (channels, error) = parse_from(&text, is_web(&source));
        if !error.is_empty() {
            return Err(error);
        }
        let cp = cache_path(&id);
        if let Some(d) = cp.parent() {
            let _ = std::fs::create_dir_all(d);
        }
        let _ = std::fs::write(&cp, &text);
        self.lists.push(List { id: id.clone(), name: label, source, channels, error, updated: now_ms(), busy: false, ext: String::new() });
        self.list = id.clone();
        self.save();
        Ok(id)
    }

    pub fn lists(&self) -> Vec<(String, String)> {
        self.lists.iter().map(|l| (l.id.clone(), l.name.clone())).collect()
    }

    /// Channels.cpp: the list on screen, the group, and the search
    pub fn all(&self) -> Vec<&Channel> {
        if self.list == "fav" {
            return self.lists.iter().flat_map(|l| l.channels.iter()).filter(|c| self.favourites.contains(&c.url)).collect();
        }
        match self.lists.iter().find(|l| l.id == self.list) {
            Some(l) => l.channels.iter().collect(),
            None => Vec::new(),
        }
    }

    pub fn total(&self) -> usize {
        self.all().len()
    }

    pub fn groups(&self) -> Vec<(String, usize)> {
        let mut out: Vec<(String, usize)> = Vec::new();
        for c in self.all() {
            let g = c.group.clone();
            match out.iter_mut().find(|(n, _)| *n == g) {
                Some(e) => e.1 += 1,
                None => out.push((g, 1)),
            }
        }
        out
    }

    pub fn view(&self) -> Vec<&Channel> {
        let q = self.query.trim().to_lowercase();
        self.all()
            .into_iter()
            .filter(|c| self.group.is_empty() || c.groups.iter().any(|g| *g == self.group))
            .filter(|c| q.is_empty() || c.name.to_lowercase().contains(&q) || c.group.to_lowercase().contains(&q))
            .collect()
    }

    pub fn is_favourite(&self, url: &str) -> bool {
        self.favourites.iter().any(|u| u == url)
    }

    pub fn toggle_favourite(&mut self, url: &str) {
        if let Some(i) = self.favourites.iter().position(|u| u == url) {
            self.favourites.remove(i);
        } else {
            self.favourites.push(url.to_string());
        }
        self.save();
    }
}

/// QUrl(where).host() for the default name of a link: the authority without its user info or port
fn url_host(url: &str) -> String {
    let rest = url.split("://").nth(1).unwrap_or("");
    let host = rest.split('/').next().unwrap_or("");
    let host = host.rsplit('@').next().unwrap_or(host);
    host.split(':').next().unwrap_or(host).to_string()
}
