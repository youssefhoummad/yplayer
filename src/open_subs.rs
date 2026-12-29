//! subtitles.cpp's OpenSubtitles.com client: the network half of the reference's `Subs` class.
//!
//! Everything here is the reference's own shape, request for request (qt/src/subtitles.cpp:249-400): the same base
//! URL, the same three headers, the same bearer token on every route but /login, the same 20 s and 30 s transfer
//! timeouts, the same query parameters (sorted, lower-cased, spaces as `+`), the same movie hash, the same error
//! mapping by HTTP status, and the same file name for a downloaded subtitle.
//!
//! The session lives in the app's data folder as opensubtitles.json - the token, the user's name and the base URL -
//! and a token whose JWT has run out is not offered to OpenSubtitles (#121: the reference refuses to show someone as
//! logged in while every download asks them to log in again).

use std::io::Read;
use std::path::{Path, PathBuf};

use serde_json::{json, Value};

/// subtitles.cpp's default base; a login may hand back another one (`base_url`).
pub const BASE: &str = "https://api.opensubtitles.com/api/v1";

/// The key this build carries. The reference's release workflow writes it into `keys.json` from a GitHub secret; the
/// port has no such workflow and the package is a single `yplayer.exe`, so the key is compiled in here and a
/// `keys.json` beside the program (or `OPENSUBTITLES_API_KEY`) overrides it when one is there.
/// It is handed to the compiler at build time (`YPLAYER_OS_KEY=... cargo build`), never written in this file: the
/// source is what stays on disk and can be shared, and a key spelled out here would travel with it.
pub const DEFAULT_KEY: &str = match option_env!("YPLAYER_OS_KEY") {
    Some(k) => k,
    None => "",
};

/// The reference's own API key rule, then this build's own key: OPENSUBTITLES_API_KEY trimmed, else keys.json beside
/// the program, else the key compiled in above.
pub fn key() -> Option<String> {
    if let Ok(k) = std::env::var("OPENSUBTITLES_API_KEY") {
        let k = k.trim().to_string();
        if !k.is_empty() {
            return Some(k);
        }
    }
    if let Some(k) = std::env::current_exe().ok().and_then(|e| e.parent().map(|d| d.to_path_buf())).and_then(|dir| {
        let text = std::fs::read_to_string(dir.join("keys.json")).ok()?;
        let v: Value = serde_json::from_str(&text).ok()?;
        let k = v.get("opensubtitles")?.as_str()?.trim().to_string();
        if k.is_empty() {
            None
        } else {
            Some(k)
        }
    }) {
        return Some(k);
    }
    if DEFAULT_KEY.trim().is_empty() {
        None
    } else {
        Some(DEFAULT_KEY.trim().to_string())
    }
}

/// One error as the dialog shows it: the code the QML switches on, the server's message, and the HTTP status.
pub struct Err {
    pub code: &'static str,
    pub message: String,
    pub status: i32,
}

/// subtitles.cpp `error()`: the code comes from the status, and 401 splits into "login" and "auth".
fn err_from(status: i32, message: &str, json: &Value) -> Err {
    let e = if message == "nokey" {
        "nokey"
    } else if status == 401 {
        if message.to_lowercase().contains("token") {
            "login"
        } else {
            "auth"
        }
    } else if status == 406 {
        "limit"
    } else if status == 429 {
        "busy"
    } else if status > 0 {
        "server"
    } else {
        "network"
    };
    let _ = json;
    Err { code: e, message: message.to_string(), status }
}

/// SearchSubs.qml's `errors`, word for word, and the reference's errorText() rules on top of them.
pub fn error_text(e: &Err) -> String {
    let (t, code) = match e.code {
        "nokey" => ("Online subtitle search is not available in this build.", e.code),
        "auth" => ("OpenSubtitles did not accept the login. Check your username and password.", e.code),
        "limit" => ("Download limit reached for today. It resets at midnight (UTC).", e.code),
        "login" => ("Log in with a free OpenSubtitles.com account to download subtitles.", e.code),
        "expired" => ("Your OpenSubtitles login has ended. Log in again to download subtitles.", e.code),
        "busy" => ("OpenSubtitles is busy right now. Try again in a moment.", e.code),
        "network" => ("Could not reach OpenSubtitles.", e.code),
        "write" => ("Could not save the subtitle file.", e.code),
        _ => ("OpenSubtitles answered with an error.", e.code),
    };
    let msg = e.message.trim();
    if code == "server" {
        return format!("{t} (HTTP {}{})", e.status, if msg.is_empty() { String::new() } else { format!(": {msg}") });
    }
    if code == "network" && !msg.is_empty() {
        return format!("{t} {msg}");
    }
    t.to_string()
}

