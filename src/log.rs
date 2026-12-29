// The log: a line-per-event file next to the program, because a Windows GUI build has no console to print to.
//
// The reference does the same (Settings → General → Save a log, and System::mark for the start-up timeline);
// here it is always on, since the only way to see what a build did on a machine that is not mine is this file.
use std::io::Write;
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};

static SINK: OnceLock<Mutex<Option<std::fs::File>>> = OnceLock::new();
static PATH: OnceLock<PathBuf> = OnceLock::new();

/// Starts the log: yplayer.log next to the exe, or in the temp folder when that cannot be written.
pub fn init() -> PathBuf {
    let mut candidates: Vec<PathBuf> = Vec::new();
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            candidates.push(dir.join("yplayer.log"));
        }
    }
    candidates.push(std::env::temp_dir().join("yplayer.log"));
    let mut chosen = candidates.last().cloned().unwrap_or_else(|| PathBuf::from("yplayer.log"));
    for path in candidates {
        if let Ok(file) = std::fs::OpenOptions::new().create(true).append(true).open(&path) {
            let _ = SINK.set(Mutex::new(Some(file)));
            chosen = path;
            break;
        }
    }
    let _ = SINK.set(Mutex::new(None));
    let _ = PATH.set(chosen.clone());
    let hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        line(&format!("PANIC: {info}"));
        hook(info);
    }));
    chosen
}

pub fn path() -> Option<&'static PathBuf> {
    PATH.get()
}

/// Her ceiling, 23 December 2026: when the file passes 2 MB it is removed and a fresh one starts in its place - no
/// copy kept. The first line of the new file says so, so a reader is never puzzled by the gap.
const MAX_BYTES: u64 = 2 * 1024 * 1024;

fn stamp_now() -> f64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs_f64())
        .unwrap_or(0.0)
}

/// Past the ceiling: the old file goes, a new one starts, and its first line says what happened.
fn at_ceiling() -> Option<std::fs::File> {
    let path = PATH.get()?;
    let _ = std::fs::remove_file(path);
    let mut file = std::fs::OpenOptions::new().create(true).append(true).open(path).ok()?;
    let _ = writeln!(file, "{:.3} log: the previous log was removed at the 2 MB ceiling", stamp_now());
    let _ = file.flush();
    Some(file)
}

/// What may not appear in a log line, whatever the caller passes: the credentials inside a URL, the value of any
/// query parameter that names a secret, and anything shaped like a bearer token or a JWT. A log is a file that gets
/// handed to another person, so this is done here, once, at the point of writing (her finding 5, 2026-12-23).
pub fn redact(text: &str) -> String {
    const SECRET: [&str; 12] = [
        "password", "passwd", "pass", "pwd", "username", "user", "login", "token", "api_key", "apikey", "key", "secret",
    ];
    let mut out = String::with_capacity(text.len());
    let b = text.as_bytes();
    let mut i = 0;
    while i < b.len() {
        // a URL's authority: scheme://user:pass@host - the userinfo goes, the host stays
        if b[i..].starts_with(b"://") {
            out.push_str("://");
            let start = i + 3;
            let mut end = start;
            while end < b.len() && !matches!(b[end], b'/' | b'?' | b'#' | b' ' | b'"' | b'\'') {
                end += 1;
            }
            let authority = &text[start..end];
            match authority.rfind('@') {
                Some(at) => {
                    out.push_str("***@");
                    out.push_str(&authority[at + 1..]);
                }
                None => out.push_str(authority),
            }
            i = end;
            continue;
        }
        // a query parameter that names a secret: keep the name, drop the value
        if b[i] == b'?' || b[i] == b'&' {
            let mark = b[i];
            let mut end = i + 1;
            while end < b.len() && !matches!(b[end], b'&' | b'#' | b' ' | b'"' | b'\'') {
                end += 1;
            }
            let pair = &text[i + 1..end];
            out.push(mark as char);
            match pair.find('=') {
                Some(eq) => {
                    let name = pair[..eq].to_ascii_lowercase();
                    out.push_str(&pair[..eq]);
                    out.push('=');
                    if SECRET.contains(&name.as_str()) {
                        out.push_str("***");
                    } else {
                        out.push_str(&pair[eq + 1..]);
                    }
                }
                None => out.push_str(pair),
            }
            i = end;
            continue;
        }
        // a JWT: three base64url runs separated by dots, the first always starting eyJ
        if b[i..].starts_with(b"eyJ") {
            let mut end = i;
            let mut dots = 0;
            while end < b.len() && (b[end].is_ascii_alphanumeric() || matches!(b[end], b'_' | b'-' | b'.')) {
                if b[end] == b'.' {
                    dots += 1;
                }
                end += 1;
            }
            if dots >= 2 && end - i > 20 {
                out.push_str("***");
                i = end;
                continue;
            }
        }
        // "Bearer <anything>" - the token after the word goes, whatever its shape
        if b[i..].starts_with(b"Bearer ") || b[i..].starts_with(b"bearer ") {
            out.push_str(&text[i..i + 7]);
            let mut end = i + 7;
            while end < b.len() && !matches!(b[end], b' ' | b'"' | b',' | b')' | b'\n') {
                end += 1;
            }
            out.push_str("***");
            i = end;
            continue;
        }
        // advance one whole character, never into the middle of one
        let step = text[i..].chars().next().map(|c| c.len_utf8()).unwrap_or(1);
        out.push_str(&text[i..i + step]);
        i += step;
    }
    out
}

