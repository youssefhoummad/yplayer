//! Arabic shaping and bidi ordering, for the one place text is laid out.
//!
//! epaint lays text out character by character: it looks each codepoint up in the font's cmap and draws it, with no
//! shaping and no bidi. Arabic therefore comes out with its letters unjoined and in logical (right-to-left) order,
//! which reads as broken. Her decision (2026-12-22): Arabic has to be right everywhere in the app, subtitles
//! included - «في كل مكان في البرنامج، حتى الترجمة».
//!
//! This module turns a logical string into the string that, drawn left to right by epaint, reads correctly:
//! unicode-bidi splits the line into visual runs, and each right-to-left run is shaped by rustybuzz and mapped back
//! to the Arabic Presentation Forms-B codepoints that face carries. A string with no right-to-left character at all
//! is returned borrowed and untouched, so nothing Latin can move.

use std::borrow::Cow;
use std::collections::HashMap;
use std::sync::OnceLock;

/// True when the string holds a character from a right-to-left script (Hebrew, Arabic, Syriac, Thaana, NKo,
/// Arabic Extended-A, the Arabic presentation forms).
fn is_rtl_char(c: char) -> bool {
    let u = c as u32;
    (0x0590..=0x05FF).contains(&u)
        || (0x0600..=0x06FF).contains(&u)
        || (0x0700..=0x074F).contains(&u)
        || (0x0780..=0x07BF).contains(&u)
        || (0x07C0..=0x07FF).contains(&u)
        || (0x08A0..=0x08FF).contains(&u)
        || (0xFB1D..=0xFB4F).contains(&u)
        || (0xFB50..=0xFDFF).contains(&u)
        || (0xFE70..=0xFEFF).contains(&u)
}

/// A combining mark: the harakat and the other signs that sit on a letter rather than standing alone.
fn is_mark(c: char) -> bool {
    let u = c as u32;
    (0x0610..=0x061A).contains(&u)
        || (0x064B..=0x065F).contains(&u)
        || u == 0x0670
        || (0x06D6..=0x06ED).contains(&u)
        || (0x08D3..=0x08E1).contains(&u)
        || (0x08E3..=0x08FF).contains(&u)
        || (0xFE70..=0xFE7F).contains(&u) && u != 0xFE70
}

fn has_rtl(s: &str) -> bool {
    s.chars().any(is_rtl_char)
}

/// The base direction of a label: the interface's own, never the string's first strong character.
///
/// T.qml's Text sets no LayoutDirection, so it takes LayoutDirectionAuto - and an item with Auto inherits its
/// parent's effective layout direction, which in this build is right to left. The port read Auto as "the string's
/// first strong character", which is what a Text does only when its parent reads left to right: every string in the
/// table that starts with a Latin character and carries Arabic after it was drawn with its runs in the wrong order
/// (her report, 25 December 2026 - the last line of the about page read "VideoLAN. علامتان تجاريتان لـ VLC وشعار
/// مخروط «VLC»"). Her architecture rule says the same thing from the other end: the widget owns the direction, not
/// the text. The text field's own starting direction is a different question and stays where it is (starts_rtl).
fn base_level() -> unicode_bidi::Level {
    if crate::i18n::rtl() {
        unicode_bidi::Level::rtl()
    } else {
        unicode_bidi::Level::ltr()
    }
}

/// The direction a field's run starts in: true when the first letter that has a direction is right-to-left.
/// A text field hands the run's direction to its paragraph, so a right-to-left run starts at the field's right
/// edge and its caret sits at that edge; digits, spaces and punctuation carry no direction of their own.
pub fn starts_rtl(s: &str) -> bool {
    for c in s.chars() {
        if is_rtl_char(c) {
            return true;
        }
        if c.is_alphabetic() {
            return false;
        }
    }
    false
}

/// The face Arabic is shaped with: the same bytes install_fonts() puts in the "arabic" slot.
struct Shaper {
    face: rustybuzz::Face<'static>,
    /// glyph id -> the codepoint that draws it, preferring a presentation form
    rev: HashMap<u16, char>,
}

/// The face Arabic is shaped with, for the one other caller that measures text (src/text_break.rs).
pub fn face() -> Option<&'static rustybuzz::Face<'static>> {
    shaper().map(|s| &s.face)
}

fn shaper() -> Option<&'static Shaper> {
    static S: OnceLock<Option<Shaper>> = OnceLock::new();
    S.get_or_init(|| {
        let bytes: &'static [u8] = Box::leak(crate::theme::arabic_face_bytes()?.into_boxed_slice());
        let face = rustybuzz::Face::from_slice(bytes, 0)?;
        let rev = reverse_cmap(bytes)?;
        Some(Shaper { face, rev })
    })
    .as_ref()
}

/// glyph id -> codepoint, from the font's own cmap. A presentation form (U+FE70-FEFF) wins over the base letter,
/// because the base letter would draw isolated and lose the joining rustybuzz just worked out.
fn reverse_cmap(bytes: &[u8]) -> Option<HashMap<u16, char>> {
    let face = ttf_parser::Face::parse(bytes, 0).ok()?;
    let cmap = face.tables().cmap?;
    let mut best: HashMap<u16, char> = HashMap::new();
    // A combining mark (the harakat: fatha, kasratan, shadda, sukun and the rest) has no joined form to keep - it
    // sits on a letter that is already drawn - so it always comes back as the mark itself. Ranking it under the
    // presentation forms is what turned "عالٍ" into "عاليل": the font maps U+064D and a presentation form onto one
    // glyph, the form won, and the mark then drew as a letter of its own.
    let rank = |c: char| {
        let u = c as u32;
        if (0x064B..=0x065F).contains(&u) || u == 0x0670 || (0x06D6..=0x06ED).contains(&u) {
            4
        } else if (0xFE70..=0xFEFF).contains(&u) {
            3
        } else if (0x0600..=0x06FF).contains(&u) || (0xFB50..=0xFDFF).contains(&u) {
            2
        } else {
            1
        }
    };
    for sub in cmap.subtables {
        if !sub.is_unicode() {
            continue;
        }
        sub.codepoints(|cp| {
            let Some(ch) = char::from_u32(cp) else { return };
            let Some(gid) = sub.glyph_index(cp) else { return };
            let better = match best.get(&gid.0) {
                Some(cur) => rank(ch) > rank(*cur),
                None => true,
            };
            if better {
                best.insert(gid.0, ch);
            }
        });
    }
    Some(best)
}

impl Shaper {
    /// One right-to-left run, shaped, as the codepoints that draw it left to right.
    fn run(&self, text: &str) -> String {
        run_with(&self.face, &self.rev, text)
    }
}

/// The run's body, apart from the face it uses, so a test can shape with a face this system does not have as its
/// interface face (Noto Naskh builds the Allah ligature, DejaVu does not).
fn run_with(face: &rustybuzz::Face, rev: &HashMap<u16, char>, text: &str) -> String {
    let mut marks: Vec<Mark> = Vec::new();
    run_with_marks(face, rev, text, &mut marks, 0)
}

