// QueuePanel.qml - what plays now and next, on the right in the player: the count and the total time in the
// header with repeat, shuffle and the close button, then a 40px row per item (the one playing in the accent).
// A click on a row plays it.
use egui::{pos2, vec2, Align2, Rect, Sense, Ui};

use crate::controls::icon_button::{self, IconButton};
use crate::controls::t;
use crate::icon::IconCache;
use crate::settings::Settings;
use crate::theme::{Theme, RADIUS};

pub const WIDTH: f32 = 340.0;
const ROW_H: f32 = 40.0;

pub struct QueuePanel {
    pub open: bool,
    pub scroll: f32,
    /// QueuePanel.qml: `property bool sortDesc` — the Sort button toggles it
    pub sort_desc: bool,
    /// ListView's dragFrom / dragTo: the row being moved and where it would land (-1 when none)
    pub drag_from: i32,
    pub drag_to: i32,
    /// the grip's dy: how far the dragged row is from its slot
    pub drag_dy: f32,
    /// QueuePanel.qml: `onVisibleChanged: if (visible) Qt.callLater(showCurrent)`
    pub was_open: bool,
    /// a drag on the grip just ended: the row must not also take the click and play itself
    pub swallow_click: bool,
}

impl Default for QueuePanel {
    fn default() -> Self {
        Self { open: false, scroll: 0.0, sort_desc: false, drag_from: -1, drag_to: -1, drag_dy: 0.0, was_open: false, swallow_click: false }
    }
}

#[derive(Default)]
pub struct Outcome {
    /// the row that was clicked: its path
    pub play: Option<String>,
    pub hide: bool,
    /// QueuePanel.qml sort(): Lib.sortItems(q, "name", sortDesc), then sortDesc flips
    pub sort: bool,
    /// clear(): only what plays now stays
    pub clear: bool,
    /// remove(src): the row's ×
    pub remove: Option<String>,
    /// the header's + is ctl.doAct("files")
    pub add_media: bool,
    /// cycleRepeat() ends with ctl.pb.osd(...)
    pub osd: Option<String>,
    /// move(from, to): the grip was released on a new slot
    pub moved: Option<(usize, usize)>,
    /// QueuePanel.qml: a right click on a row calls ctl.entryMenu({ kind: "item", it }, x, y, false)
    pub entry_menu: Option<(String, egui::Pos2)>,
}

