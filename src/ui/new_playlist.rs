// dialogs/NewPlaylist.qml: "New playlist" - a name, a cover and files. DialogBox.qml is the frame: a centred
// panel on a dark scrim, a 50px head on bg2 with the title and a close mark, the body 18 in, a 1px line, and a
// 56px foot with the buttons 18 in (Cancel on the left, the primary Save on the right).
use egui::{pos2, vec2, Align2, Color32, Rect, Sense, Ui};

use crate::controls::t;
use crate::icon::IconCache;
use crate::theme::{Theme, RADIUS};

pub const MAX_WIDTH: f32 = 560.0;

#[derive(Default)]
pub struct NewPlaylist {
    pub open: bool,
    pub name: String,
    /// TextInput's caret and selection, from the shared model: the reference's field takes Ctrl+A/C/X/V, the arrows
    /// and Delete, and its own inline loop here only ever took typed characters and Backspace
    pub name_sel: crate::ui::text_model::Sel,
    pub cover: String,
    pub files: Vec<std::path::PathBuf>,
    pub focus: bool,
}

pub enum Out {
    None,
    Close,
    Save,
    PickFiles,
    PickCover,
}

pub fn show(ui: &mut Ui, cache: &mut IconCache, theme: &Theme, screen: Rect, dlg: &mut NewPlaylist, thumbs: &mut crate::ui::thumbs::Thumbs) -> Out {
    let mut out = Out::None;
    // the scrim takes every click, so nothing behind the dialog can be used while it is open
    let _blocker = ui.interact(screen, egui::Id::new("newpl-scrim"), Sense::click());
    ui.painter().rect_filled(screen, 0.0, Color32::from_black_alpha(153));

    let w = MAX_WIDTH.min(screen.width() - 32.0);
    let pad = 18.0;
    let inner = w - 2.0 * pad;
    let line = if dlg.files.is_empty() { "" } else { "" };
    let _ = line;
    // the body's height, measured the way the reference lays it out: details, the file picker, then the list
    let zone_h = if dlg.files.is_empty() { 130.0 } else { 70.0 };
    let list_h = dlg.files.len().min(4) as f32 * 18.0;
    // the body, top to bottom: the details heading, the muted line, the name field, the gap, the files heading,
    // its line, the drop zone, the chosen files, then the padding again
    let body_h = 18.0 + 18.0 + 6.0 + 18.0 + 4.0 + 34.0 + 8.0 + 18.0 + 18.0 + zone_h + list_h + 18.0;
    let h = 50.0 + body_h + 1.0 + 56.0;
    let rect = Rect::from_center_size(screen.center(), vec2(w, h));
    // DialogBox.qml: closePolicy: C.Popup.CloseOnEscape | C.Popup.CloseOnPressOutside. The panel takes its own
    // presses, so the scrim is left holding only the presses around it.
    let _panel = ui.interact(rect, egui::Id::new("newpl-panel"), Sense::click());
    let rect = crate::ui::panel::surface(ui, theme, rect, 10.0, theme.panel, theme.line);

    // the head
    // DialogBox.qml's head, from the one place that draws it
    let head = Rect::from_min_size(rect.min, vec2(rect.width(), 50.0));
    if crate::ui::dialog::head(ui, cache, theme, rect, crate::i18n::tr("New playlist"), 13.0, theme.text2) {
        out = Out::Close;
    }

    // the body
    let body = Rect::from_min_max(pos2(rect.left() + pad, head.bottom() + pad), pos2(rect.right() - pad, rect.bottom() - 57.0 - pad));
    let (ex, ea) = crate::ui::dialog::edge(body, 0.0);
    let mut y = body.top();
    t::t(ui.painter(), pos2(ex, y + 8.0), ea, crate::i18n::tr("Playlist details"), 13.0, theme.text);
    y += 18.0 + 6.0;
    // the name column, and the 78x78 cover tile 90 in from the right edge
    let col_w = inner - 90.0;
    t::t(ui.painter(), pos2(ex, y + 8.0), ea, crate::i18n::tr("The playlist will be saved and shown with this name and cover."), 12.0, theme.muted);
    let field = crate::ui::dialog::field_at(ex, y + 22.0, vec2(col_w, 34.0));
    ui.painter().rect_filled(field, RADIUS, theme.track);
    ui.painter().rect_stroke(field, RADIUS, egui::Stroke::new(1.0_f32, if dlg.focus { theme.accent } else { theme.line }), egui::StrokeKind::Inside);
    let field_inner = Rect::from_min_max(pos2(field.left() + 10.0, field.top()), pos2(field.right() - 10.0, field.bottom()));
    if dlg.name.is_empty() {
        t::t_placeholder(ui.painter(), field_inner, crate::i18n::tr("e.g. Favorite songs"), 13.0, theme.dim);
    } else {
        t::t_field(ui.painter(), field_inner, &dlg.name, 13.0, theme.text);
    }
    // TextField.qml's caret: it sits where the next character goes, so at the right edge of a right-to-left name
    if dlg.focus && !dlg.name.is_empty() {
        let caret_x = t::field_caret_x(ui.painter(), field_inner, &dlg.name, 13.0);
        let now = ui.ctx().input(|i| i.time);
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(250));
        if (now * 2.0) as i64 % 2 == 0 {
            ui.painter().rect_filled(Rect::from_min_size(pos2(caret_x, field.top() + 9.0), vec2(1.0, 16.0)), 0.0, theme.text);
        }
    }
    if ui.interact(field, egui::Id::new("newpl-name"), Sense::click()).clicked() {
        dlg.focus = true;
    }
    crate::ui::text_model::mouse(ui, field_inner, &dlg.name, &mut dlg.name_sel, 13.0, dlg.focus);
    // TextField.qml's own keys, from the shared model (caret, selection, Home/End, Ctrl+A/C/X/V, Backspace, Delete)
    if dlg.focus {
        let _ = crate::ui::text_model::keys(ui, &mut dlg.name, &mut dlg.name_sel, true, false);
    }
    // the cover tile
    let cover = crate::ui::dialog::field_end(body, 0.0, y, vec2(78.0, 78.0));
    let cover_resp = ui.interact(cover, egui::Id::new("newpl-cover"), Sense::click());
    // NewPlaylist.qml:29: the box's border is the accent while the pointer is on it
    ui.painter().rect_filled(cover, 8.0, theme.track);
    ui.painter().rect_stroke(cover, 8.0, egui::Stroke::new(1.0_f32, if cover_resp.hovered() { theme.accent } else { theme.line }), egui::StrokeKind::Inside);
    if dlg.cover.is_empty() {
        // NewPlaylist.qml:54: the plus turns Theme.text while the pointer is on the box
        if let Some(tex) = cache.icon(ui.ctx(), "plus", if cover_resp.hovered() { theme.text } else { theme.muted }, 20.0) {
            crate::icon::draw(ui.painter(), tex, Rect::from_center_size(cover.center(), vec2(20.0, 20.0)));
        }
    } else {
        // NewPlaylist.qml:28-29: `Image { anchors.fill: parent; source: dlg.cover; fillMode: Image.PreserveAspectCrop;
        // visible: dlg.cover !== "" }` - the picture fills the 78x78 tile, cropped to it, and the plus is hidden.
        // The tile has `clip: true`, so the crop stays inside its rounded corners.
        if let Some(tex) = thumbs.texture(ui, &dlg.cover) {
            let size = tex.size_vec2();
            let scale = (cover.width() / size.x).max(cover.height() / size.y);
            let full = Rect::from_center_size(cover.center(), size * scale);
            ui.painter().with_clip_rect(cover).image(tex.id(), full, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), egui::Color32::WHITE);
        }
    }
    if cover_resp.clicked() {
        out = Out::PickCover;
    }
    y += 78.0 + 8.0;

    // the files
    t::t(ui.painter(), pos2(ex, y + 8.0), ea, crate::i18n::tr("Select files"), 13.0, theme.text);
    y += 18.0;
    t::t(ui.painter(), pos2(ex, y + 8.0), ea, crate::i18n::tr("These files will be added to the playlist."), 12.0, theme.muted);
    y += 18.0;
    let zone = crate::ui::dialog::field_at(ex, y, vec2(inner, zone_h));
    ui.painter().rect_filled(zone, 8.0, theme.track);
    // the dashed outline, 3 on 3 off (ShapePath DashLine in the reference)
    let (l, tt, r, b) = (zone.left() + 0.5, zone.top() + 0.5, zone.right() - 0.5, zone.bottom() - 0.5);
    let zone_resp = ui.interact(zone, egui::Id::new("newpl-zone"), Sense::click());
    // NewPlaylist.qml:45: the dashed outline is the accent while the pointer is on the zone (or a drag is over it)
    let stroke = egui::Stroke::new(1.0_f32, if zone_resp.hovered() { theme.accent } else { theme.line });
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
    dash(pos2(l, tt), pos2(r, tt));
    dash(pos2(r, tt), pos2(r, b));
    dash(pos2(r, b), pos2(l, b));
    dash(pos2(l, b), pos2(l, tt));
    let label = if dlg.files.is_empty() { crate::i18n::tr("Drag files here or click to choose them") } else { crate::i18n::tr("Click to choose more files") };
    // NewPlaylist.qml:53-60: the zone's contents are ONE column - the line, 10 of space, then the 30x30 plus tile -
    // and the column is centred in the zone. Its height is 18 + 10 + 30 = 58, so the line's centre sits 20 above the
    // zone's centre and the tile's centre 14 below it, with the 10 between the line's bottom and the tile's top. The
    // tile is drawn in both states, as the reference draws it. (Before this the line was 6 above the centre and the
    // tile 16 below, which put the tile's top 2 INSIDE the line: the "+" sat on the writing.)
    t::t(ui.painter(), pos2(zone.center().x, zone.center().y - 20.0), Align2::CENTER_CENTER, label, 13.0, theme.muted);
    let plus = Rect::from_center_size(pos2(zone.center().x, zone.center().y + 14.0), vec2(30.0, 30.0));
    ui.painter().rect_filled(plus, RADIUS, theme.panel2);
    if let Some(tex) = cache.icon(ui.ctx(), "plus", if zone_resp.hovered() { theme.text } else { theme.muted }, 16.0) {
        crate::icon::draw(ui.painter(), tex, Rect::from_center_size(plus.center(), vec2(16.0, 16.0)));
    }
    if zone_resp.clicked() {
        out = Out::PickFiles;
    }
    y += zone_h;
    for (i, f) in dlg.files.iter().take(4).enumerate() {
        let name = f.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        let r = Rect::from_min_size(pos2(body.left(), y + i as f32 * 18.0), vec2(inner, 18.0));
        t::t_elided(ui.painter(), r, Align2::LEFT_CENTER, &name, 12.0, theme.muted);
    }

    // the foot
    let rule = Rect::from_min_size(pos2(rect.left(), rect.bottom() - 57.0), vec2(rect.width(), 1.0));
    ui.painter().rect_filled(rule, 0.0, theme.line);
    let foot = Rect::from_min_size(pos2(rect.left(), rect.bottom() - 56.0), vec2(rect.width(), 56.0));
    // DialogBox.qml:44-63: the foot is one RowLayout, anchored 18 in from each side, the buttons in the order the
    // dialog declares them (Cancel first, the primary second) with a fill-width gap between them. Qt lays a Row out
    // in the interface's own direction, and her interface is right to left, so the first button takes the trailing
    // edge (right) and the primary the leading one (left) - the same sides the Ask dialog uses. Before this the two
    // were swapped here: this dialog put the primary at the trailing edge while the Ask put it at the leading one.
    let cancel = crate::ui::dialog::field_at(crate::ui::layout::inset(crate::ui::layout::Edge::Start, foot, 18.0), foot.center().y - 16.0, vec2(90.0, 32.0));
    let save = crate::ui::dialog::field_end(foot, 18.0, foot.center().y - 16.0, vec2(90.0, 32.0));
    let c = ui.interact(cancel, egui::Id::new("newpl-cancel"), Sense::click());
    ui.painter().rect_filled(cancel, RADIUS, if c.hovered() { theme.panel3 } else { theme.panel2 });
    t::t(ui.painter(), cancel.center(), Align2::CENTER_CENTER, crate::i18n::tr("Cancel"), 13.0, theme.text);
    let s = ui.interact(save, egui::Id::new("newpl-save"), Sense::click());
    ui.painter().rect_filled(save, RADIUS, if s.hovered() { theme.accent2() } else { theme.accent });
    t::t(ui.painter(), save.center(), Align2::CENTER_CENTER, crate::i18n::tr("Save"), 13.0, theme.accent_text);
    let c_hit = c.clicked();
    let s_hit = s.clicked();
    let _ = c.on_hover_cursor(egui::CursorIcon::PointingHand);
    let _ = s.on_hover_cursor(egui::CursorIcon::PointingHand);
    if c_hit {
        out = Out::Close;
    }
    if s_hit {
        out = Out::Save;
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