/// The run, with its marks taken out and handed back through `marks` (their base counted from `base` characters
/// into the string this run will produce).
fn run_with_marks(face: &rustybuzz::Face, rev: &HashMap<u16, char>, text: &str, marks: &mut Vec<Mark>, base: usize) -> String {
    let self_face = face;
    {
        let mut buf = rustybuzz::UnicodeBuffer::new();
        buf.push_str(text);
        buf.set_direction(rustybuzz::Direction::RightToLeft);
        let out = rustybuzz::shape(face, &[], buf);
        let infos = out.glyph_infos();
        let positions = out.glyph_positions();
        // The cluster boundaries in logical order. A glyph's cluster can cover more than one character - a face that
        // builds the Allah ligature turns the three letters of "لله" into one glyph - and every character of that
        // cluster has to come back, or text disappears. (0.8.203: the fallback used to push the cluster's first
        // character only and then leave the rest consumed by a shared iterator, so "الحمد لله" drew as "الحمد ل".)
        let mut bounds: Vec<usize> = infos.iter().map(|g| g.cluster as usize).collect();
        bounds.sort_unstable();
        let mut s = String::with_capacity(text.len());
        // One glyph per character is not how a face works: a lam and the tanween on it are two glyphs of ONE
        // cluster, and the loop below pushed that cluster's whole text for each of them, so "عالٍ" drew as
        // "عالٍلٍ" - the extra letter she saw. A cluster is written once, when its first glyph arrives.
        let mut written: Vec<usize> = Vec::new();
        for info in infos {
            let start = (info.cluster as usize).min(text.len());
            let end = bounds.iter().copied().find(|b| *b > start).unwrap_or(text.len()).min(text.len());
            let cluster = &text[start..end];
            if written.contains(&start) {
                continue;
            }
            written.push(start);
            // the glyphs of this cluster, in the order rustybuzz returns them: the letter first, the marks on it after
            let glyphs: Vec<(usize, &rustybuzz::GlyphPosition)> = infos
                .iter()
                .enumerate()
                .filter(|(_, g)| g.cluster as usize == start)
                .map(|(i, _)| (i, &positions[i]))
                .collect();
            let cluster_marks: Vec<char> = cluster.chars().filter(|c| is_mark(*c)).collect();
            // A mark on its own cluster: draw the mark itself. The font's cmap ties the mark's glyph to another
            // codepoint as well, so the reverse lookup handed back a letter and "عالٍ" drew as "عاليل".
            if cluster.chars().all(is_mark) {
                s.extend(cluster.chars().rev());
                continue;
            }
            // How many glyphs this cluster drew, and how many of its characters are letters rather than marks.
            let cluster_glyphs = glyphs.len();
            let letters = cluster.chars().filter(|c| !is_mark(*c)).count();
            let named = rev.get(&(info.glyph_id as u16));
            // The joining context, worked out from the characters and their standard forms: a letter that has an
            // initial form joins the letter after it, and a letter that has a final form takes a join from the one
            // before. Nothing here asks the face.
            let before = text[..start].chars().rev().find(|c| !is_mark(*c));
            let after = text[end..].chars().find(|c| !is_mark(*c));
            let prev_joins = before.map(joins_forward).unwrap_or(false);
            let next_joins = after.map(joins_backward).unwrap_or(false);
            let position = |p: bool, n: bool| -> u8 { match (p, n) { (true, true) => 3, (true, false) => 1, (false, true) => 2, (false, false) => 0 } };
            let take_marks = |marks: &mut Vec<Mark>, s_len: usize| {
                let base_index = base + s_len.saturating_sub(1);
                for (n, m) in cluster_marks.iter().enumerate() {
                    if let Some((_, pos)) = glyphs.get(n + 1) {
                        marks.push(Mark { base: base_index, ch: *m, dx: pos.x_offset as f32, dy: pos.y_offset as f32 });
                    } else {
                        marks.push(Mark { base: base_index, ch: *m, dx: 0.0, dy: 0.0 });
                    }
                }
            };
            match (letters, cluster_glyphs, named) {
                // One letter, with or without its marks: the letter and its position pick the codepoint
                // (src/arabic_forms.rs). The face's cmap is only asked for a character the table does not carry - it
                // named the final yaa of "محليًا" as an alef, which is a wrong answer, not a missing one.
                (1, _, named) => {
                    let letter = cluster.chars().find(|c| !is_mark(*c)).unwrap_or('\u{0621}');
                    let pos = position(prev_joins, next_joins);
                    // A letter that cannot take the position the context asks for takes the one it can: an alef with
                    // a hamza never joins the letter after it, so at the start of a word the context says "initial"
                    // and the table has no initial form for it. Asking the face there is what lost the alef of
                    // "أُضيف حديثًا": the face maps the glyph it drew for أ onto the combining hamza (U+0654) as
                    // well, the reverse table ranks a mark above a letter, so the answer came back as the mark and
                    // the mark drew alone - a floating hamza with no alef under it. The table answers first, in the
                    // positions the letter actually has, and a mark is never taken for a letter.
                    let fallback = if prev_joins { position(true, false) } else { position(false, false) };
                    let named = named.copied().filter(|c| !is_mark(*c));
                    match crate::arabic_forms::form(letter, pos)
                        .or_else(|| crate::arabic_forms::form(letter, fallback))
                        .or(named)
                    {
                        Some(ch) => s.push(ch),
                        None => s.push(letter),
                    }
                    let n = s.chars().count();
                    take_marks(marks, n);
                }
                // A ligature the face builds: several letters in one glyph. Lam and an alef is the one the standard
                // block carries, and its shape follows the same joining rule (odd codepoint isolated, even final).
                (letters, 1, named) if letters >= 2 => {
                    let joined = before.map(joins_forward).unwrap_or(false);
                    match unnamed_ligature(cluster, joined) {
                        Some(lig) => s.push(lig),
                        None => match named {
                            Some(ch) => s.push(if joined { final_ligature(*ch).unwrap_or(*ch) } else { *ch }),
                            // A cluster of several letters the cmap does not name: the letters go out one by one, in
                            // the position each one takes. The old fallback pushed them in LOGICAL order into a string
                            // that is drawn left to right, so a face that builds the Allah ligature without naming it
                            // (the Windows interface face) drew "الحمد لله" as "الحمد ه ل ل": three isolated letters,
                            // reversed. A cluster is emitted the same way whether the face gave it one glyph or none.
                            None => {
                                push_cluster_letters(&mut s, cluster, prev_joins, next_joins, self_face, rev);
                                let n = s.chars().count();
                                take_marks(marks, n);
                            }
                        },
                    }
                }
                // several characters, or a glyph the cmap does not name: every letter in the position it takes, and
                // the marks handed to the painter with the offsets the shaper gave them
                _ => {
                    push_cluster_letters(&mut s, cluster, prev_joins, next_joins, self_face, rev);
                    let len = s.chars().count();
                    take_marks(marks, len);
                }
            }
        }
        s
    }
}


/// One cluster's letters into `out`, one character each, in the order the string is drawn (left to right for a
/// right-to-left run) and in the position each letter takes in the word.
///
/// The loop runs over the cluster's letters backwards, so k = 0 is the cluster's LAST letter: it is the one that
/// reaches out to the letter after the cluster, and the cluster's first letter (k = n - 1) is the one that takes the
/// join from before it. Read the other way round, the lam of "كل" took the initial form and drew as a stroke that
/// reads as an alef.
fn push_cluster_letters(out: &mut String, cluster: &str, prev_joins: bool, next_joins: bool, face: &rustybuzz::Face, rev: &HashMap<u16, char>) {
    let cluster_letters: Vec<char> = cluster.chars().filter(|c| !is_mark(*c)).collect();
    let n = cluster_letters.len();
    for (k, c) in cluster_letters.iter().rev().enumerate() {
        let joins_prev = if k + 1 == n { prev_joins } else { true };
        let joins_next = if k == 0 { next_joins } else { true };
        let pos: u8 = match (joins_prev, joins_next) {
            (true, true) => 3,
            (true, false) => 1,
            (false, true) => 2,
            (false, false) => 0,
        };
        match crate::arabic_forms::form(*c, pos)
            .or_else(|| positional_form(face, rev, *c, pos))
            .or_else(|| crate::arabic_forms::form(*c, 0))
        {
            Some(ch) => out.push(ch),
            None => out.push(*c),
        }
    }
}

