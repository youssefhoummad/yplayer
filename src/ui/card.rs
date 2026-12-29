// Card.qml - one card of the library grid: the thumbnail (16:9, or square for sound), the name under it, the
// duration badge, the progress bar of a film already started, and a play mark on hover.
use egui::{pos2, vec2, Align2, Color32, Rect, Sense, Ui};

use crate::icon::{self, IconCache};
use crate::library::{Item, Kind};
use crate::theme::{Theme, RADIUS};
use crate::ui::layout::{anchor, corner, Edge, Vert};

/// Card.qml:20/45 `showThumbs`: whether a picture that exists is drawn on the card. InterfacePage.qml:27 owns the
/// setting; the library keeps drawing its placeholder when it is off (`visible: !showThumbs || !it.thumb`).
pub static SHOW_THUMBS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);

pub const NAME_H: f32 = 30.0; // the name under the thumbnail

/// The uniform placeholder a card carries when it has no thumbnail (the user's decision): the theme's own
/// background, the file's name cut to fit, and its length as the same badge the design uses. A card that has one
/// draws it instead (card.rs, `thumbs.texture`).
pub fn placeholder(painter: &egui::Painter, _ui: &Ui, theme: &Theme, thumb: Rect, name: &str, duration_ms: i64) {
    painter.rect_filled(thumb, RADIUS, theme.panel2);
    let badge_h = if duration_ms > 0 { 24.0 } else { 6.0 };
    // the name gets the room above the badge, so the two can never cover each other
    let text = Rect::from_min_max(pos2(thumb.left() + 10.0, thumb.top() + 8.0), pos2(thumb.right() - 10.0, thumb.bottom() - badge_h));
    crate::controls::t::t_elided(painter, text, anchor(Edge::Start, Vert::Middle), name, 13.0, theme.text2);
}

/// Draws one card; returns true when it was clicked.
pub struct Hit {
    pub clicked: bool,
    /// Card.qml:121 `root.hovered`: the pointer rests on the card, which is when its facts are shown
    pub hovered: bool,
    pub opened: bool, // a double click: a folder goes into it
    pub secondary: bool, // Card.qml's MouseArea accepts the right button: the item's own menu
    /// Card.qml:124-137 `drag.target` / `drag.onActiveChanged`: 0 none, 1 started, 2 dragging, 3 stopped
    pub drag: u8,
}