/// subtitles.cpp `networkReason()`: why OpenSubtitles could not be reached, in the reference's words.
fn network_reason(e: &ureq::Error) -> String {
    match e {
        ureq::Error::Transport(t) => {
            let text = t.to_string();
            let low = text.to_lowercase();
            if low.contains("dns") || low.contains("resolve") || low.contains("name") {
                "The address api.opensubtitles.com was not found. Some internet providers block it: another DNS server (such as 1.1.1.1) or a VPN can help.".to_string()
            } else if low.contains("refused") || low.contains("closed") || low.contains("connect") {
                "The connection was refused. A firewall, or your internet provider, may block api.opensubtitles.com.".to_string()
            } else if low.contains("timed out") || low.contains("timeout") {
                "OpenSubtitles did not answer in time.".to_string()
            } else if low.contains("tls") || low.contains("ssl") || low.contains("certificate") {
                format!("No secure connection was possible. A virus scanner, or your internet provider, may be in between. ({text})")
            } else {
                text
            }
        }
        other => other.to_string(),
    }
}

/// The saved login: opensubtitles.json in the data folder.
#[derive(Default, Clone)]
pub struct Session {
    pub token: String,
    pub user: String,
    pub base: String,
    pub expired: bool,
}

fn session_file() -> PathBuf {
    crate::settings::data_dir().join("opensubtitles.json")
}

/// A name in `dir` that nothing is using yet: `name` itself, or `name` with `-1`, `-2` ... before its extension.
/// `name` is "{stem}.{lang}.{ext}" and always carries its two dots; a name that somehow has none appends the number
/// with no extension rather than taking the program down.
/// The language code as it may appear in a file name: the API sends "ar", "pt-BR", sometimes "ar/2"; nothing but
/// latin letters, digits and the dash survives, and 16 of them at most.
fn safe_lang(lang: &str) -> String {
    let s: String = lang.to_lowercase().chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-').take(16).collect();
    if s.is_empty() { "xx".to_string() } else { s }
}

fn unique_name(dir: &Path, name: &str) -> std::path::PathBuf {
    let mut out = dir.join(name);
    if !out.exists() {
        return out;
    }
    let (base, ext) = match name.rsplit_once('.') {
        Some((b, e)) => (b.to_string(), Some(e.to_string())),
        None => (name.to_string(), None),
    };
    let mut n = 1;
    while out.exists() {
        out = match &ext {
            Some(e) => dir.join(format!("{base}-{n}.{e}")),
            None => dir.join(format!("{base}-{n}")),
        };
        n += 1;
    }
    out
}

impl Session {
    /// subtitles.cpp's constructor: read the file, and drop a token whose JWT has run out.
    pub fn load() -> Self {
        let mut s = Session { base: BASE.to_string(), ..Default::default() };
        let Ok(text) = std::fs::read_to_string(session_file()) else { return s };
        let Ok(v) = serde_json::from_str::<Value>(&text) else { return s };
        if let Some(b) = v.get("base").and_then(|b| b.as_str()) {
            s.base = b.to_string();
        }
        s.token = v.get("token").and_then(|t| t.as_str()).unwrap_or("").to_string();
        s.user = v.get("user").and_then(|u| u.get("name")).and_then(|n| n.as_str()).unwrap_or("").to_string();
        if s.token.is_empty() {
            s.user.clear();
        }
        // #121: the token is a JWT; one that has run out is not offered to OpenSubtitles
        if let Some(exp) = jwt_exp(&s.token) {
            let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0);
            if exp > 0 && exp <= now + 60 {
                crate::log::line(&format!("OpenSubtitles: the saved login expired at {exp}"));
                s.token.clear();
                s.user.clear();
                s.expired = true;
            }
        }
        s
    }

    pub fn save(&self) {
        let mut o = json!({ "base": self.base });
        if !self.user.is_empty() {
            o["user"] = json!({ "name": self.user });
        }
        if !self.token.is_empty() {
            o["token"] = json!(self.token);
        }
        let _ = crate::proc::write_atomic(&session_file(), &o.to_string());
    }

    /// dropSession(): the login is gone, and the dialog says so.
    pub fn drop(&mut self, why: &str) {
        crate::log::line(&format!("OpenSubtitles: {why}"));
        self.token.clear();
        self.user.clear();
        self.expired = true;
        let _ = std::fs::remove_file(session_file());
    }
}