/// True when this letter joins to the letter that follows it, so a ligature starting with it takes its final form.
/// The right-joining letters take no join after themselves: alef, dal, dhal, reh, zayn, waw, the hamza carriers, teh
/// marbuta, alef maqsura and the stand-alone hamza.
fn joins_forward(c: char) -> bool {
    let u = c as u32;
    if !(0x0621..=0x06FF).contains(&u) {
        return false;
    }
    // U+0626 (yeh with hamza above) is NOT in this list: it is dual-joining, so a letter after it takes a join.
    // It used to be, and that is what cut "تلقائي" in two - the yeh with the hamza was drawn in its initial form
    // with a connector running out of it, and the yeh after it was drawn isolated because the table said the letter
    // before it does not join forward, so a gap opened between two letters that are joined in the word.
    !matches!(c, '\u{0621}'..='\u{0621}' | '\u{0622}'..='\u{0625}' | '\u{0627}' | '\u{062F}'..='\u{0632}' | '\u{0648}' | '\u{0629}' | '\u{0649}' | '\u{0640}' | '\u{0671}'..='\u{0673}' | '\u{0675}'..='\u{0677}')
}

/// The final form of a lam-alef ligature when its lam joins to the letter before it: the presentation forms carry the
/// isolated and final shapes as an odd/even pair (FEF5/FEF6, FEF7/FEF8, FEF9/FEFA, FEFB/FEFC).
fn final_ligature(c: char) -> Option<char> {
    let u = c as u32;
    if (0xFEF5..=0xFEFB).contains(&u) && u % 2 == 1 {
        char::from_u32(u + 1)
    } else {
        None
    }
}


/// The ligature a cluster of two letters forms, when the face builds one glyph for it that its cmap does not name.
/// A lam followed by an alef is the lam-alef ligature, and the four shapes the block carries are picked by what the
/// alef carries and by whether the lam joins to the letter before it (odd codepoint isolated, even final).
fn unnamed_ligature(cluster: &str, joined: bool) -> Option<char> {
    let mut letters = cluster.chars().filter(|c| !is_mark(*c));
    let lam = letters.next()?;
    let alef = letters.next()?;
    if letters.next().is_some() || lam != '\u{0644}' {
        return None;
    }
    let isolated = match alef {
        // FEF5 is lam with alef with MADDA above, FEF7 lam with alef with HAMZA above: أ took the madda's
        // codepoint, so "لأن" drew the wrong ligature - a madda where the word carries a hamza.
        '\u{0622}' => 0xFEF5,
        '\u{0623}' => 0xFEF7,
        '\u{0625}' => 0xFEF9,
        '\u{0627}' => 0xFEFB,
        _ => return None,
    };
    char::from_u32(if joined { isolated + 1 } else { isolated })
}


/// The codepoint that draws one letter in a given joining position, asked of the face itself: the letter is shaped in
/// a probe string where it must take that position, the glyph the shaper returns is looked up in the face's cmap, and
/// the form codepoint it names is what epaint can draw. This is how a face whose GSUB output has no codepoint still
/// gets the right shape - DejaVu's isolated yaa and Noto Naskh's lam-alef are both glyphs the cmap does not name.
fn positional_form(face: &rustybuzz::Face, rev: &HashMap<u16, char>, c: char, pos: u8) -> Option<char> {
    // One shaping pass per (face, letter, position), kept for the life of the process: a settings page asks for the
    // same few hundred letters every frame, and the probe is the fallback, not something to pay for each time.
    static CACHE: std::sync::OnceLock<std::sync::Mutex<HashMap<(usize, char, u8), Option<char>>>> = std::sync::OnceLock::new();
    let key = (face as *const rustybuzz::Face as usize, c, pos);
    let cache = CACHE.get_or_init(|| std::sync::Mutex::new(HashMap::new()));
    if let Some(hit) = cache.lock().ok().and_then(|m| m.get(&key).copied()) {
        return hit;
    }
    let answer = probe_form(face, rev, c, pos);
    if let Ok(mut m) = cache.lock() {
        m.insert(key, answer);
    }
    answer
}

/// The shaping pass itself, behind the cache.
fn probe_form(face: &rustybuzz::Face, rev: &HashMap<u16, char>, c: char, pos: u8) -> Option<char> {
    let (probe, at) = match pos {
        0 => (format!("{c}"), 0usize),
        1 => (format!("\u{0628}{c}"), '\u{0628}'.len_utf8()),
        2 => (format!("{c}\u{0628}"), 0usize),
        _ => (format!("\u{0628}{c}\u{0628}"), '\u{0628}'.len_utf8()),
    };
    let mut buf = rustybuzz::UnicodeBuffer::new();
    buf.push_str(&probe);
    buf.set_direction(rustybuzz::Direction::RightToLeft);
    let out = rustybuzz::shape(face, &[], buf);
    let infos = out.glyph_infos();
    let gid = infos.iter().find(|g| g.cluster as usize == at)?.glyph_id as u16;
    rev.get(&gid).copied()
}

/// True when this letter takes a join from the letter before it: every Arabic letter does except the stand-alone
/// hamza and the letters that only join to their right (which never follow a join anyway).
fn joins_backward(c: char) -> bool {
    let u = c as u32;
    (0x0621..=0x06FF).contains(&u) && !matches!(c, '\u{0621}' | '\u{0640}')
}

/// A mark that has to be drawn on its letter instead of being sent through the codepoint round-trip.
///
/// A haraka belongs to the letter under it, and the run this module builds is a flat string of presentation forms
/// that epaint draws left to right, one advance at a time. A mark has no advance of its own, so as a character in
/// that string it lands wherever the pen happens to be - which is why "عالٍ" lost its kasratan. rustybuzz already
/// knows where the mark goes: the glyph's offset from the pen. This carries that offset to the painter.
pub struct Mark {
    /// the character of the shaped string the mark sits on (counted in characters, not bytes)
    pub base: usize,
    /// the mark's own character, drawn on its own at zero advance
    pub ch: char,
    /// the offset rustybuzz gives the mark, in font units, from the pen after its letter
    pub dx: f32,
    pub dy: f32,
}