/// `items`: the queue (name, path, seconds), `current`: the path that plays
#[allow(clippy::too_many_arguments)]
pub fn show(
    ui: &mut Ui,
    cache: &mut IconCache,
    theme: &Theme,
    rect: Rect,
    items: &[(String, String, f64)],
    current: Option<&str>,
    settings: &mut Settings,
    qp: &mut QueuePanel,
) -> Outcome {
    let mut out = Outcome::default();
    if !qp.open {
        qp.was_open = false;
        return out;
    }
    let rect = crate::ui::panel::surface(ui, theme, rect, 10.0, theme.panel, theme.line);
    let _keep = ui.interact(rect, egui::Id::new("queue-panel"), Sense::click_and_drag());

    // the header: the count and the total time, then the buttons (QueuePanel.qml: head)
    let total: f64 = items.iter().map(|(_, _, s)| *s).sum();
    // Main.qml:61 itemsLabel(): "1 item" / "%1 items"
    let n_label = if items.len() == 1 { "1 item".to_string() } else { format!("{} items", items.len()) };
    let label = format!("{}{}", n_label, if total > 30.0 { format!(" · {}", span(total)) } else { String::new() });
    let head = Rect::from_min_size(pos2(rect.left() + 14.0, rect.top() + 10.0), vec2(rect.width() - 24.0, 30.0));
    // the header's cells: the buttons are one right-filled Row 2px apart (QueuePanel.qml: spacing 2), and the
    // count gets what they leave, ending 8px before the first of them (rightMargin: 8)
    // yPlayerRTL: the head mirrors - the tools take the trailing side (the left in RTL) and the count the leading
    // one, so the buttons are filled from the left edge instead of the right
    let rtl = crate::i18n::rtl();
    let mut tools_row = if rtl {
        crate::ui::layout::Row::left(head.left(), 2.0)
    } else {
        crate::ui::layout::Row::right(head.right(), 2.0)
    };
    // the tools are one right-anchored Row (QueuePanel.qml: sortBtn, repeat, shuffle, trash, plus, x), so they are
    // taken from the right in the reverse of that order
    let close_cell = if rtl { tools_row.take(30.0, 30.0, head.center().y) } else { tools_row.take_right(30.0, 30.0, head.center().y) };
    let plus_cell = if rtl { tools_row.take(30.0, 30.0, head.center().y) } else { tools_row.take_right(30.0, 30.0, head.center().y) };
    let trash_cell = if rtl { tools_row.take(30.0, 30.0, head.center().y) } else { tools_row.take_right(30.0, 30.0, head.center().y) };
    let shuffle_cell = if rtl { tools_row.take(30.0, 30.0, head.center().y) } else { tools_row.take_right(30.0, 30.0, head.center().y) };
    let repeat_cell = if rtl { tools_row.take(30.0, 30.0, head.center().y) } else { tools_row.take_right(30.0, 30.0, head.center().y) };
    let sort_cell = if rtl { tools_row.take(30.0, 30.0, head.center().y) } else { tools_row.take_right(30.0, 30.0, head.center().y) };
    let label_cell = if rtl {
        tools_row.rest(head.right(), head.center().y, head.height())
    } else {
        tools_row.rest(head.left(), head.center().y, head.height())
    };
    t::t_elided(ui.painter(), label_cell, if rtl { Align2::RIGHT_CENTER } else { Align2::LEFT_CENTER }, &label, 12.5, theme.muted);
    // × hides the queue
    if icon_button::show(ui, cache, theme, close_cell, &IconButton::new("x").tip("Hide queue (Q)")) {
        out.hide = true;
    }
    if icon_button::show(ui, cache, theme, sort_cell, &IconButton::new("sortBtn").tip("Sort")) {
        out.sort = true;
    }
    // the + is ctl.doAct("files")
    if icon_button::show(ui, cache, theme, plus_cell, &IconButton::new("plus").tip("Add media")) {
        out.add_media = true;
    }
    // the trash is visible only when there is more than the one item playing
    if items.len() > 1 && icon_button::show(ui, cache, theme, trash_cell, &IconButton::new("trash").tip("Clear queue")) {
        out.clear = true;
    }
    let shuffle = settings.get_bool("shuffle", false);
    if icon_button::show(ui, cache, theme, shuffle_cell, &IconButton::new("shuffle").on(shuffle).tip("Shuffle")) {
        settings.set_bool("shuffle", !shuffle);
    }
    let repeat = settings.get_str("repeat", "off");
    if icon_button::show(ui, cache, theme, repeat_cell, &IconButton::new("repeat").on(repeat != "off").tip("Repeat")) {
        let next = match repeat.as_str() {
            "off" => "all",
            "all" => "one",
            _ => "off",
        };
        settings.set_str("repeat", next);
        // cycleRepeat() tells the player which mode it landed on
        out.osd = Some(match next {
            "all" => crate::i18n::tr("Repeat all").to_string(),
            "one" => crate::i18n::tr("Repeat one").to_string(),
            _ => crate::i18n::tr("Repeat off").to_string(),
        });
    }
    // the "1" badge when repeat is one (QueuePanel.qml: the repeat button's own T, 9px bold, 3px in)
    if repeat == "one" {
        t::t(ui.painter(), pos2(repeat_cell.right() - 3.0, repeat_cell.bottom() - 3.0), Align2::RIGHT_BOTTOM, "1", 9.0, theme.accent);
    }
    let rule_y = head.bottom() + 6.0;
    ui.painter().rect_filled(Rect::from_min_size(pos2(rect.left(), rule_y), vec2(rect.width(), 1.0)), 0.0, theme.line);

    // the list
    let list = Rect::from_min_max(pos2(rect.left() + 6.0, rule_y + 7.0), pos2(rect.right() - 6.0, rect.bottom() - 6.0));
    let total_h = items.len() as f32 * ROW_H;
    // QueuePanel.qml: showCurrent() on the panel becoming visible, with positionViewAtIndex(i, ListView.Contain):
    // scroll the least amount that brings the playing row fully into view
    if !qp.was_open {
        qp.was_open = true;
        if let Some(cur_path) = current {
            if let Some(i) = items.iter().position(|(_, p, _)| p == cur_path) {
                let top = i as f32 * ROW_H;
                let bottom = top + ROW_H;
                if top < qp.scroll {
                    qp.scroll = top;
                } else if bottom > qp.scroll + list.height() {
                    qp.scroll = bottom - list.height();
                }
            }
        }
    }
    let max_scroll = (total_h - list.height()).max(0.0);
    if list.contains(ui.ctx().pointer_latest_pos().unwrap_or(pos2(-1.0, -1.0))) {
        let delta = ui.ctx().input(|i| i.raw_scroll_delta.y) * settings.scroll_factor();
        if delta.abs() > 0.5 {
            qp.scroll -= delta;
        }
    }
    qp.scroll = qp.scroll.clamp(0.0, max_scroll);
    if items.is_empty() {
        t::t(ui.painter(), list.center(), Align2::CENTER_CENTER, crate::i18n::tr("Nothing is playing"), 13.0, theme.muted);
        return out;
    }
    let old_clip = ui.clip_rect();
    ui.set_clip_rect(list);
    let mut y = list.top() - qp.scroll;
    for (idx, (name, path, secs)) in items.iter().enumerate() {
        let row = Rect::from_min_size(pos2(list.left(), y), vec2(list.width(), ROW_H));
        if y + ROW_H > list.top() && y < list.bottom() {
            let on = current == Some(path.as_str());
            let resp = ui.interact(row, egui::Id::new(("queue-row", path.as_str())), Sense::click());
            // the row's hover comes from the pointer against the row's own rect: `resp.hovered()` goes false as
            // soon as the ×'s interaction sits on top of it, which made the × flicker out of existence and let
            // the row take the click
            let hovering = row.contains(ui.ctx().pointer_latest_pos().unwrap_or(pos2(-1.0, -1.0)));
            // QueuePanel.qml: the row being moved is panel3 and is lifted by the grip's dy (z: 2, Translate);
            // a hovered row is panel2
            let moving = qp.drag_from == idx as i32;
            if moving {
                // drawn once, over its neighbours, after the loop (QueuePanel.qml gives it z: 2)
            } else if hovering {
                ui.painter().rect_filled(row, RADIUS, theme.panel2);
            }
            // the grip: the row's 34px left strip, drag to move (QueuePanel.qml: grip MouseArea, preventStealing)
            let grip = ui.interact(Rect::from_min_size(pos2(row.left(), row.top()), vec2(34.0, ROW_H)), egui::Id::new(("queue-grip", path.as_str())), Sense::click_and_drag());
            if grip.drag_started() {
                qp.drag_from = idx as i32;
                qp.drag_to = idx as i32;
                qp.drag_dy = 0.0;
            }
            if grip.dragged() && qp.drag_from == idx as i32 {
                qp.drag_dy += grip.drag_delta().y;
                let steps = (qp.drag_dy / ROW_H).round() as i32;
                qp.drag_to = (qp.drag_from + steps).clamp(0, items.len() as i32 - 1);
            }
            if grip.drag_stopped() {
                // the release that ends a drag also arrives as a click on the row under it: swallow that click
                qp.swallow_click = true;
                let (from, to) = (qp.drag_from, qp.drag_to);
                qp.drag_from = -1;
                qp.drag_to = -1;
                qp.drag_dy = 0.0;
                if from >= 0 && to >= 0 && from != to {
                    out.moved = Some((from as usize, to as usize));
                }
            }
            // the row's cells: the 34px grip (the icon centred in it), the name, and the time 12 in from the right
            // (QueuePanel.qml: the grip MouseArea is 34 wide, the name has rightMargin: 10 against the time)
            // the row's × (QueuePanel.qml: del, 26x26, 6 in from the right, only on hover and never on the playing row)
            let del_rect = Rect::from_center_size(
                pos2(if rtl { row.left() + 6.0 + 13.0 } else { row.right() - 6.0 - 13.0 }, row.center().y),
                vec2(26.0, 26.0),
            );
            let show_del = !on && hovering;
            let time = if *secs > 0.0 { crate::ui::playback::Playback::fmt(*secs) } else { String::new() };
            let time_w = crate::ui::layout::measure(ui, &time, 12.0);
            // yPlayerRTL: the row mirrors - the grip on the right, the name right-aligned after it, the time at the
            // left edge and the × 6 in from the left
            let (grip_cell, name_cell, time_cell) = if rtl {
                let mut lead = crate::ui::layout::Row::right(row.right(), 0.0);
                let grip = lead.take_right(34.0, ROW_H, row.center().y);
                let mut trail = crate::ui::layout::Row::left(row.left() + 12.0, 10.0);
                let time = trail.take(time_w, 12.0, row.center().y);
                let name = trail.rest(grip.left() - 10.0, row.center().y, row.height());
                (grip, name, time)
            } else {
                let mut row_right = crate::ui::layout::Row::right(row.right() - 12.0, 10.0);
                let time = row_right.take_right(time_w, 12.0, row.center().y);
                let mut row_left = crate::ui::layout::Row::left(row.left(), 0.0);
                let grip = row_left.take(34.0, ROW_H, row.center().y);
                let name = row_left.rest(time.left() - 10.0, row.center().y, row.height());
                (grip, name, time)
            };
            if !moving {
                if let Some(tex) = cache.icon(ui.ctx(), if on { "play" } else { "grip" }, if on { theme.accent } else { theme.muted }, 16.0) {
                    crate::icon::draw(ui.painter(), tex, Rect::from_center_size(grip_cell.center(), vec2(16.0, 16.0)));
                }
                t::t_elided(ui.painter(), name_cell, if rtl { Align2::RIGHT_CENTER } else { Align2::LEFT_CENTER }, name, 13.0, if on { theme.accent } else { theme.text2 });
                // the time's text ends at the cell's trailing edge (QueuePanel.qml: rightMargin: 12), not at its centre
                // the time is drawn only while the × is not there (QueuePanel.qml: opacity: del.visible ? 0 : 1)
                if !show_del {
                    if rtl {
                        t::t(ui.painter(), pos2(time_cell.left(), time_cell.center().y), Align2::LEFT_CENTER, &time, 12.0, theme.muted);
                    } else {
                        t::t(ui.painter(), pos2(time_cell.right(), time_cell.center().y), Align2::RIGHT_CENTER, &time, 12.0, theme.muted);
                    }
                }
            }
            let row_resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
            let mut removed = false;
            // the moved row draws nothing at its own slot, not even its ×: QueuePanel.qml hides del while
            // list.dragFrom >= 0, and the row itself is drawn only in the overlay below
            if show_del && !moving {
                // the × is its own interaction with its own id, on top of the row's, and its click removes the
                // entry without playing it
                let del = ui.interact(del_rect, egui::Id::new(("queue-del", path.as_str())), Sense::click());
                if let Some(tex) = cache.icon(ui.ctx(), "x", theme.muted, 14.0) {
                    crate::icon::draw(ui.painter(), tex, Rect::from_center_size(del_rect.center(), vec2(14.0, 14.0)));
                }
                // QueuePanel.qml:122 `tip: qsTr("Remove from queue")`
                if del.hovered() {
                    crate::controls::tip::show(ui, theme, del_rect, crate::i18n::tr("Remove from queue"));
                } else {
                    crate::controls::tip::clear(ui, del_rect);
                }
                let del = del.on_hover_cursor(egui::CursorIcon::PointingHand);
                if del.clicked() {
                    out.remove = Some(path.clone());
                    removed = true;
                }
            }
            if !removed && row_resp.clicked() && !qp.swallow_click {
                out.play = Some(path.clone());
            }
            // the row's own menu, at the pointer (QueuePanel.qml: acceptedButtons Left | Right)
            if row_resp.secondary_clicked() {
                out.entry_menu = Some((path.clone(), ui.ctx().pointer_latest_pos().unwrap_or(row.left_top())));
            }
        }
        y += ROW_H;
    }
    // where the moved row would land: a 2px accent line 6px in from each side, below the row when moving down
    // and above it when moving up (QueuePanel.qml: the delegate's own Rectangle, y = dragTo > dragFrom ? h-1 : -1)
    if qp.drag_from >= 0 && qp.drag_to >= 0 && qp.drag_to != qp.drag_from {
        let y = list.top() - qp.scroll + qp.drag_to as f32 * ROW_H + if qp.drag_to > qp.drag_from { ROW_H - 1.0 } else { -1.0 };
        ui.painter().rect_filled(Rect::from_min_size(pos2(list.left() + 6.0, y), vec2(list.width() - 12.0, 2.0)), 1.0, theme.accent);
    }
    // QueuePanel.qml gives the moved row z: 2, so it is drawn over its neighbours: the fill and the row's own
    // content are painted again here, translated by the grip's dy, after every other row
    if qp.drag_from >= 0 && (qp.drag_from as usize) < items.len() {
        let idx = qp.drag_from as usize;
        let (name, path, secs) = &items[idx];
        let on = current == Some(path.as_str());
        let row = Rect::from_min_size(pos2(list.left(), list.top() - qp.scroll + idx as f32 * ROW_H + qp.drag_dy), vec2(list.width(), ROW_H));
        ui.painter().rect_filled(row, RADIUS, theme.panel3);
        let time = if *secs > 0.0 { crate::ui::playback::Playback::fmt(*secs) } else { String::new() };
        let time_w = crate::ui::layout::measure(ui, &time, 12.0);
        let (grip_cell, name_cell, time_cell) = if rtl {
            let mut lead = crate::ui::layout::Row::right(row.right(), 0.0);
            let grip = lead.take_right(34.0, ROW_H, row.center().y);
            let mut trail = crate::ui::layout::Row::left(row.left() + 12.0, 10.0);
            let time = trail.take(time_w, 12.0, row.center().y);
            let name = trail.rest(grip.left() - 10.0, row.center().y, row.height());
            (grip, name, time)
        } else {
            let mut row_right = crate::ui::layout::Row::right(row.right() - 12.0, 10.0);
            let time = row_right.take_right(time_w, 12.0, row.center().y);
            let mut row_left = crate::ui::layout::Row::left(row.left(), 0.0);
            let grip = row_left.take(34.0, ROW_H, row.center().y);
            let name = row_left.rest(time.left() - 10.0, row.center().y, row.height());
            (grip, name, time)
        };
        // QueuePanel.qml: the grip's icon is Theme.text while the row is moving
        if let Some(tex) = cache.icon(ui.ctx(), if on { "play" } else { "grip" }, if on { theme.accent } else { theme.text }, 16.0) {
            crate::icon::draw(ui.painter(), tex, Rect::from_center_size(grip_cell.center(), vec2(16.0, 16.0)));
        }
        t::t_elided(ui.painter(), name_cell, if rtl { Align2::RIGHT_CENTER } else { Align2::LEFT_CENTER }, name, 13.0, if on { theme.accent } else { theme.text2 });
        if rtl {
            t::t(ui.painter(), pos2(time_cell.left(), time_cell.center().y), Align2::LEFT_CENTER, &time, 12.0, theme.muted);
        } else {
            t::t(ui.painter(), pos2(time_cell.right(), time_cell.center().y), Align2::RIGHT_CENTER, &time, 12.0, theme.muted);
        }
    }

/// QueuePanel.qml span(): "1h 20m" or "20m"
fn span(seconds: f64) -> String {
    let m = (seconds / 60.0).round() as i64;
    let (h, m) = (m / 60, m % 60);
    if h > 0 { format!("{h}h {m}m") } else { format!("{m}m") }
}

    ui.set_clip_rect(old_clip);
    qp.swallow_click = false;
    // QueuePanel.qml's ListView carries the same ScrollBar.qml
    crate::ui::scrollbar::draw(ui, theme, list, list.height(), total_h, qp.scroll);
    out
}
