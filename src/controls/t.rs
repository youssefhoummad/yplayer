// T.qml - text in the app's font (13px, the system's UI font)
use egui::{Align2, Color32, FontId, Painter, Pos2, Rect};

/// The size a label of `px` is drawn at: one point up (her instruction of 20 December - the interface's text reads
/// a point smaller than the reference, so every size goes up by one). The reference's own value stays at the call
/// sites, which is why this is one place and not two hundred.
///
/// A second thing asks this size and must not ask `px`: a paragraph's line breaks (`settings_window::wrap_lines`).
/// Broken at `px` and drawn at `px + 1`, a paragraph is 8% wider than the box it was broken for, and the last word
/// of every line runs past it - which is how the extensions page drew the catalog's description under the Install
/// button (0.8.361). One function, so the two cannot drift again.
pub fn draw_px(px: f32) -> f32 {
    px + 1.0
}

pub fn font(px: f32) -> FontId {
    FontId::proportional(draw_px(px))
}

/// The bold family at `px`, measured the way `font` measures: Button.qml:37 `font.weight: root.kind === "" ?
/// Font.Normal : Font.DemiBold` gives every button that is not the plain kind the DemiBold face, a primary and a ghost
/// both, at T's own size.
pub fn font_bold(px: f32) -> FontId {
    FontId::new(draw_px(px), egui::FontFamily::Name("bold".into()))
}

/// T { text: …; px: …; color: … }
pub fn t(painter: &Painter, pos: Pos2, anchor: Align2, text: &str, px: f32, color: Color32) -> Rect {
    t_face(painter, pos, anchor, text, px, color, false)
}

/// T { text: …; px: …; color: …; font.weight: Font.DemiBold } - the same drawing in the bold face.
pub fn t_bold(painter: &Painter, pos: Pos2, anchor: Align2, text: &str, px: f32, color: Color32) -> Rect {
    t_face(painter, pos, anchor, text, px, color, true)
}

fn t_face(painter: &Painter, pos: Pos2, anchor: Align2, text: &str, px: f32, color: Color32, bold: bool) -> Rect {
    let face = if bold { font_bold(px) } else { font(px) };
    // Arabic joins and orders its letters (src/shape.rs); a string with no right-to-left character comes back
    // borrowed and unchanged, so every Latin label draws exactly as it did
    let (shaped, marks, upem) = crate::shape::shape_marks(text);
    // the reference draws text with the system's own renderer (T.qml renderType: Text.NativeRendering), which lays
    // it on the pixel grid; at a fractional position egui softens the glyphs, so the position is rounded here
    let pos = egui::pos2(pos.x.round(), pos.y.round());
    let rect = painter.text(pos, anchor, shaped.as_ref(), face.clone(), color);
    paint_marks(painter, rect, shaped.as_ref(), &marks, upem, &face, px, color);
    rect
}

/// The same drawing, at a known left-top instead of an anchored position: the OSD, a dialog's body and every other
/// place that lays a line out itself goes through here, so a haraka lands on its letter there too.
pub fn t_left_top(painter: &Painter, at: Pos2, text: &str, px: f32, color: Color32) -> Rect {
    let face = font(px);
    let (shaped, marks, upem) = crate::shape::shape_marks(text);
    let at = egui::pos2(at.x.round(), at.y.round());
    let rect = painter.text(at, Align2::LEFT_TOP, shaped.as_ref(), face.clone(), color);
    paint_marks(painter, rect, shaped.as_ref(), &marks, upem, &face, px, color);
    rect
}

/// The marks of a line that was laid out somewhere else (a wrapped paragraph, a lyric line, a value in a dialog):
/// the galley is painted as it always was, and each mark is put over its own letter afterwards. The wrapping is not
/// touched - the rows already hold one glyph per character of the shaped string, so a mark's base finds its row.
pub fn galley_marks(painter: &Painter, at: Pos2, galley: &egui::Galley, logical: &str, px: f32, color: Color32) {
    galley_marks_from(painter, at, galley, logical, px, color, 0);
}

