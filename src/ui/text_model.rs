//! A text field's model: the caret, the selection and the keys that move them.
//!
//! The reference gets all of this from Qt's TextInput, for free: a caret, Left/Right/Home/End, Shift with any of
//! them, Ctrl+A/C/X/V, Backspace, Delete, a click that places the caret with a drag to select, and a double click
//! that takes a word. The port drew its fields by hand and took only `Event::Text` and Backspace, so this module is
//! that missing model, written once for every field (`TextField.qml` and the dialogs' fields).
//!
//! Where the caret and the selection sit is not a sum of character widths. The run's box sits at the field's own
//! leading edge - its right in Arabic, its left in English - whatever script is typed into it, and inside that box
//! index i counts from the run's left end for a left-to-right run and from its right end for a right-to-left one.
//! That is the same rule `t::field_caret_x` follows for the end of the run; this generalises it to every index.

use egui::{Key, Rect, Ui};

use crate::controls::t;

/// Where the caret is and where the selection started. `caret == anchor` means no selection.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Sel {
    pub caret: usize,
    pub anchor: usize,
}

impl Sel {
    /// The selected range, whichever way it was made.
    pub fn range(&self) -> (usize, usize) {
        (self.caret.min(self.anchor), self.caret.max(self.anchor))
    }
    pub fn is_empty(&self) -> bool {
        self.caret == self.anchor
    }
    /// The selected text, clamped to the string (the string can change under a stale selection).
    pub fn text<'a>(&self, s: &'a str) -> &'a str {
        let (a, b) = self.range();
        let n = s.chars().count();
        let a = a.min(n);
        let b = b.min(n);
        let start = byte_of(s, a);
        let end = byte_of(s, b);
        &s[start..end]
    }
    fn clamp(&mut self, s: &str) {
        let n = s.chars().count();
        self.caret = self.caret.min(n);
        self.anchor = self.anchor.min(n);
    }
}

/// Byte offset of a character index.
fn byte_of(s: &str, i: usize) -> usize {
    s.char_indices().nth(i).map(|(b, _)| b).unwrap_or(s.len())
}

/// The x of every glyph boundary of the run, from its left edge: `boundaries[k]` is where glyph `k` starts.
/// The whole string is shaped once, so a boundary never falls inside a joined letter: measuring a prefix
/// instead would shape the letter at the cut in its isolated form and move the edge by a pixel or two.
fn boundaries(ui: &Ui, s: &str, px: f32) -> Vec<f32> {
    let shaped = crate::shape::shape(s);
    let galley = ui.painter().layout_no_wrap(shaped.into_owned(), t::font(px), egui::Color32::WHITE);
    let mut v = vec![0.0f32];
    let mut x = 0.0;
    if let Some(row) = galley.rows.first() {
        for g in &row.glyphs {
            x += g.advance_width;
            v.push(x);
        }
    }
    v
}

/// The x of character index `i` in a field's text rectangle, on the shaped run.
pub fn index_x(ui: &Ui, rect: Rect, s: &str, i: usize, px: f32) -> f32 {
    let b = boundaries(ui, s, px);
    let m = b.len() - 1;
    let i = i.min(m);
    // the run's box sits where the field's own script puts it: Qt's implicit alignment is AlignRight for an Arabic
    // run and AlignLeft for a Latin one (qquicktextinput.cpp:686-700), so the box is flush to the field's right edge
    // for the first and to its left edge for the second
    let left = if crate::shape::starts_rtl(s) { (rect.right() - b[m]).max(rect.left()) } else { rect.left() };
    if crate::shape::starts_rtl(s) {
        // a right-to-left run is drawn in visual order, so logical index i counts from its right end
        (left + b[m] - (b[m] - b[m - i])).clamp(rect.left(), rect.right())
    } else {
        (left + b[i]).clamp(rect.left(), rect.right())
    }
}