/// The shaped run and the marks it carries, with the face's units per em so a caller can turn font units into
/// pixels at whatever size it draws at. Marks are left out of the string: the caller paints them itself.
pub fn shape_marks(s: &str) -> (Cow<'_, str>, Vec<Mark>, f32) {
    if !has_rtl(s) {
        return (Cow::Borrowed(s), Vec::new(), 1000.0);
    }
    let Some(sh) = shaper() else { return (Cow::Borrowed(s), Vec::new(), 1000.0) };
    let upem = sh.face.units_per_em() as f32;
    let bidi = unicode_bidi::BidiInfo::new(s, Some(base_level()));
    let mut out = String::with_capacity(s.len());
    let mut marks: Vec<Mark> = Vec::new();
    for para in &bidi.paragraphs {
        let range = para.range.clone();
        let (levels, runs) = bidi.visual_runs(para, range.clone());
        // W5/W7 of the bidi algorithm fold a percent sign that follows a number into the number's own run, so "85%"
        // stays "85%". The bidi pass here leaves the sign as a neutral of its own, which put it on the far side of the
        // digits in an Arabic line (her report, 25 December 2026: the volume OSD read «%85» where the reference draws
        // «85%»). A run that is nothing but such a sign, drawn just before a run that is nothing but digits, belongs
        // to that number: the digits first, then the sign, both left to right.
        let runs: Vec<_> = runs;
        let mut merged: Vec<(usize, usize)> = Vec::new();
        let mut i = 0;
        while i < runs.len() {
            if i + 1 < runs.len() {
                let a = &s[runs[i].clone()];
                let b = &s[runs[i + 1].clone()];
                let sign_only = !a.is_empty() && a.chars().all(|c| matches!(c, '%' | '\u{2030}' | '\u{00B0}'));
                let digits_only = !b.is_empty() && b.chars().all(|c| c.is_ascii_digit());
                if sign_only && digits_only {
                    merged.push((runs[i + 1].start, runs[i + 1].end));
                    merged.push((runs[i].start, runs[i].end));
                    i += 2;
                    continue;
                }
                // A number that carries its sign: "-64.7" inside an Arabic sentence. The minus is a neutral of its
                // own to the bidi algorithm, so it lands on the far side of the digits and the line reads "64.7-"
                // (her report, 27 December 2026). Where the two runs touch in the string and the sign comes first,
                // the sign is drawn first - a sign and its number are one word. A hyphen with a space on either side
                // ("1 - 2") does not touch and is left alone.
                let number_first = !a.is_empty() && a.chars().all(|c| c.is_ascii_digit() || matches!(c, '.' | ','));
                let minus_only = !b.is_empty() && b.chars().all(|c| matches!(c, '-' | '+' | '\u{2212}'));
                if number_first && minus_only && runs[i].start == runs[i + 1].end {
                    merged.push((runs[i + 1].start, runs[i + 1].end));
                    merged.push((runs[i].start, runs[i].end));
                    i += 2;
                    continue;
                }
            }
            merged.push((runs[i].start, runs[i].end));
            i += 1;
        }
        for (k, r) in merged.iter().enumerate() {
            let run = &s[r.0..r.1];
            if run.is_empty() {
                continue;
            }
            let level = levels.get(r.0.saturating_sub(range.start)).copied().unwrap_or(para.level);
            if level.is_rtl() {
                if has_rtl(run) {
                    let base = out.chars().count();
                    // No mirroring pass here: the shaper lays the run out right to left and applies UAX #9 rule L4
                    // itself, so «(اختياري)» already comes back with the opening bracket on the left, the way HarfBuzz
                    // and Raqm draw it. A hand mirror on top of that is a second mirror, and the brackets come out
                    // inside out - which is the defect she reported on 25 December 2026.
                    let shaped = run_with_marks(&sh.face, &sh.rev, run, &mut marks, base);
                    out.push_str(&shaped);
                } else {
                    // A run with no Arabic letter in it never reaches the shaper, so nothing has mirrored it: a
                    // bracket pair standing between the Arabic and a Latin word is its own run, and reversal alone
                    // leaves it inside out. This is the one place a mirror belongs - the shaped path above already
                    // carries the standard's own L4 pass.
                    // A sign a number carries stays with the number. The run is reversed as a whole, so a sign
                    // sitting at its end - the minus of the NEXT number, since neutrals between two numbers are one
                    // run - would be drawn after this one instead: "-64.7 / -46.8" came out "64.7- / 46.8-" (her
                    // report, 27 December 2026). The sign is drawn last, which puts it just before its own digits.
                    let next_is_number = merged
                        .get(k + 1)
                        .map(|n| s[n.0..n.1].chars().next().map(|c| c.is_ascii_digit()).unwrap_or(false))
                        .unwrap_or(false);
                    let mut chars: Vec<char> = run.chars().collect();
                    let mut sign = None;
                    if next_is_number {
                        if let Some(&c) = chars.last() {
                            if matches!(c, '-' | '+' | '\u{2212}') {
                                sign = chars.pop();
                            }
                        }
                    }
                    out.extend(chars.into_iter().rev().map(crate::mirror::mirrored));
                    if let Some(c) = sign {
                        out.push(c);
                    }
                }
            } else {
                out.push_str(run);
            }
        }
    }
    (Cow::Owned(out), marks, upem)
}

/// How one word is decided, letter by letter and glyph by glyph: the joining class each letter was given, the
/// position that follows, the codepoint the standard table gives for it, and the glyph id with the codepoint the
/// face's cmap names for that glyph. Diagnostic only (YPLAYER_FORMDUMP).
pub fn form_dump(text: &str) -> String {
    let Some(sh) = shaper() else { return String::from("no Arabic face") };
    let mut out = format!("word: {text}\n");
    let mut buf = rustybuzz::UnicodeBuffer::new();
    buf.push_str(text);
    buf.set_direction(rustybuzz::Direction::RightToLeft);
    let shaped = rustybuzz::shape(&sh.face, &[], buf);
    for (info, p) in shaped.glyph_infos().iter().zip(shaped.glyph_positions()) {
        let at = (info.cluster as usize).min(text.len());
        let first = text[at..].chars().next().unwrap_or(' ');
        let cmap = sh.rev.get(&(info.glyph_id as u16)).map(|c| format!("U+{:04X}", *c as u32)).unwrap_or_else(|| String::from("none"));
        out.push_str(&format!("  glyph {} cluster {} advance {} cmap {}\n", info.glyph_id, first, p.x_advance, cmap));
    }
    let letters: Vec<char> = text.chars().filter(|c| !is_mark(*c)).collect();
    for (i, c) in letters.iter().enumerate() {
        let class = if crate::arabic_forms::form(*c, 2).is_some() {
            "dual"
        } else if crate::arabic_forms::form(*c, 1).is_some() {
            "right"
        } else {
            "none"
        };
        let prev_joins = if i > 0 { joins_forward(letters[i - 1]) } else { false };
        let next_joins = letters.get(i + 1).map(|n| joins_backward(*n)).unwrap_or(false);
        let pos = match (prev_joins, next_joins) {
            (true, true) => 3,
            (true, false) => 1,
            (false, true) => 2,
            (false, false) => 0,
        };
        let f = crate::arabic_forms::form(*c, pos).map(|x| format!("U+{:04X}", x as u32)).unwrap_or_else(|| String::from("none"));
        out.push_str(&format!(
            "  letter {c} class {class} prev_joins {prev_joins} next_joins {next_joins} pos {pos} table {f}\n"
        ));
    }
    out
}

