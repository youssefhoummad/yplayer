// library.cpp:62-89 cleanTitle(): a file name as a title - "Movie Name (2023)" or "S01E02 Episode Title" instead of
// the name with dots, website names and tags like 1080p or WEB-DL. The reference does this with four QRegularExpressions;
// this crate has no regex engine, so the same four patterns are matched here by hand, alternative by alternative, in
// the reference's own order. The behaviour that matters is the reference's: which spans are removed, where the first
// tag cuts the title, how an episode code is written, and the year in parentheses at the end.

fn is_word(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

fn lower(c: char) -> char {
    c.to_ascii_lowercase()
}

/// the characters at `i` in lower case, `n` of them (None when the string is shorter)
fn at(s: &[char], i: usize, n: usize) -> Option<String> {
    if i + n > s.len() {
        return None;
    }
    Some(s[i..i + n].iter().map(|c| lower(*c)).collect())
}

/// one of `alts` (already lower case) at `i`, case-insensitively
fn lit(s: &[char], i: usize, alts: &[&str]) -> Option<usize> {
    for a in alts {
        let n = a.chars().count();
        if at(s, i, n).as_deref() == Some(*a) {
            return Some(i + n);
        }
    }
    None
}

/// `\d{min,max}` at `i`: how many digits were read, and where they end
fn digits(s: &[char], i: usize, min: usize, max: usize) -> Option<(usize, usize)> {
    let mut n = 0;
    while n < max && i + n < s.len() && s[i + n].is_ascii_digit() {
        n += 1;
    }
    if n >= min {
        Some((n, i + n))
    } else {
        None
    }
}

/// an optional single character out of `set` at `i`
fn opt(s: &[char], i: usize, set: &[char]) -> usize {
    if i < s.len() && set.contains(&s[i]) {
        i + 1
    } else {
        i
    }
}

// ---- the patterns ---------------------------------------------------------------------------------------------

/// brackets: `\[[^\]]*\]|\{[^}]*\}|\((?:[^)]*(?:\d{3,4}p|x26[45]|hevc|web|blu|hdr|aac|10bit)[^)]*)\)`
/// Every `[...]`, every `{...}`, and a `(...)` that holds a quality word - a year in parentheses is kept.
fn is_bracket_group(s: &[char], i: usize) -> Option<usize> {
    let c = s[i];
    if c == '[' {
        let mut j = i + 1;
        while j < s.len() && s[j] != ']' {
            j += 1;
        }
        return if j < s.len() { Some(j + 1) } else { None };
    }
    if c == '{' {
        let mut j = i + 1;
        while j < s.len() && s[j] != '}' {
            j += 1;
        }
        return if j < s.len() { Some(j + 1) } else { None };
    }
    if c != '(' {
        return None;
    }
    // the inner run, up to the first ')'
    let mut j = i + 1;
    while j < s.len() && s[j] != ')' {
        j += 1;
    }
    if j >= s.len() {
        return None;
    }
    let inner: Vec<char> = s[i + 1..j].to_vec();
    let quality = ["x264", "x265", "hevc", "web", "blu", "hdr", "aac", "10bit"];
    for k in 0..inner.len() {
        if lit(&inner, k, &quality).is_some() || digits(&inner, k, 3, 4).map(|(n, e)| n >= 3 && e < inner.len() && lower(inner[e]) == 'p').unwrap_or(false) {
            return Some(j + 1);
        }
    }
    None
}

/// site: `(?:www\.)?[a-z0-9-]{2,}\.(?:com|net|org|…)` with `(?![a-z])` after it
const TLDS: &[&str] = &[
    "com", "net", "org", "tv", "tw", "ag", "in", "io", "me", "cc", "to", "ws", "xyz", "site", "online", "lol", "vip", "club", "info", "biz", "co",
    "ru", "uk", "nl", "cx", "mx", "pw", "top", "win",
];

fn is_site(s: &[char], i: usize) -> Option<usize> {
    let mut k = i;
    if at(s, k, 4).as_deref() == Some("www.") {
        k += 4;
    }
    let start = k;
    while k < s.len() && (lower(s[k]).is_ascii_alphanumeric() || s[k] == '-') {
        k += 1;
    }
    if k - start < 2 || k >= s.len() || s[k] != '.' {
        return None;
    }
    k += 1;
    let tld_start = k;
    while k < s.len() && lower(s[k]).is_ascii_alphabetic() {
        k += 1;
    }
    let tld: String = s[tld_start..k].iter().map(|c| lower(*c)).collect();
    let known = TLDS.contains(&tld.as_str());
    if !known {
        return None;
    }
    if k < s.len() && lower(s[k]).is_ascii_alphabetic() {
        return None;
    }
    Some(k)
}

/// tag: the quality and source words, `\b…\b`; the first one that is not at position 0 cuts the title there
fn is_tag(s: &[char], i: usize) -> Option<usize> {
    if i > 0 && is_word(s[i - 1]) {
        return None;
    }
    let end = tag_at(s, i)?;
    if end < s.len() && is_word(s[end]) {
        return None;
    }
    Some(end)
}

fn tag_at(s: &[char], i: usize) -> Option<usize> {
    let mut e;
    // 1080p, 720p, 480p, 2160p
    if let Some((n, d)) = digits(s, i, 3, 4) {
        if n >= 3 && d < s.len() && lower(s[d]) == 'p' {
            return Some(d + 1);
        }
    }
    for l in ["4k", "uhd", "webrip", "bluray", "brrip", "bdrip", "hdrip", "dvdrip", "hdtv", "remux", "hevc", "avc", "atmos", "truehd", "sdr",
        "proper", "repack", "extended", "unrated", "imax", "nf", "amzn", "dsnp", "hmax", "atvp", "multi", "dual", "subbed", "dubbed", "esub"]
    {
        if let Some(x) = lit(s, i, &[l]) {
            return Some(x);
        }
    }
    if let Some(x) = lit(s, i, &["web"]) {
        // web-dl, web dl, or web on its own
        let y = opt(s, x, &['-', ' ']);
        return Some(lit(s, y, &["dl"]).unwrap_or(x));
    }
    if let Some(x) = lit(s, i, &["blu"]) {
        let y = opt(s, x, &['-', ' ']);
        return Some(lit(s, y, &["ray"]).unwrap_or(x));
    }
    if let Some(x) = lit(s, i, &["x"]) {
        if let Some((_, d)) = digits(s, x, 2, 2) {
            if d < s.len() && (s[d] == '4' || s[d] == '5') {
                return Some(d + 1);
            }
        }
        return None;
    }
    if let Some(x) = lit(s, i, &["h"]) {
        let y = opt(s, x, &[' ']);
        if let Some((_, d)) = digits(s, y, 2, 2) {
            if d < s.len() && (s[d] == '4' || s[d] == '5') {
                return Some(d + 1);
            }
        }
        return None;
    }
    if let Some(x) = lit(s, i, &["aac"]) {
        e = x;
        if let Some((_, d)) = digits(s, e, 1, 1) {
            e = d;
        }
        return Some(e);
    }
    if let Some(x) = lit(s, i, &["ac3", "eac3"]) {
        return Some(x);
    }
    if let Some(x) = lit(s, i, &["dd"]) {
        e = x;
        e = opt(s, e, &['p']);
        if let Some((_, d)) = digits(s, e, 1, 1) {
            e = d;
        }
        return Some(e);
    }
    if let Some(x) = lit(s, i, &["dts"]) {
        return Some(lit(s, x, &["-hd"]).unwrap_or(x));
    }
    for n in ["10", "8"] {
        if let Some(x) = lit(s, i, &[n]) {
            let y = opt(s, x, &[' ']);
            if let Some(z) = lit(s, y, &["bit"]) {
                return Some(z);
            }
        }
    }
    if let Some(x) = lit(s, i, &["hdr10"]) {
        return Some(opt(s, x, &['+']));
    }
    if let Some(x) = lit(s, i, &["hdr", "dv"]) {
        return Some(x);
    }
    None
}

/// episode: `\b[Ss](\d{1,2})[ ]?[Ee](\d{1,3})\b|\b(\d{1,2})x(\d{2,3})\b`
fn is_episode(s: &[char], i: usize) -> Option<(usize, usize, usize)> {
    if i > 0 && is_word(s[i - 1]) {
        return None;
    }
    // S01E02
    if s[i] == 's' || s[i] == 'S' {
        if let Some((_, a)) = digits(s, i + 1, 1, 2) {
            let mut k = opt(s, a, &[' ']);
            if k < s.len() && (s[k] == 'e' || s[k] == 'E') {
                k += 1;
                if let Some((_, b)) = digits(s, k, 1, 3) {
                    if b >= s.len() || !is_word(s[b]) {
                        let season: String = s[i + 1..a].iter().collect();
                        let ep: String = s[k..b].iter().collect();
                        return Some((b, season.parse().ok()?, ep.parse().ok()?));
                    }
                }
            }
        }
        return None;
    }
    // 1x02
    if let Some((_, a)) = digits(s, i, 1, 2) {
        if a < s.len() && (s[a] == 'x' || s[a] == 'X') {
            if let Some((_, b)) = digits(s, a + 1, 2, 3) {
                if b >= s.len() || !is_word(s[b]) {
                    let season: String = s[i..a].iter().collect();
                    let ep: String = s[a + 1..b].iter().collect();
                    return Some((b, season.parse().ok()?, ep.parse().ok()?));
                }
            }
        }
    }
    None
}

/// simplified(): trim, and runs of whitespace become one space
fn simplified(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// QFileInfo::completeBaseName: the name up to its last dot
fn complete_base_name(file_name: &str) -> String {
    match file_name.rfind('.') {
        Some(i) if i > 0 => file_name[..i].to_string(),
        _ => file_name.to_string(),
    }
}

pub fn clean_title(file_name: &str) -> String {
    let base = complete_base_name(file_name);
    if base.is_empty() {
        return file_name.to_string();
    }
    // remove the brackets, then the site names
    let mut t = String::new();
    let chars: Vec<char> = base.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        if let Some(e) = is_bracket_group(&chars, i) {
            i = e;
            continue;
        }
        t.push(chars[i]);
        i += 1;
    }
    let chars: Vec<char> = t.chars().collect();
    let mut t = String::new();
    let mut i = 0;
    while i < chars.len() {
        if let Some(e) = is_site(&chars, i) {
            i = e;
            continue;
        }
        t.push(chars[i]);
        i += 1;
    }
    // [._]+ -> " "
    let mut spaced = String::new();
    let mut in_run = false;
    for c in t.chars() {
        if c == '.' || c == '_' {
            if !in_run {
                spaced.push(' ');
                in_run = true;
            }
        } else {
            spaced.push(c);
            in_run = false;
        }
    }
    let t = spaced;

    // an episode code, and the title after it
    let chars: Vec<char> = t.chars().collect();
    for i in 0..chars.len() {
        if let Some((end, season, ep)) = is_episode(&chars, i) {
            let rest: String = chars[end..].iter().collect();
            // the first tag in the rest cuts it
            let rc: Vec<char> = rest.chars().collect();
            let mut cut = rest.len();
            for k in 0..rc.len() {
                if is_tag(&rc, k).is_some() {
                    cut = rc[..k].iter().collect::<String>().len();
                    break;
                }
            }
            let mut rest = simplified(&rest[..cut]);
            while rest.starts_with('-') || rest.starts_with(' ') {
                rest = rest[1..].trim_start().to_string();
            }
            while rest.ends_with('-') {
                rest.pop();
            }
            let code = format!("S{:02}E{:02}", season, ep);
            return simplified(&format!("{} {}", code, rest.trim()));
        }
    }

    // the first tag cuts the title
    let mut t = t;
    for k in 0..chars.len() {
        if let Some(_) = is_tag(&chars, k) {
            if k > 0 {
                t = chars[..k].iter().collect();
            }
            break;
        }
    }
    let mut t = simplified(&t);

    // a year at the end goes in parentheses
    if let Some((head, year)) = split_year(&t) {
        if !head.trim().is_empty() {
            t = format!("{} ({})", head.trim(), year);
        }
    }
    while t.ends_with('-') || t.ends_with(' ') {
        t.pop();
    }
    while t.starts_with('-') || t.starts_with(' ') {
        t.remove(0);
    }
    let t = t.trim().to_string();
    if t.is_empty() {
        complete_base_name(file_name)
    } else {
        t
    }
}

/// year: `^(.+?)[ (\[]*((?:19|20)\d{2})[ )\]]*$` - the title, then a four-digit year, then only spaces, brackets or
/// parentheses to the end
fn split_year(t: &str) -> Option<(String, String)> {
    let chars: Vec<char> = t.chars().collect();
    // the year has to end the string, followed only by ' ', ')', ']'
    let mut end = chars.len();
    while end > 0 && (chars[end - 1] == ' ' || chars[end - 1] == ')' || chars[end - 1] == ']') {
        end -= 1;
    }
    if end < 4 {
        return None;
    }
    let y: String = chars[end - 4..end].iter().collect();
    if !(y.starts_with("19") || y.starts_with("20")) || !y.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    // and the four digits are not part of a longer number
    if end > 4 && chars[end - 5].is_ascii_digit() {
        return None;
    }
    let mut head_end = end - 4;
    while head_end > 0 && (chars[head_end - 1] == ' ' || chars[head_end - 1] == '(' || chars[head_end - 1] == '[') {
        head_end -= 1;
    }
    let head: String = chars[..head_end].iter().collect();
    if head.is_empty() {
        return None;
    }
    Some((head, y))
}

#[cfg(test)]
mod tests {
    use super::clean_title;

    #[test]
    fn shape() {
        assert_eq!(clean_title("Movie.Name.2023.1080p.WEB-DL.x264-GROUP.mkv"), "Movie Name (2023)");
        assert_eq!(clean_title("Some.Film.2019.720p.BluRay.x264.YIFY.mp4"), "Some Film (2019)");
        assert_eq!(clean_title("Show.S01E02.The.Title.1080p.mkv"), "S01E02 The Title");
        assert_eq!(clean_title("Show.1x02.720p.mkv"), "S01E02");
        assert_eq!(clean_title("Clip [www.example.com].mp4"), "Clip");
        assert_eq!(clean_title("Song - Artist (Official Video).mp3"), "Song - Artist (Official Video)");
        assert_eq!(clean_title("big (compressed) (2).mp4"), "big (compressed) (2)");
        assert_eq!(clean_title("Harbour.01-tide.mp3"), "Harbour 01-tide");
        assert_eq!(clean_title("movie.mkv"), "movie");
        assert_eq!(clean_title("1917.2019.1080p.mkv"), "1917 (2019)");
    }
}