pub fn line(text: &str) {
    let text = &redact(text);
    let stamp = stamp_now();
    if let Some(sink) = SINK.get() {
        if let Ok(mut guard) = sink.lock() {
            // one fstat on the open handle, and only when the next line would cross the ceiling does the file change
            let over = guard
                .as_ref()
                .and_then(|f| f.metadata().ok())
                .map(|m| m.len() + text.len() as u64 + 24 > MAX_BYTES)
                .unwrap_or(false);
            if over {
                *guard = at_ceiling();
            }
            if let Some(file) = guard.as_mut() {
                let _ = writeln!(file, "{stamp:.3} {text}");
                let _ = file.flush();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::redact;

    #[test]
    fn a_urls_credentials_go_and_its_host_stays() {
        assert_eq!(
            redact("channels: held 0.40s on http://ali:secret123@example.tv:8080/live/u/p/1.ts"),
            "channels: held 0.40s on http://***@example.tv:8080/live/u/p/1.ts"
        );
        // an address with no credentials is untouched
        let plain = "http://example.tv:8080/live/ali/secret123/1.ts";
        assert_eq!(redact(plain), plain);
    }

    #[test]
    fn query_parameters_that_name_a_secret_keep_the_name_and_lose_the_value() {
        assert_eq!(
            redact("get.php?username=ali&password=secret123&type=m3u_plus&output=ts"),
            "get.php?username=***&password=***&type=m3u_plus&output=ts"
        );
        assert_eq!(redact("?token=abc123&api_key=xyz"), "?token=***&api_key=***");
    }

    #[test]
    fn a_jwt_and_a_bearer_token_never_reach_the_file() {
        let jwt = "eyJhbGciOiJIUzI1NiJ9.eyJ1aWQiOjEyMzQ1fQ.abcdefghijklmnop";
        assert_eq!(redact(&format!("OpenSubtitles: token {jwt} used")), "OpenSubtitles: token *** used");
        assert_eq!(redact("Authorization: Bearer abc.def-ghi"), "Authorization: Bearer ***");
    }

    #[test]
    fn ordinary_lines_are_left_alone() {
        for s in [
            "window 1107x736 at scale 1.00; view videos; in_player true current /tmp/lib2/long120.mp4",
            "fps: 45.4 drawn/s over 1.01 s, 0.42 ms per drawn frame, libVLC 25.6 delivered/s",
            "probe: /tmp/lib2/movies/clip1.mp4 - mov,mp4,m4a 12.0s 320x240 h264",
            "channels: تلفزيون الأولى", // Arabic must survive byte-for-byte
        ] {
            assert_eq!(redact(s), s);
        }
    }
}
