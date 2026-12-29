// dialogs/AddChannels.qml: the link to an .m3u list, or a file, and an optional name - in DialogBox.qml's frame.
// 520 wide; head "Add a channel list"; body padding 18; the foot's Cancel / Add.
use egui::{pos2, vec2, Align2, Color32, Rect, Sense, Ui};

use crate::controls::t;
use crate::icon::IconCache;
use crate::theme::Theme;
use crate::ui::text_model;

pub struct AddChannels {
    pub open: bool,
    pub source: String,
    pub name: String,
    /// which field takes the keys: 0 the link, 1 the name
    pub focus: u8,
    /// the two fields' carets and selections (TextField.qml, through text_model.rs)
    pub source_sel: text_model::Sel,
    pub name_sel: text_model::Sel,
    /// AddChannels.qml onOpened: `where.input.selectAll()` on the link it filled in from the clipboard
    pub select_all: bool,
}

impl Default for AddChannels {
    fn default() -> Self {
        Self {
            open: false,
            source: String::new(),
            name: String::new(),
            focus: 0,
            source_sel: text_model::Sel::default(),
            name_sel: text_model::Sel::default(),
            select_all: false,
        }
    }
}

/// AddChannels.qml onOpened: `/^https?:\/\/\S*\.m3u\S*$/i` - a link to a list, and nothing else, is taken from the
/// clipboard and put in the link field.
fn is_m3u_link(s: &str) -> bool {
    let lower = s.to_ascii_lowercase();
    let scheme = lower.starts_with("http://") || lower.starts_with("https://");
    scheme && !s.chars().any(char::is_whitespace) && lower.contains(".m3u")
}

impl AddChannels {
    /// ChannelsView.qml:30 addList(): the dialog opens with the link field focused, and a channel-list link that
    /// is on the clipboard already in it and selected (typing replaces it).
    pub fn open_now(&mut self) {
        self.open = true;
        self.source.clear();
        self.name.clear();
        self.focus = 0;
        self.select_all = false;
        self.source_sel = text_model::Sel::default();
        self.name_sel = text_model::Sel::default();
        if let Ok(mut cb) = arboard::Clipboard::new() {
            if let Ok(t) = cb.get_text() {
                let t = t.trim().to_string();
                if is_m3u_link(&t) {
                    self.source = t;
                    self.select_all = true;
                }
            }
        }
    }
}

/// A TextField.qml: the track, the accent border while it has the focus, the selection, the text (or the
/// placeholder), the caret and the click. Returns true when the click landed in it.
fn text_field(ui: &mut Ui, theme: &Theme, rect: Rect, id: &str, value: &str, sel: &text_model::Sel, focused: bool, placeholder: &str) -> bool {
    ui.painter().rect_filled(rect, crate::theme::RADIUS, theme.track);
    ui.painter().rect_stroke(rect, crate::theme::RADIUS, egui::Stroke::new(1.0_f32, if focused { theme.accent } else { theme.line }), egui::StrokeKind::Inside);
    let text = Rect::from_min_max(pos2(rect.left() + 10.0, rect.top()), pos2(rect.right() - 10.0, rect.bottom()));
    text_model::draw_selection(ui, text, value, sel, 13.0, theme.accent_soft);
    if value.is_empty() {
        t::t_placeholder(ui.painter(), text, placeholder, 13.0, theme.dim);
    } else {
        t::t_field(ui.painter(), text, value, 13.0, theme.text);
    }
    if focused {
        let cx = text_model::index_x(ui, text, value, sel.caret, 13.0);
        let now = ui.ctx().input(|i| i.time);
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(250));
        if (now * 2.0) as i64 % 2 == 0 {
            ui.painter().rect_filled(Rect::from_min_size(pos2(cx, rect.top() + 8.0), vec2(1.0, 15.0)), 0.0, theme.text);
        }
    }
    ui.interact(rect, egui::Id::new(id), Sense::click()).clicked()
}

fn text_rect(rect: Rect) -> Rect {
    Rect::from_min_max(pos2(rect.left() + 10.0, rect.top()), pos2(rect.right() - 10.0, rect.bottom()))
}