/// The string to hand to the painter: unchanged and borrowed when it holds no right-to-left character.
pub fn shape(s: &str) -> Cow<'_, str> {
    if !has_rtl(s) {
        return Cow::Borrowed(s);
    }
    let Some(sh) = shaper() else { return Cow::Borrowed(s) };
    // the paragraph's base direction is the interface's (base_level), so a Latin-first line with Arabic in it is
    // laid out the way an Arabic reader reads it
    let bidi = unicode_bidi::BidiInfo::new(s, Some(base_level()));
    let mut out = String::with_capacity(s.len());
    for para in &bidi.paragraphs {
        let range = para.range.clone();
        let (levels, runs) = bidi.visual_runs(para, range.clone());
        // the same rule the marked path takes (see shape_marks): a run that is nothing but a percent sign, drawn just
        // before a run that is nothing but digits, belongs to that number - the digits first, then the sign
        let mut merged: Vec<(usize, usize)> = Vec::new();
        let mut i = 0;
        while i < runs.len() {
            if i + 1 < runs.len() {
                let a = &s[runs[i].clone()];
                let b = &s[runs[i + 1].clone()];
                let sign_only = !a.is_empty() && a.chars().all(|c| matches!(c, '%' | '\u{2030}' | '\u{00B0}'));
                let digits_only = !b.is_empty() && b.chars().all(|c| c.is_ascii_digit());
                if sign_only && digits_only {
                    merged.push((runs[i + 1].start, runs[i + 1].end));
                    merged.push((runs[i].start, runs[i].end));
                    i += 2;
                    continue;
                }
                // A number that carries its sign: "-64.7" inside an Arabic sentence. The minus is a neutral of its
                // own to the bidi algorithm, so it lands on the far side of the digits and the line reads "64.7-"
                // (her report, 27 December 2026). Where the two runs touch in the string and the sign comes first,
                // the sign is drawn first - a sign and its number are one word. A hyphen with a space on either side
                // ("1 - 2") does not touch and is left alone.
                let number_first = !a.is_empty() && a.chars().all(|c| c.is_ascii_digit() || matches!(c, '.' | ','));
                let minus_only = !b.is_empty() && b.chars().all(|c| matches!(c, '-' | '+' | '\u{2212}'));
                if number_first && minus_only && runs[i].start == runs[i + 1].end {
                    merged.push((runs[i + 1].start, runs[i + 1].end));
                    merged.push((runs[i].start, runs[i].end));
                    i += 2;
                    continue;
                }
            }
            merged.push((runs[i].start, runs[i].end));
            i += 1;
        }
        for (k, r) in merged.iter().enumerate() {
            let run = &s[r.0..r.1];
            if run.is_empty() {
                continue;
            }
            let level = levels.get(r.0.saturating_sub(range.start)).copied().unwrap_or(para.level);
            // the same L4 pass the other drawing path takes: this one reversed the run and never mirrored it, so a
            // bracket came out inside out wherever a string reached the painter through here (her report, 25 December
            // 2026: «(اختياري)» drawn as «)اختياري(»)
            if level.is_rtl() {
                if has_rtl(run) {
                    // same rule as the marked path: the shaper owns L4, nothing mirrors on top of it
                    out.push_str(&sh.run(run));
                } else {
                    // digits and punctuation inside an Arabic line: reversed and mirrored, never shaped
                    // A sign a number carries stays with the number. The run is reversed as a whole, so a sign
                    // sitting at its end - the minus of the NEXT number, since neutrals between two numbers are one
                    // run - would be drawn after this one instead: "-64.7 / -46.8" came out "64.7- / 46.8-" (her
                    // report, 27 December 2026). The sign is drawn last, which puts it just before its own digits.
                    let next_is_number = merged
                        .get(k + 1)
                        .map(|n| s[n.0..n.1].chars().next().map(|c| c.is_ascii_digit()).unwrap_or(false))
                        .unwrap_or(false);
                    let mut chars: Vec<char> = run.chars().collect();
                    let mut sign = None;
                    if next_is_number {
                        if let Some(&c) = chars.last() {
                            if matches!(c, '-' | '+' | '\u{2212}') {
                                sign = chars.pop();
                            }
                        }
                    }
                    out.extend(chars.into_iter().rev().map(crate::mirror::mirrored));
                    if let Some(c) = sign {
                        out.push(c);
                    }
                }
            } else {
                out.push_str(run);
            }
        }
    }
    Cow::Owned(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn latin_is_untouched() {
        for s in ["Play / pause", "Ctrl + O", "yPlayer", ""] {
            assert!(matches!(shape(s), Cow::Borrowed(_)));
            assert_eq!(shape(s), s);
        }
    }

    #[test]
    fn arabic_letters_join() {
        // "ملف" - meem, lam, feh: initial, medial, final in a left-to-right drawing order
        let out = shape("ملف").into_owned();
        assert_eq!(out.chars().count(), 3);
        assert!(out.chars().any(|c| (0xFE70..=0xFEFF).contains(&(c as u32))), "no presentation form: {out:?}");
        // drawn left to right the word reads feh-final, lam-medial, meem-initial: the last letter of the word is
        // the leftmost glyph, and each letter took its joined form
        let cps: Vec<u32> = out.chars().map(|c| c as u32).collect();
        assert_eq!(cps, vec![0xFED2, 0xFEE0, 0xFEE3], "joined forms in drawing order: {out:?}");
    }

    /// The lam-alef pair is drawn as the one presentation form the block carries for it, which is the ligature the
    /// standard expects: "لا" becomes "\u{FEFB}", a single character that stands for both letters. The count test
    /// below therefore leaves it out - it is the one place where fewer characters is the right answer.
    #[test]
    fn lam_alef_is_one_ligature_glyph() {
        let out = shape("لا").into_owned();
        assert_eq!(out, "\u{FEFB}", "lam-alef drawn as its ligature: {out:?}");
    }

    /// A letter with a hamza carries a damma in four strings of the table ("أُضيف حديثًا" and the three others), and
    /// the alef body used to be dropped there: the context calls the letter initial, an alef with a hamza has no
    /// initial form, and the face's cmap names the glyph it drew as the combining hamza, so the mark drew alone. The
    /// base letter has to survive in every one of them, and the three other alefs must keep the form they had.
    #[test]
    fn an_alef_with_a_hamza_keeps_its_body_under_a_mark() {
        for s in [
            "أُضيف حديثًا",
            "أُنشئت قائمة التشغيل «%1»",
            "أُضيف إلى %1",
            "أُعيد ضبط مرشّحات الفيديو",
        ] {
            let out = shape(s).into_owned();
            // a lone hamza in the drawing means the alef under it went missing
            assert!(!out.contains('\u{0654}'), "{s}: the hamza drew without its alef: {out:?}");
            let letters = out.chars().filter(|c| !is_mark(*c)).count();
            let want = s.chars().filter(|c| !is_mark(*c)).count();
            assert_eq!(letters, want, "{s}: {out:?}");
            // the alef with the hamza is drawn: isolated U+FE83 at the start of a word, final U+FE84 after a joiner
            assert!(
                out.chars().any(|c| c == '\u{FE83}' || c == '\u{FE84}' || c == '\u{0623}'),
                "{s}: no alef with a hamza in {out:?}"
            );
        }
    }

    #[test]
    fn the_other_alefs_are_unchanged() {
        // إضافة: a hamza below an alef, which does join the letter after it and has an initial form
        let out = shape("إضافة").into_owned();
        // إ joins only the letter before it, so at the start of a word it is isolated (U+FE87), not initial. The run
        // is drawn left to right, so the first letter of the word is the LAST character of the run.
        assert!(out.contains('\u{FE87}'), "alef with hamza below, isolated: {out:?}");
        // آ: alef with a madda, no initial form, so it falls to isolated at the start of a word
        let out = shape("آخر").into_owned();
        assert!(out.contains('\u{FE81}'), "alef with a madda, isolated: {out:?}");
        // a plain alef in the same place
        let out = shape("ابدأ").into_owned();
        assert!(out.contains('\u{FE8D}'), "plain alef, isolated: {out:?}");
    }

    /// «بلا» and the lam-alef pairs: the lam and the alef become the one presentation form the block carries for the
    /// pair, wherever the pair sits in the word, and each pair has its own codepoint (لا, لأ, لإ, لآ).
    #[test]
    fn lam_alef_forms_in_every_position() {
        for (s, lig) in [
            ("لا", '\u{FEFB}'),
            ("بلا", '\u{FEFC}'),
            ("لأ", '\u{FEF7}'),
            ("لإ", '\u{FEF9}'),
            ("لآ", '\u{FEF5}'),
        ] {
            let out = shape(s).into_owned();
            assert!(out.contains(lig), "{s}: no lam-alef ligature {lig:?} in {out:?}");
            assert!(!out.contains('\u{0644}'), "{s}: a bare lam survived beside the alef: {out:?}");
        }
        // "الله": the four letters keep every character, whatever form the face builds them in
        let out = shape("الله").into_owned();
        assert_eq!(out.chars().filter(|c| !is_mark(*c)).count(), 4, "{out:?}");
        // "لأن": the lam-alef pair is one character for two letters, so the run is two characters for three letters
        let out = shape("لأن").into_owned();
        assert_eq!(out.chars().count(), 2, "{out:?}");
    }

    /// The class her report named (2026-12-25): a face that builds the Allah ligature but whose cmap does not name
    /// that glyph. The cluster's letters have to come out one by one, each in the position it takes, in the order the
    /// string is drawn. Before this the fallback pushed them in LOGICAL order, so a face like that drew
    /// "الحمد لله" as "الحمد ه ل ل" - three isolated letters, reversed.
    #[test]
    fn an_unnamed_ligature_cluster_keeps_its_letters_joined_and_in_order() {
        let path = "/usr/share/fonts/truetype/noto/NotoNaskhArabic-Regular.ttf";
        let Ok(bytes) = std::fs::read(path) else { return }; // the face is not on every machine
        let Some(face) = rustybuzz::Face::from_slice(&bytes, 0) else { return };
        // a face whose cmap names nothing: the unnamed-ligature path, which is the one the Windows face takes
        let empty: HashMap<u16, char> = HashMap::new();
        // "لله" alone: final ha, medial lam, initial lam, in the drawn order
        assert_eq!(run_with(&face, &empty, "لله"), "\u{FEEA}\u{FEE0}\u{FEDF}");
        // mid-word and at the end of a word: no bare isolated lam, no bare isolated ha, and every character kept
        for s in ["الحمد لله", "لله", "الله", "اللغة", "محمد لله", "باللغة", "ليلى"] {
            let drawn = run_with(&face, &empty, s);
            assert_eq!(drawn.chars().count(), s.chars().count(), "{s}: {drawn:?}");
            assert!(!drawn.contains('\u{0644}'), "{s}: a bare isolated lam survived: {drawn:?}");
            assert!(!drawn.contains('\u{0647}'), "{s}: a bare isolated ha survived: {drawn:?}");
        }
        // "ليلى": no lam-lam at all, and its final alef maqsura is drawn first (leftmost)
        assert!(run_with(&face, &empty, "ليلى").starts_with('\u{FEF0}'), "leyla: {:?}", run_with(&face, &empty, "ليلى"));
    }

    #[test]
    fn a_ligature_keeps_every_character() {
        // "الحمد لله": the face builds the Allah ligature over the last three letters, so one glyph covers three
        // characters. Every one of them has to survive shaping. ("لا" is left out: its ligature is a single
        // character by design, pinned by the test above.)
        for s in ["الحمد لله", "الله", "إن شاء الله", "بسم الله الرحمن الرحيم"] {
            let out = shape(s).into_owned();
            assert_eq!(out.chars().count(), s.chars().count(), "{s}: {out:?}");
        }
    }

    #[test]
    fn a_face_that_builds_the_allah_ligature_keeps_every_character() {
        // Noto Naskh Arabic (the face the reference's Linux used before her font instruction) builds the Allah
        // ligature: the three letters of "لله" come back as ONE glyph, which is the case that lost text. Whatever
        // the face does with the cluster, every character of it has to survive.
        let path = "/usr/share/fonts/truetype/noto/NotoNaskhArabic-Regular.ttf";
        let Ok(bytes) = std::fs::read(path) else { return }; // the face is not on every machine
        let Some(face) = rustybuzz::Face::from_slice(&bytes, 0) else { return };
        let Some(rev) = reverse_cmap(&bytes) else { return };
        let mut b = rustybuzz::UnicodeBuffer::new();
        b.push_str("الحمد لله");
        b.set_direction(rustybuzz::Direction::RightToLeft);
        let out = rustybuzz::shape(&face, &[], b);
        assert!(out.len() < 9, "this face no longer builds the ligature: {} glyphs for 9 characters", out.len());
        for s in ["الحمد لله", "الله", "لا", "إن شاء الله", "بسم الله الرحمن الرحيم"] {
            let drawn = run_with(&face, &rev, s);
            assert_eq!(drawn.chars().count(), s.chars().count(), "{s}: {drawn:?}");
        }
    }

    /// Not a test: prints what each face does with the ligatures, for docs/differences.md. Run with
    /// `cargo test --release ligature_faces -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn ligature_faces() {
        for path in [
            "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
            "/usr/share/fonts/truetype/noto/NotoNaskhArabic-Regular.ttf",
            "/usr/share/fonts/truetype/noto/NotoSansArabic-Regular.ttf",
        ] {
            let Ok(bytes) = std::fs::read(path) else { continue };
            let Some(face) = rustybuzz::Face::from_slice(&bytes, 0) else { continue };
            for s in ["الحمد لله", "لا"] {
                let mut b = rustybuzz::UnicodeBuffer::new();
                b.push_str(s);
                b.set_direction(rustybuzz::Direction::RightToLeft);
                let out = rustybuzz::shape(&face, &[], b);
                let clusters: Vec<u32> = out.glyph_infos().iter().map(|g| g.cluster).collect();
                println!("{path}: {s} -> {} glyph(s) for {} char(s), clusters {clusters:?}", out.len(), s.chars().count());
            }
        }
    }

    /// The four strings in the table that start with a Latin character and carry Arabic after it. Each is drawn
    /// with the interface's base direction (base_level), so the Latin that ends the sentence is drawn first, at the
    /// left end of the line, where an Arabic reader starts. With the first-strong rule this replaced, every one of
    /// them came out backwards (her report, 25 December 2026).
    #[test]
    fn a_label_takes_its_base_direction_from_the_interface() {
        // 1. the about page's last line: «VLC» وشعار مخروط VLC علامتان تجاريتان لـ VideoLAN.
        let s = "\u{ab}VLC\u{bb} وشعار مخروط VLC علامتان تجاريتان لـ VideoLAN.";
        let out = shape(s).into_owned();
        // the sentence's own full stop is a neutral in a right-to-left paragraph, so it is drawn to the left of the
        // Latin run it follows - ".VideoLAN" at the left end, not "VideoLAN."
        assert!(out.starts_with(".VideoLAN") || out.starts_with("VideoLAN"), "the last word is drawn first: {out:?}");
        assert!(out.contains("VLC") && out.ends_with("\u{ab}VLC\u{bb}"), "the first word is drawn last: {out:?}");
        // no count check here: the lam-alef pair in "لـ" draws as one ligature codepoint (lam_alef_is_one_ligature_glyph),
        // so this line is legitimately one character shorter than the string it came from
        // 2. Windows 11 يستدير زوايا النوافذ تلقائيًا.
        let out = shape("Windows 11 يستدير زوايا النوافذ تلقائيًا.").into_owned();
        assert!(out.ends_with("Windows 11"), "the Latin belongs at the right end: {out:?}");
        // 3. HDR إلى SDR: the Latin runs swap ends, so SDR is drawn first and HDR last
        let out = shape("HDR إلى SDR").into_owned();
        assert!(out.starts_with("SDR"), "{out:?}");
        assert!(out.ends_with("HDR"), "{out:?}");
        // 4. SoundFont من إضافة: the Arabic is drawn first and the Latin last
        let out = shape("SoundFont من إضافة").into_owned();
        assert!(out.ends_with("SoundFont"), "{out:?}");
        // the Arabic is still there, in some form: the face this system picks decides which (see arabic_letters_join)
        assert!(out.chars().any(|c| (0x0600..=0x06FF).contains(&(c as u32)) || (0xFE70..=0xFEFF).contains(&(c as u32))), "the Arabic went missing: {out:?}");
    }

    #[test]
    fn numbers_inside_arabic_keep_their_order() {
        // the number keeps its own order and stays at the right of an Arabic line, so drawn left to right it is
        // the last thing on the line
        let out = shape("5 ملفات").into_owned();
        assert!(out.ends_with('5'), "{out:?}");
        assert!(out.chars().any(|c| (0xFE70..=0xFEFF).contains(&(c as u32))), "{out:?}");
    }

    /// Diagnostic, not a check: prints the visual runs and their levels, which is how the percent-sign split was
    /// found (25 December 2026). `cargo test --release --features rtl dump_runs -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn dump_runs() {
        let s = "مستوى الصوت 85%";
        let bidi = unicode_bidi::BidiInfo::new(s, Some(base_level()));
        for para in &bidi.paragraphs {
            let (levels, runs) = bidi.visual_runs(para, para.range.clone());
            println!("para level {:?}", para.level);
            for r in runs {
                let level = levels.get(r.start.saturating_sub(para.range.start)).copied();
                println!("run {:?} {:?} -> {:?}", r.clone(), level, &s[r.clone()]);
            }
        }
    }

    #[test]
    fn a_signed_number_keeps_its_sign_in_front() {
        // her report of 27 December 2026: the 0.9.46 notes drew "-64.7" as "64.7-"
        let s = "الصوت: -64.7 / -46.8 dBFS عند 200 %";
        let out = shape(s).to_string();
        let at = out.find("64.7").expect("the number is drawn");
        assert_eq!(&out[at - 1..at], "-", "the sign comes before its number: {out}");
        // a hyphen with a space on either side is a separator, not a sign, and is left where the algorithm puts it
        let r = "من 1 - 2 مرات";
        let out = shape(r).to_string();
        assert!(!out.contains("-21") && !out.contains("-12"), "a spaced hyphen is not folded into a number: {out}");
    }

    #[test]
    fn a_percent_after_a_number_stays_after_it() {
        // her report (25 December 2026): the volume OSD read «%85» where the reference draws «85%»
        let out = shape("مستوى الصوت 85%").into_owned();
        let i = out.find('8').expect(&out);
        assert!(out[i..].starts_with("85%"), "{out:?}");
    }

    #[test]
    fn a_mark_is_kept_and_placed() {
        // "عالٍ": three letters and a kasratan. The mark is not in the string - a zero-advance character in a run
        // that is drawn advance by advance lands wherever the pen is - it comes back with the letter it sits on.
        let (txt, marks, _) = shape_marks("عالٍ");
        assert_eq!(txt.chars().count(), 3, "letters only: {txt:?}");
        assert_eq!(marks.len(), 1, "one mark");
        assert_eq!(marks[0].ch, '\u{64D}', "the kasratan itself");
        assert_eq!(marks[0].base, 0, "on the lam, the run's first drawn character");
        // and the string the painter would get holds no mark at all
        assert!(!shape("عالٍ").chars().any(is_mark), "no mark left in the run");
    }
}