/// The character index nearest to an x in the field. A right-to-left run counts from its right edge.
pub fn index_at(ui: &Ui, rect: Rect, s: &str, x: f32, px: f32) -> usize {
    let n = s.chars().count();
    let mut best = 0;
    let mut best_d = f32::INFINITY;
    for i in 0..=n {
        let d = (index_x(ui, rect, s, i, px) - x).abs();
        if d < best_d {
            best_d = d;
            best = i;
        }
    }
    best
}

/// The character index nearest an x on one line of the multi-line box, counted from that box's left edge.
pub fn ml_index_at_x(ui: &Ui, rect: Rect, s: &str, x: f32, px: f32, box_rtl: bool) -> usize {
    let n = s.chars().count();
    let mut best = 0;
    let mut best_d = f32::INFINITY;
    for i in 0..=n {
        let d = (ml_index_x(ui, rect, s, i, px, box_rtl) - x).abs();
        if d < best_d {
            best_d = d;
            best = i;
        }
    }
    best
}

/// The word around an index: the run of letters, digits and marks it sits in (a double click's selection).
pub fn word_at(s: &str, i: usize) -> (usize, usize) {
    let chars: Vec<char> = s.chars().collect();
    let mut a = i.min(chars.len());
    let mut b = a;
    while a > 0 && (chars[a - 1].is_alphanumeric() || chars[a - 1] == '_') {
        a -= 1;
    }
    while b < chars.len() && (chars[b].is_alphanumeric() || chars[b] == '_') {
        b += 1;
    }
    (a, b)
}

/// What the field must do after this frame's input.
#[derive(Default)]
pub struct Out {
    /// the text changed (the field's filter should run again)
    pub changed: bool,
    /// a Cut or a Copy happened (for the caller's log, and so Paste can be enabled honestly)
    pub copied: bool,
    /// Escape was pressed while the field had the keyboard
    pub escaped: bool,
}