/// The `exp` claim of a JWT, if the token carries one.
pub fn jwt_exp(token: &str) -> Option<i64> {
    let part = token.split('.').nth(1)?;
    let bytes = b64url(part)?;
    let v: Value = serde_json::from_slice(&bytes).ok()?;
    v.get("exp")?.as_i64()
}

fn b64url(s: &str) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    let mut buf = 0u32;
    let mut bits = 0u32;
    for c in s.bytes() {
        let v = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'-' | b'+' => 62,
            b'_' | b'/' => 63,
            b'=' => break,
            _ => return None,
        } as u32;
        buf = (buf << 6) | v;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((buf >> bits) as u8);
        }
    }
    Some(out)
}

/// subtitles.cpp `api()`: one request, its status, its JSON and its message.
fn api(session: &Session, key: &str, method: &str, route: &str, body: Option<Value>, timeout_s: u64) -> (i32, Value, String) {
    let agent = ureq::AgentBuilder::new().timeout(std::time::Duration::from_secs(timeout_s)).build();
    let url = format!("{}{}", session.base, route);
    let mut req = agent
        .request(method, &url)
        .set("Api-Key", key)
        .set("User-Agent", &format!("Vela Player v{}", env!("CARGO_PKG_VERSION")))
        .set("Accept", "application/json");
    if !session.token.is_empty() && route != "/login" {
        req = req.set("Authorization", &format!("Bearer {}", session.token));
    }
    let sent = match &body {
        Some(b) => req.set("Content-Type", "application/json").send_string(&b.to_string()),
        None => req.call(),
    };
    let (status, text) = match sent {
        Ok(resp) => {
            let st = resp.status() as i32;
            (st, resp.into_string().unwrap_or_default())
        }
        Err(ureq::Error::Status(code, resp)) => {
            let st = code as i32;
            (st, resp.into_string().unwrap_or_default())
        }
        Err(e) => {
            let why = network_reason(&e);
            crate::log::line(&format!("OpenSubtitles: {url}: {why}"));
            return (-2, Value::Null, why);
        }
    };
    let json: Value = serde_json::from_str(&text).unwrap_or(Value::Null);
    let mut message = json.get("message").and_then(|m| m.as_str()).unwrap_or("").to_string();
    if message.is_empty() {
        if let Some(errors) = json.get("errors").and_then(|e| e.as_array()) {
            message = errors.iter().filter_map(|e| e.as_str()).collect::<Vec<_>>().join(", ");
        }
    }
    if status >= 400 {
        crate::log::line(&format!("OpenSubtitles: {url}: HTTP {status}, {message}"));
    }
    (status, json, message)
}

fn ok(status: i32) -> bool {
    (200..300).contains(&status)
}

/// subtitles.cpp's query encoding: everything but the unreserved characters, `,` and ` `, then spaces as `+`.
fn enc(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' | b',' => out.push(b as char),
            b' ' => out.push('+'),
            other => out.push_str(&format!("%{other:02X}")),
        }
    }
    out
}

/// OpenSubtitles' file hash: the size plus the 64-bit sums of the first and last 64 KB.
pub fn movie_hash(path: &Path) -> Option<String> {
    let meta = std::fs::metadata(path).ok()?;
    let size = meta.len();
    let chunk = 65536u64;
    if size < chunk {
        return None;
    }
    let mut f = std::fs::File::open(path).ok()?;
    let mut buf = Vec::with_capacity((chunk * 2) as usize);
    let mut head = vec![0u8; chunk as usize];
    f.read_exact(&mut head).ok()?;
    buf.extend_from_slice(&head);
    use std::io::Seek;
    f.seek(std::io::SeekFrom::Start(size - chunk)).ok()?;
    let mut tail = vec![0u8; chunk as usize];
    f.read_exact(&mut tail).ok()?;
    buf.extend_from_slice(&tail);
    let mut h = size;
    let mut i = 0;
    while i + 8 <= buf.len() {
        let mut v = [0u8; 8];
        v.copy_from_slice(&buf[i..i + 8]);
        h = h.wrapping_add(u64::from_le_bytes(v));
        i += 8;
    }
    Some(format!("{h:016x}"))
}