/// The same, for one run of a line that carries several: `start` is how many glyphs of the galley come before this
/// run (a bullet, the spans ahead of it), so a mark of this run still lands on its own letter. A line built span by
/// span - the "What's new" notes, where a bold phrase sits inside a plain one - draws each span's marks with this.
#[allow(clippy::too_many_arguments)]
pub fn galley_marks_from(painter: &Painter, at: Pos2, galley: &egui::Galley, logical: &str, px: f32, color: Color32, start: usize) {
    let (_, marks, upem) = crate::shape::shape_marks(logical);
    if marks.is_empty() {
        return;
    }
    let scale = (px + 1.0) / upem.max(1.0);
    let mut first = 0usize;
    for pr in &galley.rows {
        let n = pr.row.glyphs.len();
        let row_top = at.y + pr.pos.y;
        for m in marks.iter().filter(|m| m.base + start >= first && m.base + start < first + n) {
            let g = &pr.row.glyphs[m.base + start - first];
            let pen = at.x + pr.pos.x + g.pos.x;
            // the offset rustybuzz gives from the pen after the letter, or the middle of the letter when the face has
            // none (DejaVu gives none for the harakat)
            let x = if m.dx != 0.0 { pen + g.advance_width + m.dx * scale } else { pen + g.advance_width * 0.5 };
            let y = row_top - m.dy * scale;
            let mut buf = [0u8; 4];
            painter.text(egui::pos2(x.round(), y.round()), Align2::LEFT_TOP, m.ch.encode_utf8(&mut buf), font(px), color);
        }
        first += n;
    }
}

/// where the marks of a shaped line go
#[allow(clippy::too_many_arguments)]
fn paint_marks(painter: &Painter, rect: Rect, shaped: &str, marks: &[crate::shape::Mark], upem: f32, face: &egui::FontId, px: f32, color: Color32) -> Rect {
    // The marks (fatha, kasratan, shadda ...) are painted on their own, at the offset rustybuzz gave them from the
    // pen after their letter. In the run itself they would have no advance and land wherever the pen happened to
    // be, which is how "عالٍ" lost its kasratan.
    if !marks.is_empty() {
        let scale = (px + 1.0) / upem.max(1.0);
        let chars: Vec<char> = shaped.chars().collect();
        for m in marks {
            let end = m.base.min(chars.len().saturating_sub(1));
            let upto: String = chars[..=end].iter().collect();
            let before: String = chars[..end].iter().collect();
            let w_upto = painter.layout_no_wrap(upto, face.clone(), color).size().x;
            let w_before = painter.layout_no_wrap(before, face.clone(), color).size().x;
            // Where the mark goes: the offset rustybuzz gives it from the pen after its letter when the face has one,
            // and the middle of the letter's own advance when it does not (DejaVu gives none for the harakat).
            let x = if m.dx != 0.0 {
                rect.left() + w_upto + m.dx * scale
            } else {
                rect.left() + w_before + (w_upto - w_before) * 0.5
            };
            let at = egui::pos2(x.round(), (rect.top() - m.dy * scale).round());
            let mut buf = [0u8; 4];
            painter.text(at, Align2::LEFT_TOP, m.ch.encode_utf8(&mut buf), face.clone(), color);
        }
    }
    rect
}

/// T { elide: Text.ElideRight } inside `rect`: the text, cut with … when it does not fit.
pub fn t_elided(painter: &Painter, rect: Rect, anchor: Align2, text: &str, px: f32, color: Color32) -> Rect {
    let logical_text = text;
    let text = crate::shape::shape(text);
    let text = text.as_ref();
    let fits = |s: &str| painter.layout_no_wrap(s.to_owned(), font(px), color).size().x <= rect.width();
    if fits(text) {
        let size = painter.layout_no_wrap(text.to_owned(), font(px), color).size();
        let pos = anchor.align_size_within_rect(size, rect).min;
        return t_left_top(painter, pos, logical_text, px, color);
    }
    // The cut is taken from the LOGICAL string and shaped again afterwards. Cutting the shaped run instead split a
    // ligature and left its letters standing alone - "الحمد لله" came out "الحمد ه ل ل" whenever the name did not fit.
    let logical: Vec<char> = logical_text.chars().collect();
    let (mut lo, mut hi) = (0usize, logical.len());
    while lo < hi {
        let mid = (lo + hi + 1) / 2;
        let candidate: String = logical[..mid].iter().collect::<String>() + "…";
        let shaped = crate::shape::shape(&candidate);
        if fits(shaped.as_ref()) {
            lo = mid;
        } else {
            hi = mid - 1;
        }
    }
    let cut_logical: String = logical[..lo].iter().collect::<String>() + "…";
    let cut: String = crate::shape::shape(&cut_logical).into_owned();
    let size = painter.layout_no_wrap(cut, font(px), color).size();
    let pos = anchor.align_size_within_rect(size, rect).min;
    t_left_top(painter, pos, &cut_logical, px, color)
}

