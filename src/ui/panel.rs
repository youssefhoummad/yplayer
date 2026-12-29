// The two shapes QuickPanel.qml and QueuePanel.qml both draw: the panel's own surface, and the band that runs along
// one of its edges. Each QML file draws them inline (QuickPanel.qml:8-9 and 64-67 and .qfoot; QueuePanel.qml:20), and
// the port drew them inline in both files too - two copies of the surface and two of the band. One drawing each, so a
// panel cannot end up with a radius or a border the other one does not have.
use egui::{Color32, Rect, Ui};

use crate::theme::Theme;

/// The one way a surface is drawn, every surface, everywhere: the rounded background, then its 1px border, and the
/// rect the content belongs in - the surface pulled in by one pixel. Everything inside the surface is drawn in that
/// rect, so nothing can reach the edge and the border is never covered: no clipping, no layers, no deferral.
///
/// `QuickPanel.qml:8-9`, `QueuePanel.qml:20`, `MenuBackground.qml:8` and `DialogBox.qml:30` all draw the same
/// thing: `radius: 10; color: Theme.panel; border.width: 1; border.color: Theme.line`.
pub fn surface(ui: &Ui, theme: &Theme, rect: Rect, radius: f32, bg: Color32, border: Color32) -> Rect {
    let _ = theme;
    ui.painter().rect_filled(rect, radius, bg);
    ui.painter().rect_stroke(rect, radius, egui::Stroke::new(1.0_f32, border), egui::StrokeKind::Inside);
    rect.shrink(1.0)
}

/// A band inside a panel: the panel's own radius on the edge that touches the panel's border, square where it meets
/// the body. QuickPanel.qml draws it twice - the tab strip (`Rectangle { radius: 10 }` with a 10px square Rectangle
/// laid over its bottom) and the foot (the same, over its top). `round_top` is which edge keeps the radius.
pub fn band(ui: &Ui, rect: Rect, radius: f32, color: Color32, round_top: bool) {
    ui.painter().rect_filled(rect, radius, color);
    let filler = if round_top {
        Rect::from_min_size(egui::pos2(rect.left(), rect.bottom() - radius), egui::vec2(rect.width(), radius))
    } else {
        Rect::from_min_size(rect.min, egui::vec2(rect.width(), radius))
    };
    ui.painter().rect_filled(filler, 0.0, color);
}