/// subtitles.cpp `search()`: the parameters, the request, and the rows the dialog draws.
pub fn search(session: &Session, key: &str, query: &str, langs: &str, src: &str) -> Result<Vec<crate::ui::search_subs::Row>, Err> {
    let mut p: std::collections::BTreeMap<String, String> = std::collections::BTreeMap::new();
    if !src.is_empty() && !src.starts_with("http://") && !src.starts_with("https://") {
        if let Some(h) = movie_hash(Path::new(src)) {
            p.insert("moviehash".to_string(), h);
        }
    }
    if !query.is_empty() {
        let q: String = query.chars().take(200).collect();
        p.insert("query".to_string(), q.to_lowercase());
    }
    if !langs.is_empty() {
        let mut l: Vec<String> = langs
            .to_lowercase()
            .split(|c: char| c == ',' || c.is_whitespace())
            .filter(|s| !s.is_empty())
            .map(|s| s.to_string())
            .collect();
        l.sort();
        p.insert("languages".to_string(), l.join(","));
    }
    p.insert("order_by".to_string(), "download_count".to_string());
    let q: Vec<String> = p.iter().map(|(k, v)| format!("{k}={}", enc(v))).collect();
    let (status, json, message) = api(session, key, "GET", &format!("/subtitles?{}", q.join("&")), None, 20);
    if !ok(status) {
        return Err(err_from(status, &message, &json));
    }
    Ok(parse_search(&json))
}

/// The rows of a /subtitles answer, as `SearchSubs.qml`'s model reads them. Its own function so a recorded answer
/// can be checked without the network (tests/data/opensubtitles-search.json).
pub fn parse_search(json: &Value) -> Vec<crate::ui::search_subs::Row> {
    let mut out = Vec::new();
    for d in json.get("data").and_then(|d| d.as_array()).cloned().unwrap_or_default() {
        let a = &d["attributes"];
        let Some(f) = a.get("files").and_then(|f| f.as_array()).and_then(|f| f.first()) else { continue };
        let release = a.get("release").and_then(|r| r.as_str()).unwrap_or("");
        let file = f.get("file_name").and_then(|n| n.as_str()).unwrap_or("").to_string();
        let fd = &a["feature_details"];
        let title = match fd.get("title").and_then(|t| t.as_str()) {
            Some(t) if !t.is_empty() => t.to_string(),
            _ => fd.get("movie_name").and_then(|t| t.as_str()).unwrap_or("").to_string(),
        };
        out.push(crate::ui::search_subs::Row {
            name: if release.is_empty() { file.clone() } else { release.to_string() },
            file,
            lang: a.get("language").and_then(|l| l.as_str()).unwrap_or("").to_string(),
            title,
            year: fd.get("year").map(|y| y.to_string().trim_matches('"').to_string()).unwrap_or_default(),
            downloads: a.get("download_count").and_then(|d| d.as_u64()).unwrap_or(0),
            fits: a.get("moviehash_match").and_then(|m| m.as_bool()).unwrap_or(false),
            hi: a.get("hearing_impaired").and_then(|m| m.as_bool()).unwrap_or(false),
            file_id: f.get("file_id").and_then(|i| i.as_u64()).unwrap_or(0),
        });
        if out.len() >= 60 {
            break;
        }
    }
    out
}