#[allow(clippy::too_many_arguments)]
pub fn show(
    ui: &Ui,
    clip: &egui::Painter,
    cache: &mut IconCache,
    theme: &Theme,
    rect: Rect,
    item: &Item,
    playing: bool,
    duration_ms: i64,
    thumbs: &mut crate::ui::thumbs::Thumbs,
    watched: bool,
    dim_watched: bool,
    // #49 Card.qml:17 `selected`: a 3px accent ring and the check badge
    selected: bool,
    // Card.qml:117-120 `dropMark`: Some(true) = the drop lands after this card, Some(false) = before it
    drop_after: Option<bool>,
    // Card.qml:83 and :100 `!root.ctl.dragging`: while a drag runs no card shows its hover ring or its play mark
    dragging: bool,
    // Card.qml:19/:70-73 `prog`: how far into the file the person is, (position, length) in seconds
    progress: Option<(f64, f64)>,
) -> Hit {
    // Card.qml:124-129: the same MouseArea both clicks and drags (`drag.target`, `drag.threshold: 6`)
    let resp = ui.interact(rect, egui::Id::new(("card", item.path.to_string_lossy().to_string())), Sense::click_and_drag());
    let hovered = resp.hovered();
    let audio = item.kind == Kind::Audio;
    let thumb_h = if audio { rect.width() } else { (rect.width() * 9.0 / 16.0).round() };
    let thumb = Rect::from_min_size(rect.min, vec2(rect.width(), thumb_h));
    let painter = clip;

    // .thumb: the picture ffmpeg made (Card.qml's Image), or .ph - the icon - when there is none. A folder shows
    // the first picture of the files under it at 0.35 over panel2 (Card.qml:43-51), and its own icon on top of it.
    let show = SHOW_THUMBS.load(std::sync::atomic::Ordering::Relaxed);
    let picture = if show { item.thumb.as_deref().and_then(|path| thumbs.texture(ui, path)) } else { None };
    match (picture, item.kind) {
        (Some(tex), _) => {
            painter.rect_filled(thumb, RADIUS, theme.panel2);
            if item.kind == Kind::Folder {
                // Card.qml:48 `opacity: 0.35`: the picture under the folder's icon is a hint, not a picture
                let clipped = painter.with_clip_rect(thumb);
                let size = tex.size_vec2();
                let scale = (thumb.width() / size.x).max(thumb.height() / size.y);
                let full = Rect::from_center_size(thumb.center(), size * scale);
                clipped.image(tex.id(), full, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::from_white_alpha(89));
            } else {
                crate::ui::thumbs::draw_in(painter, &tex, thumb);
            }
        }
        (None, Kind::Folder) => {
            painter.rect_filled(thumb, RADIUS, theme.panel2);
        }
        (None, _) => placeholder(painter, ui, theme, thumb, &item.name, duration_ms),
    }
    // Card.qml:73-79 .dur: the length on the picture's own corner, 6 in from both edges, a 3-radius box of
    // #bb000000 with the text at 11 in white - and only when the item has a length at all. It was drawn by the
    // placeholder alone before, so every card that had a picture showed no length (her finding, 2026-12-24).
    if item.kind != Kind::Folder && duration_ms > 0 {
        let label = crate::library::short_fmt(duration_ms);
        // through the shaper, like every other label: a bare layout leaves Arabic in isolated letterforms
        let (shaped, _, _) = crate::shape::shape_marks(&label);
        let galley = ui.painter().layout_no_wrap(shaped.as_ref().to_owned(), crate::controls::t::font(11.0), Color32::WHITE);
        // Card.qml: the box is the text plus 10 wide and plus 2 tall
        let (bw, bh) = (galley.size().x + 10.0, galley.size().y + 2.0);
        // the reference's `anchors.right` corner, 6 in from both edges, mirrored with the build's direction
        let badge = corner(thumb, Edge::End, true, 6.0, 6.0, vec2(bw, bh));
        painter.rect_filled(badge, 3.0, Color32::from_black_alpha(187));
        painter.galley(badge.center() - galley.size() / 2.0, galley, Color32::WHITE);
    }
    // Card.qml:56-62: a folder's icon sits centred over that picture - 46x46, the muted colour, its stroke 1.1
    if item.kind == Kind::Folder {
        if let Some(tex) = cache.icon(ui.ctx(), "folder", theme.muted, 46.0) {
            icon::draw(painter, tex, Rect::from_center_size(thumb.center(), vec2(46.0, 46.0)));
        }
        // Card.qml:64-69 .fcount: how many items are under it, x 8, 6 up from the bottom
        // the badge goes through the shaper like every other label: layout_no_wrap left the Arabic in isolated
        // letterforms in its logical order, so عناصر came out as ع ن ا ص ر. The width is measured on the shaped run.
        let label = crate::i18n::count_label(item.count);
        let (shaped, _, _) = crate::shape::shape_marks(&label);
        let galley = ui.painter().layout_no_wrap(shaped.as_ref().to_owned(), crate::controls::t::font(11.0), Color32::WHITE);
        let badge_w = galley.size().x + 12.0;
        // Card.qml's `.fcount` x: 8, 6 up from the bottom - the picture's start corner
        let badge = corner(thumb, Edge::Start, true, 8.0, 6.0, vec2(badge_w, galley.size().y + 2.0));
        painter.rect_filled(badge, 3.0, Color32::from_rgba_unmultiplied(0, 0, 0, 0xaa));
        crate::controls::t::t(painter, badge.center(), Align2::CENTER_CENTER, &label, 11.0, Color32::WHITE);
    }
    // Card.qml:52: a watched item's picture sits at 0.75 over the card's black, which is a quarter of black on top
    if watched && item.kind != Kind::Folder {
        painter.rect_filled(thumb, RADIUS, Color32::from_black_alpha(64));
    }
    // Card.qml:81-86 `.play`: the picture dims under a 0x66 black scrim and a 28px filled play triangle sits in the
    // middle of it while the pointer is on the card. It is white whether or not the item is playing - the name is
    // what turns the accent colour when it plays (Card.qml:114).
    let hovered = hovered && !dragging;
    if hovered {
        painter.rect_filled(thumb, RADIUS, Color32::from_black_alpha(0x66));
        if let Some(tex) = cache.icon_filled(ui.ctx(), "play", Color32::WHITE, 28.0) {
            icon::draw(painter, tex, Rect::from_center_size(thumb.center(), vec2(28.0, 28.0)));
        }
    }
    // Card.qml:96-101: the outline is the accent at 2px on hover, and 3px sitting 1px further out when the card is
    // selected - selected wins, so a selected card keeps its ring while the pointer is on it
    if selected || hovered {
        let w = if selected { 3.0_f32 } else { 2.0 };
        let off = if selected { 4.0_f32 } else { 2.0 };
        let outline = Rect::from_min_size(pos2(thumb.left() - off, thumb.top() - off), thumb.size() + vec2(2.0 * off, 2.0 * off));
        painter.rect_stroke(outline, RADIUS - off, egui::Stroke::new(w, theme.accent), egui::StrokeKind::Middle);
    }
    // Card.qml:103-107: the check of a selected card - a 20px accent disc 6 in from the picture's corner with a 14px
    // white check centred in it
    if selected {
        let badge = corner(thumb, Edge::Start, false, 6.0, 6.0, vec2(20.0, 20.0));
        painter.circle_filled(badge.center(), 10.0, theme.accent);
        if let Some(tex) = cache.icon(ui.ctx(), "check", Color32::WHITE, 14.0) {
            icon::draw(painter, tex, Rect::from_center_size(badge.center(), vec2(14.0, 14.0)));
        }
    }
    // Card.qml:117-120: where a dragged item would land - a 3px accent bar at x -4 ("before") or width + 1
    // ("after"), 1 from the top, thumb height - 2
    if let Some(after) = drop_after {
        // "before" is the card's start edge and "after" its end edge, so the two swap with the build's direction
        let edge = if after { Edge::End } else { Edge::Start };
        painter.rect_filled(corner(rect, edge, false, -4.0, 1.0, vec2(3.0, thumb.height() - 2.0)), 1.0, theme.accent);
    }
    // Card.qml:114: playing wins, then a watched item while "Dim watched items" is on, then the normal colour.
    // (The reference's `selected` case has nothing to read here: this port has no multi-select yet.)
    let name_col = if playing {
        theme.accent
    } else if selected {
        theme.text
    } else if watched && dim_watched {
        theme.dim
    } else {
        theme.text2
    };
    // the name under it, elided
    // Card.qml:19 `prog` / :70-73: a 3px accent line across the bottom of the picture, as wide as the part played.
    // Home has drawn this since the beginning (home.rs:47-49); a card in the grid or the list is the same card.
    if let Some((pos, dur)) = progress {
        if dur > 0.0 && pos > 0.0 {
            let pct = (pos / dur).clamp(0.0, 1.0) as f32;
            if pct > 0.0 {
                let track = Rect::from_min_size(pos2(thumb.left() + 6.0, thumb.bottom() - 8.0), vec2(thumb.width() - 12.0, 3.0));
                painter.rect_filled(track, 1.5, Color32::from_black_alpha(170));
                painter.rect_filled(crate::ui::layout::fill(track, pct), 1.5, theme.accent);
            }
        }
    }
    let name_rect = Rect::from_min_max(pos2(rect.left(), thumb.bottom() + 8.0), pos2(rect.right(), rect.bottom()));
    crate::controls::t::t_elided(painter, name_rect, anchor(Edge::Start, Vert::Top), &item.name, 13.0, name_col);
    // the size of the file, small and dim (the design shows the duration there; this line carries the size)
    if item.kind != Kind::Folder {
        let sx = Edge::Start.x(rect);
        crate::controls::t::t(painter, pos2(sx, rect.bottom() + 2.0), anchor(Edge::Start, Vert::Top), &crate::library::size_fmt(item.size), 11.0, theme.dim);
    }
    let drag = if resp.drag_started() {
        1
    } else if resp.dragged() {
        2
    } else if resp.drag_stopped() {
        3
    } else {
        0
    };
    {
        let down = ui.ctx().input(|i| i.pointer.primary_down());
        if drag != 0 || (down && resp.hovered()) {
            crate::log::line(&format!(
                "card drag {}: started={} dragged={} stopped={} down={down} ptr={:?} rect={:?}",
                item.path.to_string_lossy(),
                resp.drag_started(),
                resp.dragged(),
                resp.drag_stopped(),
                ui.ctx().pointer_interact_pos(),
                rect
            ));
        }
    }
    let hit = Hit { clicked: resp.clicked(), hovered: resp.hovered(), opened: resp.double_clicked(), secondary: resp.secondary_clicked(), drag };
    let _ = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    hit
}

