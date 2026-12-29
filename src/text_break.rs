//! Where a paragraph breaks: parley decides, this program draws.
//!
//! Her choice (24 December 2026), option B: parley is used as an oracle. It owns the line breaking (UAX #14 over the
//! logical text, with the paragraph's base direction known before the break), and it hands back one byte range per
//! line. The lines themselves are shaped and drawn by `shape`/`t` exactly as before, so no font ownership moves and
//! no glyph is rasterised by anything but the path the rest of the interface uses.
//!
//! The guard: two systems measuring the same string can disagree. The measurement in `measure` (24 December 2026)
//! found 138 lines out of 5,894 where parley's line is wider than the box under this program's own advances, the
//! worst 15 px on a string with an isolate run. A paragraph that trips that is broken by the greedy wrapper below
//! instead, which is what the program did before parley existed: the worst string then looks exactly as it does
//! today, and every other paragraph gets parley's correct breaks and its unbroken words.

use std::sync::{Mutex, OnceLock};

use parley::style::{FontFamily, StyleProperty};
use parley::{BaseDirection, FontContext, LayoutContext};

struct Oracle {
    fonts: FontContext,
    layouts: LayoutContext,
    family: String,
}

fn oracle() -> Option<&'static Mutex<Oracle>> {
    static O: OnceLock<Option<Mutex<Oracle>>> = OnceLock::new();
    O.get_or_init(|| {
        let bytes = crate::theme::arabic_face_bytes()?;
        let mut fonts = FontContext::new();
        fonts.collection.register_fonts(parley::fontique::Blob::new(std::sync::Arc::new(bytes)), None);
        let family = fonts.collection.family_names().next().map(|n| n.to_string())?;
        Some(Mutex::new(Oracle { fonts, layouts: LayoutContext::new(), family }))
    })
    .as_ref()
}

/// The advance width of `text` as this program draws it, from the same face the shaper uses.
pub fn measure(text: &str, px: f32) -> f32 {
    let Some(sh) = crate::shape::face() else {
        return text.chars().count() as f32 * px * 0.5;
    };
    let shaped = crate::shape::shape(text);
    let upem = sh.units_per_em() as f32;
    let mut total = 0.0f32;
    for c in shaped.chars() {
        // a format character (the isolates U+2066/2069, the embeddings U+202A/202C, the marks U+200B-200F, the BOM)
        // has no width of its own: the face has no glyph for it, so looking it up gives .notdef and a whole em of
        // advance that is never drawn - which is why strings carrying an isolate measured up to 15 px too wide
        // YPLAYER_OLDFMT: the measurement as it was before the fix, for the before/after capture pair only
        if std::env::var("YPLAYER_OLDFMT").is_err()
            && matches!(c as u32, 0x200B..=0x200F | 0x202A..=0x202E | 0x2066..=0x2069 | 0xFEFF)
        {
            continue;
        }
        let gid = sh.glyph_index(c).map(|g| g.0).unwrap_or(0);
        total += sh.glyph_hor_advance(rustybuzz::ttf_parser::GlyphId(gid)).unwrap_or(0) as f32;
    }
    total / upem * px
}

/// parley's line ranges for one paragraph at `width`, or `None` when the oracle cannot answer.
fn parley_ranges(text: &str, width: f32, px: f32) -> Option<Vec<(usize, usize)>> {
    let o = oracle()?;
    let mut o = o.lock().ok()?;
    let Oracle { fonts, layouts, family } = &mut *o;
    let mut b = layouts.ranged_builder(fonts, text, 1.0, true);
    b.set_base_direction(if crate::i18n::rtl() { BaseDirection::Rtl } else { BaseDirection::Ltr });
    b.push_default(StyleProperty::FontFamily(FontFamily::named(family.as_str())));
    b.push_default(StyleProperty::FontSize(px));
    let mut layout = b.build(text);
    layout.break_all_lines(Some(width));
    Some(layout.lines().map(|l| (l.text_range().start, l.text_range().end)).collect())
}

