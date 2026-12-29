// dialogs/Network.qml: "Open network stream" - one or more URLs, an optional playlist name and, under "Show more
// options", VLC's "Play another media synchronously". DialogBox.qml is the frame: a centred panel on a dark scrim,
// a 50px head on bg2 with the title and a close mark, the body 18 in, a 1px line, and a 56px foot with the buttons
// 18 in (Cancel on the left, the primary Open on the right). maxWidth: 560.
use egui::{pos2, vec2, Align2, Color32, Rect, Sense, Ui};

use crate::controls::t;
use crate::icon::IconCache;
use crate::theme::{Theme, RADIUS};
use crate::ui::text_model;

pub const MAX_WIDTH: f32 = 560.0;

#[derive(Default)]
pub struct Network {
    pub open: bool,
    pub urls: String,
    pub name: String,
    pub more: bool,
    pub sync_on: bool,
    pub sync: String,
    /// 0 none, 1 the URLs, 2 the playlist name, 3 the synchronous path
    pub focus: u8,
    /// Network.qml onOpened: `urls.selectAll()` - the first thing typed replaces the link that was filled in
    pub select_all: bool,
    /// TextEdit's caret and selection in the URL box
    pub sel: text_model::Sel,
    /// the box's own scroll (Flickable), in pixels
    pub scroll: f32,
    /// the playlist name's and the synchronous path's caret and selection (TextField.qml)
    pub name_sel: text_model::Sel,
    pub sync_sel: text_model::Sel,
    /// EditMenu.qml on the URL box: where the popup is, and which of its submenus is open
    pub edit_menu: Option<(egui::Pos2, Option<usize>)>,
}

pub enum Out {
    None,
    Close,
    Open,
    Browse,
}

