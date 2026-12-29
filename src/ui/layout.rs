// The layout the widgets are placed by. Before this, every widget computed its own rect from the window's
// edges and nothing knew where its neighbour had landed, so at a narrow width two widgets could claim the
// same pixels. A Row and a Col hand out one slot at a time, so the neighbour's place is known before the
// next widget asks for its own.
use egui::{pos2, vec2, Align2, Rect, Ui};

/// A row of slots, left to right. Each `take` returns the slot and moves the cursor past it and the gap.
pub struct Row {
    pub cursor: f32,
    pub gap: f32,
}

impl Row {
    pub fn left(x: f32, gap: f32) -> Row {
        Row { cursor: x, gap }
    }
    /// A row that is filled from its right edge, as the reference anchors its right-hand clusters.
    pub fn right(x: f32, gap: f32) -> Row {
        Row { cursor: x, gap }
    }
    /// The next slot to the right: `w` wide, `h` high, centred on `cy`.
    pub fn take(&mut self, w: f32, h: f32, cy: f32) -> Rect {
        let r = Rect::from_min_size(pos2(self.cursor, cy - h / 2.0), vec2(w, h));
        self.cursor += w + self.gap;
        r
    }
    /// The next slot to the left, ending at the cursor.
    pub fn take_right(&mut self, w: f32, h: f32, cy: f32) -> Rect {
        let r = Rect::from_min_size(pos2(self.cursor - w, cy - h / 2.0), vec2(w, h));
        self.cursor -= w + self.gap;
        r
    }
    /// The space left after the slots taken so far, up to `end`.
    pub fn rest(&self, end: f32, cy: f32, h: f32) -> Rect {
        let (a, b) = if self.cursor <= end { (self.cursor, end) } else { (end, self.cursor) };
        Rect::from_min_size(pos2(a, cy - h / 2.0), vec2((b - a).max(0.0), h))
    }
}

/// A column of slots, top to bottom.
pub struct Col {
    pub cursor: f32,
    pub gap: f32,
}

impl Col {
    pub fn top(y: f32, gap: f32) -> Col {
        Col { cursor: y, gap }
    }
    pub fn take(&mut self, h: f32, x: f32, w: f32) -> Rect {
        let r = Rect::from_min_size(pos2(x, self.cursor), vec2(w, h));
        self.cursor += h + self.gap;
        r
    }
    pub fn rest(&self, bottom: f32, x: f32, w: f32) -> Rect {
        Rect::from_min_size(pos2(x, self.cursor), vec2(w, (bottom - self.cursor).max(0.0)))
    }
}

/// Where a row of items sits in its rect: against the leading edge of the area, the trailing one, or centred.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum RowAt {
    Leading,
    Trailing,
    Center,
}

/// The rects of a row of items, in the order the row reads: the first item at the row's leading edge in the
/// interface's direction and the rest after it, `gap` apart, each `height` tall and centred on the area's middle.
///
/// A QML `Row` does exactly this - it mirrors with the layout, so in Arabic the row's first child is the rightmost -
/// and every row of buttons asks this instead of stepping x by hand, so the order of the buttons is the order of the
/// slice and no surface can place its own. Her instruction (2026-12-25): the row reverses as a whole in Arabic.
pub fn row(area: Rect, widths: &[f32], gap: f32, height: f32, at: RowAt) -> Vec<Rect> {
    let total = widths.iter().sum::<f32>() + gap * (widths.len().saturating_sub(1)) as f32;
    let rtl = crate::i18n::rtl();
    // the leading edge of the whole row, from which the items run in the reading direction
    let start = match at {
        RowAt::Leading => {
            if rtl {
                area.right()
            } else {
                area.left()
            }
        }
        RowAt::Trailing => {
            if rtl {
                area.left() + total
            } else {
                area.right() - total
            }
        }
        RowAt::Center => {
            if rtl {
                area.center().x + total / 2.0
            } else {
                area.center().x - total / 2.0
            }
        }
    };
    let cy = area.center().y;
    let mut cursor = start;
    let mut out = Vec::with_capacity(widths.len());
    for w in widths {
        let rect = if rtl {
            let r = Rect::from_min_size(pos2(cursor - w, cy - height / 2.0), vec2(*w, height));
            cursor -= w + gap;
            r
        } else {
            let r = Rect::from_min_size(pos2(cursor, cy - height / 2.0), vec2(*w, height));
            cursor += w + gap;
            r
        };
        out.push(rect);
    }
    out
}

/// The width a label takes at `px`, so a cluster can be measured before it is drawn.
pub fn measure(ui: &Ui, text: &str, px: f32) -> f32 {
    let text = crate::shape::shape(text);
    ui.painter().layout_no_wrap(text.into_owned(), crate::controls::t::font(px), egui::Color32::WHITE).size().x
}