/// Card.qml's `entry.kind === "playlist"`: the cover area in panel2, the library or playlist icon centred, the
/// count badge at the bottom left (x 8, 6 up), and the name under it.
pub fn playlist(ui: &Ui, cache: &mut IconCache, theme: &Theme, rect: Rect, name: &str, count: usize, all: bool) -> PlHit {
    let thumb_h = rect.width() * 9.0 / 16.0;
    let thumb = Rect::from_min_size(rect.min, vec2(rect.width(), thumb_h));
    ui.painter().rect_filled(thumb, RADIUS, theme.panel2);
    let icon_name = if all { "library" } else { "playlist" };
    let color = if all { theme.accent } else { theme.muted };
    if let Some(tex) = cache.icon(ui.ctx(), icon_name, color, 40.0) {
        icon::draw(ui.painter(), tex, Rect::from_center_size(thumb.center(), vec2(40.0, 40.0)));
    }
    // the count badge: the width is measured on the shaped run, and in Arabic the chip sits at the card's bottom
    // right, the same corner the folder card's chip takes
    let label = crate::i18n::count_label(count);
    let (shaped, _, _) = crate::shape::shape_marks(&label);
    let w = ui.painter().layout_no_wrap(shaped.as_ref().to_owned(), crate::controls::t::font(11.0), Color32::WHITE).size().x;
    let badge = corner(thumb, Edge::Start, true, 8.0, 6.0, vec2(w + 12.0, 18.0));
    ui.painter().rect_filled(badge, 3.0, Color32::from_black_alpha(0xaa));
    crate::controls::t::t(ui.painter(), badge.center(), Align2::CENTER_CENTER, &label, 11.0, Color32::WHITE);
    let name_rect = Rect::from_min_max(pos2(rect.left(), thumb.bottom() + 8.0), pos2(rect.right(), rect.bottom()));
    crate::controls::t::t_elided(ui.painter(), name_rect, anchor(Edge::Start, Vert::Top), name, 13.0, theme.text2);
    let resp = ui.interact(rect, egui::Id::new(("pl-card", name)), Sense::click());
    let hit = PlHit { clicked: resp.clicked(), secondary: resp.secondary_clicked() };
    let _ = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    hit
}