/// Give the field the reference's keys and its mouse. `focused` is the caller's own flag; this only reports.
pub fn keys(ui: &Ui, text: &mut String, sel: &mut Sel, focused: bool, secret: bool) -> Out {
    let mut out = Out::default();
    sel.clamp(text);
    if !focused {
        return out;
    }
    let rtl = crate::shape::starts_rtl(text);
    let events = ui.ctx().input(|i| i.events.clone());
    for ev in events {
        match ev {
            egui::Event::Text(txt) => {
                // a secret field takes the text but the selection still replaces
                let (a, b) = sel.range();
                if !sel.is_empty() {
                    let start = byte_of(text, a);
                    let end = byte_of(text, b);
                    text.replace_range(start..end, "");
                    sel.caret = a;
                    sel.anchor = a;
                }
                let at = byte_of(text, sel.caret);
                text.insert_str(at, &txt);
                sel.caret += txt.chars().count();
                sel.anchor = sel.caret;
                out.changed = true;
            }
            // the platform turns Ctrl+C/X/V into these three events rather than key presses (egui-winit), so
            // the reference's clipboard shortcuts arrive here and not in the Key arm below
            egui::Event::Copy => {
                if !secret && !sel.is_empty() {
                    ui.ctx().copy_text(sel.text(text).to_string());
                    out.copied = true;
                }
            }
            egui::Event::Cut => {
                if !secret && !sel.is_empty() {
                    ui.ctx().copy_text(sel.text(text).to_string());
                    let (a, b) = sel.range();
                    text.replace_range(byte_of(text, a)..byte_of(text, b), "");
                    sel.caret = a;
                    sel.anchor = a;
                    out.copied = true;
                    out.changed = true;
                }
            }
            egui::Event::Paste(txt) => {
                let (a, b) = sel.range();
                text.replace_range(byte_of(text, a)..byte_of(text, b), &txt);
                sel.caret = a + txt.chars().count();
                sel.anchor = sel.caret;
                out.changed = true;
            }
            egui::Event::Key { key, pressed: true, modifiers, .. } => {
                let shift = modifiers.shift;
                let ctrl = modifiers.ctrl || modifiers.command;
                let n = text.chars().count();
                match key {
                    Key::ArrowLeft | Key::ArrowRight | Key::Home | Key::End => {
                        let to = match key {
                            // in a right-to-left run the visual left is the later character
                            Key::ArrowLeft => {
                                if rtl {
                                    sel.caret + 1
                                } else {
                                    sel.caret.saturating_sub(1)
                                }
                            }
                            Key::ArrowRight => {
                                if rtl {
                                    sel.caret.saturating_sub(1)
                                } else {
                                    sel.caret + 1
                                }
                            }
                            Key::Home => 0,
                            _ => n,
                        };
                        sel.caret = to.min(n);
                        if !shift {
                            sel.anchor = sel.caret;
                        }
                    }
                    Key::A if ctrl => {
                        sel.anchor = 0;
                        sel.caret = n;
                    }
                    Key::C if ctrl => {
                        if !secret && !sel.is_empty() {
                            ui.ctx().copy_text(sel.text(text).to_string());
                            out.copied = true;
                        }
                    }
                    Key::X if ctrl => {
                        if !secret && !sel.is_empty() {
                            ui.ctx().copy_text(sel.text(text).to_string());
                            let (a, b) = sel.range();
                            text.replace_range(byte_of(text, a)..byte_of(text, b), "");
                            sel.caret = a;
                            sel.anchor = a;
                            out.copied = true;
                            out.changed = true;
                        }
                    }
                    Key::V if ctrl => {
                        if let Some(pasted) = clipboard() {
                            let (a, b) = sel.range();
                            text.replace_range(byte_of(text, a)..byte_of(text, b), &pasted);
                            sel.caret = a + pasted.chars().count();
                            sel.anchor = sel.caret;
                            out.changed = true;
                        }
                    }
                    Key::Backspace => {
                        if !sel.is_empty() {
                            let (a, b) = sel.range();
                            text.replace_range(byte_of(text, a)..byte_of(text, b), "");
                            sel.caret = a;
                            sel.anchor = a;
                            out.changed = true;
                        } else if sel.caret > 0 {
                            let a = sel.caret - 1;
                            text.replace_range(byte_of(text, a)..byte_of(text, sel.caret), "");
                            sel.caret = a;
                            sel.anchor = a;
                            out.changed = true;
                        }
                    }
                    Key::Delete => {
                        if !sel.is_empty() {
                            let (a, b) = sel.range();
                            text.replace_range(byte_of(text, a)..byte_of(text, b), "");
                            sel.caret = a;
                            sel.anchor = a;
                            out.changed = true;
                        } else if sel.caret < n {
                            text.replace_range(byte_of(text, sel.caret)..byte_of(text, sel.caret + 1), "");
                            out.changed = true;
                        }
                    }
                    Key::Escape => out.escaped = true,
                    _ => {}
                }
                sel.clamp(text);
            }
            _ => {}
        }
    }
    out
}

/// The mouse: a click places the caret, a drag selects, a double click takes the word.
pub fn mouse(ui: &Ui, rect: Rect, text: &str, sel: &mut Sel, px: f32, focused: bool) -> bool {
    let mut changed = false;
    if !focused {
        return false;
    }
    let p = ui.ctx().pointer_latest_pos();
    if ui.ctx().input(|i| i.pointer.primary_pressed()) {
        if let Some(p) = p {
            if rect.contains(p) {
                let i = index_at(ui, rect, text, p.x, px);
                if ui.ctx().input(|i| i.pointer.button_double_clicked(egui::PointerButton::Primary)) {
                    let (a, b) = word_at(text, i);
                    sel.anchor = a;
                    sel.caret = b;
                } else {
                    sel.caret = i;
                    sel.anchor = if ui.ctx().input(|i| i.modifiers.shift) { sel.anchor } else { i };
                }
                changed = true;
            }
        }
    }
    if ui.ctx().input(|i| i.pointer.primary_down()) && !sel.is_empty() {
        if let Some(p) = p {
            let i = index_at(ui, rect, text, p.x.clamp(rect.left(), rect.right()), px);
            if i != sel.caret {
                sel.caret = i;
                changed = true;
            }
        }
    }
    changed
}