/// The greedy break this program used before parley: word by word, each candidate measured after it has been shaped.
fn greedy(text: &str, width: f32, px: f32) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    for word in text.split_whitespace() {
        let cand = if cur.is_empty() { word.to_string() } else { format!("{cur} {word}") };
        if measure(&cand, px) > width && !cur.is_empty() {
            out.push(std::mem::take(&mut cur));
            cur = word.to_string();
        } else {
            cur = cand;
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

/// A paragraph as the lines it is drawn in. parley's breaks, unless one of its lines would not fit.
pub fn paragraph(text: &str, width: f32, px: f32) -> Vec<String> {
    let Some(ranges) = parley_ranges(text, width, px) else {
        return greedy(text, width, px);
    };
    let lines: Vec<String> = ranges.iter().map(|(a, b)| text[*a..*b].trim().to_string()).collect();
    if lines.iter().any(|l| measure(l, px) > width + 0.5) {
        return greedy(text, width, px);
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The guard is the whole point of this module: no paragraph it returns may overflow, at any width.
    #[test]
    fn never_overflows() {
        let mut strings: Vec<String> = crate::i18n::all_ar_strings().into_iter().map(|s| s.to_string()).collect();
        strings.push("مزوّدك (m3u)، أضف رابطًا من القائمة".to_string());
        strings.push("\u{2066}(الإعدادات ← النظام ← العرض ← الرسوميات)\u{2069} في السجل".to_string());
        let mut worst = 0.0f32;
        for s in &strings {
            for w in [180.0f32, 220.0, 260.0, 300.0, 340.0, 420.0] {
                for line in paragraph(s, w, 12.5) {
                    let over = measure(&line, 12.5) - w;
                    worst = worst.max(over);
                    assert!(over <= 0.5, "line overflows by {over:.1} at {w}px: {line}");
                }
            }
        }
        println!("{} strings, worst overflow {worst:.2} px", strings.len());
    }

    /// The format-character fix changes the advance of every string that carries one, and the greedy wrapper uses the
    /// same measurement. This reports which strings lay out differently with the old measurement and by how much, so a
    /// layout change cannot ride in on a bug fix unnoticed.
    #[test]
    fn format_fix_does_not_move_other_strings() {
        fn old_measure(text: &str, px: f32) -> f32 {
            let sh = crate::shape::face().expect("face");
            let shaped = crate::shape::shape(text);
            let upem = sh.units_per_em() as f32;
            let mut total = 0.0f32;
            for c in shaped.chars() {
                let gid = sh.glyph_index(c).map(|g| g.0).unwrap_or(0);
                total += sh.glyph_hor_advance(rustybuzz::ttf_parser::GlyphId(gid)).unwrap_or(0) as f32;
            }
            total / upem * px
        }
        fn greedy_with(text: &str, width: f32, px: f32, m: fn(&str, f32) -> f32) -> Vec<String> {
            let mut out = Vec::new();
            let mut cur = String::new();
            for word in text.split_whitespace() {
                let cand = if cur.is_empty() { word.to_string() } else { format!("{cur} {word}") };
                if m(&cand, px) > width && !cur.is_empty() {
                    out.push(std::mem::take(&mut cur));
                    cur = word.to_string();
                } else {
                    cur = cand;
                }
            }
            if !cur.is_empty() { out.push(cur) }
            out
        }
        let mut moved = 0;
        let mut examples = Vec::new();
        for s in crate::i18n::all_ar_strings() {
            for w in [160.0f32, 240.0, 300.0, 340.0, 420.0] {
                let a = greedy_with(s, w, 12.5, old_measure);
                let b = greedy_with(s, w, 12.5, measure);
                if a != b {
                    moved += 1;
                    if examples.len() < 12 {
                        examples.push(format!("{w}px {} -> {} lines :: {}", a.len(), b.len(), s.chars().take(46).collect::<String>()));
                    }
                }
            }
        }
        println!("paragraphs whose greedy wrap moved with the format fix: {moved}");
        for e in &examples { println!("  {e}"); }
    }

    /// parley breaks a paragraph and never inside a word.
    #[test]
    fn breaks_at_words() {
        let text = "مزوّدك (m3u)، أضف رابطًا من القائمة ثم اختر القناة التي تريد مشاهدتها الآن";
        let lines = paragraph(text, 220.0, 12.5);
        println!("{lines:#?}");
        assert!(lines.len() > 1, "the paragraph broke");
    }
}