/// A playlist card's answer: the left button opens it, the right one opens its menu (Main.qml:212 entryMenu).
pub struct PlHit {
    pub clicked: bool,
    pub secondary: bool,
}

/// Card.qml's `entry.kind === "action"`: the dashed tile (3 on, 3 off, radius) with its icon centred and the
/// name under it, for "Create playlist" and "Import playlist…".
pub fn action(ui: &Ui, cache: &mut IconCache, theme: &Theme, rect: Rect, id: &str, label: &str) -> bool {
    let thumb_h = rect.width() * 9.0 / 16.0;
    let thumb = Rect::from_min_size(rect.min, vec2(rect.width(), thumb_h));
    // the dashes, walked round the tile's own outline
    let (l, t, r, b) = (thumb.left() + 0.5, thumb.top() + 0.5, thumb.right() - 0.5, thumb.bottom() - 0.5);
    // Card.qml:86-93 draws the tile at full opacity - the dashes in Theme.line, the icon and the name in
    // Theme.muted - whether or not the action is wired
    let dim = |c: Color32| c;
    let stroke = egui::Stroke::new(1.0_f32, dim(theme.line));
    let dash = |a: egui::Pos2, z: egui::Pos2| {
        let len = (z - a).length();
        let dir = (z - a) / len.max(0.001);
        let mut d = 0.0;
        while d < len {
            let e = (d + 3.0).min(len);
            ui.painter().line_segment([a + dir * d, a + dir * e], stroke);
            d += 6.0;
        }
    };
    dash(pos2(l, t), pos2(r, t));
    dash(pos2(r, t), pos2(r, b));
    dash(pos2(r, b), pos2(l, b));
    dash(pos2(l, b), pos2(l, t));
    let icon_name = if id == "newpl" { "plus" } else { "download" };
    if let Some(tex) = cache.icon(ui.ctx(), icon_name, dim(theme.muted), 40.0) {
        icon::draw(ui.painter(), tex, Rect::from_center_size(thumb.center(), vec2(40.0, 40.0)));
    }
    let name_rect = Rect::from_min_max(pos2(rect.left(), thumb.bottom() + 8.0), pos2(rect.right(), rect.bottom()));
    crate::controls::t::t_elided(ui.painter(), name_rect, anchor(Edge::Start, Vert::Top), label, 13.0, theme.muted);
    // the tile still takes the click: the two actions are wired now, they were greyed while they were not
    let resp = ui.interact(rect, egui::Id::new(("pl-action", id)), Sense::click());
    let hit = resp.clicked();
    let _ = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    hit
}

