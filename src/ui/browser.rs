// Browser.qml - the toolbar (back/forward, breadcrumb, count, sort, rescan, grid/list, search), the grid or the
// list of the current view, and the empty-library screen.
use egui::{pos2, vec2, Align2, Rect, Sense, Ui};

use crate::controls::icon_button::{self, IconButton};
use crate::controls::t;
use crate::icon::IconCache;
use crate::library::{Item, Kind};
use crate::theme::{Theme, RADIUS};
use crate::ui::card;

pub const TOOLBAR_H: f32 = 56.0; // Browser.qml: toolbar height 56

pub struct BrowserState {
    pub query: String,
    pub list: bool,
    pub sorted_desc: bool,
    /// the column the list header is sorting on (Lib.js sortBy): "name", "album" or "duration"
    pub sort_key: &'static str,
    /// #49 Browser.qml:171-173: the selection bar's 150 ms fade and slide up 20px, and the content it keeps while it
    /// fades out (the selection is already empty by then)
    pub sel_anim: f32,
    pub sel_keep: Vec<(String, &'static str, bool)>,
    pub sel_keep_count: usize,
    /// #49 Card.qml:121-155's drag: the source being dragged and where the pointer is, and the card the pointer is
    /// over with whether the drop lands after it (dropMark)
    pub drag: Option<(String, egui::Pos2)>,
    pub drop_mark: Option<(String, bool)>,
    /// the search field has the keyboard (the reference's TextField.activeFocus): keys then go to it, not to the player
    pub query_focused: bool,
    /// TextField.qml's caret and selection in the search field (text_model.rs)
    pub sel: crate::ui::text_model::Sel,
    /// the field's right-click menu: where it was opened, and its open submenu (EditMenu.qml)
    pub edit_menu: Option<(egui::Pos2, Option<usize>)>,
    /// how far the list is scrolled (the reference's ListView); the header stays put above it
    pub scroll: f32,
    /// Browser.qml:57 root.phoneSearch: the field is out, in the breadcrumb's place, because the search icon
    /// was tapped (only at a width where the field itself does not fit)
    pub search_open: bool,
}

/// One card of the grid: a library item, a playlist, or one of the page's actions.
pub enum Entry<'a> {
    Item(&'a Item),
    Playlist { name: String, count: usize, all: bool },
    Action { id: &'static str, label: &'static str },
}

pub struct Outcome {
    pub clicked: Option<std::path::PathBuf>,
    /// a playlist card was clicked: usize::MAX is the built-in "All media", otherwise its index
    pub playlist: Option<usize>,
    /// Main.qml:236 entryMenu(playlist): the card's right button, with the playlist (usize::MAX is "All media")
    pub playlist_menu: Option<(usize, egui::Pos2)>,
    /// Card.qml: a right click on a media card calls ctl.entryMenu({ kind: "item", it }, x, y, true)
    pub entry_menu: Option<(std::path::PathBuf, egui::Pos2)>,
    /// #49 Main.qml:129-136 selectClick: a card clicked with Ctrl (toggle) or Shift (range from the anchor)
    pub sel_toggle: Option<(std::path::PathBuf, bool)>,
    /// Browser.qml:167-196: which of the selection bar's action buttons was clicked, and its two own buttons
    pub sel_action: Option<usize>,
    pub sel_all: bool,
    /// Browser.qml:41: an ancestor of the breadcrumb was clicked (its index in the chain)
    pub crumb_to: Option<usize>,
    /// Browser.qml:55: the shuffle button, "Shuffle play"
    pub shuffle: bool,
    pub sel_clear: bool,
    /// Card.qml:151-153 onDropped: moveItem(source, target, after) - the playlist reorder
    pub move_item: Option<(String, String, bool)>,
    /// the "Create playlist" card
    pub new_playlist: bool,
    /// the "Import playlist…" card
    pub import_playlist: bool,
    pub open_files: bool,
    pub add_folder: bool,
    pub network: bool,
    pub opened_folder: Option<std::path::PathBuf>,
    pub back: bool,
    pub forward: bool,
    pub rescan: bool,
    pub sort_by: Option<&'static str>,
    /// Browser.qml:71 `more`: the toolbar's More button, and where its menu goes (Main.qml:185-193)
    pub more_menu: Option<egui::Pos2>,
    /// Card.qml:121: the card the pointer rests on, and where it is - the facts label (Settings → "Show details when
    /// pointing at a file") is drawn over everything by the main window
    pub hover_card: Option<(std::path::PathBuf, Rect)>,
}

#[allow(clippy::too_many_arguments)]
pub fn show(
    ui: &Ui,
    cache: &mut IconCache,
    theme: &Theme,
    rect: Rect,
    // Browser.qml:29-49: the breadcrumb chain - (label, clickable), the last one where the person already is
    crumbs: &[(String, bool)],
    items: &[&Item],
    playing: Option<&std::path::Path>,
    durations: &std::collections::HashMap<std::path::PathBuf, i64>,
    // Library.positions: where each file was left, so a card can draw how far in it is (Card.qml:70-73)
    positions: &std::collections::HashMap<String, f64>,
    state: &mut BrowserState,
    can_back: bool,
    can_forward: bool,
    thumbs: &mut crate::ui::thumbs::Thumbs,
    view: &str,
    watched: &std::collections::HashSet<String>,
    dim_watched: bool,
    // #49: the selected sources, so a card can draw its ring and its check, and the bar's own buttons
    sel: &std::collections::HashSet<String>,
    sel_buttons: &[(String, &'static str, bool)],
    playlists: &[crate::library::Playlist],
    pl_open: bool,
    // ControlsPage.qml Scroll speed (Settings::scroll_factor)
    scroll_factor: f32,
) -> Outcome {
    let mut out = Outcome {
        entry_menu: None,
        sel_toggle: None,
        sel_action: None,
        sel_all: false,
        crumb_to: None,
        shuffle: false,
        sel_clear: false,
        move_item: None,
        clicked: None,
        playlist: None,
        playlist_menu: None,
        new_playlist: false,
        import_playlist: false,
        opened_folder: None,
        open_files: false,
        add_folder: false,
        network: false,
        back: false,
        forward: false,
        rescan: false,
        sort_by: None,
        more_menu: None,
        hover_card: None,
    };
    ui.painter().rect_filled(rect, 0.0, theme.panel);

    // #toolbar: 56px, 18px in from its own 12px margins
    let bar = Rect::from_min_size(pos2(rect.left() + 12.0, rect.top()), vec2(rect.width() - 24.0, TOOLBAR_H));
    let cy = bar.center().y;
    // Browser.qml:36,40: in its compact layout the toolbar loses its 18px inset and the Forward button.
    // The reference instead lets this row overflow in a narrow window (its `tr` is anchored right with no
    // width limit and `.path` is clipped behind it). Here every control gives way by width, in the
    // reference's own order, until the nav buttons and the breadcrumb's 40px minimum fit. Logged in
    // docs/differences.md.
    // Lib.js: home counts the library's items (:173), the playlists page with nothing open counts the playlists
    // (:180), every other page the list plus its folders (:186). Browser.qml:61 draws the label only above zero.
    let n = if view == "home" {
        items.len()
    } else if view == "playlists" && !pl_open && state.query.is_empty() {
        playlists.len()
    } else {
        items.len()
    };
    // Browser.qml's count label; the Arabic is drawn, so the width below is measured from it
    let count = crate::i18n::count_label(n);
    let count_w = if count.is_empty() { 0.0 } else { crate::ui::layout::measure(ui, &count, 12.0) + 12.0 };
    // Browser.qml:64: width: root.ctl.phone ? root.width - 140 : root.ctl.compact ? 120 : 230
    let mut search_slot = if bar.width() < 620.0 { 90.0 } else if bar.width() < 900.0 { 120.0 } else { 230.0 };
    let mut left_in = 18.0;
    let mut forward = true;
    let mut show_count = bar.width() > 720.0 && !count.is_empty();
    let mut show_view = true;
    let mut show_rescan = true;
    let mut show_sort = true;
    let mut show_search = true;
    // Main.qml:109 canShuffle: not the playlists page with nothing open and no search, and neither of the network
    // pages; Browser.qml:55 shows the button only when there is something on the page to shuffle
    let can_shuffle = !(view == "playlists" && !pl_open && state.query.is_empty()) && view != "network" && view != "tv";
    let mut show_shuffle = can_shuffle && !items.is_empty();
    // the two nav buttons (back always, forward until it has to go) plus the 12px of air before the crumb
    let nav_w = |left_in: f32, forward: bool| left_in + 36.0 + if forward { 36.0 } else { 0.0 } + 18.0;
    let cluster_w = |search_w: f32, count: bool, view: bool, rescan: bool, sort: bool, search: bool, shuffle: bool| {
        let mut w = 30.0;
        let mut n = 1.0f32;
        if search {
            w += search_w;
            n += 1.0;
        }
        if view {
            w += 30.0;
            n += 1.0;
        }
        if rescan {
            w += 30.0;
            n += 1.0;
        }
        if sort {
            w += 30.0;
            n += 1.0;
        }
        if shuffle {
            w += 30.0;
            n += 1.0;
        }
        if count {
            w += count_w;
            n += 1.0;
        }
        if n > 0.0 { w + n * 6.0 } else { 0.0 }
    };
    loop {
        let need = nav_w(left_in, forward) + 40.0 + cluster_w(search_slot, show_count, show_view, show_rescan, show_sort, show_search, show_shuffle);
        if need <= bar.width() {
            break;
        }
        if show_search && search_slot > 90.0 {
            search_slot = 90.0;
        } else if show_count {
            show_count = false;
        } else if show_view {
            show_view = false;
        } else if show_rescan {
            show_rescan = false;
        } else if show_sort {
            show_sort = false;
        } else if show_shuffle {
            show_shuffle = false;
        } else if forward {
            forward = false;
        } else if left_in > 0.0 {
            // Browser.qml:36: the compact toolbar drops its 18px inset before it gives up a control
            left_in = 0.0;
        } else if show_search && search_slot > 30.0 {
            // Browser.qml:57: on a phone the field gives way to a 30px search icon, and tapping the icon
            // brings the field back in the breadcrumb's place. The same happens here when the field cannot
            // fit but the icon can.
            search_slot = 30.0;
        } else if show_search {
            show_search = false;
        } else {
            break;
        }
    }
    // yPlayerRTL: the two nav buttons start from the bar's right edge and the cluster grows leftwards
    let rtl = crate::i18n::rtl();
    let mut x = if rtl { bar.right() - left_in } else { bar.left() + left_in };
    let slot30 = |at: &mut f32| -> Rect {
        // yPlayerRTL: the two buttons run from the bar's right edge leftwards, so the next slot is 6px to the LEFT
        // of the one just taken (it used to advance rightwards in RTL too, which put Forward past the bar's edge,
        // over the seam and the side panel)
        let r = if rtl {
            Rect::from_min_size(pos2(*at - 30.0, cy - 15.0), vec2(30.0, 30.0))
        } else {
            Rect::from_min_size(pos2(*at, cy - 15.0), vec2(30.0, 30.0))
        };
        if rtl {
            *at -= 36.0;
        } else {
            *at += 36.0;
        }
        r
    };
    let back_rect = slot30(&mut x);
    if icon_button::show(ui, cache, theme, back_rect, &IconButton::new("navBack").tip("Back").alpha(if can_back { 1.0 } else { 0.35 })) && can_back {
        out.back = true;
    }
    if forward {
        let fwd_rect = slot30(&mut x);
        if icon_button::show(ui, cache, theme, fwd_rect, &IconButton::new("navFwd").tip("Forward").alpha(if can_forward { 1.0 } else { 0.35 })) && can_forward {
            out.forward = true;
        }
    }
    if rtl {
        x -= 6.0;
    } else {
        x += 6.0;
    }
    // the right side, from the right: search, grid/list, rescan, sort, count - each in its slot, so the
    // title on the left knows where it has to stop (layout::Row) and the two cannot overlap
    let inset = if left_in == 0.0 { 0.0 } else { 18.0 };
    let mut right_row = crate::ui::layout::Dir::trailing(bar.left() + inset, bar.right() - inset, 6.0);
    // Browser.qml:71: the More button is the toolbar's last control, so it is the rightmost of them
    let more_rect = right_row.take(30.0, 30.0, cy);
    // the search icon (a narrow bar) and the field (a wide one) are the same slot
    let search_icon = show_search && search_slot <= 30.0;
    let open = search_icon && state.search_open;
    let icon_rect = if search_icon { right_row.take(30.0, 30.0, cy) } else { Rect::NOTHING };
    let field = if show_search && !search_icon { right_row.take(search_slot, 30.0, cy) } else { Rect::NOTHING };
    let view_rect = if show_view { right_row.take(30.0, 30.0, cy) } else { Rect::NOTHING };
    let rescan_rect = if show_rescan { right_row.take(30.0, 30.0, cy) } else { Rect::NOTHING };
    let sort_rect = if show_sort { right_row.take(30.0, 30.0, cy) } else { Rect::NOTHING };
    // Browser.qml:55: between the sort button and the count, the reference's own order in that Row
    let shuffle_rect = if show_shuffle { right_row.take(30.0, 30.0, cy) } else { Rect::NOTHING };
    let count_rect = if show_count { right_row.take(count_w, 22.0, cy) } else { Rect::NOTHING };
    let right_edge = right_row.cursor() + right_row.gap();
    // the breadcrumb: from the nav buttons to the measured right cluster, elided, never under it
    // the crumb starts where the two nav buttons ended (the cursor x), and stops before the right cluster
    // yPlayerRTL: in RTL the cluster is laid out from the bar's right edge leftwards, so `right_edge` is not the
    // crumb's stop - the cluster's own leftmost cell is. Measured from the rects actually taken, so the page
    // title can never run into the panel's own title on the other side of the seam.
    // yPlayerRTL: the mirror of the line above. In RTL the cluster grows from the bar's left edge and the nav
    // buttons sit at its right edge, so the crumb is the gap between the cluster's right edge and them. Taking
    // the stop from `right_edge` (a trailing row's cursor) put the crumb 156px past the bar and drew the page
    // title on top of the panel's own title.
    let (t_lo, t_hi) = if rtl {
        let cluster_right = bar.left() + left_in + cluster_w(search_slot, show_count, show_view, show_rescan, show_sort, show_search, show_shuffle);
        // the crumb never leaves the bar it belongs to: `x` came back wider than the bar in RTL, which is what
        // pushed the page title over the panel's own title
        let hi = x.min(bar.right() - left_in);
        let lo = (cluster_right + 12.0).max(bar.left() + left_in);
        if lo <= hi { (lo, hi) } else { (hi, hi) }
    } else if x <= right_edge {
        (x, right_edge - 12.0)
    } else {
        (right_edge + 12.0, x)
    };
    let title_w = (t_hi - t_lo).max(40.0);
    // Browser.qml:44: the breadcrumb gives way while the phone search is out
    if !open && title_w > 0.0 {
        draw_crumbs(ui, theme, t_lo, t_hi, cy, crumbs, rtl, &mut out);
    }
    // out, the field takes the breadcrumb's span and the icon's slot (Browser.qml:64: root.width - 140)
    let field = if open {
        Rect::from_min_size(pos2(x, cy - 15.0), vec2((icon_rect.left() - 6.0 - x).max(60.0), 30.0))
    } else {
        field
    };
    if show_search {
    ui.painter().rect_filled(field, 4.0, theme.panel2);
    // Browser.qml:65: border.color: input.activeFocus ? Theme.accent : "transparent"
    if state.query_focused {
        ui.painter().rect_stroke(field, 4.0, egui::Stroke::new(1.0_f32, theme.accent), egui::StrokeKind::Inside);
    }
    // Browser.qml:66 `Icon { x: 9; ... }` - QML's x is a physical offset, so the magnifier stands 9 px in from the
    // field's left in both directions, and the text begins after it (TextField.qml:21 `leftMargin: 10 + iconLeft`)
    // her instruction (2026-12-25): in Arabic the magnifier belongs at the field's right edge and the text starts
    // from it and runs left, so the field mirrors - the icon and its margin swap sides with the run
    let frtl = crate::i18n::rtl();
    if let Some(tex) = cache.icon(ui.ctx(), "search", theme.muted, 14.0) {
        let ix = if frtl { field.right() - 9.0 - 14.0 } else { field.left() + 9.0 };
        crate::icon::draw(ui.painter(), tex, Rect::from_min_size(pos2(ix, field.top() + 8.0), vec2(14.0, 14.0)));
    }
    // TextField.qml:21 `leftMargin: 10 + iconLeft` and `rightMargin: 10`: the icon's side takes 30, the other 10
    let text_rect = if frtl { crate::ui::layout::field_text(field, 10.0, 30.0) } else { crate::ui::layout::field_text(field, 30.0, 10.0) };
    // TextField.qml's selection sits under the text, aligned to the shaped clusters (Theme.accent)
    crate::ui::text_model::draw_selection(ui, text_rect, &state.query, &state.sel, 13.0, theme.accent_soft);
    // TextField.qml:30's placeholder has no horizontal anchor, so it sits at the field's physical left even though
    // the typed run follows its own script through t_field
    if state.query.is_empty() {
        t::t_placeholder(ui.painter(), text_rect, crate::i18n::tr("Search"), 13.0, theme.dim);
    } else {
        t::t_field(ui.painter(), text_rect, state.query.as_str(), 13.0, theme.text);
    }
    // TextField.qml's caret: at the index the model holds, which for a right-to-left query counts from the right
    if state.query_focused && !state.query.is_empty() {
        let caret_x = crate::ui::text_model::index_x(ui, text_rect, &state.query, state.sel.caret, 13.0);
        let now = ui.ctx().input(|i| i.time);
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(250));
        if (now * 2.0) as i64 % 2 == 0 {
            ui.painter().rect_filled(Rect::from_min_size(pos2(caret_x, field.top() + 8.0), vec2(1.0, 14.0)), 0.0, theme.text);
        }
    }
    // a click in the field gives it the keyboard; a click anywhere else takes it away, and closes the field
    // when it is out in the breadcrumb's place
    if ui.ctx().input(|i| i.pointer.primary_clicked()) {
        if let Some(p) = ui.ctx().pointer_latest_pos() {
            let had = state.query_focused;
            state.query_focused = field.contains(p);
            // the ring is drawn before this handler runs, so a change of focus needs one more frame to show it
            if had != state.query_focused {
                ui.ctx().request_repaint();
            }
            // a click places the caret, a drag selects, a double click takes the word (TextField.qml)
            if state.query_focused {
                crate::ui::text_model::mouse(ui, text_rect, &state.query, &mut state.sel, 13.0, true);
            }
            // Browser.qml:64: the field stays out while it holds text, even without the keyboard
            if open && !field.contains(p) && state.query.is_empty() {
                state.search_open = false;
            }
        }
    }
    // a right click inside the field opens its own menu (EditMenu.qml); a right click is not a primary click, so
    // this cannot live in the block above
    crate::ui::text_model::open_on_right_click(ui, field, &mut state.edit_menu, crate::ui::menu::OWNER_BROWSER_FIELD);
    // typing goes to the field while the mouse is over it, or while it is out: the reference's TextField.
    // The keys are TextField.qml's own (text_model.rs): the caret, the selection, Home/End, Ctrl+A/C/X/V,
    // Backspace and Delete, where the port used to take only text and Backspace at the end of the string.
    // while the field's own menu is open, Escape belongs to the menu: it closes the popup and leaves the field's
    // caret and focus alone (ContextMenu.qml), so the field must not also take it here
    let menu_has_escape = state.edit_menu.is_some() && ui.ctx().input(|i| i.key_pressed(egui::Key::Escape));
    if (field.contains(ui.ctx().pointer_latest_pos().unwrap_or(pos2(-1.0, -1.0))) || (open && state.query_focused)) && !menu_has_escape {
        let out = crate::ui::text_model::keys(ui, &mut state.query, &mut state.sel, true, false);
        if out.escaped {
            state.query_focused = false;
            // ...and Escape puts the title back only when there is nothing typed
            if state.query.is_empty() {
                state.search_open = false;
            }
        }
    }
    }
    // the search icon, where the field does not fit: tapping it brings the field out (Browser.qml:57)
    if search_icon && !open && icon_button::show(ui, cache, theme, icon_rect, &IconButton::new("search").tip(crate::i18n::tr("Search"))) {
        state.search_open = true;
        state.query_focused = true;
    }
    if show_view && icon_button::show(ui, cache, theme, view_rect, &IconButton::new("viewToggle").on(state.list).tip("Grid / list")) {
        state.list = !state.list;
    }
    if show_rescan && icon_button::show(ui, cache, theme, rescan_rect, &IconButton::new("rotate").tip("Rescan")) {
        out.rescan = true;
    }
    // Browser.qml:55: `IconButton { name: "shuffle"; tip: qsTr("Shuffle play") … }`
    if show_shuffle && icon_button::show(ui, cache, theme, shuffle_rect, &IconButton::new("shuffle").tip("Shuffle play")) {
        out.shuffle = true;
    }
    if show_sort && icon_button::show(ui, cache, theme, sort_rect, &IconButton::new("sortBtn").on(state.sorted_desc).tip("Sort")) {
        state.sorted_desc = !state.sorted_desc;
    }
    // Browser.qml:71: the More button opens Main.qml:185-193's menu under it
    if icon_button::show(ui, cache, theme, more_rect, &IconButton::new("moreBtn").tip("More")) {
        out.more_menu = Some(egui::pos2(more_rect.right() - 260.0, more_rect.bottom() + 4.0));
    }
    if show_count {
        t::t(ui.painter(), count_rect.center(), Align2::CENTER_CENTER, &count, 12.0, theme.muted);
    }
    // the line under the toolbar
    ui.painter().rect_filled(Rect::from_min_size(pos2(bar.left(), bar.bottom() - 1.0), vec2(bar.width(), 1.0)), 0.0, theme.line);

    // the items
    let body = Rect::from_min_max(pos2(rect.left() + 30.0, bar.bottom() + 12.0), pos2(rect.right() - 30.0, rect.bottom() - 12.0));
    // Lib.js:175-181: the Playlists page with no playlist chosen has cards of its own (All media, every playlist
    // and the two actions), so it is never "empty" even when the library is
    let pl_page = view == "playlists" && !pl_open;
    if items.is_empty() && !pl_page {
        // #empty: the title, the line under it, then Open files (primary), Add media folder, Network stream...
        let cx = body.center().x;
        let cy = body.center().y - 30.0;
        // Lib.js page() empty: the words of each section, and the design's own three buttons (Browser.qml .empty).
        // The TV channels are not the Browser at all in the reference (ChannelsView.qml:183-188): one line, no
        // picture and no buttons.
        let tv = view == "tv";
        let (title, line) = if !state.query.is_empty() {
            ("Nothing found", "Try a different search term.")
        } else {
            match view {
                "tv" => ("No channels found", ""),
                "playlists" => ("Playlist is empty", "Right-click a video or song and choose \"Add to playlist\"."),
                "network" => ("Network streams", "Open a URL (http/https, including .m3u8 streams)."),
                "recent" => ("Nothing played yet", "Recently played media will appear here."),
                "music" => ("No music yet", "Add a media folder or drag audio files here."),
                _ => ("No media yet", "Add a media folder, drag files here or open a file."),
            }
        };
        if !tv {
            // her icon in the browser's empty state (the 128 frame, drawn at 90) once the mark is accepted
            #[cfg(feature = "icon")]
            let logo = cache.app_icon(ui.ctx(), 90.0);
            #[cfg(not(feature = "icon"))]
            let logo = cache.logo(ui.ctx(), theme, 90.0);
            crate::icon::draw(ui.painter(), logo, Rect::from_center_size(pos2(cx, cy - 88.0), vec2(90.0, 90.0)));
        }
        // the empty state's words are drawn text like any other: through the Arabic table
        t::t(ui.painter(), pos2(cx, cy), Align2::CENTER_CENTER, crate::i18n::tr(title), 18.0, theme.text);
        if !line.is_empty() {
            t::t(ui.painter(), pos2(cx, cy + 26.0), Align2::CENTER_CENTER, crate::i18n::tr(line), 13.0, theme.muted);
        }
        if !tv {
            let buttons: [(&str, bool, &str); 3] =
                [("Open files", true, "open-files"), ("Add media folder", false, "add-folder"), ("Network stream…", false, "network")];
            // Browser.qml: the three buttons are a Grid centred on the page with `spacing: 8`, so the group is
            // centred on its own width (it was laid out from a hand count of 205 with 10px gaps before this)
            let widths = [108.0_f32, 140.0, 140.0];
            // the row is centred on the page and reads in the interface's direction: the first button - Open files,
            // the primary - sits at the row's leading edge, which in Arabic is its right end
            let total = widths.iter().sum::<f32>() + 8.0 * (widths.len() as f32 - 1.0);
            let band = Rect::from_min_size(pos2(cx - total / 2.0, cy + 52.0), vec2(total, 32.0));
            let rects = crate::ui::layout::row(band, &widths, 8.0, 32.0, crate::ui::layout::RowAt::Center);
            for ((label, primary, id), rect) in buttons.into_iter().zip(rects) {
                let resp = ui.interact(rect, egui::Id::new(("empty", id)), Sense::click());
                let (fill, text_color) = if primary {
                    (if resp.hovered() { theme.accent2() } else { theme.accent }, theme.accent_text)
                } else {
                    (if resp.hovered() { theme.panel3 } else { theme.panel2 }, theme.text)
                };
                ui.painter().rect_filled(rect, RADIUS, fill);
                t::t(ui.painter(), rect.center(), Align2::CENTER_CENTER, crate::i18n::tr(label), 13.0, text_color);
                let hit = resp.clicked();
                let _ = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
                if hit {
                    match id {
                        "open-files" => out.open_files = true,
                        "add-folder" => out.add_folder = true,
                        _ => out.network = true,
                    }
                }
            }
        }
        return out;
    }
    if state.list {
        // .lhead (Browser.qml): the column headers, 30px of panel over the rows; click to sort, again to reverse
        let fr = (body.width() - 16.0 - 46.0 - 70.0 - 36.0) / 1.7; // minmax(0,1fr) minmax(0,.7fr)
        let head = Rect::from_min_size(pos2(body.left(), body.top()), vec2(body.width(), 30.0));
        ui.painter().rect_filled(head, 0.0, theme.panel);
        ui.painter().rect_filled(Rect::from_min_size(pos2(head.left(), head.bottom() - 1.0), vec2(head.width(), 1.0)), 0.0, theme.edge);
        // yPlayerRTL: the columns mirror - the thumbnail's 66px, the title, the album and then the length, read from
        // the right; the length keeps the outer edge, now the left one
        let lrtl = crate::i18n::rtl();
        let columns: [(&'static str, &str, f32, f32, Align2); 3] = if lrtl {
            [
                ("name", "Title", body.width() - 66.0 - fr, fr, Align2::RIGHT_CENTER),
                ("album", "Artist / album", body.width() - 66.0 - fr - 12.0 - fr * 0.7, fr * 0.7, Align2::RIGHT_CENTER),
                ("duration", "Duration", 8.0, 70.0, Align2::LEFT_CENTER),
            ]
        } else {
            [
                ("name", "Title", 66.0, fr, Align2::LEFT_CENTER),
                ("album", "Artist / album", 66.0 + fr + 12.0, fr * 0.7, Align2::LEFT_CENTER),
                ("duration", "Duration", body.width() - 8.0 - 70.0, 70.0, Align2::RIGHT_CENTER),
            ]
        };
        for (key, label, cx, cw, align) in columns {
            let cell = Rect::from_min_size(pos2(body.left() + cx, head.top() + 4.0), vec2(cw, 22.0));
            let resp = ui.interact(cell, egui::Id::new(("lhead", key)), Sense::click());
            let on = state.sort_key == key;
            let mut text = label.to_owned();
            if on {
                text.push_str(if state.sorted_desc { " ▼" } else { " ▲" });
            }
            let color = if on || resp.hovered() { theme.text } else { theme.muted };
            let hit = resp.clicked();
            let _ = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
            t::t(ui.painter(), cell.center(), align, &text, 12.0, color);
            if hit {
                out.sort_by = Some(key);
            }
        }
        // ListRow.qml: 40px rows, a 46x30 thumbnail at x 8, the title, the artist / album, the length
        let list = Rect::from_min_max(pos2(body.left(), head.bottom() + 4.0), body.max);
        let total = items.len() as f32 * 40.0;
        let max_scroll = (total - list.height()).max(0.0);
        // the wheel scrolls the list under the header (the header itself never moves)
        if list.contains(ui.ctx().pointer_latest_pos().unwrap_or(pos2(-1.0, -1.0))) {
            let wheel = ui.ctx().input(|i| i.raw_scroll_delta.y) * scroll_factor;
            if wheel.abs() > 0.5 {
                state.scroll = (state.scroll - wheel).clamp(0.0, max_scroll);
            }
        }
        state.scroll = state.scroll.clamp(0.0, max_scroll);
        let painter = ui.painter_at(list);
        let mut y = list.top() - state.scroll;
        for item in items {
            if y + 40.0 < list.top() {
                y += 40.0;
                continue;
            }
            if y > list.bottom() {
                break;
            }
            let row = Rect::from_min_size(pos2(body.left(), y), vec2(body.width(), 40.0));
            let ctx = crate::ui::list_row::Ctx {
                playing,
                durations,
                watched,
                sel,
                dim_watched,
                reorder: pl_open,
                rtl: lrtl,
                fr,
            };
            let lout = crate::ui::list_row::row(ui, cache, theme, thumbs, &painter, &ctx, item, row, &mut state.drag, &mut state.drop_mark);
            if lout.move_item.is_some() {
                out.move_item = lout.move_item;
            }
            if lout.clicked.is_some() {
                out.clicked = lout.clicked;
            }
            if lout.opened_folder.is_some() {
                out.opened_folder = lout.opened_folder;
            }
            y += 40.0;
        }
        // the scrollbar (ListView's ScrollBar): ScrollBar.qml at the browser's right edge
        crate::ui::scrollbar::draw(ui, theme, list, list.height(), total, state.scroll);
        return out;
    }

    // the grid: cards 220 wide, 16px apart (the design's .card). Like the list it scrolls: every item the
    // header counts is laid out and the wheel moves the whole grid, so nothing is ever dropped.
    // Browser.qml:101-135 (#grid): `repeat(auto-fill, minmax(190px, 1fr))`, padding 18px 30px 140px, gap
    // 22px 18px; `cols = max(1, floor((inner + gap) / (190 + gap)))`, `cell = (inner - gap*(cols-1)) / cols`
    // `body` already carries the reference's 30px inset on each side (line 252), so the grid adds none of its
    // own here: padding it again drew the cards 60px in instead of 30.
    let pad = 0.0;
    // the grid's own edges: Browser.qml's `padding: 18px 30px 140px` measured from the browser's own rect, not
    // from our content inset, so nothing is compensated for by hand here
    let gx0 = rect.left() + 30.0;
    let gx1 = rect.right() - 30.0;
    let gap = 18.0;
    let row_gap = 22.0;
    let inner = (gx1 - gx0 - 2.0 * pad).max(1.0);
    let cols = (((inner + gap) / (190.0 + gap)).floor() as usize).max(1);
    let card_w = (inner - gap * (cols - 1) as f32) / cols as f32;
    // Card.qml:109: the name is one line, 8px under the thumbnail, so the card's height follows the text's own
    let name_h = ui.painter().layout_no_wrap("X".to_string(), crate::controls::t::font(13.0), theme.text2).size().y;
    // Lib.js:175-181: the Playlists page with no playlist chosen is cards, not items - "All media" first, then
    // every playlist with its own count, then the two actions. Every other page here is library items.
    let entries: Vec<Entry> = if pl_page {
        let mut v = vec![Entry::Playlist { name: "All media".to_string(), count: items.len(), all: true }];
        for p in playlists {
            v.push(Entry::Playlist { name: p.name.clone(), count: p.srcs.len(), all: false });
        }
        v.push(Entry::Action { id: "newpl", label: "Create playlist" });
        v.push(Entry::Action { id: "importpl", label: "Import playlist…" });
        v
    } else {
        items.iter().map(|i| Entry::Item(*i)).collect()
    };
    let mut row_hs: Vec<f32> = Vec::new();
    for (i, entry) in entries.iter().enumerate() {
        let thumb_h = match entry {
            Entry::Item(item) => if item.kind == Kind::Audio { card_w } else { card_w * 9.0 / 16.0 },
            _ => card_w * 9.0 / 16.0,
        };
        let h = thumb_h + 8.0 + name_h;
        let r = i / cols;
        if row_hs.len() <= r {
            row_hs.push(h);
        } else if h > row_hs[r] {
            row_hs[r] = h;
        }
    }
    // the grid's own top and bottom padding (18 and 140) are part of what scrolls
    let total: f32 = 18.0 + row_hs.iter().sum::<f32>() + row_gap * row_hs.len().saturating_sub(1) as f32 + 140.0;
    let max_scroll = (total - body.height()).max(0.0);
    if body.contains(ui.ctx().pointer_latest_pos().unwrap_or(pos2(-1.0, -1.0))) {
        let wheel = ui.ctx().input(|i| i.raw_scroll_delta.y) * scroll_factor;
        if wheel.abs() > 0.5 {
            state.scroll = (state.scroll - wheel).clamp(0.0, max_scroll);
        }
    }
    state.scroll = state.scroll.clamp(0.0, max_scroll);
    // Browser.qml:104: the grid starts 18 below the toolbar, which is the reference's own number
    let mut row_top = bar.bottom() + 18.0 - state.scroll;
    // Browser.qml's ListView has `clip: true`: a card the scroll has pushed half under the toolbar or half past
    // the bottom edge is drawn and cut at the edge, not dropped and not painted over the bar.
    let grid_clip = ui.painter().with_clip_rect(body);
    for (i, entry) in entries.iter().enumerate() {
        let r = i / cols;
        let c = i % cols;
        if c == 0 && r > 0 {
            row_top += row_hs[r - 1] + row_gap;
        }
        // yPlayerRTL: the columns fill from the right edge, so the first card of a row is the rightmost one
        let col_x = if crate::i18n::rtl() { (cols - 1 - c) as f32 } else { c as f32 };
        let rect = Rect::from_min_size(pos2(gx0 + pad + col_x * (card_w + gap), row_top), vec2(card_w, row_hs[r]));
        // only a row the scroll has taken entirely above the body is skipped; a partly visible one is drawn and
        // clipped to the body (the reference's ListView draws the row that is half in view)
        if rect.bottom() < body.top() - 0.5 {
            continue;
        }
        match entry {
            Entry::Item(item) => {
                let on = playing.map(|p| p == item.path.as_path()).unwrap_or(false);
                let dur = durations.get(&item.path).copied().unwrap_or(0);
                let w = watched.contains(&item.path.to_string_lossy().to_string());
                let is_sel = sel.contains(&item.path.to_string_lossy().to_string());
                let src_now = item.path.to_string_lossy().to_string();
                let mark = state.drop_mark.as_ref().and_then(|(over, after)| if over == &src_now { Some(*after) } else { None });
                let prog = {
                    let src = item.path.to_string_lossy().to_string();
                    let pos = positions.get(&src).copied().unwrap_or(0.0);
                    let dur_s = dur as f64 / 1000.0;
                    if pos > 0.0 && dur_s > 0.0 { Some((pos, dur_s)) } else { None }
                };
                let hit = card::show(ui, &grid_clip, cache, theme, rect, item, on, dur, thumbs, w, dim_watched, is_sel, mark, state.drag.is_some(), prog);
                if hit.hovered && !state.drag.is_some() {
                    out.hover_card = Some((item.path.clone(), rect));
                }
                if hit.clicked {
                    // Main.qml:129-136: Ctrl+click toggles the card, Shift+click takes the range from the anchor
                    let (ctrl, shift) = ui.input(|i| (i.modifiers.ctrl || i.modifiers.command, i.modifiers.shift));
                    if ctrl || shift {
                        out.sel_toggle = Some((item.path.clone(), shift));
                    } else if item.kind == Kind::Folder {
                        out.opened_folder = Some(item.path.clone());
                    } else {
                        out.clicked = Some(item.path.clone());
                    }
                }
                if hit.secondary {
                    if let Some(pos) = ui.ctx().pointer_interact_pos() {
                        out.entry_menu = Some((item.path.clone(), pos));
                    }
                }
                // Card.qml:121-155: only inside one's own playlist (Browser.qml:135-136 `reorder: root.pg.reorder`)
                if pl_open {
                    // the window is event-driven and does not repaint while the pointer moves with the button held,
                    // so the drag would track a pointer that is a frame or two behind - ask for the next frame
                    if ui.ctx().input(|i| i.pointer.any_down()) {
                        ui.ctx().request_repaint();
                    }
                    let src = item.path.to_string_lossy().to_string();
                    let pos = ui.ctx().pointer_interact_pos().unwrap_or(rect.center());
                    match hit.drag {
                        1 => {
                            state.drag = Some((src.clone(), pos));
                            state.drop_mark = None;
                        }
                        2 => {
                            if let Some((_, at)) = &mut state.drag {
                                *at = pos;
                            }
                        }
                        3 => {
                            if let Some((from, _)) = state.drag.take() {
                                if let Some((target, after)) = state.drop_mark.take() {
                                    if from != target {
                                        out.move_item = Some((from, target, after));
                                    }
                                }
                            }
                            state.drop_mark = None;
                        }
                        _ => {}
                    }
                    // Card.qml:146-155 DropArea: the mark is on whichever card the pointer is over, and egui keeps
                    // the drag on the source widget, so every card looks for the pointer rather than waiting for its
                    // own drag event
                    if let Some((from, _)) = &state.drag {
                        if from != &src && rect.contains(pos) {
                            state.drop_mark = Some((src.clone(), pos.x > rect.center().x));
                        }
                    }
                }
            }
            Entry::Playlist { name, count, all } => {
                let hit = card::playlist(ui, cache, theme, rect, name, *count, *all);
                if hit.clicked {
                    out.playlist = Some(if *all { usize::MAX } else { i - 1 });
                }
                if hit.secondary {
                    if let Some(pos) = ui.ctx().pointer_interact_pos() {
                        out.playlist_menu = Some((if *all { usize::MAX } else { i - 1 }, pos));
                    }
                }
            }
            Entry::Action { id, label } => {
                if card::action(ui, cache, theme, rect, id, crate::i18n::tr(label)) {
                    match *id {
                        "newpl" => out.new_playlist = true,
                        _ => out.import_playlist = true,
                    }
                }
            }
        }
    }
    // ScrollBar.qml: the grid's ListView spans the browser's width, so the bar sits at the browser's edge, 30 in
    // from the last card
    let flick = Rect::from_min_max(pos2(body.left(), body.top()), pos2(rect.right(), body.bottom()));
    crate::ui::scrollbar::draw(ui, theme, flick, body.height(), total, state.scroll);

    // Browser.qml:167-196: the selection bar - a floating panel centred under the grid, `y = height - h - 22`, a
    // 1px line border, "%1 selected" then a compact button per bulk action, then Select all and Clear selection
    let count = sel.len();
    // Browser.qml:171-173: `opacity: show ? 1 : 0` and `y: ... + (show ? 0 : 20)`, both over 150 ms
    let dt = ui.ctx().input(|i| i.stable_dt).min(0.1);
    let target = if count > 0 { 1.0 } else { 0.0 };
    let step = dt / 0.150;
    // the step lands on the target exactly: a bare `min(1.0)` left the value a hair above 1.0, the next frame took
    // the "coming down" branch and the bar's `(1 - anim) * 20` term put it 2px higher, then back - the wobble she
    // recorded. Snapping to the target also stops the repaint request below, so the bar settles.
    let delta = target - state.sel_anim;
    state.sel_anim = if delta.abs() <= step { target } else { state.sel_anim + step * delta.signum() };
    if count > 0 {
        state.sel_keep = sel_buttons.to_vec();
        state.sel_keep_count = count;
    }
    let anim = state.sel_anim;
    // an event-driven window does not repaint on its own: while the bar is moving, ask for the next frame
    if (anim > 0.0 && anim < 1.0) || anim != target {
        ui.ctx().request_repaint();
    }
    if count > 0 || anim > 0.01 {
    let sel_buttons: &[(String, &'static str, bool)] = if count > 0 { sel_buttons } else { &state.sel_keep };
    let count = if count > 0 { count } else { state.sel_keep_count };
    let a = |c: egui::Color32| egui::Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), ((c.a() as f32) * anim) as u8);
    if true {
        let rtl = crate::i18n::rtl();
        let mut x = 0.0_f32;
        // Browser.qml:171 the label; the count takes the Arabic rule (one, two, three-up) like the menu's rows
        let label = crate::i18n::count(count, "%1 selected", "لا شيء محدد", "عنصر واحد محدد", "عنصران محددان", "%1 محددة", "%1 عنصرًا محددًا");
        let lg = crate::controls::t::font(13.0);
        let lgal = ui.painter().layout_no_wrap(crate::shape::shape(&label).into_owned(), lg, theme.text);
        let mut btn_w: Vec<f32> = Vec::new();
        x += lgal.size().x + 16.0;
        for (text, _, _) in sel_buttons.iter() {
            // the reference measures the shaped text (Button.qml's implicitWidth comes from the drawn label), so the
            // Arabic is shaped before it is measured here too - the unshaped string is wider than what is painted
            let shaped = crate::shape::shape(text).into_owned();
            let g = ui.painter().layout_no_wrap(shaped, crate::controls::t::font(12.0), theme.text);
            let w = g.size().x + 36.0;
            btn_w.push(w);
            x += w + 6.0;
        }
        let gall = ui.painter().layout_no_wrap(crate::shape::shape(crate::i18n::tr("Select all")).into_owned(), crate::controls::t::font(12.0), theme.text);
        let wall = gall.size().x + 24.0;
        x += wall + 6.0;
        let cl_text = crate::i18n::tr("Clear selection");
        // measured shaped, like the action chips: the unshaped Arabic is wider than what is painted, and the bar
        // came out ~9px wider than its contents (the left chip sat on the panel's edge instead of 10 in)
        let gcl = ui.painter().layout_no_wrap(crate::shape::shape(cl_text).into_owned(), crate::controls::t::font(12.0), theme.text);
        let wcl = gcl.size().x + 34.0;
        x += wcl;
        // Browser.qml:175 `width: bar.implicitWidth + 20; height: bar.height + 16` with a 32 tall label and 30 tall
        // compact buttons, so the bar is 48 high; it is centred on the browser with no clamp, which is why it hangs
        // over the panel edges here - that is the reference's own behaviour, not a fix of mine
        // her decision, 26 December 2026: the bar is held inside the browser's own width. Browser.qml:175 sizes it to
        // its content with no clamp, so a narrow window let it hang over the panel's edges; the row is clipped to the
        // panel here, which is the smallest change that keeps every chip where the reference puts it when it fits.
        let bar_w = (x + 20.0).min((rect.width() - 16.0).max(160.0));
        let bar_h = 32.0 + 16.0;
        // Browser.qml:172 `anchors.horizontalCenter: parent.horizontalCenter`, and the Browser's parent is `main`
        // (Main.qml:1099-1106), which starts where the side panel ends: `left: side.visible ? side.right : …`. So the
        // bar centres on the visible content area, not on the window - centred on the window it ran under the side
        // panel and its right-hand chips were cut there (her report, 25 December 2026)
        let left = rect.center().x - bar_w / 2.0;
        let top = rect.bottom() - bar_h - 22.0 + (1.0 - anim) * 20.0;
        let panel = Rect::from_min_size(pos2(left, top), vec2(bar_w, bar_h));
        ui.painter().rect_filled(panel, 12.0, a(theme.panel));
        ui.painter().rect_stroke(panel, 12.0, egui::Stroke::new(1.0_f32, a(theme.line)), egui::StrokeKind::Inside);
        // the chips and the two own buttons stay inside the panel when the window is narrower than the row
        // yPlayerRTL: the row starts at the leading edge - the label at the right, then the buttons, then Select all
        // and Clear selection, which leaves the clear at the far left. Inside a button the icon takes the leading edge
        // and the text follows it.
        let mut cursor = if rtl { panel.right() - 10.0 } else { panel.left() + 10.0 };
        let clipped = ui.painter().with_clip_rect(panel.shrink(1.0));
        let ly = (panel.center().y - lgal.size().y / 2.0).round();
        let label_w = lgal.size().x;
        if rtl {
            let at = pos2((cursor - 8.0 - label_w).round(), ly);
            clipped.galley(at, lgal.clone(), a(theme.text));
            // a haraka lands on its own letter (t::galley_marks)
            t::galley_marks(&clipped, at, &lgal, &label, 13.0, a(theme.text));
            cursor -= 8.0 + label_w + 16.0;
        } else {
            let at = pos2((cursor + 8.0).round(), ly);
            clipped.galley(at, lgal.clone(), a(theme.text));
            t::galley_marks(&clipped, at, &lgal, &label, 13.0, a(theme.text));
            cursor += 8.0 + label_w + 16.0;
        }
        let by = panel.center().y - 15.0;
        let place = |cursor: &mut f32, w: f32| -> Rect {
            let x0 = if rtl { *cursor - w } else { *cursor };
            *cursor = if rtl { *cursor - w - 6.0 } else { *cursor + w + 6.0 };
            Rect::from_min_size(pos2(x0, by), vec2(w, 30.0))
        };
        // her decision, 26 December 2026: a chip that no longer fits is dropped whole - the row used to be cut
        // mid-word at the panel's edge ("تحديد ال"), which reads as broken. The clip below stays as a safety net.
        let fits = |cursor: f32, w: f32| -> bool { chip_fits(rtl, cursor, w, panel.left(), panel.right()) };
        for (i, (text, icon, danger)) in sel_buttons.iter().enumerate() {
            if !fits(cursor, btn_w[i]) {
                break;
            }
            let r = place(&mut cursor, btn_w[i]);
            let resp = ui.interact(r, egui::Id::new(("selbar-act", i)), Sense::click());
            let _ = resp.clone().on_hover_cursor(egui::CursorIcon::PointingHand);
            clipped.rect_filled(r, crate::theme::RADIUS, a(if resp.hovered() { theme.panel3 } else { theme.panel2 }));
            let col = a(if *danger { theme.danger } else { theme.text });
            let mut tx = if rtl { r.right() - 8.0 } else { r.left() + 8.0 };
            if !icon.is_empty() {
                let ix = if rtl { tx - 7.0 } else { tx + 7.0 };
                if let Some(tex) = cache.icon(ui.ctx(), icon, col, 14.0) {
                    crate::icon::draw(ui.painter(), tex, Rect::from_center_size(pos2(ix, r.center().y), vec2(14.0, 14.0)));
                }
                tx += if rtl { -20.0 } else { 20.0 };
            }
            if rtl {
                crate::controls::t::t(ui.painter(), pos2(tx, r.center().y), Align2::RIGHT_CENTER, text, 12.0, col);
            } else {
                crate::controls::t::t(ui.painter(), pos2(tx, r.center().y), Align2::LEFT_CENTER, text, 12.0, col);
            }
            if resp.clicked() {
                out.sel_action = Some(i);
            }
        }
        // the row has no room left for these two either: each is dropped whole, never cut
        if fits(cursor, wall) {
            let r = place(&mut cursor, wall);
            let resp = ui.interact(r, egui::Id::new("selbar-all"), Sense::click());
            clipped.rect_filled(r, crate::theme::RADIUS, a(if resp.hovered() { theme.panel3 } else { theme.panel2 }));
            crate::controls::t::t(&clipped, r.center(), Align2::CENTER_CENTER, crate::i18n::tr("Select all"), 12.0, a(theme.text));
            if resp.clicked() {
                out.sel_all = true;
            }
            if fits(cursor, wcl) {
                let r = place(&mut cursor, wcl);
                let resp = ui.interact(r, egui::Id::new("selbar-clear"), Sense::click());
                clipped.rect_filled(r, crate::theme::RADIUS, a(if resp.hovered() { theme.panel3 } else { theme.panel2 }));
                let ix = if rtl { r.right() - 15.0 } else { r.left() + 15.0 };
                if let Some(tex) = cache.icon(ui.ctx(), "x", theme.text, 14.0) {
                    crate::icon::draw(ui.painter(), tex, Rect::from_center_size(pos2(ix, r.center().y), vec2(14.0, 14.0)));
                }
                if rtl {
                    crate::controls::t::t(ui.painter(), pos2(r.right() - 26.0, r.center().y), Align2::RIGHT_CENTER, cl_text, 12.0, a(theme.text));
                } else {
                    crate::controls::t::t(ui.painter(), pos2(r.left() + 26.0, r.center().y), Align2::LEFT_CENTER, cl_text, 12.0, a(theme.text));
                }
                if resp.clicked() {
                    out.sel_clear = true;
                }
            }
        }
    }
    }
    out
}


/// Her decision (26 December 2026): the selection bar's row is never cut through a label. A chip is drawn only when
/// its whole width still fits inside the panel, and the chips that follow are dropped with it - the row used to be
/// clipped at the panel's edge, which cut "تحديد الكل" down to "تحديد ال" mid-word.
fn chip_fits(rtl: bool, cursor: f32, w: f32, panel_left: f32, panel_right: f32) -> bool {
    if rtl {
        cursor - w >= panel_left + 10.0
    } else {
        cursor + w <= panel_right - 10.0
    }
}

/// Browser.qml:29-49: the breadcrumb as a chain - each ancestor in the second text colour, the last one in the first,
/// a small arrow between them, and an ancestor that has somewhere to go reacts to the pointer (Browser.qml:39-43).
fn draw_crumbs(ui: &Ui, theme: &Theme, lo: f32, hi: f32, cy: f32, crumbs: &[(String, bool)], rtl: bool, out: &mut Outcome) {
    if crumbs.is_empty() {
        return;
    }
    let mut p = ui.painter().clone();
    p.set_clip_rect(Rect::from_min_max(pos2(lo, cy - 14.0), pos2(hi, cy + 14.0)));
    let mut cur = if rtl { hi } else { lo };
    let n = crumbs.len();
    for (i, (label, clickable)) in crumbs.iter().enumerate() {
        let last = i + 1 == n;
        // Browser.qml:33-45: the label sits in a Rectangle of `cl.implicitWidth + 12`, the MouseArea fills that
        // Rectangle, and the arrow between two crumbs is its own item 4px away. Each one keeps to its own cell, so
        // the arrow can never be drawn over a letter and a click never lands on the neighbour's cell.
        let w = p.layout_no_wrap(label.clone(), t::font(14.0), theme.text).size().x;
        let cell_w = w + 12.0;
        let (c0, c1) = if rtl { (cur - cell_w, cur) } else { (cur, cur + cell_w) };
        if c0 < lo || c1 > hi {
            break;
        }
        let cell = Rect::from_min_max(pos2(c0, cy - 13.0), pos2(c1, cy + 13.0));
        if !last && *clickable {
            let resp = ui.interact(cell, egui::Id::new(("crumb", i)), Sense::click());
            if resp.hovered() {
                p.rect_filled(cell, 4.0, theme.panel2);
            }
            if resp.clicked() {
                out.crumb_to = Some(i);
            }
            let _ = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
        }
        t::t(&p, cell.center(), Align2::CENTER_CENTER, label, 14.0, if last { theme.text } else { theme.text2 });
        cur = if rtl { c0 - 4.0 } else { c1 + 4.0 };
        if !last {
            let ar = t::t(&p, pos2(cur, cy), if rtl { Align2::RIGHT_CENTER } else { Align2::LEFT_CENTER }, crumb_sep(rtl), 9.0, theme.muted);
            cur = if rtl { ar.left() - 4.0 } else { ar.right() + 4.0 };
        }
    }
}

/// The mark between two crumbs of the chain, in the direction the chain runs. The reference draws a plain "▶"
/// (Browser.qml:39) and QML does not mirror a text glyph, so it points right in both languages; her rule is that
/// every icon flips in an Arabic window (the three exemptions are `check`, `ph_audio`, `view_music`), and the chain
/// reads right to left there, so the mark points left. This is a deliberate divergence from the reference, recorded
/// in docs/differences.md. One function, so a second separator cannot be added pointing the other way.
pub fn crumb_sep(rtl: bool) -> &'static str {
    if rtl { "\u{25C0}" } else { "\u{25B6}" }
}

#[cfg(test)]
mod chip_fit_tests {
    use super::chip_fits;

    /// the 1230-wide window's own numbers: the row runs right to left from the panel's right edge, and the chip that
    /// no longer fits is the one dropped - the panel is 814 wide, so a chip needing 200 at cursor 250 cannot be drawn
    #[test]
    fn a_chip_that_does_not_fit_is_dropped_whole() {
        let (left, right) = (8.0, 822.0);
        assert!(chip_fits(true, 400.0, 300.0, left, right));
        assert!(!chip_fits(true, 250.0, 300.0, left, right));
        assert!(chip_fits(false, 250.0, 300.0, left, right));
        assert!(!chip_fits(false, 600.0, 300.0, left, right));
    }

    /// the last chip that exactly fits is still drawn: the boundary is the panel's 10 px inset, not a hair less
    #[test]
    fn the_boundary_is_the_panels_inset() {
        let (left, right) = (8.0, 822.0);
        // the panel's left edge is 8 and the inset is 10, so a 100 wide chip needs its cursor at 118 or more
        assert!(chip_fits(true, 118.0, 100.0, left, right));
        assert!(!chip_fits(true, 117.0, 100.0, left, right));
    }
}