/// The edge of a widget a mark hangs on. `Start` is the edge a line of text begins at - the left in English, the right
/// in Arabic - and `End` the other one. The reference anchors the duration badge on the picture's right and the count
/// chip on its left; in this build both take the mirrored edge, so a card reads the same way in both languages.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Edge {
    Start,
    End,
}

/// The vertical side of a line box that a text anchor takes: the top of it, or its middle.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Vert {
    Top,
    Middle,
}

impl Edge {
    /// Whether this edge is the rect's left one in the direction this build draws.
    pub fn is_left(self) -> bool {
        match self {
            Edge::Start => !crate::i18n::rtl(),
            Edge::End => crate::i18n::rtl(),
        }
    }

    /// The x of the edge itself in the direction this build draws.
    pub fn x(self, area: Rect) -> f32 {
        if self.is_left() {
            area.left()
        } else {
            area.right()
        }
    }
}

/// The rect of a card's own mark: `size` big, `inset` in from `edge` of `area`, `v_inset` in from its top - or from
/// its bottom when `bottom`. The one place that decides which edge "the card's own corner" is, so a badge, a check disc
/// and a count chip cannot end up on three different corners.
///
/// The inset is measured inwards from whichever physical edge the mark lands on: on the start edge the mark goes
/// `inset` to the right of it, on the end edge `inset` to the left of it. Measuring both sides from the right is the
/// mistake to avoid - in Arabic the start edge is the right one, so a badge measured that way went 6px outside the
/// picture instead of 6px inside it. A negative inset puts the mark just outside the edge, which is how the drop bar
/// sits beside the card it marks.
pub fn corner(area: Rect, edge: Edge, bottom: bool, inset: f32, v_inset: f32, size: egui::Vec2) -> Rect {
    // the inset is measured inwards from the edge, whichever physical side it landed on
    let x = if edge.is_left() { area.left() + inset } else { area.right() - inset - size.x };
    let y = if bottom { area.bottom() - v_inset - size.y } else { area.top() + v_inset };
    Rect::from_min_size(pos2(x, y), size)
}

/// Where a line of text begins on the card, and the alignment that puts it there.
pub fn anchor(edge: Edge, v: Vert) -> Align2 {
    match (edge.is_left(), v) {
        (true, Vert::Top) => Align2::LEFT_TOP,
        (true, Vert::Middle) => Align2::LEFT_CENTER,
        (false, Vert::Top) => Align2::RIGHT_TOP,
        (false, Vert::Middle) => Align2::RIGHT_CENTER,
    }
}

/// The text area of a TextField: `left` in from the field's physical left and `right` in from its physical right.
/// TextField.qml:21 writes both as physical margins (`leftMargin: 10 + root.iconLeft`, `rightMargin: 10`), so a
/// mirrored build does not swap them: a search field's magnifier and the text that follows it keep the left side in
/// both directions, and the run inside that area is what takes the field's own alignment.
pub fn field_text(area: Rect, left: f32, right: f32) -> Rect {
    Rect::from_min_max(pos2(area.left() + left, area.top()), pos2(area.right() - right, area.bottom()))
}

/// `by` in from `edge` of `area`: the one arithmetic every inset needs, so an inset is measured inwards from the
/// edge it landed on and never from the right in both directions.
pub fn inset(edge: Edge, area: Rect, by: f32) -> f32 {
    if edge.is_left() {
        area.left() + by
    } else {
        area.right() - by
    }
}

/// Where a line of text of width `w` begins when it is laid against the edge the interface reads from: the area's
/// left in the normal build, its right less the line's width in yPlayerRTL. The caller keeps its own `y`.
pub fn line_start(area: Rect, w: f32) -> f32 {
    if Edge::Start.is_left() {
        area.left()
    } else {
        area.right() - w
    }
}



/// The width of a line as the painter will draw it (`text_width`, next to the plain `measure`).
///
/// A label measured here and drawn by `t::t` are the same width only if both ask the same question: `t::t` shapes the
/// text (src/shape.rs), and shaping is what turns Arabic letters into joined presentation forms, which are not the
/// width of the raw characters. Measuring the unshaped string sizes a row for text nobody draws - the label and the
/// gap beside it then sit a few pixels apart. This is the one place that answers "how wide will this be", so a caller
/// cannot get it wrong twice.
pub fn text_width(ui: &Ui, text: &str, font: egui::FontId) -> f32 {
    ui.painter().layout_no_wrap(crate::shape::shape(text).into_owned(), font, egui::Color32::WHITE).size().x
}

