// SidePanel.qml - the library panel next to the rail: the current view as a list (folders first), or the
// playlists (Lib.js side()), with the title and the item count at the top.
use egui::{pos2, vec2, Align2, Rect, Sense, Ui};

use crate::controls::icon_button::{self, IconButton};
use crate::controls::t;
use crate::icon::IconCache;
use crate::library::{Item, Kind};
use crate::theme::{Theme, RADIUS};
use crate::ui::thumbs;

pub const WIDTH: f32 = 250.0;

/// Lib.js side(): every row is one of the three kinds it builds - an entry of the view, one of the playlists
/// ("All media" first, its key 'all'), or one of the two actions above them.
pub enum Row<'a> {
    Item(&'a Item),
    /// { kind: 'playlist', key: 'all' | i, name, cover, icon }
    Playlist { index: Option<usize>, name: String, cover: String },
    /// { kind: 'action', act, icon, name }
    Action { act: &'static str, icon: &'static str, name: &'static str },
}

/// What a click on a row asks for: sideClicked() hands an item to playItem, and everything else to entryClicked().
pub enum Hit {
    Play(std::path::PathBuf),
    Folder(std::path::PathBuf),
    /// a playlist row: None is "All media" (the key 'all')
    Playlist(Option<usize>),
    Action(&'static str),
}

/// What the panel's own buttons and rows asked for (SidePanel.qml: goBack, sideMenu, toggleSort, sideClicked).
#[derive(Default)]
pub struct Outcome {
    pub hit: Option<Hit>,
    pub back: bool,
    pub more: bool,
    pub sort: bool,
    pub menu_at: Option<egui::Pos2>,
    /// SidePanel.qml: the row's MouseArea takes the right button too and opens `entryMenu` at the pointer
    pub entry_menu: Option<(std::path::PathBuf, egui::Pos2)>,
    /// Main.qml:236 entryMenu(playlist): a playlist row's right button (None is "All media")
    pub playlist_menu: Option<(Option<usize>, egui::Pos2)>,
}

/// Draws the panel; returns what was asked for. `count` is the number the header shows (Lib.js side(): the rows'
/// length, or the playlists' count on the playlists page), and `open_playlist` says which playlist is open so its
/// row draws in the accent colour (`on` in SidePanel.qml).
pub fn show(
    ui: &Ui,
    cache: &mut IconCache,
    theme: &Theme,
    rect: Rect,
    title: &str,
    rows: &[Row],
    count: usize,
    open_playlist: Option<Option<usize>>,
    playing: Option<&std::path::Path>,
    sort_desc: bool,
    scroll: &mut f32,
    thumbs_cache: &mut thumbs::Thumbs,
    // ControlsPage.qml Scroll speed (Settings::scroll_factor)
    scroll_factor: f32,
) -> Outcome {
    let mut out = Outcome::default();
    ui.painter().rect_filled(rect, 0.0, theme.bg2);
    // the 1px edge on the right
    ui.painter().rect_filled(Rect::from_min_size(pos2(rect.right() - 1.0, rect.top()), vec2(1.0, rect.height())), 0.0, theme.edge);

    // .side-head: 12px 10px 4px, 26px tall. A Row hands out its three cells - the back button, the title in what
    // the two buttons leave, the more button - so the title's width is the gap between them and not a hand count.
    let head = Rect::from_min_size(pos2(rect.left() + 10.0, rect.top() + 12.0), vec2(rect.width() - 20.0, 26.0));
    // yPlayerRTL: the head mirrors - the back button takes the leading side (the right in RTL), the more button
    // the trailing one, and the title is elided from the right between them. SidePanel.qml's own margins are 6.
    let rtl = crate::i18n::rtl();
    let (back_cell, more_cell, title_rect) = if rtl {
        let mut lead = crate::ui::layout::Row::right(head.right(), 0.0);
        let back = lead.take_right(26.0, 26.0, head.center().y);
        let mut trail = crate::ui::layout::Row::left(head.left(), 0.0);
        let more = trail.take(26.0, 26.0, head.center().y);
        let title = Rect::from_min_max(pos2(more.right() + 6.0, head.top()), pos2(back.left() - 6.0, head.bottom()));
        (back, more, title)
    } else {
        let mut head_right = crate::ui::layout::Row::right(head.right(), 0.0);
        let more = head_right.take_right(26.0, 26.0, head.center().y);
        let mut head_left = crate::ui::layout::Row::left(head.left(), 6.0);
        let back = head_left.take(26.0, 26.0, head.center().y);
        // SidePanel.qml: the title's leftMargin and rightMargin are both 6 (this port ended it 30 in from the right,
        // two pixels wider than the reference's more button leaves it)
        let title = head_left.rest(more.left() - 6.0, head.center().y, head.height());
        (back, more, title)
    };
    if icon_button::show(ui, cache, theme, back_cell, &IconButton::new("backBtn").tip("Back")) {
        out.back = true;
    }
    t::t_elided(ui.painter(), title_rect, if rtl { Align2::RIGHT_CENTER } else { Align2::LEFT_CENTER }, title, 15.0, theme.text);
    if icon_button::show(ui, cache, theme, more_cell, &IconButton::new("sideMore").tip("More")) {
        out.more = true;
        // the menu opens under the button (SidePanel.qml: sideMenu at the button's bottom); in RTL the menu grows
        // leftwards from the pointer, so it is anchored at the button's right edge
        out.menu_at = Some(pos2(if rtl { more_cell.right() } else { more_cell.left() }, more_cell.bottom() + 4.0));
    }

    // .side-sub: the count and the sort button, with a line under them
    let sub = Rect::from_min_size(pos2(rect.left() + 6.0, head.bottom() + 4.0), vec2(rect.width() - 12.0, 36.0));
    let count_text = crate::i18n::count_label(count);
    // yPlayerRTL: the count takes the leading side (the right in RTL) and the sort button the trailing one
    if rtl {
        t::t(ui.painter(), pos2(sub.right() - 14.0, sub.center().y - 5.0), Align2::RIGHT_CENTER, &count_text, 12.0, theme.muted);
    } else {
        t::t(ui.painter(), pos2(sub.left() + 14.0, sub.center().y - 5.0), Align2::LEFT_CENTER, &count_text, 12.0, theme.muted);
    }
    // the sort button's cell, 4 in from the panel's trailing edge (SidePanel.qml: rightMargin: 4)
    let sort_cell = if rtl {
        crate::ui::layout::Row::left(sub.left() + 4.0, 0.0).take(26.0, 26.0, sub.center().y - 5.0)
    } else {
        crate::ui::layout::Row::right(sub.right() - 4.0, 0.0).take_right(26.0, 26.0, sub.center().y - 5.0)
    };
    if icon_button::show(ui, cache, theme, sort_cell, &IconButton::new("sortBtn").on(sort_desc).tip("Sort")) {
        out.sort = true;
    }
    ui.painter().rect_filled(Rect::from_min_size(pos2(sub.left(), sub.bottom() - 1.0), vec2(sub.width(), 1.0)), 0.0, theme.line);

    // #sideList: 34px rows, 10px in, an icon then the name. It scrolls like the reference's ListView: every
    // row stays reachable and nothing is dropped because it does not fit.
    let list = Rect::from_min_max(pos2(rect.left() + 6.0, sub.bottom() + 8.0), pos2(rect.right() - 6.0, rect.bottom() - 8.0));
    let total = rows.len() as f32 * 34.0;
    let max_scroll = (total - list.height()).max(0.0);
    if list.contains(ui.ctx().pointer_latest_pos().unwrap_or(pos2(-1.0, -1.0))) {
        let wheel = ui.ctx().input(|i| i.raw_scroll_delta.y) * scroll_factor;
        if wheel.abs() > 0.5 {
            *scroll = (*scroll - wheel).clamp(0.0, max_scroll);
        }
    }
    *scroll = scroll.clamp(0.0, max_scroll);
    let mut y = list.top() - *scroll;
    for (i, entry) in rows.iter().enumerate() {
        let row = Rect::from_min_size(pos2(list.left(), y), vec2(list.width(), 34.0));
        if row.bottom() < list.top() || row.top() > list.bottom() {
            y += 34.0;
            continue;
        }
        // SidePanel.qml's delegate: `on` (an item that plays, or the playlist that is open), then the colour,
        // the icon, the cover and the name.
        let (on, action, name, cover, icon_name, _item) = match entry {
            Row::Item(it) => {
                let on = playing.map(|p| p == it.path.as_path()).unwrap_or(false);
                let icon = if on {
                    "play"
                } else {
                    match it.kind {
                        Kind::Folder => "folder",
                        Kind::Audio => "ph_audio",
                        Kind::Video => "row_video",
                    }
                };
                (on, false, it.name.clone(), String::new(), icon, Some(*it))
            }
            Row::Playlist { index, name, cover } => {
                let on = open_playlist == Some(*index);
                let icon = if index.is_none() { "library" } else { "playlist" };
                (on, false, name.clone(), cover.clone(), icon, None)
            }
            Row::Action { name, icon, .. } => (false, true, crate::i18n::tr(name).to_string(), String::new(), *icon, None),
        };
        let resp = ui.interact(row, egui::Id::new(("side-row", i)), Sense::click());
        if resp.hovered() {
            ui.painter().rect_filled(row, RADIUS, theme.panel2);
        }
        let color = if on { theme.accent } else if action { theme.muted } else { theme.text2 };
        // the row's own Row: 10 in, the cover or the icon, 10 of air, then the name (SidePanel.qml: Row { x: 10;
        // spacing: 10 }); the cover and the icon take the same place, since the icon is hidden when there is one
        // yPlayerRTL: the row mirrors - the icon or the cover on the right, 10 in from the panel's edge, then the
        // name right-aligned in what is left. The name itself keeps its own direction (a Latin title stays LTR).
        let mut row_cells = if rtl {
            crate::ui::layout::Row::right(row.right() - 10.0, 10.0)
        } else {
            crate::ui::layout::Row::left(row.left() + 10.0, 10.0)
        };
        let slot = if cover.is_empty() { 16.0 } else { 22.0 };
        let cell = if rtl { row_cells.take_right(slot, slot, row.center().y) } else { row_cells.take(slot, slot, row.center().y) };
        if cover.is_empty() {
            if let Some(tex) = cache.icon(ui.ctx(), icon_name, color, 16.0) {
                crate::icon::draw(ui.painter(), tex, cell);
            }
        } else {
            // .cov: 22x22, radius 4, panel3, the image cropped to fill it
            ui.painter().rect_filled(cell, 4.0, theme.panel3);
            if let Some(tex) = thumbs_cache.texture(ui, &cover) {
                let painter = ui.painter().with_clip_rect(cell);
                let size = tex.size_vec2();
                let scale = (cell.width() / size.x).max(cell.height() / size.y);
                let full = Rect::from_center_size(cell.center(), size * scale);
                painter.image(tex.id(), full, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), egui::Color32::WHITE);
            }
        }
        // SidePanel.qml: the row's name is `width: row.width - 46`, so it ends 10px from the panel's right edge
        let text = if rtl {
            row_cells.rest(row.left() + 10.0, row.center().y, row.height())
        } else {
            row_cells.rest(row.right() - 10.0, row.center().y, row.height())
        };
        t::t_elided(ui.painter(), text, if rtl { Align2::RIGHT_CENTER } else { Align2::LEFT_CENTER }, &name, 13.0, color);
        // SidePanel.qml: `acceptedButtons: Qt.LeftButton | Qt.RightButton` - the right button opens the row's menu
        if resp.secondary_clicked() {
            if let Some(pos) = ui.ctx().pointer_interact_pos() {
                match entry {
                    Row::Item(it) => out.entry_menu = Some((it.path.clone(), pos)),
                    Row::Playlist { index, .. } => out.playlist_menu = Some((*index, pos)),
                    // Main.qml:212 entryMenu has no branch for an action row: the right button does nothing there
                    Row::Action { .. } => {}
                }
            }
        }
        let hit = resp.clicked();
        let _ = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
        if hit {
            // sideClicked: a folder opens, an item plays, a playlist opens, an action does what it says
            out.hit = Some(match entry {
                Row::Item(it) if it.kind == Kind::Folder => Hit::Folder(it.path.clone()),
                Row::Item(it) => Hit::Play(it.path.clone()),
                Row::Playlist { index, .. } => Hit::Playlist(*index),
                Row::Action { act, .. } => Hit::Action(act),
            });
        }
        y += 34.0;
    }
    // the panel's own scrollbar (SidePanel.qml's ListView, ScrollBar.qml at the list's right edge)
    crate::ui::scrollbar::draw_right(ui, theme, list, list.height(), total, *scroll);
    out
}
