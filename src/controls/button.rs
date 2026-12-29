// Button.qml: accent (accent2 hovered) for primary, else panel2 with a 1px line border and panel3 when hovered, the
// word centred in 13px. One function, because Button.qml is one component: it was `settings_window`'s private
// `button_at` while the ChannelsView drew its own three by hand - the same drawing twice, once without the border.
use egui::{Align2, Rect, Sense, Ui};

use crate::controls::t;
use crate::theme::Theme;

pub fn button_at(ui: &Ui, theme: &Theme, rect: Rect, text: &str, primary: bool, live: bool) -> bool {
    if !live {
        ui.painter().rect_filled(rect, crate::theme::RADIUS, crate::theme::faded(theme, theme.panel));
        t::t(ui.painter(), rect.center(), Align2::CENTER_CENTER, crate::i18n::tr(text), 13.0, crate::theme::faded(theme, theme.text));
        return false;
    }
    let resp = ui.interact(rect, egui::Id::new(("btn", text, rect.left() as i32)), Sense::click());
    let fill = if primary {
        if resp.hovered() { theme.accent2() } else { theme.accent }
    } else if resp.hovered() {
        theme.panel3
    } else {
        theme.panel2
    };
    ui.painter().rect_filled(rect, crate::theme::RADIUS, fill);
    if !primary {
        ui.painter().rect_stroke(rect, crate::theme::RADIUS, egui::Stroke::new(1.0_f32, theme.line), egui::StrokeKind::Inside);
    }
    let color = if primary { theme.accent_text } else { theme.text };
    // Button.qml:35 `font.weight: root.kind === "" ? Font.Normal : Font.DemiBold` - a primary button's word is
    // DemiBold, everything else Normal, both at T's 13px
    if primary {
        let bold = egui::FontId::new(13.0, egui::FontFamily::Name("bold".into()));
        let galley = ui.painter().layout_no_wrap(crate::shape::shape(crate::i18n::tr(text)).into_owned(), bold, color);
        ui.painter().galley(rect.center() - galley.size() / 2.0, galley, color);
    } else {
        t::t(ui.painter(), rect.center(), Align2::CENTER_CENTER, crate::i18n::tr(text), 13.0, color);
    }
    let hit = resp.clicked();
    let _ = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    hit
}