/// The selection's own rectangles, aligned to the shaped clusters (`Theme.accent`; the reference takes the colour
/// from Qt's palette, which is the highlight colour - logged in differences.md).
pub fn draw_selection(ui: &Ui, rect: Rect, text: &str, sel: &Sel, px: f32, color: egui::Color32) {
    if sel.is_empty() {
        return;
    }
    let (a, b) = sel.range();
    let xa = index_x(ui, rect, text, a, px);
    let xb = index_x(ui, rect, text, b, px);
    let (lo, hi) = (xa.min(xb), xa.max(xb));
    let r = Rect::from_min_max(egui::pos2(lo, rect.top() + 5.0), egui::pos2(hi, rect.bottom() - 5.0));
    ui.painter().rect_filled(r, 0.0, color);
}

/// The system clipboard. Cut and Copy never need this: `Context::copy_text` writes. Paste does, and `arboard` is
/// already a dependency of this port (it is how the reference's Ctrl+V reaches the system clipboard).
fn clipboard() -> Option<String> {
    arboard::Clipboard::new().ok().and_then(|mut c| c.get_text().ok())
}

/// EditMenu.qml: the right-click menu of a text field, drawn by the port's own popup (`menu::show`) with the
/// reference's four items and its rules - Cut and Paste are absent on a read-only field, Cut, Copy and Paste are
/// disabled with nothing selected (or when the clipboard is empty), Select all is disabled on an empty field, and
/// the whole menu is off for a secret field. Returns true once the popup has closed.
pub fn edit_menu(
    ui: &Ui,
    cache: &mut crate::icon::IconCache,
    theme: &crate::theme::Theme,
    at: egui::Pos2,
    text: &mut String,
    sel: &mut Sel,
    read_only: bool,
    secret: bool,
    open_sub: &mut Option<usize>,
) -> bool {
    if secret {
        return true;
    }
    // ContextMenu.qml closes on Escape; the key is taken here so the field does not also lose its focus this frame
    if ui.ctx().input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
        return true;
    }
    let some = !sel.is_empty();
    let paste_ok = clipboard().map(|s| !s.is_empty()).unwrap_or(false);
    let mut items: Vec<crate::ui::menu::Item> = Vec::new();
    if !read_only {
        items.push(crate::ui::menu::Item::row("Cut", "", "Ctrl + X", crate::ui::menu::Action::EditCut, !some));
    }
    items.push(crate::ui::menu::Item::row("Copy", "", "Ctrl + C", crate::ui::menu::Action::EditCopy, !some));
    if !read_only {
        items.push(crate::ui::menu::Item::row("Paste", "", "Ctrl + V", crate::ui::menu::Action::EditPaste, !paste_ok));
    }
    items.push(crate::ui::menu::Item::sep());
    items.push(crate::ui::menu::Item::row("Select all", "", "Ctrl + A", crate::ui::menu::Action::EditSelectAll, text.is_empty()));
    let (picked, close) = crate::ui::menu::show(ui, cache, theme, at, &items, open_sub);
    if let Some(a) = picked {
        apply(ui.ctx(), a, text, sel);
    }
    close
}

/// The chosen item, done to the field. The same code the keys use, so a menu Cut and a Ctrl+X leave the field in
/// the same state.
pub fn apply(ctx: &egui::Context, action: crate::ui::menu::Action, text: &mut String, sel: &mut Sel) {
    match action {
        crate::ui::menu::Action::EditCut => {
            let s = sel.text(text).to_string();
            ctx.copy_text(s);
            let (a, b) = sel.range();
            text.replace_range(byte_of(text, a)..byte_of(text, b), "");
            sel.caret = a;
            sel.anchor = a;
        }
        crate::ui::menu::Action::EditCopy => {
            let s = sel.text(text).to_string();
            ctx.copy_text(s);
        }
        crate::ui::menu::Action::EditPaste => {
            if let Some(pasted) = clipboard() {
                let (a, b) = sel.range();
                text.replace_range(byte_of(text, a)..byte_of(text, b), &pasted);
                sel.caret = a + pasted.chars().count();
                sel.anchor = sel.caret;
            }
        }
        crate::ui::menu::Action::EditSelectAll => {
            sel.anchor = 0;
            sel.caret = text.chars().count();
        }
        _ => {}
    }
    sel.clamp(text);
}

