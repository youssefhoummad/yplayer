// Tip.qml (#168): a small label that shows what a button does once the mouse rests on it. A child of the button; it
// goes above it, under it near the top of the window. 12px text on panel3 with a line border, 6 from the button,
// 360 at most, after a 500ms wait.
//
// The text is drawn by the program's own shaper (shape.rs), not by the framework's tooltip: an Arabic tip drawn the
// framework's way came out with its letters unjoined and in the wrong order, because that path never reaches the
// shaper. Every tip in the program goes through here for that reason.
use egui::{pos2, vec2, Rect, Ui};

use crate::theme::Theme;

/// Tip.qml `wait: 500`
const WAIT: f64 = 0.5;

/// Tip.qml `maxWidth: 360`
const MAX_W: f32 = 360.0;

fn key(anchor: Rect) -> egui::Id {
    egui::Id::new(("tip-when", anchor.min.x as i32, anchor.min.y as i32, anchor.max.x as i32))
}

/// Draws `text` for the button at `anchor` once the mouse has rested on it for the reference's half second.
pub fn show(ui: &Ui, theme: &Theme, anchor: Rect, text: &str) {
    place(ui, theme, anchor, text, false, None);
}

/// The same tip, kept above `floor`: the control bar's own buttons sit in the row the volume slider lives in, and a
/// tip that hangs into that row lands on the slider. The tip's bottom is held 10 above the row's top edge.
pub fn show_floor(ui: &Ui, theme: &Theme, anchor: Rect, text: &str, floor: Option<f32>) {
    place(ui, theme, anchor, text, false, floor);
}

/// Tip.qml `side: true` (the rail's own icons): beside the button, toward the inside of the window, not above it.
pub fn show_side(ui: &Ui, theme: &Theme, anchor: Rect, text: &str) {
    place(ui, theme, anchor, text, true, None);
}

fn place(ui: &Ui, theme: &Theme, anchor: Rect, text: &str, side: bool, floor: Option<f32>) {
    if text.is_empty() {
        return;
    }
    let now = ui.input(|i| i.time);
    let since: Option<f64> = ui.ctx().data(|d| d.get_temp(key(anchor)));
    match since {
        Some(t) if now - t >= WAIT => {}
        Some(_) => return,
        None => {
            ui.ctx().data_mut(|d| d.insert_temp(key(anchor), now));
            return;
        }
    }
    let painter = ui.ctx().layer_painter(egui::LayerId::new(
        egui::Order::Tooltip,
        egui::Id::new(("tip", anchor.min.x as i32, anchor.min.y as i32, anchor.max.x as i32)),
    ));
    let galley = painter.layout(crate::shape::shape(text).into_owned(), crate::controls::t::font(12.0), theme.text, MAX_W);
    let size = galley.size();
    let w = size.x + 16.0;
    let h = size.y + 9.0;
    let screen = ui.ctx().screen_rect();
    // Tip.qml: `below` when the button is within its own height + 10 of the top of the window
    let (x, y) = if side {
        // Tip.qml `side`: beside the button, on the window's inside; the rail is on the right in yPlayerRTL
        let x = if crate::i18n::rtl() { anchor.left() - w - 6.0 } else { anchor.right() + 6.0 };
        (x.clamp(screen.left() + 2.0, screen.right() - w - 2.0), (anchor.center().y - h / 2.0).max(screen.top() + 2.0))
    } else {
        // Tip.qml: above the button, under it when there is no room above
        let mut y = anchor.top() - h - 6.0;
        // the row the button sits in wins over the button's own edge: the tip goes fully above it, never into it
        if let Some(f) = floor {
            y = y.min(f - h - 10.0);
        }
        if y < screen.top() + 2.0 {
            y = anchor.bottom() + 6.0;
        }
        ((anchor.center().x - w / 2.0).clamp(screen.left() + 2.0, screen.right() - w - 2.0), y)
    };
    let r = Rect::from_min_size(pos2(x, y), vec2(w, h));
    painter.rect_filled(r, 5.0, theme.panel3);
    painter.rect_stroke(r, 5.0, egui::Stroke::new(1.0_f32, theme.line), egui::StrokeKind::Inside);
    painter.galley(pos2(r.left() + 8.0, r.top() + 4.5), galley, theme.text);
}

/// The mouse is no longer on the button: the next hover waits again.
pub fn clear(ui: &Ui, anchor: Rect) {
    ui.ctx().data_mut(|d| d.remove::<f64>(key(anchor)));
}
