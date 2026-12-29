//! ScrollBar.qml - v2.x's scrollbar, the same one on every scrolling surface (SettingsWindow's two Flickables,
//! Browser's grid, SidePanel's lists, QueuePanel's list, QuickPanel's body, ChannelsView, the dialogs): 10px wide,
//! `padding: 2`, a 6px Theme.panel3 thumb with round ends, no track, and `minimumSize: 0.05`. It sits at the right
//! edge of the flickable it belongs to (`C.ScrollBar.vertical` on a Flickable/ListView is placed there), and it is
//! only drawn while there is more to see (`policy: size < 1 ? AsNeeded : AlwaysOff`).
use crate::theme::Theme;
use egui::{pos2, vec2, Rect, Ui};

pub const WIDTH: f32 = 10.0; // implicitWidth: 10
pub const PAD: f32 = 2.0; // padding: 2
pub const MIN: f32 = 0.05; // minimumSize: 0.05

/// `flick` is the flickable's own rect: the bar is drawn against its right edge and runs its full height.
pub fn draw(ui: &Ui, theme: &Theme, flick: Rect, view: f32, content: f32, scroll: f32) {
    // yPlayerRTL: in an Arabic layout the bar sits on the left, and it sits *flush* - her finding, 2026-12-24, from
    // the shortcuts dialog: 2 of padding at an 18 in body read as a hairline border, not as a scrollbar. One place,
    // so every surface that comes through here gets the same edge.
    if crate::i18n::rtl() {
        draw_flush_left(ui, theme, flick, view, content, scroll)
    } else {
        draw_side(ui, theme, flick, view, content, scroll, false)
    }
}

/// The same bar, kept on the right whatever the direction: the library panel's own list, which sits on the right in
/// Arabic and keeps the bar on the side it has always had there (her call, 0.8.280).
pub fn draw_right(ui: &Ui, theme: &Theme, flick: Rect, view: f32, content: f32, scroll: f32) {
    draw_side(ui, theme, flick, view, content, scroll, false)
}

/// The bar hard against the left edge of `flick`, with no padding on that side: her call for the Quickpanel - the bar
/// has to hug the absolute left edge of the panel, not sit a couple of pixels inside it.
pub fn draw_flush_left(ui: &Ui, theme: &Theme, flick: Rect, view: f32, content: f32, scroll: f32) {
    let max_scroll = (content - view).max(0.0);
    if max_scroll <= 0.0 {
        return;
    }
    let zone = Rect::from_min_max(pos2(flick.left(), flick.top()), pos2(flick.left() + WIDTH, flick.bottom()));
    let track = Rect::from_min_max(pos2(zone.left(), zone.top() + PAD), pos2(zone.right() - PAD, zone.bottom() - PAD));
    if track.height() <= 0.0 {
        return;
    }
    let size = (view / content).clamp(MIN, 1.0);
    let h = (track.height() * size).max(6.0);
    let t = (scroll / max_scroll).clamp(0.0, 1.0);
    let thumb = Rect::from_min_size(pos2(track.left(), track.top() + (track.height() - h) * t), vec2(track.width(), h));
    let mut p = ui.painter().clone();
    p.set_clip_rect(flick);
    p.rect_filled(thumb, 3.0, theme.panel3);
}

fn draw_side(ui: &Ui, theme: &Theme, flick: Rect, view: f32, content: f32, scroll: f32, on_left: bool) {
    let max_scroll = (content - view).max(0.0);
    if max_scroll <= 0.0 {
        return;
    }
    // yPlayerRTL: in an Arabic layout the bar sits on the left edge of what it scrolls, in every surface that has
    // one; the library panel's list asks for the right side by name
    let zone = if on_left {
        Rect::from_min_max(pos2(flick.left(), flick.top()), pos2(flick.left() + WIDTH, flick.bottom()))
    } else {
        Rect::from_min_max(pos2(flick.right() - WIDTH, flick.top()), pos2(flick.right(), flick.bottom()))
    };
    let track = zone.shrink(PAD);
    if track.height() <= 0.0 {
        return;
    }
    let size = (view / content).clamp(MIN, 1.0);
    let h = (track.height() * size).max(6.0);
    let t = (scroll / max_scroll).clamp(0.0, 1.0);
    let thumb = Rect::from_min_size(pos2(track.left(), track.top() + (track.height() - h) * t), vec2(track.width(), h));
    // the surfaces draw their rows inside a content inset narrower than the flickable, so the bar carries the
    // flickable's own clip instead of theirs
    let mut p = ui.painter().clone();
    p.set_clip_rect(flick);
    p.rect_filled(thumb, 3.0, theme.panel3);
}