/// Open the menu at a press, if the press was a right click inside `rect`.
pub fn open_on_right_click(ui: &Ui, rect: Rect, open: &mut Option<(egui::Pos2, Option<usize>)>, owner: u64) {
    if ui.ctx().input(|i| i.pointer.secondary_clicked()) {
        if let Some(p) = ui.ctx().pointer_latest_pos() {
            if rect.contains(p) {
                // the press that opens this popup closes whichever popup was open
                crate::ui::menu::claim(ui.ctx(), owner);
                *open = Some((p, None));
            }
        }
    }
}

/// Draw the open menu, if any, and close it when it is done.
pub fn show_menu(
    ui: &Ui,
    cache: &mut crate::icon::IconCache,
    theme: &crate::theme::Theme,
    open: &mut Option<(egui::Pos2, Option<usize>)>,
    text: &mut String,
    sel: &mut Sel,
    read_only: bool,
    secret: bool,
    owner: u64,
) {
    if open.is_some() && !crate::ui::menu::owns(ui.ctx(), owner) {
        // another popup opened after this one, so this one closes
        *open = None;
    }
    if let Some((at, mut sub)) = *open {
        // The menu is drawn where the caller draws it, and every caller draws it at the end of its own frame, so the
        // popup lands above the page's own decorations - the grid's scrollbar was painted after it otherwise.
        let done = edit_menu(ui, cache, theme, at, text, sel, read_only, secret, &mut sub);
        *open = if done { None } else { Some((at, sub)) };
    }
}

// ---------------------------------------------------------------------------------------------------------------
// TextEdit: the same model, wrapped. Network.qml's URL box is a Qt TextEdit with `wrapMode: TextEdit.WrapAnywhere`
// inside a Flickable, so unlike every other field in the reference it holds several lines, breaks anywhere a
// character does not fit, and scrolls when its content is taller than the box. The model below is the TextInput
// one above with the wrapping, the vertical moves and the newline added; where a rule is shared it is the same rule.
// ---------------------------------------------------------------------------------------------------------------

/// One wrapped line: the logical characters it holds and the y of its row inside the field's text rectangle.
#[derive(Clone, Copy, Debug)]
pub struct Line {
    pub start: usize,
    pub end: usize,
    pub y: f32,
}

pub fn slice(s: &str, a: usize, b: usize) -> String {
    s.chars().skip(a).take(b.saturating_sub(a)).collect()
}

/// TextEdit WrapAnywhere: the paragraphs broken at `width`, anywhere a character does not fit. A paragraph's
/// boundaries come from shaping the whole paragraph once, the way Qt lays a paragraph out before breaking it, and
/// a right-to-left paragraph is measured from its right edge the way `index_x` measures its caret.
pub fn wrap(ui: &Ui, text: &str, width: f32, px: f32, line_h: f32) -> Vec<Line> {
    let mut out: Vec<Line> = Vec::new();
    let mut base = 0usize;
    let mut y = 0.0f32;
    for para in text.split('\n') {
        let b = boundaries(ui, para, px);
        let m = b.len() - 1;
        let rtl = crate::shape::starts_rtl(para);
        let x_at = |i: usize| if rtl { b[m] - b[m - i] } else { b[i] };
        if m == 0 {
            out.push(Line { start: base, end: base, y });
            y += line_h;
        } else {
            let mut start = 0usize;
            while start < m {
                let mut k = start + 1;
                while k < m && x_at(k + 1) - x_at(start) <= width {
                    k += 1;
                }
                out.push(Line { start: base + start, end: base + k, y });
                y += line_h;
                start = k;
            }
        }
        base += para.chars().count() + 1;
    }
    out
}

