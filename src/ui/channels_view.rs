// ChannelsView.qml: the TV channels of a channel list (.m3u), over the whole body: the library's toolbar with its
// back and forward, the channel count, and the channels themselves as tiles, each with its name and its group.
// Groups, favourites, search and the list picker are the next pass.
use egui::{pos2, vec2, Align2, Rect, Sense, Ui};

use crate::channels::Channels;
use crate::controls::icon_button::{self, IconButton};
use crate::controls::t;
use crate::icon::IconCache;
use crate::theme::Theme;

pub const TOOLBAR_H: f32 = 56.0;

/// What the page keeps between frames: the list picker open, and the search field's text and focus
#[derive(Default)]
pub struct ChannelsUi {
    pub list_open: bool,
    pub search: String,
    pub search_focused: bool,
    /// ChannelsView.qml:171 onPressAndHold: which card is held, since when, and whether its menu has opened.
    /// Qt's interval is QStyleHints::mousePressAndHoldInterval, 800 ms.
    pub hold: Option<(usize, f64, bool)>,
}

#[derive(Default)]
pub struct Outcome {
    pub play: Option<String>,
    pub add_list: bool,
    /// ChannelsView.qml:204 "Open Extensions": ctl.openSettings("extensions"), the same page the list menu opens
    pub open_extensions: bool,
    /// ChannelsView.qml:186 "Try again" under the error of a list that holds nothing
    pub try_again: bool,
    pub back: bool,
    pub forward: bool,
    /// ChannelsView.qml: a group in the left column, "" for all of them
    pub group: Option<String>,
    /// the star on a tile
    pub favourite: Option<String>,
    /// the list chosen in the picker above the groups
    pub list: Option<String>,
    /// the picker's own box, and what its popup offers: Select.qml draws that popup as a Popup over the whole
    /// window, so main_window draws it after everything else rather than here
    pub pick: Option<Rect>,
    pub choices: Vec<(String, String)>,
    /// the more button of the toolbar, whose menu main_window draws over everything
    pub more: Option<Rect>,
    /// ChannelsView.qml channelMenu(): the channel right-clicked and where the pointer was
    pub channel_menu: Option<(String, egui::Pos2)>,
}

/// ChannelsView.qml:170-172: the initials of a channel with no logo — "(HD)" and "[x]" out, two words, first
/// letters, upper case
fn initials(name: &str) -> String {
    let mut clean = String::new();
    let mut depth = 0i32;
    for c in name.chars() {
        match c {
            '(' | '[' => depth += 1,
            ')' | ']' => depth -= 1,
            _ if depth <= 0 => clean.push(c),
            _ => {}
        }
    }
    let words: Vec<&str> = clean.split(|c: char| !c.is_alphanumeric() && c != ' ').flat_map(|w| w.split_whitespace()).filter(|w| !w.is_empty()).collect();
    words.iter().take(2).filter_map(|w| w.chars().next()).map(|c| c.to_uppercase().to_string()).collect()
}

