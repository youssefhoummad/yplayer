// dialogs/Bookmarks.qml (#120): the file's chapters and the user's own bookmarks. A time jumps there, a bookmark can be
// removed, and one can be added at the current place.
use egui::{pos2, vec2, Align2, Color32, Rect, Sense, Ui};

use crate::controls::icon_button::{self, IconButton};
use crate::controls::t;
use crate::icon::IconCache;
use crate::theme::Theme;

#[derive(Default)]
pub struct Bookmarks {
    pub open: bool,
    /// the bookmark whose name is being typed, and what has been typed so far
    pub editing: Option<usize>,
    pub buffer: String,
}

/// what a click in the dialog asks the window to do
pub enum Act {
    Seek(f64),
    Remove(usize),
    Add,
    /// Bookmarks.qml's TextField `onEditingFinished`: the bookmark's name was changed
    Rename(usize, String),
}

/// Bookmarks.qml `clock()`: h:mm:ss with the hour only when there is one
pub fn clock(s: f64) -> String {
    let s = s.max(0.0).floor() as i64;
    let (h, m, x) = (s / 3600, (s % 3600) / 60, s % 60);
    if h > 0 {
        format!("{h}:{m:02}:{x:02}")
    } else {
        format!("{m}:{x:02}")
    }
}