/// subtitles.cpp `download()`: the file id becomes a link, the link becomes a file next to the video when it can.
pub fn download(session: &mut Session, key: &str, file_id: u64, src: &str, lang: &str) -> Result<(PathBuf, Option<u64>), Err> {
    if session.token.is_empty() {
        // OpenSubtitles only allows downloads with a (free) account
        return Err(Err { code: "login", message: String::new(), status: 0 });
    }
    let (status, json, message) = api(session, key, "POST", "/download", Some(json!({ "file_id": file_id })), 20);
    if status == 401 && !session.token.is_empty() {
        session.drop(&format!("the login was refused ({message})"));
        return Err(Err { code: "expired", message, status });
    }
    if !ok(status) {
        return Err(err_from(status, &message, &json));
    }
    let link = json.get("link").and_then(|l| l.as_str()).unwrap_or("").to_string();
    if link.is_empty() {
        return Err(Err { code: "network", message, status });
    }
    let remaining = json.get("remaining").and_then(|r| r.as_u64());
    let agent = ureq::AgentBuilder::new().timeout(std::time::Duration::from_secs(30)).build();
    let data = match agent.get(&link).call() {
        Ok(resp) => {
            let mut buf = Vec::new();
            // a subtitle file is a few kilobytes; 64 MB is a ceiling no real one reaches, and it keeps a broken or
            // hostile server from filling memory with an endless body
            if resp.into_reader().take(64 * 1024 * 1024).read_to_end(&mut buf).is_err() {
                return Err(Err { code: "network", message: String::new(), status: 0 });
            }
            buf
        }
        Err(e) => return Err(Err { code: "network", message: network_reason(&e), status: 0 }),
    };
    let file_name = json.get("file_name").and_then(|f| f.as_str()).unwrap_or("");
    let ext = file_name
        .rsplit_once('.')
        .map(|(_, e)| e.to_lowercase())
        .filter(|e| ["srt", "vtt", "ass", "ssa", "sub"].contains(&e.as_str()))
        .unwrap_or_else(|| "srt".to_string());
    let local = !src.is_empty() && !src.starts_with("http://") && !src.starts_with("https://");
    let stem = if local {
        Path::new(src).file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "subtitle".to_string())
    } else {
        "subtitle".to_string()
    };
    let name = format!("{stem}.{}.{ext}", safe_lang(lang));
    let mut dirs: Vec<PathBuf> = Vec::new();
    if local {
        if let Some(p) = Path::new(src).parent() {
            dirs.push(p.to_path_buf());
        }
    }
    dirs.push(crate::settings::data_dir().join("subtitles"));
    for dir in dirs {
        let _ = std::fs::create_dir_all(&dir);
        let out = unique_name(&dir, &name);
        if std::fs::write(&out, &data).is_ok() {
            return Ok((out, remaining));
        }
    }
    Err(Err { code: "write", message: String::new(), status: 0 })
}

/// subtitles.cpp `login()`: the token, the user's name, and the base URL the login hands back.
pub fn login(session: &mut Session, key: &str, user: &str, password: &str) -> Result<(), Err> {
    let (status, json, message) = api(session, key, "POST", "/login", Some(json!({ "username": user, "password": password })), 20);
    if !ok(status) {
        return Err(err_from(status, &message, &json));
    }
    session.token = json.get("token").and_then(|t| t.as_str()).unwrap_or("").to_string();
    session.expired = false;
    session.user = json
        .get("user")
        .and_then(|u| u.get("username"))
        .and_then(|n| n.as_str())
        .map(|s| s.to_string())
        .unwrap_or_else(|| user.to_string());
    if let Some(b) = json.get("base_url").and_then(|b| b.as_str()) {
        if !b.is_empty() {
            let trimmed = b.trim_start_matches("https://").trim_start_matches("http://").trim_end_matches('/');
            session.base = format!("https://{trimmed}/api/v1");
        }
    }
    session.save();
    Ok(())
}

/// subtitles.cpp `logout()`: tell the server, then forget the session.
pub fn logout(session: &mut Session, key: &str) {
    if !session.token.is_empty() {
        let _ = api(session, key, "DELETE", "/logout", None, 20);
    }
    session.token.clear();
    session.user.clear();
    session.expired = false;
    session.base = BASE.to_string();
    let _ = std::fs::remove_file(session_file());
}

#[cfg(test)]
mod unique_name_tests {
    use super::unique_name;