/// The line a character index sits on (the last one that holds it, so a wrap boundary belongs to the line below).
pub fn line_of(lines: &[Line], i: usize) -> usize {
    let mut at = 0;
    for (k, l) in lines.iter().enumerate() {
        if i >= l.start && i <= l.end {
            at = k;
        }
    }
    at
}

/// The caret's position for a character index: its x on the shaped line and the y of that line's top.
/// The x of index `i` on one line of the multi-line box. Network.qml:26-33 sets no alignment on its TextEdit, so Qt
/// takes the implicit one from the document: qquicktextedit.cpp:2897-2905 computes `contentDirection` once, from the
/// first block with a strong character, and `determineHorizontalAlignment` turns that one value into AlignRight or
/// AlignLeft for every block. The box therefore has one alignment for all its lines - an Arabic box puts a Latin
/// line flush right too - which is not the single-line field's per-field rule, so it keeps its own function.
pub fn ml_index_x(ui: &Ui, rect: Rect, s: &str, i: usize, px: f32, box_rtl: bool) -> f32 {
    let b = boundaries(ui, s, px);
    let m = b.len() - 1;
    let i = i.min(m);
    let left = if box_rtl { (rect.right() - b[m]).max(rect.left()) } else { rect.left() };
    if crate::shape::starts_rtl(s) {
        (left + b[m] - (b[m] - b[m - i])).clamp(rect.left(), rect.right())
    } else {
        (left + b[i]).clamp(rect.left(), rect.right())
    }
}

pub fn ml_caret(ui: &Ui, rect: Rect, text: &str, lines: &[Line], i: usize, px: f32) -> (f32, f32) {
    if lines.is_empty() {
        return (rect.left(), 0.0);
    }
    let k = line_of(lines, i);
    let l = lines[k];
    let line = slice(text, l.start, l.end);
    let x = ml_index_x(ui, rect, &line, i.saturating_sub(l.start).min(l.end - l.start), px, crate::shape::starts_rtl(text));
    (x, l.y)
}

/// The character index nearest a point in the field, on the line the point's y falls on.
pub fn ml_index_at(ui: &Ui, rect: Rect, text: &str, lines: &[Line], p: egui::Pos2, line_h: f32, px: f32) -> usize {
    if lines.is_empty() {
        return 0;
    }
    let row = (((p.y - rect.top()) / line_h).floor().max(0.0) as usize).min(lines.len() - 1);
    let l = lines[row];
    let line = slice(text, l.start, l.end);
    l.start + ml_index_at_x(ui, rect, &line, p.x, px, crate::shape::starts_rtl(text))
}

/// The selection, split across the lines it covers, on the shaped clusters of each.
pub fn ml_draw_selection(ui: &Ui, rect: Rect, text: &str, lines: &[Line], sel: &Sel, px: f32, line_h: f32, color: egui::Color32, clip: Rect) {
    if sel.is_empty() {
        return;
    }
    let (a, b) = sel.range();
    for l in lines {
        let lo = a.max(l.start);
        let hi = b.min(l.end);
        if hi <= lo {
            continue;
        }
        let line = slice(text, l.start, l.end);
        let box_rtl = crate::shape::starts_rtl(text);
        let xa = ml_index_x(ui, rect, &line, lo - l.start, px, box_rtl);
        let xb = ml_index_x(ui, rect, &line, hi - l.start, px, box_rtl);
        let r = Rect::from_min_max(
            egui::pos2(xa.min(xb), rect.top() + l.y + 2.0),
            egui::pos2(xa.max(xb), rect.top() + l.y + line_h - 2.0),
        );
        // the bands are clipped to the field: a selection that runs past the box's last visible line would
        // otherwise paint under the dialog
        ui.painter().with_clip_rect(clip).rect_filled(r, 0.0, color);
    }
}