pub fn show(
    ui: &Ui,
    cache: &mut IconCache,
    theme: &Theme,
    rect: Rect,
    ch: &Channels,
    playing: Option<&str>,
    can_back: bool,
    can_forward: bool,
    // ChannelsView.qml: `Settings.values.tvLogos !== false`
    logos: bool,
    scroll: &mut f32,
    st: &mut ChannelsUi,
    // ControlsPage.qml Scroll speed (Settings::scroll_factor)
    scroll_factor: f32,
) -> Outcome {
    let mut out = Outcome::default();
    ui.painter().rect_filled(rect, 0.0, theme.panel);

    // the toolbar, like the library's (ChannelsView.qml:53-88)
    let bar = Rect::from_min_size(pos2(rect.left() + 12.0, rect.top()), vec2(rect.width() - 24.0, TOOLBAR_H));
    let cy = bar.center().y;
    // yPlayerRTL: the two buttons start at the bar's right edge and run leftwards, as the library's toolbar does -
    // Back first at the far right, then Forward - and the title reads to their left
    let trtl = crate::i18n::rtl();
    let mut x = if trtl { bar.right() - 18.0 } else { bar.left() + 18.0 };
    for (name, tip, can, is_back) in [("navBack", "Back", can_back, true), ("navFwd", "Forward", can_forward, false)] {
        if !is_back && bar.width() < 520.0 {
            continue;
        }
        let r = if trtl {
            Rect::from_center_size(pos2(x - 15.0, cy), vec2(30.0, 30.0))
        } else {
            Rect::from_center_size(pos2(x + 15.0, cy), vec2(30.0, 30.0))
        };
        if icon_button::show(ui, cache, theme, r, &IconButton::new(name).tip(tip)) {
            if is_back {
                out.back = true;
            } else {
                out.forward = true;
            }
        }
        let _ = can;
        if trtl {
            x -= 36.0;
        } else {
            x += 36.0;
        }
    }
    // yPlayerRTL: the title reads from the right, after the nav buttons on that side
    if crate::i18n::rtl() {
        t::t(ui.painter(), pos2(x - 6.0, cy), Align2::RIGHT_CENTER, crate::i18n::tr("TV channels"), 14.0, theme.text);
    } else {
        t::t(ui.painter(), pos2(x + 6.0, cy), Align2::LEFT_CENTER, crate::i18n::tr("TV channels"), 14.0, theme.text);
    }

    // right: the count, the search field, "Add a channel list" and "More" (ChannelsView.qml:65-88)
    let mut right = bar.right() - 18.0;
    // the more button is the last of them, rightmost; it is not drawn at all when there is nothing to show
    if !(ch.lists.is_empty() && ch.favourites.is_empty()) {
        let more = Rect::from_center_size(pos2(right - 15.0, cy), vec2(30.0, 30.0));
        if icon_button::show(ui, cache, theme, more, &IconButton::new("moreBtn").tip("More")) {
            out.more = Some(more);
        }
        right -= 36.0;
    }
    let plus = Rect::from_center_size(pos2(right - 15.0, cy), vec2(30.0, 30.0));
    if icon_button::show(ui, cache, theme, plus, &IconButton::new("plus").tip("Add a channel list")) {
        out.add_list = true;
    }
    right -= 36.0;
    if !ch.lists.is_empty() {
        // the search field (ChannelsView.qml:70-74): 230 wide, 30 tall, panel2, the magnifier at 9px
        let field = Rect::from_min_size(pos2(right - 236.0, cy - 15.0), vec2(230.0, 30.0));
        ui.painter().rect_filled(field, 4.0, theme.panel2);
        let frtl = crate::i18n::rtl();
        if let Some(tex) = cache.icon(ui.ctx(), "search", theme.muted, 14.0) {
            let ix = if frtl { field.right() - 9.0 - 14.0 } else { field.left() + 9.0 };
            crate::icon::draw(ui.painter(), tex, Rect::from_min_size(pos2(ix, cy - 7.0), vec2(14.0, 14.0)));
        }
        let label = if st.search.is_empty() { "Search".to_string() } else { st.search.clone() };
        let colour = if st.search.is_empty() { theme.dim } else { theme.text };
        let (la, lb) = if frtl {
            (pos2(field.left() + 8.0, field.top()), pos2(field.right() - 30.0, field.bottom()))
        } else {
            (pos2(field.left() + 30.0, field.top()), pos2(field.right() - 8.0, field.bottom()))
        };
        t::t_elided(ui.painter(), Rect::from_min_max(la, lb), if frtl { Align2::RIGHT_CENTER } else { Align2::LEFT_CENTER }, &label, 13.0, colour);
        let resp = ui.interact(field, egui::Id::new("channels-search"), Sense::click());
        if resp.clicked() {
            st.search_focused = true;
        } else if ui.ctx().input(|i| i.pointer.any_click()) && !resp.hovered() {
            st.search_focused = false;
        }
        if st.search_focused {
            ui.ctx().input(|i| {
                for event in &i.events {
                    match event {
                        egui::Event::Text(txt) => st.search.push_str(txt),
                        egui::Event::Key { key: egui::Key::Backspace, pressed: true, .. } => {
                            st.search.pop();
                        }
                        egui::Event::Key { key: egui::Key::Escape, pressed: true, .. } => st.search_focused = false,
                        _ => {}
                    }
                }
            });
        }
        right -= 236.0 + 6.0;
    }
    if !ch.lists.is_empty() {
        let n = ch.total();
        let text = if n == 1 { "1 channel".to_string() } else { format!("{n} channels") };
        let w = crate::ui::layout::measure(ui, &text, 12.0);
        t::t(ui.painter(), pos2(right - w, cy), Align2::LEFT_CENTER, &text, 12.0, theme.muted);
    }
    ui.painter().rect_filled(Rect::from_min_size(pos2(bar.left(), bar.bottom() - 1.0), vec2(bar.width(), 1.0)), 0.0, theme.line);

    let body = Rect::from_min_max(pos2(rect.left(), bar.bottom()), rect.max);

    if ch.lists.is_empty() {
        // ChannelsView.qml:191-205: a Column, spacing 14, `width: Math.min(460, parent.width - 40)`, centred with
        // verticalCenterOffset 20; then a Grid of the two buttons, spacing 8, `columns: root.ctl.phone ? 1 : 2` -
        // the reference's desktop build has no phone layout, so the two sit side by side.
        let w = 460.0_f32.min(body.width() - 40.0);
        // every string here goes through the shaper: this screen drew its heading, its paragraph and its primary
        // button straight into the painter, so an Arabic sentence came out with its letters joined and its order
        // reversed - the one label that read correctly was the secondary button, which went through t::t (her report,
        // 24 December 2026)
        let title_text = crate::shape::shape(crate::i18n::tr("Watch TV channels"));
        let title = ui.painter().layout_no_wrap(title_text.to_string(), t::font(18.0), theme.text);
        let line = crate::i18n::tr("Add the channel list (.m3u) of your provider, or get a list of free public channels under Extensions.");
        // the shared paragraph path: it resolves direction, shapes each line, wraps it and lays it against the edge the
        // text reads from - so in Arabic both lines end flush at the right and the rag is on the left, which a galley
        // drawn at a position could not do (her report, 24 December 2026)
        let galley_h = crate::ui::settings_window::wrapped_h(ui, line, 13.0, w);
        // Button.qml: implicitWidth is the label plus 32 (16 a side), implicitHeight 32
        let label_w = |ui: &Ui, text: &str| ui.painter().layout_no_wrap(crate::shape::shape(text).to_string(), t::font(13.0), theme.text).size().x;
        let add_w = label_w(ui, crate::i18n::tr("Add a channel list")) + 32.0;
        let ext_w = label_w(ui, crate::i18n::tr("Open Extensions")) + 32.0;
        let grid_w = add_w + 8.0 + ext_w;
        let stack = 64.0 + 14.0 + title.size().y + 14.0 + galley_h + 14.0 + 32.0;
        let mut y = body.center().y + 20.0 - stack / 2.0;
        if let Some(tex) = cache.icon(ui.ctx(), "view_tv", theme.accent, 64.0) {
            crate::icon::draw(ui.painter(), tex, Rect::from_min_size(pos2(body.center().x - 32.0, y), vec2(64.0, 64.0)));
        }
        y += 64.0 + 14.0;
        ui.painter().text(pos2((body.center().x - title.size().x / 2.0).round(), y.round()), Align2::LEFT_TOP, title_text.to_string(), t::font(18.0), theme.text);
        y += title.size().y + 14.0;
        y += galley_h + 14.0;
        crate::ui::settings_window::wrapped(ui, pos2(body.center().x - w / 2.0, y - galley_h - 14.0), line, 13.0, w, theme.muted);
        // the two buttons are a row that reads in the interface's direction: the first - Add a channel list, the
        // primary - at the row's leading edge, which in Arabic is its right end
        let band = Rect::from_min_size(pos2(body.center().x - grid_w / 2.0, y), vec2(grid_w, 32.0));
        let rects = crate::ui::layout::row(band, &[add_w, ext_w], 8.0, 32.0, crate::ui::layout::RowAt::Center);
        // Button.qml, kind "primary" - through the shared control, which is where DemiBold and the 13px live
        let add = rects[0];
        if crate::controls::button::button_at(ui, theme, add, "Add a channel list", true, true) {
            out.add_list = true;
        }
        // and kind "" - the same control, panel2 under a 1px Theme.line
        let ext = rects[1];
        if crate::controls::button::button_at(ui, theme, ext, "Open Extensions", false, true) {
            out.open_extensions = true;
        }
        return out;
    }

    let view = ch.view();
    // the tiles (ChannelsView.qml:124-172): 172px at least, 16:9 with the name and the group under it
    // ChannelsView.qml:95-121: the lists and the groups, 210px, 30 in from the left
    let left = Rect::from_min_size(pos2(body.left() + 30.0, body.top() + 14.0), vec2(210.0, body.height() - 20.0));
    // the list picker (ChannelsView.qml:97-98, Select.qml): a box the width of the column, 32 tall, `Theme.track`
    // with a 1px line that turns accent while its list is open, the current name, and a chevron turned down
    let pick = Rect::from_min_size(left.min, vec2(left.width(), 32.0));
    let current = if ch.list == "fav" {
        "Favorites".to_string()
    } else {
        ch.lists().iter().find(|(id, _)| *id == ch.list).map(|(_, n)| n.clone()).unwrap_or_else(|| "Channels".to_string())
    };
    ui.painter().rect_filled(pick, crate::theme::RADIUS, theme.track);
    ui.painter().rect_stroke(
        pick,
        crate::theme::RADIUS,
        egui::Stroke::new(1.0_f32, if st.list_open { theme.accent } else { theme.line }),
        egui::StrokeKind::Inside,
    );
    t::t_elided(ui.painter(), Rect::from_min_max(pos2(pick.left() + 10.0, pick.top()), pos2(pick.right() - 27.0, pick.bottom())), Align2::LEFT_CENTER, &current, 13.0, theme.text);
    // Select.qml's arrow: 12x12, rightMargin 9, `rotation: 90` — the chevron of Icons.js points right
    if let Some(tex) = cache.icon(ui.ctx(), "chevron", theme.muted, 12.0) {
        draw_turned(ui.painter(), tex, Rect::from_min_size(pos2(pick.right() - 21.0, pick.center().y - 6.0), vec2(12.0, 12.0)));
    }
    let pick_resp = ui.interact(pick, egui::Id::new("channels-list-pick"), Sense::click());
    if pick_resp.clicked() {
        st.list_open = !st.list_open;
    }
    // Select.qml `options`: the favourites first when there are any, then every list
    let mut choices: Vec<(String, String)> = Vec::new();
    if !ch.favourites.is_empty() {
        choices.push(("fav".to_string(), "Favorites".to_string()));
    }
    choices.extend(ch.lists());
    out.pick = Some(pick);
    out.choices = choices;

    let mut groups: Vec<(String, usize)> = vec![(String::new(), ch.total())];
    groups.extend(ch.groups());
    let mut y = pick.bottom() + 8.0;
    for (name, count) in &groups {
        let row = Rect::from_min_size(pos2(left.left(), y), vec2(left.width() - 10.0, 32.0));
        if row.bottom() > left.bottom() {
            break;
        }
        let on = ch.group == *name;
        let resp = ui.interact(row, egui::Id::new(("group", name.as_str())), Sense::click());
        if on {
            ui.painter().rect_filled(row, crate::theme::RADIUS, theme.accent_soft);
        } else if resp.hovered() {
            ui.painter().rect_filled(row, crate::theme::RADIUS, theme.panel2);
        }
        let label = if name.is_empty() { crate::i18n::tr("All channels").to_string() } else { name.clone() };
        // yPlayerRTL: the group's name takes the leading side (the right) and its count the trailing one
        if crate::i18n::rtl() {
            t::t(ui.painter(), pos2(row.right() - 10.0, row.center().y), Align2::RIGHT_CENTER, &label, 13.0, if on { theme.text } else { theme.text2 });
            t::t(ui.painter(), pos2(row.left() + 10.0, row.center().y), Align2::LEFT_CENTER, &count.to_string(), 11.0, theme.muted);
        } else {
            t::t(ui.painter(), pos2(row.left() + 10.0, row.center().y), Align2::LEFT_CENTER, &label, 13.0, if on { theme.text } else { theme.text2 });
            t::t(ui.painter(), pos2(row.right() - 10.0, row.center().y), Align2::RIGHT_CENTER, &count.to_string(), 11.0, theme.muted);
        }
        let hit = resp.clicked();
        let _ = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
        if hit {
            out.group = Some(name.clone());
        }
        y += 32.0 + 2.0;
    }

    let grid = Rect::from_min_max(pos2(left.right() + 14.0, body.top()), pos2(body.right() - 22.0, body.bottom() - 16.0));
    if view.is_empty() {
        // ChannelsView.qml:183-190: the line over the reason, then "Try again" for a list that holds nothing.
        // The reference's order: loading, the list's own error, the favourites' own sentence, then "No channels".
        let info = ch.current().cloned();
        let total = ch.total();
        let text = match info.as_ref() {
            Some(l) if total == 0 && !l.error.is_empty() => l.error.clone(),
            _ if ch.list == "fav" && total == 0 => "No favorites yet. Click the star on a channel.".to_string(),
            _ => crate::i18n::tr("No channels found").to_string(),
        };
        let w = 420.0_f32.min(grid.width() - 32.0);
        let galley = ui.painter().layout(text.clone(), t::font(13.0), theme.muted, w);
        let mut y = grid.center().y - 16.0;
        let at = pos2(grid.center().x - galley.size().x / 2.0, y);
        ui.painter().galley(at, galley.clone(), theme.muted);
        // a mark of an Arabic line lands on its own letter (t::galley_marks)
        t::galley_marks(ui.painter(), at, &galley, &text, 13.0, theme.muted);
        y += galley.size().y + 12.0;
        if total == 0 && info.is_some() {
            // Button.qml, the default kind: 32 tall, its label plus 32 wide, panel2 under a 1px Theme.line
            let label = ui.painter().layout_no_wrap(crate::shape::shape(crate::i18n::tr("Try again")).into_owned(), t::font(13.0), theme.text);
            let btn = Rect::from_min_size(pos2(grid.center().x - (label.size().x + 32.0) / 2.0, y), vec2(label.size().x + 32.0, 32.0));
            if crate::controls::button::button_at(ui, theme, btn, "Try again", false, true) {
                out.try_again = true;
            }
        }
        return out;
    }

    let cols = ((grid.width() / 172.0).floor() as usize).max(2);
    let cw = (grid.width() / cols as f32).floor();
    let th = ((cw - 16.0) * 9.0 / 16.0).round();
    let cell_h = th + 50.0;
    let top = grid.top() + 14.0;
    let rows = (view.len() + cols - 1) / cols;
    let content = rows as f32 * cell_h + 14.0;
    let max_scroll = (content - grid.height()).max(0.0);
    if grid.contains(ui.ctx().pointer_latest_pos().unwrap_or(pos2(-1.0, -1.0))) {
        let delta = ui.ctx().input(|i| i.raw_scroll_delta.y) * scroll_factor;
        if delta.abs() > 0.5 {
            *scroll -= delta;
        }
    }
    *scroll = scroll.clamp(0.0, max_scroll);
    // ChannelsView.qml:137 `C.ScrollBar.vertical: ScrollBar {}` on the grid
    crate::ui::scrollbar::draw(ui, theme, grid, grid.height(), content, *scroll);
    let shift = -*scroll;
    let p = ui.painter().with_clip_rect(grid);
    for (i, c) in view.iter().enumerate() {
        let col = (i % cols) as f32;
        let row = (i / cols) as f32;
        let cell = Rect::from_min_size(pos2(grid.left() + col * cw, top + row * cell_h + shift), vec2(cw, cell_h));
        if cell.top() > grid.bottom() {
            break;
        }
        if cell.bottom() < grid.top() {
            continue;
        }
        let tile = Rect::from_min_size(pos2(cell.left() + 8.0, cell.top()), vec2(cell.width() - 16.0, th));
        let on = playing == Some(c.url.as_str());
        let resp = ui.interact(cell, egui::Id::new(("channel", i)), Sense::click());
        let hovered = resp.hovered();
        // ChannelsView.qml:154-165: the tile is a middle grey under a logo that is ready, panel2 otherwise
        let pic = if logos && !c.logo.is_empty() { crate::logos::get(ui.ctx(), &c.logo) } else { None };
        p.rect_filled(tile, 8.0, if pic.is_some() { crate::logos::TILE_WITH_LOGO } else { theme.panel2 });
        if on || hovered {
            p.rect_stroke(tile, 8.0, egui::Stroke::new(2.0_f32, if on { theme.accent } else { theme.panel3 }), egui::StrokeKind::Inside);
        }
        if let Some(tex) = pic {
            // Image: fill the tile with 14 margins, PreserveAspectFit
            let inner = tile.shrink(14.0);
            let [tw, th] = tex.size();
            let scale = (inner.width() / tw as f32).min(inner.height() / th as f32);
            let size = vec2(tw as f32 * scale, th as f32 * scale);
            let at = Rect::from_center_size(inner.center(), size);
            p.image(tex.id(), at, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), egui::Color32::WHITE);
        } else {
            let mark = initials(&c.name);
            if !mark.is_empty() {
                t::t(&p, tile.center(), Align2::CENTER_CENTER, &mark, 22.0, theme.dim);
            }
        }
        // yPlayerRTL: the tile's name and group read from the right
        if crate::i18n::rtl() {
            t::t(&p, pos2(cell.right() - 10.0, tile.bottom() + 9.0), Align2::RIGHT_CENTER, &c.name, 13.0, if on { theme.accent } else { theme.text });
            if !c.group.is_empty() {
                t::t(&p, pos2(cell.right() - 10.0, tile.bottom() + 27.0), Align2::RIGHT_CENTER, &c.group, 11.0, theme.muted);
            }
        } else {
            t::t(&p, pos2(cell.left() + 10.0, tile.bottom() + 9.0), Align2::LEFT_CENTER, &c.name, 13.0, if on { theme.accent } else { theme.text });
            if !c.group.is_empty() {
                t::t(&p, pos2(cell.left() + 10.0, tile.bottom() + 27.0), Align2::LEFT_CENTER, &c.group, 11.0, theme.muted);
            }
        }
        // ChannelsView.qml:157-167: the star, on a favourite or under the pointer
        let fav = ch.is_favourite(&c.url);
        if fav || hovered {
            let star = Rect::from_center_size(pos2(tile.right() - 20.0, tile.top() + 20.0), vec2(28.0, 28.0));
            p.circle_filled(star.center(), 14.0, egui::Color32::from_rgba_unmultiplied(0, 0, 0, 0x99));
            if let Some(tex) = cache.icon(ui.ctx(), "star", if fav { theme.accent } else { egui::Color32::WHITE }, 15.0) {
                crate::icon::draw(&p, tex, Rect::from_center_size(star.center(), vec2(15.0, 15.0)));
            }
            if ui.interact(star, egui::Id::new(("fav", i)), Sense::click()).clicked() {
                out.favourite = Some(c.url.clone());
                return out;
            }
        }
        // ChannelsView.qml:171 onPressAndHold: holding the card opens the same menu where the pointer is. Qt fires
        // it 800 ms after the press and does not also report that press as a click, so the card is not played when
        // the finger comes up. The press is followed through the raw pointer state, and a frame is asked for while
        // it lasts: an egui frame otherwise only comes with input.
        let (down, pressed, at_ptr, now) = ui.input(|i| (i.pointer.primary_down(), i.pointer.primary_pressed(), i.pointer.interact_pos(), i.time));
        let inside = at_ptr.map(|p| cell.contains(p)).unwrap_or(false);
        if pressed && inside && !c.url.is_empty() {
            st.hold = Some((i, now, false));
        }
        if down {
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(60));
        }
        if let Some((i_h, t0, fired)) = st.hold {
            if i_h == i && !fired && now - t0 >= 0.8 {
                if let Some(at) = at_ptr.or_else(|| ui.ctx().pointer_latest_pos()) {
                    if !c.url.is_empty() {
                        crate::log::line(&format!("channels: held {:.2}s on {}", now - t0, c.url));
                        st.hold = Some((i, t0, true));
                        out.channel_menu = Some((c.url.clone(), at));
                        return out;
                    }
                }
            }
        }
        let held = matches!(st.hold, Some((i_h, _, true)) if i_h == i);
        if !down && matches!(st.hold, Some((i_h, _, _)) if i_h == i) {
            st.hold = None;
        }
        // ChannelsView.qml:157: `acceptedButtons: Qt.LeftButton | Qt.RightButton` — a right click opens the
        // channel's menu where the pointer is, a left click plays it. A channel with no address has no menu
        // (`channelMenu` returns at once when `!it.src`).
        if resp.secondary_clicked() {
            if let Some(at) = resp.interact_pointer_pos() {
                if !c.url.is_empty() {
                    out.channel_menu = Some((c.url.clone(), at));
                }
            }
        }
        let clicked = resp.clicked() && !held;
        let _ = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
        if clicked {
            out.play = Some(c.url.clone());
        }
    }
    out
}

/// Icon.qml's `rotation: 90`: the texture drawn turned a quarter clockwise (the chevron of Icons.js points right,
/// the picker's arrow points down). A mesh with its uv corners swapped, so the stroke keeps its own shape.
pub fn draw_turned(painter: &egui::Painter, tex: egui::TextureId, rect: Rect) {
    let mut mesh = egui::Mesh::with_texture(tex);
    let uv = |u: f32, v: f32| egui::pos2(u, v);
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    mesh.vertices.push(egui::epaint::Vertex { pos: rect.left_top(), uv: uv(0.0, 1.0), color: egui::Color32::WHITE });
    mesh.vertices.push(egui::epaint::Vertex { pos: rect.right_top(), uv: uv(0.0, 0.0), color: egui::Color32::WHITE });
    mesh.vertices.push(egui::epaint::Vertex { pos: rect.right_bottom(), uv: uv(1.0, 0.0), color: egui::Color32::WHITE });
    mesh.vertices.push(egui::epaint::Vertex { pos: rect.left_bottom(), uv: uv(1.0, 1.0), color: egui::Color32::WHITE });
    painter.add(egui::Shape::mesh(mesh));
}