    fn dir(tag: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("yplayer-unique-{}-{tag}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn a_free_name_is_used_as_it_is() {
        let d = dir("free");
        assert_eq!(unique_name(&d, "clip.ar.srt"), d.join("clip.ar.srt"));
    }

    #[test]
    fn a_taken_name_gets_a_number_before_its_extension() {
        let d = dir("taken");
        std::fs::write(d.join("clip.ar.srt"), b"x").unwrap();
        assert_eq!(unique_name(&d, "clip.ar.srt"), d.join("clip.ar-1.srt"));
        std::fs::write(d.join("clip.ar-1.srt"), b"x").unwrap();
        assert_eq!(unique_name(&d, "clip.ar.srt"), d.join("clip.ar-2.srt"));
    }

    #[test]
    fn a_name_without_a_dot_gets_the_number_and_no_extension() {
        let d = dir("nodot");
        std::fs::write(d.join("subtitle"), b"x").unwrap();
        assert_eq!(unique_name(&d, "subtitle"), d.join("subtitle-1"));
    }

    #[test]
    fn a_directory_that_is_not_there_is_not_a_panic() {
        let missing = std::path::Path::new("/nonexistent-yplayer-dir/x");
        assert_eq!(unique_name(missing, "a.b.srt"), missing.join("a.b.srt"));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_query_encoding_is_the_references() {
        assert_eq!(enc("en,nl"), "en,nl");
        assert_eq!(enc("the show"), "the+show");
        assert_eq!(enc("c++"), "c%2B%2B");
        assert_eq!(enc("Amélie"), "Am%C3%A9lie");
    }

    #[test]
    fn a_token_that_has_run_out_is_read_as_expired() {
        // {"exp": 1000000000} -> the payload of a JWT, base64url without padding
        let payload = "eyJleHAiOjEwMDAwMDAwMDB9";
        let token = format!("head.{payload}.sig");
        assert_eq!(jwt_exp(&token), Some(1000000000));
        assert_eq!(jwt_exp("nonsense"), None);
        assert_eq!(jwt_exp("a.b.c"), None);
    }

    #[test]
    fn the_hash_needs_a_file_of_at_least_two_chunks() {
        let small = std::env::temp_dir().join("osub-small.mp4");
        std::fs::write(&small, vec![0u8; 1024]).unwrap();
        assert_eq!(movie_hash(&small), None);
        let _ = std::fs::remove_file(&small);
        let big = std::env::temp_dir().join("osub-big.mp4");
        std::fs::write(&big, vec![7u8; 200_000]).unwrap();
        let h = movie_hash(&big).unwrap();
        assert_eq!(h.len(), 16);
        let _ = std::fs::remove_file(&big);
    }

    #[test]
    fn the_errors_carry_the_references_words() {
        let e = Err { code: "limit", message: String::new(), status: 406 };
        assert_eq!(error_text(&e), "Download limit reached for today. It resets at midnight (UTC).");
        let e = Err { code: "server", message: "boom".into(), status: 500 };
        assert_eq!(error_text(&e), "OpenSubtitles answered with an error. (HTTP 500: boom)");
        assert_eq!(err_from(401, "token is expired", &Value::Null).code, "login");
        assert_eq!(err_from(401, "bad password", &Value::Null).code, "auth");
        assert_eq!(err_from(-2, "no route", &Value::Null).code, "network");
    }
}

#[cfg(test)]
mod search_fixture_tests {
    /// A recorded /subtitles answer, checked against the rows the dialog draws: language, name, downloads, year, the
    /// hash match, the hearing-impaired flag and the file id. The real search needs an API key this box does not
    /// have, so this is the proof of the parsing and of what the rows carry.
    #[test]
    fn the_recorded_answer_becomes_the_rows_the_dialog_shows() {
        let text = std::fs::read_to_string("tests/data/opensubtitles-search.json").expect("the fixture");
        let json: serde_json::Value = serde_json::from_str(&text).unwrap();
        let rows = super::parse_search(&json);
        assert_eq!(rows.len(), 3, "three subtitles in the answer");
        assert_eq!(rows[0].lang, "en");
        assert_eq!(rows[0].downloads, 48213);
        assert!(rows[0].fits, "the hash matches the playing file");
        assert_eq!(rows[0].file_id, 900001);
        assert_eq!(rows[0].title, "The Movie");
        assert_eq!(rows[0].year, "2019");
        assert_eq!(rows[0].name, "The.Movie.2019.1080p.WEB-DL.x264-GROUP");
        assert_eq!(rows[1].lang, "ar");
        assert!(!rows[1].fits);
        assert_eq!(rows[2].lang, "fr");
        assert!(rows[2].hi, "the hearing-impaired flag comes through");
        // no release name: the file name is the row's name, as the reference falls back
        assert_eq!(rows[2].name, "The.Movie.2019.fr.srt");
        assert_eq!(rows[2].year, "2019", "a year given as a string still reads");
    }
}