#[cfg(test)]
mod mirror_tests {
    use super::*;

    /// The drawn order of a bracket pair around Arabic, pinned against the reference renderer.
    ///
    /// UAX #9 rule L4 mirrors a character whose level is odd, and the shaper already does that: rustybuzz lays the
    /// Arabic run out right to left and returns «(اختياري)» with U+0028 first, which is exactly what HarfBuzz and
    /// Raqm draw (`d.text(..., direction="rtl")` in Pillow, 25 December 2026). So there is no mirroring pass of our
    /// own, and a test that expects one pins a double mirror - the defect she reported: «)اختياري(» instead of
    /// «(اختياري)».
    #[test]
    fn brackets_around_arabic_keep_written_order() {
        for s in ["(اختياري)", "(موسيقى)", "[نص]"] {
            let out = shape(s);
            let cps: Vec<String> = out.chars().map(|c| format!("U+{:04X}", c as u32)).collect();
            println!("{s} -> {out}   [{}]", cps.join(" "));
            assert_eq!(out.chars().next(), s.chars().next(), "the opening bracket stays at the left edge: {s}");
            assert_eq!(out.chars().last(), s.chars().last(), "and the closing one at the right edge: {s}");
        }
    }

    /// The marked path (the one the painter uses) draws the same order as the plain one.
    #[test]
    fn marked_path_agrees_with_plain() {
        for s in ["(اختياري)", "«الإعدادات»"] {
            let (m, _, _) = shape_marks(s);
            println!("{s} -> {m}");
            assert_eq!(m.chars().next(), s.chars().next(), "left edge: {s}");
            assert_eq!(m.chars().last(), s.chars().last(), "right edge: {s}");
        }
    }

