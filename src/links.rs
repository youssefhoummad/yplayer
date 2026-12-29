// system.cpp:332-342 (#177): what counts as a link, and the links on the clipboard.
//
// The reference has one test for this and everything that takes a link asks it: the "Open network stream" dialog
// (`Main.qml:301 openLinks`), and the clipboard fill (`System.clipboardLinks()`). It used to be an inline regex in
// Main.qml over http/rtsp/rtmp/mms; #177 moved it into C++ and added the servers: ftp, ftps, ftpes, sftp, smb.

/// `^(https?|rtsp|rtmp|mms|ftp|ftps|ftpes|sftp|smb)://\S+$`, case-insensitive
const SCHEMES: [&str; 10] = ["http", "https", "rtsp", "rtmp", "mms", "ftp", "ftps", "ftpes", "sftp", "smb"];

pub fn is_link(text: &str) -> bool {
    let Some((scheme, rest)) = text.split_once("://") else {
        return false;
    };
    if !SCHEMES.iter().any(|s| scheme.eq_ignore_ascii_case(s)) {
        return false;
    }
    // `\S+`: something after the slashes, and nothing in the text is whitespace
    !rest.is_empty() && !rest.chars().any(char::is_whitespace)
}

/// system.cpp:336-342 `clipboardLinks()`: every line has to be a link (one that is not means none of them are), and
/// more than fifty lines is not a list of links any more
pub fn clipboard_links(text: &str) -> Option<String> {
    let mut out: Vec<&str> = Vec::new();
    for line in text.split('\n') {
        let t = line.trim();
        if t.is_empty() {
            continue;
        }
        if !is_link(t) {
            return None;
        }
        out.push(t);
    }
    if out.len() > 50 {
        return None;
    }
    Some(out.join("\n"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_schemes_the_reference_takes() {
        for u in [
            "http://example.com/a.mp4",
            "https://example.com/a.mp4",
            "rtsp://cam/live",
            "rtmp://host/app",
            "mms://host/x",
            "ftp://host/file.mkv",
            "ftps://host/file.mkv",
            "ftpes://host/file.mkv",
            "sftp://user@host/file.mkv",
            "smb://server/share/file.mkv",
            "FTP://host/file.mkv",
        ] {
            assert!(is_link(u), "{u} is a link");
        }
    }

    #[test]
    fn what_is_not_a_link() {
        for u in ["ftp:/host/file", "file:///tmp/a.mp4", "http://", "http://a b", "host/file.mkv", "smb://", ""] {
            assert!(!is_link(u), "{u} is not a link");
        }
    }

    #[test]
    fn the_clipboard_is_all_links_or_nothing() {
        assert_eq!(clipboard_links("http://a/1\n  ftp://b/2  \n\n").as_deref(), Some("http://a/1\nftp://b/2"));
        assert_eq!(clipboard_links("http://a/1\njust some words"), None);
        assert_eq!(clipboard_links(""), Some(String::new()));
    }
}
