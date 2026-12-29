// Rail.qml - #rail: the views (Home … Recent) and "Add item". 52px, with the icons at x 11 in a 38px row.
use egui::{pos2, vec2, Rect, Sense, Ui};

use crate::controls::t;
use crate::icon::{self, IconCache};
use crate::theme::{Theme, RADIUS};

pub const WIDTH: f32 = 52.0;
/// Rail.qml:12: with "Sidebar with labels" (navExpanded) the rail is 200 wide, on bg2, with an 8px radius on its
/// right edge and an 8px square strip on the left so that corner stays square.
pub const WIDTH_EXPANDED: f32 = 200.0;
const ROW_H: f32 = 38.0;
const GAP: f32 = 4.0;

pub struct Item {
    pub id: &'static str,
    pub label: &'static str,
    pub icon: &'static str,
}

pub const ITEMS: [Item; 8] = [
    Item { id: "home", label: "Home", icon: "view_home" },
    Item { id: "videos", label: "Videos", icon: "view_videos" },
    Item { id: "music", label: "Music", icon: "view_music" },
    Item { id: "network", label: "Network", icon: "view_network" },
    Item { id: "tv", label: "TV channels", icon: "view_tv" },
    Item { id: "playlists", label: "Playlists", icon: "view_playlists" },
    Item { id: "recent", label: "Recent", icon: "view_recent" },
    Item { id: "add", label: "Add item", icon: "addBtn" },
];

/// Draws the rail; returns the id of the item clicked and its row, if any. `audio_label` is Settings → "Call the
/// music section Audio" (Rail.qml:32), and `expanded` is "Sidebar with labels".
pub fn show(ui: &Ui, cache: &mut IconCache, theme: &Theme, rect: Rect, active: &str, expanded: bool, audio_label: bool) -> Option<(&'static str, Rect)> {
    let painter = ui.painter();
    // Rail.qml:14-18: bg2 and a radius of 8 when expanded, with an 8px strip on the left keeping that corner square
    painter.rect_filled(rect, if expanded { RADIUS } else { 0.0 }, if expanded { theme.bg2 } else { theme.bg });
    if expanded {
        // yPlayerRTL: the rail sits on the window's right edge, so the strip that keeps that corner square is on
        // its right and the 8px radius is on its left
        let strip = if crate::i18n::rtl() {
            Rect::from_min_size(pos2(rect.right() - 8.0, rect.top()), vec2(8.0, rect.height()))
        } else {
            Rect::from_min_size(rect.min, vec2(8.0, rect.height()))
        };
        painter.rect_filled(strip, 0.0, theme.bg2);
    } else {
        // the 1px edge on the right
        let edge_x = if crate::i18n::rtl() { rect.left() } else { rect.right() - 1.0 };
        painter.rect_filled(Rect::from_min_size(pos2(edge_x, rect.top()), vec2(1.0, rect.height())), 0.0, theme.edge);
    }

    let mut clicked = None;
    // the rail is a column of 38px rows 4 apart from 8 in (Rail.qml), handed out by a Col
    let mut rows = crate::ui::layout::Col::top(rect.top() + 8.0, GAP);
    for item in ITEMS.iter() {
        let row = rows.take(ROW_H, rect.left() + 6.0, rect.width() - 12.0);
        let resp = ui.interact(row, egui::Id::new(("rail", item.id)), Sense::click());
        let on = active == item.id;
        let hovered = resp.hovered();
        // Rail.qml:34: the row takes panel2 on hover, and while expanded on the view that is showing
        if hovered || (expanded && on) {
            ui.painter().rect_filled(row, RADIUS, theme.panel2);
        }
        let color = if on {
            theme.accent
        } else if hovered {
            theme.text
        } else {
            theme.muted
        };
        if let Some(tex) = cache.icon(ui.ctx(), item.icon, color, 18.0) {
            // the icon's own cell, 11 in from the row's left edge
            let icon_cell = if crate::i18n::rtl() {
                crate::ui::layout::Row::right(row.right() - 11.0, 0.0).take_right(18.0, 18.0, row.center().y)
            } else {
                crate::ui::layout::Row::left(row.left() + 11.0, 0.0).take(18.0, 18.0, row.center().y)
            };
            icon::draw(ui.painter(), tex, icon_cell);
        }
        // Rail.qml:32: the music view's name, and with "Call the music section Audio" its new name
        let label = if item.id == "music" && audio_label { "Audio" } else { item.label };
        if expanded {
            // Rail.qml:47-51: the name after the icon, 12px on, in Theme.text on the active row and Theme.text2.
            // yPlayerRTL: "after" is to the left of the icon, and the line is anchored on its right edge.
            let rtl = crate::i18n::rtl();
            let text_x = if rtl {
                row.right() - 11.0 - 18.0 - 12.0
            } else {
                row.left() + 11.0 + 18.0 + 12.0
            };
            let align = if rtl { egui::Align2::RIGHT_CENTER } else { egui::Align2::LEFT_CENTER };
            let colour = if on { theme.text } else { theme.text2 };
            t::t(ui.painter(), pos2(text_x, row.center().y), align, crate::i18n::tr(label), 13.0, colour);
        }
        // Tip { text: label; side: true } (#168)
        let hit = resp.clicked();
        if expanded {
            crate::controls::tip::clear(ui, row);
        } else if resp.hovered() {
            crate::controls::tip::show_side(ui, theme, row, crate::i18n::tr(label));
        } else {
            crate::controls::tip::clear(ui, row);
        }
        let _ = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
        if hit {
            clicked = Some((item.id, row));
        }
    }
    clicked
}