    /// Around a Latin word the pair must not move either, and the Latin itself is not reversed.
    #[test]
    fn brackets_around_latin_stay() {
        let out = shape("مزوّدك (m3u)");
        println!("مزوّدك (m3u) -> {out}");
        let i = out.find('(').expect("an opening bracket is drawn");
        let j = out.find(')').expect("a closing bracket is drawn");
        assert!(i < j, "left-to-right bracket order is kept around a Latin word");
        assert!(out.contains("m3u"), "the Latin word keeps its own order: {out}");
    }
}

#[cfg(test)]
mod parley_probe {
    /// B (her choice): parley as an oracle. This probe only proves the integration works on our own face and shows
    /// the line ranges it returns; the counting harness comes after it.
    #[test]
    fn breaks_one_paragraph() {
        use parley::style::{FontFamily, StyleProperty};
        use parley::{BaseDirection, FontContext, LayoutContext};

        let bytes = crate::theme::arabic_face_bytes().expect("the Arabic face is bundled");
        let mut fonts = FontContext::new();
        fonts
            .collection
            .register_fonts(parley::fontique::Blob::new(std::sync::Arc::new(bytes)), None);
        let family = fonts
            .collection
            .family_names()
            .next()
            .map(|n| n.to_string())
            .expect("the registered face names a family");
        let mut layouts = LayoutContext::new();
        let text = "مزوّدك (m3u)، أضف رابطًا من القائمة ثم اختر القناة التي تريد مشاهدتها الآن";
        let mut builder = layouts.ranged_builder(&mut fonts, &text, 1.0, true);
        builder.set_base_direction(BaseDirection::Rtl);
        builder.push_default(StyleProperty::FontFamily(FontFamily::named(family.as_str())));
        builder.push_default(StyleProperty::FontSize(12.5));
        let mut layout: parley::Layout<()> = builder.build(&text);
        layout.break_all_lines(Some(220.0));
        let ranges: Vec<(usize, usize)> = layout.lines().map(|l| (l.text_range().start, l.text_range().end)).collect();
        println!("family {family} lines {ranges:?}");
        for (a, b) in ranges.clone() {
            println!("  [{}]", &text[a..b]);
        }
        assert!(!ranges.is_empty(), "parley broke the paragraph into lines");
    }
}

