// DialogBox.qml's frame, in one place. Eight dialogs draw it - Open network stream, Add a channel list, New playlist,
// Compress or convert, Search subtitles online, Media information, Chapters and bookmarks, and Ask - and until now each
// one rolled its own offsets: six of them put the title 18 px from the panel's physical left with the close mark on
// its physical right, so in yPlayerRTL the panel read left to right while its words were Arabic (her finding,
// 25 December 2026: «هذه النافذة يجب ان تكون rtl»). The two that had been mirrored by hand - Media information and
// Chapters and bookmarks - now take this one too, so there is a single head and a single body edge to get right.
use egui::{pos2, vec2, Rect, Ui};

use crate::controls::icon_button::{self, IconButton};
use crate::icon::IconCache;
use crate::theme::Theme;
use crate::ui::layout::{anchor, corner, inset, Edge, Vert};
use crate::controls::t;

/// The head band: 50 px of bg2 with a 10 px strip under it, the title 18 px in from the panel's leading edge and the
/// close mark 10 px in from its trailing edge. Returns true when the close mark was clicked.
pub fn head(ui: &Ui, cache: &mut IconCache, theme: &Theme, panel: Rect, title: &str, px: f32, colour: egui::Color32) -> bool {
    let head = Rect::from_min_size(panel.min, vec2(panel.width(), 50.0));
    ui.painter().rect_filled(head, 10.0, theme.bg2);
    ui.painter().rect_filled(Rect::from_min_size(pos2(head.left(), head.bottom() - 10.0), vec2(head.width(), 10.0)), 0.0, theme.bg2);
    // DialogBox.qml's title is a literal in the reference's own dialogs and every port dialog hands this helper one;
    // the table is asked here so a caller cannot draw an English title in the Arabic build
    t::t(ui.painter(), pos2(inset(Edge::Start, head, 18.0), head.center().y), anchor(Edge::Start, Vert::Middle), crate::i18n::tr(title), px, colour);
    let at = corner(head, Edge::End, false, 10.0, 0.0, vec2(30.0, 30.0));
    let close = Rect::from_min_size(pos2(at.left(), head.center().y - 15.0), vec2(30.0, 30.0));
    icon_button::show(ui, cache, theme, close, &IconButton::new("x").tip("Close"))
}

/// The body's own edge: `inset` in from the panel's leading edge, with the alignment that lays a line there. A dialog
/// body reads from that edge, and its fields and hints take their rects from the same one.
pub fn edge(panel: Rect, by: f32) -> (f32, egui::Align2) {
    (inset(Edge::Start, panel, by), anchor(Edge::Start, Vert::Middle))
}

/// A field of `size` ending at the body's trailing edge, `y` down the panel: the Browse button beside a path field.
pub fn field_end(panel: Rect, by: f32, y: f32, size: egui::Vec2) -> Rect {
    let e = inset(Edge::End, panel, by);
    let x = if Edge::End.is_left() { e } else { e - size.x };
    Rect::from_min_size(pos2(x, y), size)
}

/// A field of `size` at the body's leading edge, `y` down the panel.
pub fn field_at(edge_x: f32, y: f32, size: egui::Vec2) -> Rect {
    let x = if Edge::Start.is_left() { edge_x } else { edge_x - size.x };
    Rect::from_min_size(pos2(x, y), size)
}