/// A wrapped paragraph laid against the edge the interface reads from: every row flush right in yPlayerRTL, flush
/// left otherwise. A T in the reference is a plain Text with no horizontalAlignment of its own, and Qt mirrors an
/// AlignLeft to AlignRight when the item's layout direction is right to left (qquicktext.cpp,
/// effectiveHorizontalAlignment) - so in the Arabic build a paragraph hugs the right edge, its English words
/// included. egui lays every row from the left of the galley unless the job says otherwise, which is what `halign`
/// is for.
pub fn paragraph(ui: &Ui, text: &str, font: egui::FontId, colour: egui::Color32, width: f32) -> std::sync::Arc<egui::Galley> {
    // shaped before it is laid out, for the same reason text_width shapes before it measures: the painter lays
    // characters one after another, and Arabic only reads correctly once the shaper has joined and ordered them
    let mut job = egui::text::LayoutJob::simple(crate::shape::shape(text).into_owned(), font, colour, width);
    job.halign = if Edge::Start.is_left() { egui::Align::LEFT } else { egui::Align::RIGHT };
    ui.painter().layout_job(job)
}

/// A bar's filled part: `frac` of `track`'s width, drawn from the edge the line starts at. The reference draws every
/// one of these from the physical left (QML's `width: parent.width * f`, x left at 0); here the fill grows from the
/// side the interface reads from, so a bar at half reads half from either end. `track` is the whole bar, and the fill
/// keeps its top and height, which is what lets a 3px card line and a 20px slider share the one call.
pub fn fill(track: Rect, frac: f32) -> Rect {
    let w = track.width() * frac;
    if crate::i18n::rtl() {
        Rect::from_min_size(pos2(track.right() - w, track.top()), vec2(w, track.height()))
    } else {
        Rect::from_min_size(track.min, vec2(w, track.height()))
    }
}

/// Keeps a rect inside `bounds` on the horizontal axis, so a panel never runs off the window.
pub fn clamp_x(r: Rect, bounds: Rect) -> Rect {
    let w = r.width();
    let x = r.left().clamp(bounds.left(), (bounds.right() - w).max(bounds.left()));
    Rect::from_min_size(pos2(x, r.top()), vec2(w, r.height()))
}

/// A row that follows the build's direction: in yPlayerRTL every slot is taken from the other edge, so the widget's
/// own code reads the same in both builds and a cluster that sat at the window's left sits at its right.
///
/// `leading` is the cluster the reference anchors on the side a line starts from (prev/play/next, the time), and
/// `trailing` the one it anchors on the side a line ends at (volume, fullscreen, the settings gear).
pub struct Dir {
    row: Row,
    /// which way the slots advance: the leading cluster in a left-to-right build and the trailing one in a
    /// right-to-left build both advance to the right
    rightward: bool,
}

impl Dir {
    pub fn leading(from_left: f32, from_right: f32, gap: f32) -> Dir {
        if crate::i18n::rtl() {
            Dir { row: Row::right(from_right, gap), rightward: false }
        } else {
            Dir { row: Row::left(from_left, gap), rightward: true }
        }
    }

    pub fn trailing(from_left: f32, from_right: f32, gap: f32) -> Dir {
        if crate::i18n::rtl() {
            Dir { row: Row::left(from_left, gap), rightward: true }
        } else {
            Dir { row: Row::right(from_right, gap), rightward: false }
        }
    }

    /// The next slot, taken from the row's own side.
    pub fn take(&mut self, w: f32, h: f32, cy: f32) -> Rect {
        if self.rightward {
            self.row.take(w, h, cy)
        } else {
            self.row.take_right(w, h, cy)
        }
    }

    /// Where the slots taken so far have reached.
    pub fn cursor(&self) -> f32 {
        self.row.cursor
    }

    /// The same cursor, moved inward by a gap (the quality pill's 6px before its slot).
    pub fn back(&mut self, by: f32) {
        if self.rightward {
            self.row.cursor -= by;
        } else {
            self.row.cursor += by;
        }
    }

    /// The same cursor, moved outward by a gap: the air before a slot. `back` pulls the cursor inwards, so it cannot
    /// be used to leave a gap before a slot - doing that put the volume bar on top of the Audio button's glyph.
    pub fn skip(&mut self, by: f32) {
        if self.rightward {
            self.row.cursor += by;
        } else {
            self.row.cursor -= by;
        }
    }

    pub fn gap(&self) -> f32 {
        self.row.gap
    }

    /// The space the slots taken so far leave behind: from `leading` up to the cursor in a left-to-right build, from
    /// the cursor up to `trailing` in a right-to-left one. A label drawn in it therefore begins at the widget's own
    /// leading edge and stops where the cluster begins, in both directions.
    pub fn rest(&self, leading: f32, trailing: f32, cy: f32, h: f32) -> Rect {
        if self.rightward {
            Rect::from_min_size(pos2(self.row.cursor, cy - h / 2.0), vec2((trailing - self.row.cursor).max(0.0), h))
        } else {
            Rect::from_min_size(pos2(leading, cy - h / 2.0), vec2((self.row.cursor - leading).max(0.0), h))
        }
    }
}