#[cfg(test)]
mod parley_measure {
    use super::*;
    use parley::style::{FontFamily, StyleProperty};
    use parley::{BaseDirection, FontContext, LayoutContext};

    /// Our own measurement: the advance width of a string as this program draws it, from the same face the shaper
    /// uses. This is the number parley's lines have to agree with.
    fn our_width(text: &str, px: f32) -> f32 {
        // the one measurement the program itself uses (src/text_break.rs), format characters excluded
        return crate::text_break::measure(text, px);
        #[allow(unreachable_code)]
        let sh = shaper().expect("the face is bundled");
        let shaped = shape(text);
        let upem = sh.face.units_per_em() as f32;
        let mut total = 0.0f32;
        for c in shaped.chars() {
            let gid = sh.face.glyph_index(c).map(|g| g.0).unwrap_or(0);
            let adv = sh.face.glyph_hor_advance(rustybuzz::ttf_parser::GlyphId(gid)).unwrap_or(0) as f32;
            total += adv;
        }
        total / upem * px
    }

    fn parley_only<B: parley::Brush>(text: &str, w: f32, fonts: &mut FontContext, layouts: &mut LayoutContext<B>, family: &str) -> Option<Vec<String>> {
        let mut b = layouts.ranged_builder(fonts, text, 1.0, true);
        b.set_base_direction(BaseDirection::Rtl);
        b.push_default(StyleProperty::FontFamily(FontFamily::named(family)));
        b.push_default(StyleProperty::FontSize(12.5));
        let mut l = b.build(text);
        l.break_all_lines(Some(w));
        Some(l.lines().map(|x| text[x.text_range().start..x.text_range().end].trim().to_string()).collect())
    }

    #[test]
    fn counts() {
        let bytes = crate::theme::arabic_face_bytes().expect("the Arabic face is bundled");
        let mut fonts = FontContext::new();
        fonts.collection.register_fonts(parley::fontique::Blob::new(std::sync::Arc::new(bytes)), None);
        let family = fonts.collection.family_names().next().map(|n| n.to_string()).expect("a family");
        let mut layouts = LayoutContext::new();

        // the corpus: every Arabic line the interface can draw, plus the mixed strings that break today
        let mut corpus: Vec<String> = crate::i18n::all_ar_strings().into_iter().map(|s| s.to_string()).collect();
        for extra in [
            "مزوّدك (m3u)، أضف رابطًا من القائمة",
            "اسم الملف: S01E02 Episode Title 1080p WEB-DL.mkv",
            "1.00× السرعة، 00:12:34 المدة",
            "الملف /home/user/مكتبة/أفلام/اسم-طويل-جدًا-للملف.mp4 لم يُعثر عليه",
        ] {
            corpus.push(extra.to_string());
        }
        // the widths the sites really use: the search field, a queue row, a settings note, the empty state, plus the
        // pixel either side of each, which is where an off-by-one in a break shows up
        let widths = [160.0f32, 161.0, 239.0, 240.0, 241.0, 299.0, 300.0, 301.0, 339.0, 340.0, 341.0, 420.0];
        let (mut overflow, mut waste, mut emergency, mut lines_total) = (0, 0, 0, 0);
        let (mut over_isolate, mut over_plain) = (0, 0);
        let mut worst: Vec<(f32, String)> = Vec::new();

        for text in &corpus {
            for w in widths {
                let mut b = layouts.ranged_builder(&mut fonts, text, 1.0, true);
                b.set_base_direction(BaseDirection::Rtl);
                b.push_default(StyleProperty::FontFamily(FontFamily::named(family.as_str())));
                b.push_default(StyleProperty::FontSize(12.5));
                let mut layout: parley::Layout<()> = b.build(text);
                layout.break_all_lines(Some(w));
                let ranges: Vec<(usize, usize)> = layout.lines().map(|l| (l.text_range().start, l.text_range().end)).collect();
                lines_total += ranges.len();
                for (i, (a, b)) in ranges.iter().enumerate() {
                    let line = &text[*a..*b];
                    let ours = our_width(line, 12.5);
                    if ours > w + 0.5 {
                        overflow += 1;
                        if text.contains('\u{2066}') || text.contains('\u{202A}') { over_isolate += 1 } else { over_plain += 1 }
                        worst.push((ours - w, line.to_string()));
                    }
                    // waste: the next word would still have fitted
                    if let Some((_, next_end)) = ranges.get(i + 1) {
                        let next_word: String = text[*b..*next_end].split_whitespace().next().unwrap_or("").to_string();
                        if !next_word.is_empty() {
                            let with_next = our_width(&format!("{line} {next_word}"), 12.5);
                            if with_next <= w {
                                waste += 1;
                            }
                        }
                    }
                    // emergency: the break splits a word - a letter on both sides of it, not punctuation or a space
                    let next_char = text[*b..].chars().next();
                    let prev_char = text[..*b].chars().next_back();
                    let letter = |c: Option<char>| matches!(c, Some(c) if c.is_alphabetic());
                    if letter(next_char) && letter(prev_char) {
                        emergency += 1;
                    }
                }
            }
        }
        worst.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));
        let mut fell_back: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
        for text in &corpus {
            for w in widths {
                if let Some(ranges) = {
                    let mut b = layouts.ranged_builder(&mut fonts, text, 1.0, true);
                    b.set_base_direction(BaseDirection::Rtl);
                    b.push_default(StyleProperty::FontFamily(FontFamily::named(family.as_str())));
                    b.push_default(StyleProperty::FontSize(12.5));
                    let mut l = b.build(text);
                    l.break_all_lines(Some(w));
                    Some(l.lines().map(|x| (x.text_range().start, x.text_range().end)).collect::<Vec<_>>())
                } {
                    if ranges.iter().any(|(a, b)| our_width(&text[*a..*b].trim(), 12.5) > w + 0.5) {
                        fell_back.insert(text.to_string());
                    }
                }
            }
        }
        println!("distinct strings the guard would fall back on: {} of {}", fell_back.len(), corpus.len());
        // the real guard, as it will run: src/text_break.rs decides per paragraph
        let mut guard_fires = 0usize;
        let mut guard_strings: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
        for text in &corpus {
            for w in widths {
                let parley_lines: Vec<String> = match parley_only(text, w, &mut fonts, &mut layouts, family.as_str()) {
                    Some(l) => l,
                    None => continue,
                };
                if parley_lines.iter().any(|l| crate::text_break::measure(l, 12.5) > w + 0.5) {
                    guard_fires += 1;
                    guard_strings.insert(text.to_string());
                }
            }
        }
        println!("guard fires on {} of {} paragraphs; distinct strings {}", guard_fires, corpus.len() * widths.len(), guard_strings.len());
        println!("corpus {} strings x {} widths", corpus.len(), widths.len());
        println!("lines {lines_total}  overflow {overflow}  waste {waste}  emergency {emergency}");
        println!("overflow split: in strings with an isolate run {over_isolate}, in plain strings {over_plain}");
        for (over, line) in worst.iter().take(5) {
            println!("  overflow by {over:.1}px: {line}");
        }
    }
}