/// Tip.qml (#168): the small label that says what a card is - panel3 on a 1px line, radius 5, 8/8/4/5 padding, 12px
/// Theme.text, wrapped at 360 wide, below the card (or above it near the bottom of the window). The reference reads the
/// file's size and date in the background (System.fileFacts); here they are read when the mouse stops, which is the same
/// moment the label appears.
pub fn tip(ui: &Ui, theme: &Theme, anchor: Rect, text: &str) {
    if text.is_empty() {
        return;
    }
    let font = crate::controls::t::font(12.0);
    let max_w = 360.0_f32 - 16.0;
    // the lines, wrapped where they are wider than the tip may be
    let mut lines: Vec<String> = Vec::new();
    for para in text.split('\n') {
        let mut line = String::new();
        for word in para.split(' ') {
            let try_line = if line.is_empty() { word.to_string() } else { format!("{line} {word}") };
            let w = ui.painter().layout_no_wrap(crate::shape::shape(&try_line).as_ref().to_string(), font.clone(), theme.text).size().x;
            if w > max_w && !line.is_empty() {
                lines.push(std::mem::take(&mut line));
                line = word.to_string();
            } else {
                line = try_line;
            }
        }
        lines.push(line);
    }
    let mut w: f32 = 0.0;
    for l in &lines {
        let lw = ui.painter().layout_no_wrap(crate::shape::shape(l).as_ref().to_string(), font.clone(), theme.text).size().x;
        w = w.max(lw);
    }
    let line_h = ui.painter().layout_no_wrap("Ag".to_string(), font.clone(), theme.text).size().y;
    let h = line_h * lines.len() as f32 + 4.0 + 5.0;
    let size = vec2(w + 16.0, h);
    let below = anchor.bottom() + 6.0 + size.y < ui.ctx().screen_rect().bottom();
    let y = if below { anchor.bottom() + 6.0 } else { anchor.top() - 6.0 - size.y };
    let x = (anchor.center().x - size.x / 2.0).clamp(ui.ctx().screen_rect().left() + 2.0, ui.ctx().screen_rect().right() - size.x - 2.0);
    let box_rect = Rect::from_min_size(pos2(x.round(), y.round()), size);
    let p = ui.painter();
    p.rect_filled(box_rect, 5.0, theme.panel3);
    p.rect_stroke(box_rect, 5.0, egui::Stroke::new(1.0_f32, theme.line), egui::StrokeKind::Inside);
    let mut ly = box_rect.top() + 4.0;
    for l in &lines {
        crate::controls::t::t(p, pos2(box_rect.left() + 8.0, ly), Align2::LEFT_TOP, l, 12.0, theme.text);
        ly += line_h;
    }
}