pub enum Out {
    None,
    Close,
    Browse,
    /// the link (or file) and the optional name
    Add(String, String),
}

pub fn show(ui: &mut Ui, cache: &mut IconCache, theme: &Theme, screen: Rect, dlg: &mut AddChannels) -> Out {
    let mut out = Out::None;
    let _blocker = ui.interact(screen, egui::Id::new("addch-scrim"), Sense::click());
    ui.painter().rect_filled(screen, 0.0, Color32::from_black_alpha(153));
    let w = 520.0_f32.min(screen.width() - 32.0);
    let inner = w - 36.0;
    let hint = "An .m3u list, for example from your TV or internet provider. yPlayer loads a link again once a day. Only use lists whose channels you may watch.";
    let hint_galley = ui.painter().layout(hint.to_string(), t::font(12.0), theme.muted, inner);
    // label 18 + 6, the field row 32, 6, the hint, 8, the Name row 18 + 6, the name field 32
    let body = 18.0 + 6.0 + 32.0 + 6.0 + hint_galley.size().y + 8.0 + 18.0 + 6.0 + 32.0;
    let h = 50.0 + 18.0 + body + 18.0 + 1.0 + 56.0;
    let rect = Rect::from_center_size(screen.center(), vec2(w, h));
    // DialogBox.qml: closePolicy: C.Popup.CloseOnEscape | C.Popup.CloseOnPressOutside. The panel takes its own
    // presses, so the scrim is left holding only the presses around it.
    let _panel = ui.interact(rect, egui::Id::new("addch-panel"), Sense::click());
    let rect = crate::ui::panel::surface(ui, theme, rect, 10.0, theme.panel, theme.line);
    // DialogBox.qml's head, from the one place that draws it: the title at the panel's leading edge and the close
    // mark at its trailing one
    let head = Rect::from_min_size(rect.min, vec2(rect.width(), 50.0));
    if crate::ui::dialog::head(ui, cache, theme, rect, crate::i18n::tr("Add a channel list"), 13.0, theme.text2) {
        out = Out::Close;
    }
    let (left, la) = crate::ui::dialog::edge(rect, 18.0);
    let mut y = head.bottom() + 18.0;
    // "Link or file", DemiBold in the text colour
    t::t(ui.painter(), pos2(left, y + 9.0), la, crate::i18n::tr("Link or file"), 13.0, theme.text);
    y += 18.0 + 6.0;
    // the field and the Browse button 8 to its right
    let browse = crate::ui::dialog::field_end(rect, 18.0, y, vec2(90.0, 32.0));
    let field = crate::ui::dialog::field_at(left, y, vec2(inner - 90.0 - 8.0, 32.0));
    // onOpened: the link filled in from the clipboard is selected, so the first thing typed replaces it
    if dlg.select_all {
        dlg.source_sel.anchor = 0;
        dlg.source_sel.caret = dlg.source.chars().count();
        dlg.select_all = false;
    }
    if text_field(ui, theme, field, "addch-where", &dlg.source, &dlg.source_sel, dlg.focus == 0, "https://…/playlist.m3u") && dlg.focus != 0 {
        dlg.focus = 0;
        ui.ctx().request_repaint();
    }
    text_model::mouse(ui, text_rect(field), &dlg.source, &mut dlg.source_sel, 13.0, dlg.focus == 0);
    let b = ui.interact(browse, egui::Id::new("addch-browse"), Sense::click());
    // Button.qml kind: "ghost" - no background and no border until it is hovered, its label Theme.text2 in the
    // DemiBold face Button.qml:37 gives every kind but the plain one
    if b.hovered() {
        ui.painter().rect_filled(browse, crate::theme::RADIUS, theme.panel2);
    }
    t::t_bold(ui.painter(), browse.center(), Align2::CENTER_CENTER, crate::i18n::tr("Browse"), 13.0, theme.text2);
    if b.clicked() {
        out = Out::Browse;
    }
    let _ = b.on_hover_cursor(egui::CursorIcon::PointingHand);
    y += 32.0 + 6.0;
    let hint_x = if crate::ui::layout::Edge::Start.is_left() { left } else { left - hint_galley.size().x };
    ui.painter().galley(pos2(hint_x, y), hint_galley.clone(), theme.muted);
    y += hint_galley.size().y + 8.0;
    t::t(ui.painter(), pos2(left, y + 9.0), la, crate::i18n::tr("Name"), 13.0, theme.text);
    let name_w = crate::ui::layout::text_width(ui, crate::i18n::tr("Name"), t::font(13.0));
    let name_x = crate::ui::layout::inset(crate::ui::layout::Edge::Start, rect, 18.0 + name_w + 4.0);
    t::t(ui.painter(), pos2(name_x, y + 9.0), la, crate::i18n::tr("(optional)"), 12.0, theme.muted);
    y += 18.0 + 6.0;
    let name_field = crate::ui::dialog::field_at(left, y, vec2(inner, 32.0));
    if text_field(ui, theme, name_field, "addch-name", &dlg.name, &dlg.name_sel, dlg.focus == 1, "") && dlg.focus != 1 {
        dlg.focus = 1;
        ui.ctx().request_repaint();
    }
    text_model::mouse(ui, text_rect(name_field), &dlg.name, &mut dlg.name_sel, 13.0, dlg.focus == 1);
    // the keys go to the field that has the focus: TextField.qml's own, from the shared model (caret, selection,
    // Home/End, Ctrl+A/C/X/V, Backspace, Delete)
    if dlg.focus == 0 {
        text_model::keys(ui, &mut dlg.source, &mut dlg.source_sel, true, false);
    } else {
        text_model::keys(ui, &mut dlg.name, &mut dlg.name_sel, true, false);
    }
    // AddChannels.qml: `onAccepted: if (text.trim()) dlg.done(...)` - Enter submits only when the link is not blank
    let enter = ui.ctx().input(|i| i.key_pressed(egui::Key::Enter));
    let accepted = enter && !dlg.source.trim().is_empty();
    // the key belongs to the dialog: a QML popup takes it, so the window behind it never sees the Enter that
    // submitted the link (the port let it through, and the player's own Enter started the last file)
    if enter {
        ui.ctx().input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Enter));
    }

    // the foot
    ui.painter().rect_filled(Rect::from_min_size(pos2(rect.left(), rect.bottom() - 57.0), vec2(rect.width(), 1.0)), 0.0, theme.line);
    let foot = Rect::from_min_size(pos2(rect.left(), rect.bottom() - 56.0), vec2(rect.width(), 56.0));
    let cancel = crate::ui::dialog::field_at(crate::ui::layout::inset(crate::ui::layout::Edge::Start, foot, 18.0), foot.center().y - 16.0, vec2(90.0, 32.0));
    let add = crate::ui::dialog::field_end(foot, 18.0, foot.center().y - 16.0, vec2(90.0, 32.0));
    let c = ui.interact(cancel, egui::Id::new("addch-cancel"), Sense::click());
    ui.painter().rect_filled(cancel, crate::theme::RADIUS, if c.hovered() { theme.panel3 } else { theme.panel2 });
    t::t(ui.painter(), cancel.center(), Align2::CENTER_CENTER, crate::i18n::tr("Cancel"), 13.0, theme.text);
    let a = ui.interact(add, egui::Id::new("addch-add"), Sense::click());
    ui.painter().rect_filled(add, crate::theme::RADIUS, if a.hovered() { theme.accent2() } else { theme.accent });
    t::t(ui.painter(), add.center(), Align2::CENTER_CENTER, crate::i18n::tr("Add"), 13.0, theme.accent_text);
    let c_hit = c.clicked();
    let a_hit = a.clicked();
    let _ = c.on_hover_cursor(egui::CursorIcon::PointingHand);
    let _ = a.on_hover_cursor(egui::CursorIcon::PointingHand);
    if c_hit {
        out = Out::Close;
    }
    if a_hit || accepted {
        out = Out::Add(dlg.source.clone(), dlg.name.clone());
    }
    if ui.ctx().input(|i| i.key_pressed(egui::Key::Escape)) {
        ui.ctx().input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape));
        out = Out::Close;
    }
    // DialogBox.qml: CloseOnPressOutside - a press on the scrim around the panel closes the dialog
    if _blocker.clicked() {
        out = Out::Close;
    }
    out
}