/// TextEdit's keys: TextInput's, plus Enter for a new line and Up/Down/Home/End that move by the wrapped line.
pub fn ml_keys(ui: &Ui, rect: Rect, text: &mut String, sel: &mut Sel, focused: bool, px: f32, width: f32, line_h: f32) -> Out {
    let mut out = Out::default();
    sel.clamp(text);
    if !focused {
        return out;
    }
    let events = ui.ctx().input(|i| i.events.clone());
    for ev in events {
        match ev {
            egui::Event::Text(txt) => {
                let (a, b) = sel.range();
                if !sel.is_empty() {
                    text.replace_range(byte_of(text, a)..byte_of(text, b), "");
                    sel.caret = a;
                    sel.anchor = a;
                }
                let at = byte_of(text, sel.caret);
                text.insert_str(at, &txt);
                sel.caret += txt.chars().count();
                sel.anchor = sel.caret;
                out.changed = true;
            }
            // the platform turns Ctrl+C/X/V into these three events rather than key presses (egui-winit), so
            // the reference's clipboard shortcuts arrive here and not in the Key arm below
            egui::Event::Copy => {
                if !sel.is_empty() {
                    ui.ctx().copy_text(sel.text(text).to_string());
                    out.copied = true;
                }
            }
            egui::Event::Cut => {
                if !sel.is_empty() {
                    ui.ctx().copy_text(sel.text(text).to_string());
                    let (a, b) = sel.range();
                    text.replace_range(byte_of(text, a)..byte_of(text, b), "");
                    sel.caret = a;
                    sel.anchor = a;
                    out.copied = true;
                    out.changed = true;
                }
            }
            egui::Event::Paste(txt) => {
                let (a, b) = sel.range();
                text.replace_range(byte_of(text, a)..byte_of(text, b), &txt);
                sel.caret = a + txt.chars().count();
                sel.anchor = sel.caret;
                out.changed = true;
            }
            egui::Event::Key { key, pressed: true, modifiers, .. } => {
                let shift = modifiers.shift;
                let ctrl = modifiers.ctrl || modifiers.command;
                let n = text.chars().count();
                let lines = wrap(ui, text, width, px, line_h);
                let k = line_of(&lines, sel.caret);
                let rtl = crate::shape::starts_rtl(&slice(text, lines[k].start, lines[k].end));
                match key {
                    Key::ArrowLeft | Key::ArrowRight => {
                        let to = if key == Key::ArrowLeft {
                            if rtl {
                                sel.caret + 1
                            } else {
                                sel.caret.saturating_sub(1)
                            }
                        } else if rtl {
                            sel.caret.saturating_sub(1)
                        } else {
                            sel.caret + 1
                        };
                        sel.caret = to.min(n);
                        if !shift {
                            sel.anchor = sel.caret;
                        }
                    }
                    Key::ArrowUp | Key::ArrowDown => {
                        let (x, _) = ml_caret(ui, rect, text, &lines, sel.caret, px);
                        let target = if key == Key::ArrowUp { k.saturating_sub(1) } else { (k + 1).min(lines.len() - 1) };
                        if target != k {
                            let l = lines[target];
                            let line = slice(text, l.start, l.end);
                            sel.caret = l.start + index_at(ui, rect, &line, x, px);
                        } else if key == Key::ArrowUp {
                            sel.caret = 0;
                        } else {
                            sel.caret = n;
                        }
                        if !shift {
                            sel.anchor = sel.caret;
                        }
                    }
                    Key::Home | Key::End => {
                        let l = lines[k];
                        sel.caret = if ctrl {
                            if key == Key::Home {
                                0
                            } else {
                                n
                            }
                        } else if key == Key::Home {
                            l.start
                        } else {
                            l.end
                        };
                        if !shift {
                            sel.anchor = sel.caret;
                        }
                    }
                    Key::A if ctrl => {
                        sel.anchor = 0;
                        sel.caret = n;
                    }
                    Key::C if ctrl => {
                        if !sel.is_empty() {
                            ui.ctx().copy_text(sel.text(text).to_string());
                            out.copied = true;
                        }
                    }
                    Key::X if ctrl => {
                        if !sel.is_empty() {
                            ui.ctx().copy_text(sel.text(text).to_string());
                            let (a, b) = sel.range();
                            text.replace_range(byte_of(text, a)..byte_of(text, b), "");
                            sel.caret = a;
                            sel.anchor = a;
                            out.copied = true;
                            out.changed = true;
                        }
                    }
                    Key::V if ctrl => {
                        if let Some(pasted) = clipboard() {
                            let (a, b) = sel.range();
                            text.replace_range(byte_of(text, a)..byte_of(text, b), &pasted);
                            sel.caret = a + pasted.chars().count();
                            sel.anchor = sel.caret;
                            out.changed = true;
                        }
                    }
                    Key::Backspace => {
                        if !sel.is_empty() {
                            let (a, b) = sel.range();
                            text.replace_range(byte_of(text, a)..byte_of(text, b), "");
                            sel.caret = a;
                            sel.anchor = a;
                            out.changed = true;
                        } else if sel.caret > 0 {
                            let a = sel.caret - 1;
                            text.replace_range(byte_of(text, a)..byte_of(text, sel.caret), "");
                            sel.caret = a;
                            sel.anchor = a;
                            out.changed = true;
                        }
                    }
                    Key::Delete => {
                        if !sel.is_empty() {
                            let (a, b) = sel.range();
                            text.replace_range(byte_of(text, a)..byte_of(text, b), "");
                            sel.caret = a;
                            sel.anchor = a;
                            out.changed = true;
                        } else if sel.caret < n {
                            text.replace_range(byte_of(text, sel.caret)..byte_of(text, sel.caret + 1), "");
                            out.changed = true;
                        }
                    }
                    Key::Enter => {
                        let (a, b) = sel.range();
                        text.replace_range(byte_of(text, a)..byte_of(text, b), "\n");
                        sel.caret = a + 1;
                        sel.anchor = sel.caret;
                        out.changed = true;
                    }
                    Key::Escape => out.escaped = true,
                    _ => {}
                }
                sel.clamp(text);
            }
            _ => {}
        }
    }
    out
}

