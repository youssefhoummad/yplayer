// KeyCaps.qml: the keys of an action as key caps. One cap is 12px Theme.text in a rect at least 34 wide and 32 tall,
// radius 6, panel2 under a 1px Theme.line, with the 2px Theme.edge bar just under it (KeyCaps.qml's inset 2 / hang 2);
// the caps of a row are 6 apart and a "/" in Theme.dim sits between two keys. KeyCaps.qml is one component, so this is
// one module and both surfaces that draw caps - the shortcuts dialog and the Controls page - draw through it.
use egui::{pos2, vec2, Align2, Rect, Ui};

use crate::controls::t;
use crate::icon::IconCache;
use crate::theme::Theme;

/// The four media keys are this port's own play / next / previous / stop icons: neither font it can load has
/// ⏯ ⏭ ⏮ ⏹ (docs/differences.md).
fn cap_icon(cap: &str) -> Option<&'static str> {
    match cap {
        "\u{23ef}" => Some("play"),
        "\u{23ed}" => Some("next"),
        "\u{23ee}" => Some("prev"),
        "\u{23f9}" => Some("stop"),
        _ => None,
    }
}

/// kbd.cap: 20 around the key, at least 34 wide.
pub fn cap_w(ui: &Ui, cap: &str) -> f32 {
    (crate::ui::layout::text_width(ui, cap, t::font(12.0)) + 20.0).max(34.0)
}

fn slash_w(ui: &Ui) -> f32 {
    crate::ui::layout::text_width(ui, "/", t::font(12.0))
}

/// The width of a row of caps, the way `draw` lays them out: `(slash_before, key)`.
pub fn caps_w(ui: &Ui, caps: &[(bool, String)]) -> f32 {
    let mut w = 0.0;
    for (i, (slash, cap)) in caps.iter().enumerate() {
        if i > 0 {
            w += 6.0;
        }
        if *slash {
            w += slash_w(ui) + 6.0;
        }
        w += cap_w(ui, cap);
    }
    w
}

/// The caps of a row from `left`, the first one at that edge.
pub fn draw(ui: &Ui, cache: &mut IconCache, theme: &Theme, left: f32, cy: f32, caps: &[(bool, String)]) {
    let mut x = left;
    for (i, (slash, cap)) in caps.iter().enumerate() {
        if i > 0 {
            x += 6.0;
        }
        if *slash {
            let sw = slash_w(ui);
            t::t(ui.painter(), pos2(x, cy), Align2::LEFT_CENTER, "/", 12.0, theme.dim);
            x += sw + 6.0;
        }
        let w = cap_w(ui, cap);
        let rect = Rect::from_min_size(pos2(x, cy - 16.0), vec2(w, 32.0));
        ui.painter().rect_filled(Rect::from_min_size(pos2(x + 2.0, rect.bottom() - 1.0), vec2(w - 4.0, 2.0)), 1.0, theme.edge);
        ui.painter().rect_filled(rect, 6.0, theme.panel2);
        ui.painter().rect_stroke(rect, 6.0, egui::Stroke::new(1.0_f32, theme.line), egui::StrokeKind::Inside);
        match cap_icon(cap) {
            Some(name) => {
                if let Some(tex) = cache.icon(ui.ctx(), name, theme.text, 14.0) {
                    crate::icon::draw(ui.painter(), tex, Rect::from_center_size(rect.center(), vec2(14.0, 14.0)));
                }
            }
            None => {
                t::t(ui.painter(), rect.center(), Align2::CENTER_CENTER, cap, 12.0, theme.text);
            }
        }
        x += w;
    }
}