pub fn show(ui: &mut Ui, cache: &mut IconCache, theme: &Theme, screen: Rect, dlg: &mut Network) -> Out {
    let mut out = Out::None;
    // the scrim takes every click, so nothing behind the dialog can be used while it is open
    let _blocker = ui.interact(screen, egui::Id::new("network-scrim"), Sense::click());
    ui.painter().rect_filled(screen, 0.0, Color32::from_black_alpha(153));

    let w = MAX_WIDTH.min(screen.width() - 32.0);
    let pad = 18.0;
    let inner = w - 2.0 * pad;
    let more_h = if dlg.more { 18.0 + 36.0 + 6.0 + 34.0 } else { 0.0 };
    let body_h = 18.0 + 18.0 + 110.0 + 8.0 + 18.0 + 18.0 + 34.0 + 28.0 + more_h + 18.0;
    let h = 50.0 + body_h + 1.0 + 56.0;
    let rect = Rect::from_center_size(screen.center(), vec2(w, h));
    // DialogBox.qml: closePolicy: C.Popup.CloseOnEscape | C.Popup.CloseOnPressOutside. The panel takes its own
    // presses, so the scrim is left holding only the presses around it.
    let _panel = ui.interact(rect, egui::Id::new("network-panel"), Sense::click());
    let rect = crate::ui::panel::surface(ui, theme, rect, 10.0, theme.panel, theme.line);

    // the head: DialogBox.qml's, from the one place that draws it, laid out from the edge the interface reads from
    let head = Rect::from_min_size(rect.min, vec2(rect.width(), 50.0));
    if crate::ui::dialog::head(ui, cache, theme, rect, crate::i18n::tr("Open network stream"), 13.0, theme.text2) {
        out = Out::Close;
    }

    // the body
    let body = Rect::from_min_max(pos2(rect.left() + pad, head.bottom() + pad), pos2(rect.right() - pad, rect.bottom() - 57.0 - pad));
    // every line, field and button in the body takes its place from the body's leading edge, which is the right
    // one in yPlayerRTL; the reference's own insets are kept, only the side they are measured from follows the build
    let (ex, ea) = crate::ui::dialog::edge(body, 0.0);
    let mut y = body.top();
    t::t(ui.painter(), pos2(ex, y + 9.0), ea, crate::i18n::tr("Network URL"), 13.0, theme.text);
    y += 18.0;
    t::t(ui.painter(), pos2(ex, y + 9.0), ea, crate::i18n::tr("You can enter multiple links, one per line."), 12.0, theme.muted);
    y += 18.0;
    // .txt.area: 110 tall, the track colour, a 1px line, the accent border while it has the focus
    let area = crate::ui::dialog::field_at(ex, y, vec2(inner, 110.0));
    ui.painter().rect_filled(area, RADIUS, theme.track);
    ui.painter().rect_stroke(area, RADIUS, egui::Stroke::new(1.0_f32, if dlg.focus == 1 { theme.accent } else { theme.line }), egui::StrokeKind::Inside);
    let text = Rect::from_min_max(pos2(area.left() + 8.0, area.top() + 8.0), pos2(area.right() - 8.0, area.bottom() - 8.0));
    // onOpened: `urls.selectAll()` - the link filled in from the clipboard is selected, so typing replaces it
    if dlg.select_all && dlg.focus == 1 {
        dlg.sel.anchor = 0;
        dlg.sel.caret = dlg.urls.chars().count();
        dlg.select_all = false;
    }
    let hit = ui.interact(area, egui::Id::new("net-urls"), Sense::click());
    // Network.qml attaches an EditMenu to the box: a right click inside it opens the reference's four items
    crate::ui::text_model::open_on_right_click(ui, area, &mut dlg.edit_menu, crate::ui::menu::OWNER_NETWORK_FIELD);
    if hit.clicked() && dlg.focus != 1 {
        dlg.focus = 1;
        ui.ctx().request_repaint();
    }
    // the reference's TextEdit (wrapMode: TextEdit.WrapAnywhere) inside a Flickable: the text breaks at the
    // field's own width, the box scrolls when the content is taller than it is, and the caret, the selection
    // and the keys are the shared model's (text_model.rs)
    let line_h = 17.0;
    let lines = text_model::wrap(ui, &dlg.urls, text.width(), 13.0, line_h);
    let content_h = lines.len() as f32 * line_h;
    let max_scroll = (content_h - text.height()).max(0.0);
    if hit.hovered() {
        let wheel = ui.ctx().input(|i| i.raw_scroll_delta.y);
        if wheel != 0.0 {
            dlg.scroll = (dlg.scroll - wheel).clamp(0.0, max_scroll);
        }
    }
    dlg.scroll = dlg.scroll.clamp(0.0, max_scroll);
    if dlg.urls.is_empty() {
        t::t(ui.painter(), pos2(text.left(), text.top() + 7.0), Align2::LEFT_CENTER, crate::i18n::tr("e.g. https://www.example.com/stream.m3u8"), 13.0, theme.dim);
    } else {
        text_model::ml_draw_selection(ui, text, &dlg.urls, &lines, &dlg.sel, 13.0, line_h, theme.accent_soft, text);
        let clip = ui.painter().with_clip_rect(text);
        let box_rtl = crate::shape::starts_rtl(&dlg.urls);
        for l in &lines {
            let y = text.top() + l.y - dlg.scroll;
            if y + line_h < text.top() || y > text.bottom() {
                continue;
            }
            let line = text_model::slice(&dlg.urls, l.start, l.end);
            // Network.qml:26-33 sets no alignment on this TextEdit - no horizontalAlignment, no LayoutMirroring -
            // so Qt takes the implicit one from the document: qquicktextedit.cpp:2897-2905 reads contentDirection
            // once, from the first block with a strong character, and determineHorizontalAlignment then aligns every
            // block that way. The box has one side for all its lines, so Arabic content puts every line flush right
            // (a Latin line inside it included) and Latin content puts every line flush left. Aligning each line by
            // its own script was the port's own invention; so was putting every line at the physical left.
            let (lx, la) = if box_rtl { (text.right(), Align2::RIGHT_CENTER) } else { (text.left(), Align2::LEFT_CENTER) };
            t::t(&clip, pos2(lx, y + line_h * 0.5), la, &line, 13.0, theme.text);
        }
        // TextEdit's caret: a 1px line at the index the model holds, on its own line, blinking once a second
        if dlg.focus == 1 {
            let (cx, cy) = text_model::ml_caret(ui, text, &dlg.urls, &lines, dlg.sel.caret, 13.0);
            let now = ui.ctx().input(|i| i.time);
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(250));
            if (now * 2.0) as i64 % 2 == 0 {
                let y = text.top() + cy - dlg.scroll + 2.0;
                ui.painter().with_clip_rect(text).rect_filled(Rect::from_min_size(pos2(cx, y), vec2(1.0, 14.0)), 0.0, theme.text);
            }
        }
        // a click places the caret on the line it lands on, a drag selects across lines, a double click takes the word
        text_model::ml_mouse(ui, text, &dlg.urls, &lines, &mut dlg.sel, 13.0, line_h, dlg.scroll, dlg.focus == 1);
    }
    y += 110.0 + 8.0;
    t::t(ui.painter(), pos2(ex, y + 9.0), ea, crate::i18n::tr("Playlist name"), 13.0, theme.text);
    let name_w = crate::ui::layout::text_width(ui, crate::i18n::tr("Playlist name"), t::font(13.0));
    t::t(ui.painter(), pos2(crate::ui::layout::inset(crate::ui::layout::Edge::Start, body, name_w + 4.0), y + 9.0), ea, crate::i18n::tr("(optional)"), 12.0, theme.muted);
    y += 18.0;
    t::t(ui.painter(), pos2(ex, y + 9.0), ea, crate::i18n::tr("The playlist will be saved and shown with this name."), 12.0, theme.muted);
    y += 18.0;
    let field = crate::ui::dialog::field_at(ex, y, vec2(inner, 34.0));
    ui.painter().rect_filled(field, RADIUS, theme.track);
    ui.painter().rect_stroke(field, RADIUS, egui::Stroke::new(1.0_f32, if dlg.focus == 2 { theme.accent } else { theme.line }), egui::StrokeKind::Inside);
    let name_text = Rect::from_min_max(pos2(field.left() + 10.0, field.top()), pos2(field.right() - 10.0, field.bottom()));
    text_model::draw_selection(ui, name_text, &dlg.name, &dlg.name_sel, 13.0, theme.accent_soft);
    if dlg.name.is_empty() {
        t::t_placeholder(ui.painter(), name_text, crate::i18n::tr("e.g. Favorite TV channels"), 13.0, theme.dim);
    } else {
        t::t_field(ui.painter(), name_text, &dlg.name, 13.0, theme.text);
    }
    if dlg.focus == 2 {
        // TextField.qml's caret, blinking once a second
        let cx = text_model::index_x(ui, name_text, &dlg.name, dlg.name_sel.caret, 13.0);
        let now = ui.ctx().input(|i| i.time);
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(250));
        if (now * 2.0) as i64 % 2 == 0 {
            ui.painter().rect_filled(Rect::from_min_size(pos2(cx, field.top() + 9.0), vec2(1.0, 16.0)), 0.0, theme.text);
        }
    }
    if ui.interact(field, egui::Id::new("net-name"), Sense::click()).clicked() && dlg.focus != 2 {
        dlg.focus = 2;
        ui.ctx().request_repaint();
    }
    text_model::mouse(ui, name_text, &dlg.name, &mut dlg.name_sel, 13.0, dlg.focus == 2);
    y += 34.0;
    // .formcol > .linkbtn: the accent link that opens the rest
    let link = crate::ui::dialog::field_at(ex, y + 6.0, vec2(inner, 18.0));
    t::t(ui.painter(), pos2(ex, link.center().y), ea, if dlg.more { crate::i18n::tr("Show fewer options") } else { crate::i18n::tr("Show more options") }, 12.0, theme.accent);
    if ui.interact(link, egui::Id::new("net-more"), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
        dlg.more = !dlg.more;
    }
    y += 28.0;
    if dlg.more {
        // label.chk: a 16x16 box with the accent check
        let boxr = crate::ui::dialog::field_at(ex, y + 1.0, vec2(16.0, 16.0));
        ui.painter().rect_filled(boxr, 4.0, if dlg.sync_on { theme.accent } else { theme.track });
        ui.painter().rect_stroke(boxr, 4.0, egui::Stroke::new(1.0_f32, if dlg.sync_on { theme.accent } else { theme.line }), egui::StrokeKind::Inside);
        if dlg.sync_on {
            if let Some(tex) = cache.icon(ui.ctx(), "check", theme.accent_text, 12.0) {
                crate::icon::draw(ui.painter(), tex, Rect::from_center_size(boxr.center(), vec2(12.0, 12.0)));
            }
        }
        t::t(ui.painter(), pos2(crate::ui::layout::inset(crate::ui::layout::Edge::Start, body, 24.0), boxr.center().y), ea, crate::i18n::tr("Play another media synchronously"), 13.0, theme.text);
        let row = crate::ui::dialog::field_at(ex, y, vec2(inner, 18.0));
        if ui.interact(row, egui::Id::new("net-sync-on"), Sense::click()).clicked() {
            dlg.sync_on = !dlg.sync_on;
        }
        y += 18.0;
        t::t(ui.painter(), pos2(ex, y + 9.0), ea, crate::i18n::tr("Plays the audio of this file or URL together with the stream, for example a separate audio track."), 12.0, theme.muted);
        y += 36.0 + 6.0;
        let path = crate::ui::dialog::field_at(ex, y, vec2(inner - 90.0 - 8.0, 34.0));
        ui.painter().rect_filled(path, RADIUS, theme.track);
        ui.painter().rect_stroke(path, RADIUS, egui::Stroke::new(1.0_f32, if dlg.focus == 3 { theme.accent } else { theme.line }), egui::StrokeKind::Inside);
        let sync_text = Rect::from_min_max(pos2(path.left() + 10.0, path.top()), pos2(path.right() - 10.0, path.bottom()));
        text_model::draw_selection(ui, sync_text, &dlg.sync, &dlg.sync_sel, 13.0, theme.accent_soft);
        if dlg.sync.is_empty() {
            t::t_placeholder(ui.painter(), sync_text, crate::i18n::tr("File or URL, e.g. an audio track or dub"), 13.0, theme.dim);
        } else {
            t::t_field(ui.painter(), sync_text, &dlg.sync, 13.0, theme.text);
        }
        if dlg.focus == 3 {
            let cx = text_model::index_x(ui, sync_text, &dlg.sync, dlg.sync_sel.caret, 13.0);
            let now = ui.ctx().input(|i| i.time);
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(250));
            if (now * 2.0) as i64 % 2 == 0 {
                ui.painter().rect_filled(Rect::from_min_size(pos2(cx, path.top() + 9.0), vec2(1.0, 16.0)), 0.0, theme.text);
            }
        }
        if ui.interact(path, egui::Id::new("net-sync"), Sense::click()).clicked() && dlg.focus != 3 {
            dlg.focus = 3;
            ui.ctx().request_repaint();
        }
        text_model::mouse(ui, sync_text, &dlg.sync, &mut dlg.sync_sel, 13.0, dlg.focus == 3);
        let browse = crate::ui::dialog::field_end(body, 0.0, y, vec2(90.0, 34.0));
        let b = ui.interact(browse, egui::Id::new("net-browse"), Sense::click());
        ui.painter().rect_filled(browse, RADIUS, if b.hovered() { theme.panel3 } else { theme.panel2 });
        t::t(ui.painter(), browse.center(), Align2::CENTER_CENTER, crate::i18n::tr("Browse"), 13.0, theme.text);
        if b.clicked() {
            out = Out::Browse;
        }
    }

    // the URL box is the reference's TextEdit: its keys are the shared model's, wrapped, with Enter for a new line
    if dlg.focus == 1 {
        let out = text_model::ml_keys(ui, text, &mut dlg.urls, &mut dlg.sel, true, 13.0, text.width(), line_h);
        if out.changed {
            dlg.scroll = dlg.scroll.min((text_model::wrap(ui, &dlg.urls, text.width(), 13.0, line_h).len() as f32 * line_h - text.height()).max(0.0));
        }
    }
    // the two TextFields take the typing while they have the focus, through the same model the search fields use
    if dlg.focus == 2 {
        text_model::keys(ui, &mut dlg.name, &mut dlg.name_sel, true, false);
    } else if dlg.focus == 3 {
        let out = text_model::keys(ui, &mut dlg.sync, &mut dlg.sync_sel, true, false);
        if out.changed {
            // onTextChanged: `dlg.syncOn = !!text.trim()`
            dlg.sync_on = !dlg.sync.trim().is_empty();
        }
    }

    // the foot
    let rule = Rect::from_min_size(pos2(rect.left(), rect.bottom() - 57.0), vec2(rect.width(), 1.0));
    ui.painter().rect_filled(rule, 0.0, theme.line);
    let foot = Rect::from_min_size(pos2(rect.left(), rect.bottom() - 56.0), vec2(rect.width(), 56.0));
    // the foot is a space-between row: Cancel at the leading edge, the primary Open at the trailing one - the
    // reference's own order, read from the other side in yPlayerRTL
    let cancel = crate::ui::dialog::field_at(crate::ui::layout::inset(crate::ui::layout::Edge::Start, foot, 18.0), foot.center().y - 16.0, vec2(90.0, 32.0));
    let open = crate::ui::dialog::field_end(foot, 18.0, foot.center().y - 16.0, vec2(90.0, 32.0));
    let c = ui.interact(cancel, egui::Id::new("net-cancel"), Sense::click());
    ui.painter().rect_filled(cancel, RADIUS, if c.hovered() { theme.panel3 } else { theme.panel2 });
    t::t(ui.painter(), cancel.center(), Align2::CENTER_CENTER, crate::i18n::tr("Cancel"), 13.0, theme.text);
    let o = ui.interact(open, egui::Id::new("net-open"), Sense::click());
    ui.painter().rect_filled(open, RADIUS, if o.hovered() { theme.accent2() } else { theme.accent });
    t::t(ui.painter(), open.center(), Align2::CENTER_CENTER, crate::i18n::tr("Open"), 13.0, theme.accent_text);
    let c_hit = c.clicked();
    let o_hit = o.clicked();
    let _ = c.on_hover_cursor(egui::CursorIcon::PointingHand);
    let _ = o.on_hover_cursor(egui::CursorIcon::PointingHand);
    if c_hit {
        out = Out::Close;
    }
    if o_hit {
        out = Out::Open;
    }
    // the URL box's EditMenu, over the dialog (Network.qml attaches it to the box)
    if let Some((at, sub)) = dlg.edit_menu {
        let mut open_sub = sub;
        let closed = text_model::edit_menu(ui, cache, theme, at, &mut dlg.urls, &mut dlg.sel, false, false, &mut open_sub);
        if closed {
            dlg.edit_menu = None;
        } else {
            dlg.edit_menu = Some((at, open_sub));
        }
    }
    // Escape closes it (DialogBox: CloseOnEscape)
    if ui.ctx().input(|i| i.key_pressed(egui::Key::Escape)) {
        out = Out::Close;
    }
    // DialogBox.qml: CloseOnPressOutside - a press on the scrim around the panel closes the dialog
    if _blocker.clicked() {
        out = Out::Close;
    }
    out
}