/// TextEdit's mouse: a click places the caret on the line it lands on, a drag selects across lines, a double
/// click takes the word. `scroll` is the field's own scroll, so the pointer is measured against the text.
pub fn ml_mouse(ui: &Ui, rect: Rect, text: &str, lines: &[Line], sel: &mut Sel, px: f32, line_h: f32, scroll: f32, focused: bool) -> bool {
    let mut changed = false;
    if !focused {
        return false;
    }
    let p = ui.ctx().pointer_latest_pos();
    if ui.ctx().input(|i| i.pointer.primary_pressed()) {
        if let Some(p) = p {
            if rect.contains(p) {
                let q = egui::pos2(p.x, p.y - rect.top() + scroll);
                let i = ml_index_at(ui, rect, text, lines, q, line_h, px);
                if ui.ctx().input(|i| i.pointer.button_double_clicked(egui::PointerButton::Primary)) {
                    let (a, b) = word_at(text, i);
                    sel.anchor = a;
                    sel.caret = b;
                } else {
                    sel.caret = i;
                    sel.anchor = if ui.ctx().input(|i| i.modifiers.shift) { sel.anchor } else { i };
                }
                changed = true;
            }
        }
    }
    if ui.ctx().input(|i| i.pointer.primary_down()) && !sel.is_empty() {
        if let Some(p) = p {
            let q = egui::pos2(p.x.clamp(rect.left(), rect.right()), p.y - rect.top() + scroll);
            let i = ml_index_at(ui, rect, text, lines, q, line_h, px);
            if i != sel.caret {
                sel.caret = i;
                changed = true;
            }
        }
    }
    changed
}
