//! A DVD as libVLC wants it. `qml/player/Playback.qml:36-41`:
//!
//! ```js
//! function dvdMrl(src) {
//!   const tm = /#t(\d+)(?:n\d+)?$/.exec(src), file = tm ? src.slice(0, tm.index) : src;
//!   const disc = /\.iso$/i.test(file) ? file : file.replace(/[\\/]VIDEO_TS[\\/]VIDEO_TS\.IFO$/i, "") + "/";
//!   return "dvd://" + (disc.startsWith("/") ? "" : "/") + disc.replace(/\\/g, "/") + (tm ? "#" + tm[1] : "");
//! }
//! readonly property var dvdRe: /(\.iso|[\\/]VIDEO_TS\.IFO)(#t\d+(?:n\d+)?)?$/i
//! function mrl(i) { return i.remote ? i.src : dvdRe.test(i.src) ? dvdMrl(i.src) : i.src; }
//! ```
//!
//! The port's own regex, because Rust has none in the standard library: the same two shapes, `.iso` at the end of the
//! path or `VIDEO_TS.IFO` at the end of it, either of them optionally followed by `#t<n>` and `#t<n>n<m>`.

/// `dvdRe`: does this path name a disc? Case-insensitive, as the QML regex is.
fn disc_end(file: &str) -> Option<usize> {
    let low = file.to_ascii_lowercase();
    if low.ends_with(".iso") {
        return Some(file.len() - 4);
    }
    for tail in ["/video_ts/video_ts.ifo", "\\video_ts\\video_ts.ifo"] {
        if low.ends_with(tail) {
            return Some(file.len() - tail.len());
        }
    }
    None
}

/// The `#t<n>n<m>` tail the reference allows: the title (and chapter) an item asks for. Returns (file, title).
fn split_title(src: &str) -> (&str, Option<&str>) {
    let Some(hash) = src.rfind('#') else { return (src, None) };
    let tail = &src[hash + 1..];
    let Some(rest) = tail.strip_prefix('t') else { return (src, None) };
    // t<n> or t<n>n<m>, digits only, nothing after
    let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
    if digits.is_empty() {
        return (src, None);
    }
    let after = &rest[digits.len()..];
    let ok = after.is_empty()
        || (after.starts_with('n')
            && after.len() > 1
            && after[1..].chars().all(|c| c.is_ascii_digit()));
    if ok {
        (&src[..hash], Some(&rest[..digits.len()]))
    } else {
        (src, None)
    }
}

/// Playback.qml `mrl(i)`: the MRL an item is opened with. Anything that is not a disc comes back unchanged.
pub fn mrl(src: &str) -> String {
    if src.contains("://") {
        // `i.remote ? i.src : …`: a remote item is opened exactly as it stands
        return src.to_string();
    }
    let (file, tm) = split_title(src);
    let Some(end) = disc_end(file) else { return src.to_string() };
    let disc = if file.to_ascii_lowercase().ends_with(".iso") {
        file.to_string()
    } else {
        format!("{}/", &file[..end])
    };
    let mut out = String::from("dvd://");
    if !disc.starts_with('/') {
        out.push('/');
    }
    out.push_str(&disc.replace('\\', "/"));
    if let Some(t) = tm {
        out.push('#');
        out.push_str(t);
    }
    out
}

/// `dvdRe.test(src)`: does this path name a disc? What `Engine.qml:108` and `:128` ask before the options are built.
pub fn is_disc(src: &str) -> bool {
    if src.contains("://") {
        return false;
    }
    disc_end(split_title(src).0).is_some()
}

/// vlcplayer.cpp:442 `const bool dvd = src.startsWith("dvd:", Qt::CaseInsensitive)`.
pub fn is_dvd(src: &str) -> bool {
    src.len() >= 4 && src[..4].eq_ignore_ascii_case("dvd:")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_iso_is_the_disc() {
        assert_eq!(mrl("/films/x.iso"), "dvd:///films/x.iso");
        assert_eq!(mrl("/films/X.ISO"), "dvd:///films/X.ISO");
    }

    #[test]
    fn a_video_ts_ifo_is_its_folder() {
        assert_eq!(mrl("/films/DVD/VIDEO_TS/VIDEO_TS.IFO"), "dvd:///films/DVD/");
        assert_eq!(mrl("/films/DVD/VIDEO_TS/video_ts.ifo"), "dvd:///films/DVD/");
    }

    #[test]
    fn a_title_tail_is_the_title_number() {
        assert_eq!(mrl("/films/x.iso#t3"), "dvd:///films/x.iso#3");
        assert_eq!(mrl("/films/x.iso#t3n2"), "dvd:///films/x.iso#3");
        assert_eq!(mrl("/films/DVD/VIDEO_TS/VIDEO_TS.IFO#t7"), "dvd:///films/DVD/#7");
    }

    #[test]
    fn a_windows_path_keeps_its_drive_and_gains_a_slash() {
        assert_eq!(mrl("C:\\films\\DVD\\VIDEO_TS\\VIDEO_TS.IFO"), "dvd:///C:/films/DVD/");
    }

    #[test]
    fn anything_else_is_unchanged() {
        assert_eq!(mrl("/films/clip.mp4"), "/films/clip.mp4");
        assert_eq!(mrl("/films/x.iso.txt"), "/films/x.iso.txt");
        assert_eq!(mrl("/films/x.iso#t"), "/films/x.iso#t");
        assert_eq!(mrl("https://example.com/x.iso"), "https://example.com/x.iso");
        assert_eq!(mrl("dvd:///films/x.iso"), "dvd:///films/x.iso");
    }

    #[test]
    fn is_disc_is_the_two_shapes() {
        assert!(is_disc("/films/x.iso"));
        assert!(is_disc("/films/DVD/VIDEO_TS/VIDEO_TS.IFO"));
        assert!(is_disc("/films/x.iso#t3n2"));
        assert!(!is_disc("/films/clip.mp4"));
        assert!(!is_disc("https://example.com/x.iso"));
    }

    #[test]
    fn is_dvd_is_the_prefix() {
        assert!(is_dvd("dvd:///films/x.iso"));
        assert!(is_dvd("DVD:///films/x.iso"));
        assert!(!is_dvd("/films/clip.mp4"));
        assert!(!is_dvd("dvd"));
    }
}