/// One card: the picture, the place so far as a bar, the name, and how much is left (or the length).
#[allow(clippy::too_many_arguments)]
pub fn home_card(
    ui: &Ui,
    cache: &mut IconCache,
    theme: &Theme,
    rect: Rect,
    item: &Item,
    entry: Option<(f64, f64)>,
    duration_ms: i64,
    thumbs: &mut crate::ui::thumbs::Thumbs,
    section: usize,
) -> (bool, bool) {
    let thumb_h = rect.width() * 9.0 / 16.0;
    let thumb = Rect::from_min_size(rect.min, vec2(rect.width(), thumb_h));
    // the section is part of the id: an item with a place appears in "Continue watching" and again in "Recently
    // added", and two widgets with one id are one widget to egui - the second took the interaction and a click on
    // the first row's card did nothing (her report, 24 December 2026)
    let path_key = item.path.to_string_lossy().to_string();
    let resp = ui.interact(rect, egui::Id::new(("home-card", section, path_key.clone())), Sense::click());
    // the picture ffmpeg made, or the uniform placeholder when there is none
    match item.thumb.as_deref().and_then(|path| thumbs.texture(ui, path)) {
        Some(tex) => crate::ui::thumbs::draw(ui, &tex, thumb),
        None => placeholder(ui.painter(), ui, theme, thumb, &item.name, duration_ms),
    }
    if resp.hovered() {
        let disc = Rect::from_center_size(thumb.center(), vec2(44.0, 44.0));
        ui.painter().circle_filled(disc.center(), 22.0, Color32::from_black_alpha(160));
        if let Some(tex) = cache.icon(ui.ctx(), "play", Color32::WHITE, 18.0) {
            crate::icon::draw(ui.painter(), tex, Rect::from_center_size(disc.center(), vec2(18.0, 18.0)));
        }
    }
    // the place so far, as the reference's .prog bar across the bottom of the picture
    if let Some((pos, dur)) = entry {
        if dur > 0.0 {
            let pct = (pos / dur).clamp(0.0, 1.0) as f32;
            let track = Rect::from_min_size(pos2(thumb.left() + 6.0, thumb.bottom() - 8.0), vec2(thumb.width() - 12.0, 3.0));
            ui.painter().rect_filled(track, 1.5, Color32::from_black_alpha(170));
            // the bar fills from the edge the page reads from
            ui.painter().rect_filled(crate::ui::layout::fill(track, pct), 1.5, theme.accent);
        }
        // how much is left, where the length normally sits
        let left = (dur - pos).max(0.0);
        let label = crate::i18n::tr("%1 left").replace("%1", &crate::ui::settings_window::ltr_run(&crate::library::short_fmt((left * 1000.0) as i64)));
        // the badge hugs the card's trailing corner, 6 in from it (HomeCard's `anchors.rightMargin: 6`): the right in
        // a left-to-right window, the left in an Arabic one
        let mut cells = crate::ui::layout::Dir::trailing(thumb.left() + 6.0, thumb.right() - 6.0, 0.0);
        let badge = cells.take(64.0, 18.0, thumb.bottom() - 13.0);
        ui.painter().rect_filled(badge, 3.0, Color32::from_black_alpha(190));
        crate::controls::t::t(ui.painter(), badge.center(), Align2::CENTER_CENTER, &label, 11.0, Color32::WHITE);
    }
    let name_rect = Rect::from_min_max(pos2(rect.left(), thumb.bottom() + 8.0), pos2(rect.right(), rect.bottom()));
    // the name reads from the card's leading edge
    let name_align = if crate::i18n::rtl() { Align2::RIGHT_TOP } else { Align2::LEFT_TOP };
    crate::controls::t::t_elided(ui.painter(), name_rect, name_align, &item.name, 13.0, theme.text2);
    let card_hit = resp.clicked();
    // Card.qml: a right click opens the item's own menu at the pointer
    let menu_hit = resp.secondary_clicked();
    let _ = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    // the reference draws no x on a card (Lib.js home() emits plain item cards), so there is none to answer
    (card_hit, menu_hit)
}