/// T { elide: Text.ElideNone } inside `rect`: the text, cut off at the rect's edge and drawn no further.
pub fn t_clipped(painter: &Painter, rect: Rect, anchor: Align2, text: &str, px: f32, color: Color32) -> Rect {
    let shaped = crate::shape::shape(text);
    let size = painter.layout_no_wrap(shaped.into_owned(), font(px), color).size();
    let pos = anchor.align_size_within_rect(size, rect).min;
    // through `t_left_top`, inside the clip: the marks go on the line they belong to
    let p = painter.with_clip_rect(rect);
    t_left_top(&p, pos, text, px, color)
}

/// A field's text (TextField.qml): a right-to-left run starts at the field's right edge, anything else at its left.
/// A centred label is untouched - only a field, which lays its text out from an edge, changes side.
pub fn t_field(painter: &Painter, rect: Rect, text: &str, px: f32, color: Color32) -> Rect {
    // TextField.qml:19-31 sets no horizontalAlignment, and Qt then takes the implicit alignment from the field's own
    // first strong character (qquicktextinput.cpp:686-700): a Latin run starts at the field's physical left, an
    // Arabic run at its right, each ragged on the other side. The mirroring branch of effectiveHAlign only runs for
    // an alignment set by hand, so it never applies here. The caret and the selection follow through
    // text_model::index_x, which reads the same rule.
    let a = if crate::shape::starts_rtl(text) { Align2::RIGHT_CENTER } else { Align2::LEFT_CENTER };
    t_elided(painter, rect, a, text, px, color)
}

/// A field's placeholder, which is not the field's text: TextField.qml:30's T is anchored to the input vertically
/// only, so it sits at the input's physical left edge whatever the interface reads and whatever its own script.
pub fn t_placeholder(painter: &Painter, rect: Rect, text: &str, px: f32, color: Color32) -> Rect {
    t_elided(painter, rect, Align2::LEFT_CENTER, text, px, color)
}

/// Where a field's caret sits: after the run, which for a right-to-left run is its left end.
pub fn field_caret_x(painter: &Painter, rect: Rect, text: &str, px: f32) -> f32 {
    let w = painter.layout_no_wrap(crate::shape::shape(text).into_owned(), font(px), Color32::WHITE).size().x;
    // the run's box sits at the field's leading edge, and inside that box the caret at the logical end of the run is
    // the box's left end for a right-to-left run and its right end for a left-to-right one
    let left = if crate::shape::starts_rtl(text) { (rect.right() - w).max(rect.left()) } else { rect.left() };
    if crate::shape::starts_rtl(text) {
        (left - 1.0).max(rect.left())
    } else {
        (left + w + 1.0).min(rect.right())
    }
}

#[cfg(test)]
mod bold_tests {
    // Button.qml:37: a button that is not the plain kind draws its word in Font.DemiBold, at T's own size - which in
    // this port is `draw_px`, one point up like every other label
    #[test]
    fn the_bold_face_is_the_bold_family_at_the_same_size() {
        let b = super::font_bold(13.0);
        assert_eq!(b.size, super::font(13.0).size);
        assert!(matches!(b.family, egui::FontFamily::Name(_)), "the bold face is the \"bold\" family, not the regular one");
    }
}