/// draws the dialog; (closed this frame, what was asked)
pub fn show(
    ui: &mut Ui,
    cache: &mut IconCache,
    theme: &Theme,
    screen: Rect,
    bm: &mut Bookmarks,
    chapters: &[crate::probe::Chapter],
    marks: &[(f64, String)],
    at: f64,
) -> (bool, Option<Act>) {
    let mut close = false;
    let mut act: Option<Act> = None;
    let _blocker = ui.interact(screen, egui::Id::new("bookmarks-scrim"), Sense::click());
    ui.painter().rect_filled(screen, 0.0, Color32::from_black_alpha(153));
    let w = 520.0_f32.min(screen.width() - 32.0);
    let inner = w - 36.0;
    // the column: Chapters, its rows, a 6px gap, Bookmarks, its rows, a 6px gap, the Add button, the note
    let row_h = 34.0_f32;
    let note = "Ctrl+B adds a bookmark while playing, Ctrl+Shift+B opens this window. Shift+N and Shift+P jump to the next and previous chapter or bookmark.";
    // the note wraps through the page's own wrapper, so in yPlayerRTL each of its lines ends at the right
    let note_h = crate::ui::settings_window::wrapped_h(ui, crate::i18n::tr(note), 12.0, inner);
    let chapters_h = 20.0 + if chapters.is_empty() { 20.0 } else { chapters.len() as f32 * row_h };
    let marks_h = 20.0 + if marks.is_empty() { 34.0 } else { marks.len() as f32 * row_h };
    let body = chapters_h + 6.0 + marks_h + 6.0 + 32.0 + 10.0 + note_h;
    let h = 50.0 + 18.0 + body + 18.0;
    let rect = Rect::from_center_size(screen.center(), vec2(w, h));
    // DialogBox.qml: closePolicy: C.Popup.CloseOnEscape | C.Popup.CloseOnPressOutside. The panel takes its own
    // presses, so the scrim is left holding only the presses around it.
    let _panel = ui.interact(rect, egui::Id::new("bookmarks-panel"), Sense::click());
    let rect = crate::ui::panel::surface(ui, theme, rect, 10.0, theme.panel, theme.line);
    let head = Rect::from_min_size(rect.min, vec2(rect.width(), 50.0));
    ui.painter().rect_filled(head, 10.0, theme.bg2);
    ui.painter().rect_filled(Rect::from_min_size(pos2(head.left(), head.bottom() - 10.0), vec2(rect.width(), 10.0)), 0.0, theme.bg2);
    // DialogBox's head: the title at the head's left, the close button at its right; mirrored in yPlayerRTL
    let rtl = crate::i18n::rtl();
    let (title_x, title_a) = (crate::ui::layout::inset(crate::ui::layout::Edge::Start, head, 18.0), crate::ui::layout::anchor(crate::ui::layout::Edge::Start, crate::ui::layout::Vert::Middle));
    t::t(ui.painter(), pos2(title_x, head.center().y), title_a, crate::i18n::tr("Chapters and bookmarks"), 13.0, theme.text2);
    let close_x = crate::ui::layout::inset(crate::ui::layout::Edge::End, head, 10.0) - if crate::ui::layout::Edge::End.is_left() { 0.0 } else { 30.0 };
    if icon_button::show(ui, cache, theme, Rect::from_min_size(pos2(close_x, head.center().y - 15.0), vec2(30.0, 30.0)), &IconButton::new("x").tip("Close")) {
        close = true;
    }
    let left = rect.left() + 18.0;
    // the column starts at the body's left in the reference; mirrored it starts at the body's right, and each row
    // lays its time button at that edge with its name, field and remove button running leftwards
    let right = rect.right() - 18.0;
    let (edge, edge_a) = if rtl { (right, Align2::RIGHT_CENTER) } else { (left, Align2::LEFT_CENTER) };
    let time_x = if rtl { right - 72.0 } else { left };
    let mut y = head.bottom() + 18.0;
    let time_button = |ui: &mut Ui, theme: &Theme, x: f32, y: f32, id: egui::Id, label: &str| -> bool {
        let r = Rect::from_min_size(pos2(x, y), vec2(72.0, 26.0));
        let resp = ui.interact(r, id, Sense::click());
        let hov = resp.hovered();
        let clicked = resp.clicked();
        let _ = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
        ui.painter().rect_filled(r, crate::theme::RADIUS, if hov { theme.panel3 } else { theme.panel2 });
        ui.painter().rect_stroke(r, crate::theme::RADIUS, egui::Stroke::new(1.0_f32, theme.line), egui::StrokeKind::Inside);
        t::t(ui.painter(), r.center(), Align2::CENTER_CENTER, label, 12.0, theme.text);
        clicked
    };
    // Chapters
    t::t(ui.painter(), pos2(edge, y + 10.0), edge_a, crate::i18n::tr("Chapters"), 13.0, theme.text2);
    y += 20.0;
    if chapters.is_empty() {
        t::t(ui.painter(), pos2(edge, y + 10.0), edge_a, crate::i18n::tr("This file has no chapters."), 13.0, theme.muted);
        y += 20.0;
    } else {
        for (i, c) in chapters.iter().enumerate() {
            if time_button(ui, theme, time_x, y + 4.0, egui::Id::new(("bm-chapter", i)), &clock(c.start)) {
                act = Some(Act::Seek(c.start));
            }
            let name = if c.title.is_empty() {
                crate::i18n::tr("Chapter {}").replace("{}", &(i + 1).to_string())
            } else {
                c.title.clone()
            };
            let lw = w - 130.0;
            let (nr, na) = if rtl {
                (Rect::from_min_max(pos2(time_x - 10.0 - lw, y), pos2(time_x - 10.0, y + row_h)), Align2::RIGHT_CENTER)
            } else {
                (Rect::from_min_size(pos2(left + 82.0, y), vec2(lw, row_h)), Align2::LEFT_CENTER)
            };
            t::t_elided(ui.painter(), nr, na, &name, 13.0, theme.text);
            y += row_h;
        }
    }
    y += 6.0;
    // Bookmarks
    t::t(ui.painter(), pos2(edge, y + 10.0), edge_a, crate::i18n::tr("Bookmarks"), 13.0, theme.text2);
    y += 20.0;
    if marks.is_empty() {
        let empty = crate::i18n::tr("No bookmarks yet. Press Ctrl+B while playing to add one.");
        let gh = crate::ui::settings_window::wrapped_h(ui, empty, 13.0, inner);
        crate::ui::settings_window::wrapped(ui, pos2(left, y), empty, 13.0, inner, theme.muted);
        y += gh.max(20.0) + 14.0;
    } else {
        for (i, (tm, name)) in marks.iter().enumerate() {
            if time_button(ui, theme, time_x, y + 4.0, egui::Id::new(("bm-mark", i)), &clock(*tm)) {
                act = Some(Act::Seek(*tm));
            }
            // the reference's TextField: the name, edited in place, committed on Enter or when the field loses focus
            let lw = w - 36.0 - 72.0 - 10.0 - 32.0 - 10.0;
            let field_x = if rtl { time_x - 10.0 - lw } else { left + 82.0 };
            let field = Rect::from_min_size(pos2(field_x, y + 3.0), vec2(lw, 28.0));
            let editing_this = bm.editing == Some(i);
            ui.painter().rect_filled(field, crate::theme::RADIUS, theme.track);
            ui.painter().rect_stroke(field, crate::theme::RADIUS, egui::Stroke::new(1.0_f32, theme.line), egui::StrokeKind::Inside);
            if editing_this {
                let te = egui::TextEdit::singleline(&mut bm.buffer).desired_width(lw - 12.0).margin(vec2(5.0, 4.0));
                let mut child = ui.new_child(egui::UiBuilder::new().max_rect(field.shrink(3.0)));
                let r = child.add(te);
                r.request_focus();
                if ui.input(|i| i.key_pressed(egui::Key::Enter)) || r.lost_focus() {
                    act = Some(Act::Rename(i, bm.buffer.clone()));
                    bm.editing = None;
                }
            } else {
                let (shown, col) = if name.is_empty() { (crate::i18n::tr("Name").to_string(), theme.dim) } else { (name.clone(), theme.text) };
                let (tr_, ta_) = if rtl {
                    (Rect::from_min_size(pos2(field.right() - 7.0 - (lw - 14.0), field.top()), vec2(lw - 14.0, 28.0)), Align2::RIGHT_CENTER)
                } else {
                    (Rect::from_min_size(pos2(field.left() + 7.0, field.top()), vec2(lw - 14.0, 28.0)), Align2::LEFT_CENTER)
                };
                t::t_elided(ui.painter(), tr_, ta_, &shown, 13.0, col);
                let hit = ui.interact(field, egui::Id::new(("bm-field", i)), Sense::click());
                if hit.clicked() {
                    bm.editing = Some(i);
                    bm.buffer = name.clone();
                }
            }
            let remove_x = if rtl { field_x - 10.0 - 26.0 } else { left + 82.0 + lw + 10.0 };
            if icon_button::show(ui, cache, theme, Rect::from_min_size(pos2(remove_x, y + (row_h - 26.0) / 2.0), vec2(26.0, 26.0)), &IconButton::new("x").tip("Remove")) {
                act = Some(Act::Remove(i));
            }
            y += row_h;
        }
    }
    y += 6.0;
    // Add bookmark here (Button primary)
    let add_x = if rtl { right - 150.0 } else { left };
    let add = Rect::from_min_size(pos2(add_x, y), vec2(150.0, 32.0));
    let a = ui.interact(add, egui::Id::new("bm-add"), Sense::click());
    let hov = a.hovered();
    let clicked = a.clicked();
    let _ = a.on_hover_cursor(egui::CursorIcon::PointingHand);
    ui.painter().rect_filled(add, crate::theme::RADIUS, if hov { theme.accent2() } else { theme.accent });
    t::t(ui.painter(), add.center(), Align2::CENTER_CENTER, crate::i18n::tr("Add bookmark here"), 13.0, theme.accent_text);
    if clicked {
        let _ = at;
        act = Some(Act::Add);
    }
    y += 32.0 + 10.0;
    crate::ui::settings_window::wrapped(ui, pos2(left, y), crate::i18n::tr(note), 12.0, inner, theme.muted);
    if ui.ctx().input(|i| i.key_pressed(egui::Key::Escape)) {
        close = true;
    }
    // DialogBox.qml: CloseOnPressOutside - a press on the scrim around the panel closes the dialog
    if _blocker.clicked() {
        close = true;
    }
    (close, act)
}
