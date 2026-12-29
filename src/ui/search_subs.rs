// dialogs/SearchSubs.qml - "Search subtitles online": OpenSubtitles.com by title and languages, plus the file's own
// hash, and a login form for the free account a download needs. DialogBox.qml is the frame: a centred panel on a dark
// scrim, a 50px head on bg2, the body 18 in, a 1px line, and a 56px foot with the buttons 18 in.
//
// The key rule is the reference's own (qt/src/subtitles.cpp:55-60): OPENSUBTITLES_API_KEY, else keys.json beside the
// program under "opensubtitles". With neither, the dialog shows the reference's own "Online subtitle search is not
// available in this build." state and hides the account block (SearchSubs.qml: `visible: dlg.subs.online`).
use egui::{pos2, vec2, Align2, Color32, Rect, Sense, Ui};

use crate::controls::t;
use crate::icon::IconCache;
use crate::open_subs::{self, Err as OsErr};
use crate::theme::{Theme, RADIUS};
use crate::ui::layout::{self, Dir, Edge};
use crate::ui::text_model;

pub const MAX_WIDTH: f32 = 720.0;

/// The reference's strings, word for word (SearchSubs.qml `errors` and its status lines).
pub const E_NOKEY: &str = "Online subtitle search is not available in this build.";
pub const E_UNKNOWN_LANG: &str = "Unknown language. Use two-letter codes like en or nl.";
pub const E_SEARCHING: &str = "Searching…";
pub const E_NONE: &str = "No subtitles found. Try a shorter title or another language.";
pub const E_LOGGING_IN: &str = "Logging in…";

/// `subs.online`: a key is there, so the dialog can search. Downloading needs the account below.
pub fn online() -> bool {
    open_subs::key().is_some()
}

/// The API key, from the reference's own rule.
pub fn key() -> Option<String> {
    open_subs::key()
}

/// One row of SearchSubs.qml's `.osresults` model, field for field.
#[derive(Clone, Default)]
pub struct Row {
    pub name: String,
    pub file: String,
    pub lang: String,
    pub title: String,
    pub year: String,
    pub downloads: u64,
    /// `match`: the subtitle's own hash fits the playing file
    pub fits: bool,
    /// `hi`: hearing-impaired
    pub hi: bool,
    pub file_id: u64,
}

/// SearchSubs.qml:66: the languages field starts from the preferred language, or the locale's two letters.
pub fn langs_for(preferred: &str) -> String {
    let codes = crate::subtitles::lang_codes(preferred).join(", ");
    if !codes.is_empty() {
        return codes;
    }
    // Qt.locale().name.slice(0, 2): the environment's language, "en_US.UTF-8" -> "en"
    for var in ["LC_ALL", "LC_MESSAGES", "LANG"] {
        if let Ok(v) = std::env::var(var) {
            let v = v.trim();
            if v.len() >= 2 && v.as_bytes()[0].is_ascii_alphabetic() && v.as_bytes()[1].is_ascii_alphabetic() {
                return v[..2].to_lowercase();
            }
        }
    }
    "en".to_string()
}

/// What a worker thread reports back: the reference's `searched` / `downloaded` / `loggedIn` signals.
enum Msg {
    Searched(Result<Vec<Row>, OsErr>),
    Downloaded(Result<(std::path::PathBuf, Option<u64>), OsErr>),
    LoggedIn(Result<(), OsErr>),
}

pub struct SearchSubs {
    pub open: bool,
    pub title: String,
    pub langs: String,
    pub status: String,
    pub results: Vec<Row>,
    /// the row being downloaded, -1 when none (SearchSubs.qml `busy`)
    pub busy: i32,
    /// which field has the keyboard: 0 the title, 1 the languages, 2 the user, 3 the password
    pub focus: usize,
    pub src: String,
    pub session: open_subs::Session,
    pub user_in: String,
    pub pass_in: String,
    /// where the caret and the selection are in each field: the title, the languages, the user, the password
    pub title_sel: text_model::Sel,
    pub langs_sel: text_model::Sel,
    pub user_sel: text_model::Sel,
    pub pass_sel: text_model::Sel,
    pub login_msg: String,
    /// how far the results list is scrolled (the reference's ListView ScrollBar)
    pub scroll: f32,
    rx: Option<std::sync::mpsc::Receiver<Msg>>,
}

impl Default for SearchSubs {
    fn default() -> Self {
        Self {
            open: false,
            title: String::new(),
            langs: String::new(),
            status: String::new(),
            results: Vec::new(),
            busy: -1,
            focus: 0,
            src: String::new(),
            session: open_subs::Session::load(),
            user_in: String::new(),
            pass_in: String::new(),
            title_sel: text_model::Sel::default(),
            langs_sel: text_model::Sel::default(),
            user_sel: text_model::Sel::default(),
            pass_sel: text_model::Sel::default(),
            login_msg: String::new(),
            scroll: 0.0,
            rx: None,
        }
    }
}

pub enum Out {
    None,
    Close,
    /// `ctl.sb.addFile(r.file, true)`: the downloaded subtitle becomes the subtitle of what plays
    Loaded(std::path::PathBuf, Option<u64>),
}

/// A TextField.qml through the shared model: the track, the accent border while it has the focus, the selection,
/// the text (or the placeholder), the caret, the click, and the keys (Ctrl+C/X/V, Home/End, Delete, and the arrow
/// keys). `password` is `input.echoMode: TextInput.Password`: the field shows one dot per character and the model
/// turns its copy and its menu off.
pub(crate) fn field(ui: &mut Ui, theme: &Theme, id: &str, rect: Rect, text: &mut String, sel: &mut text_model::Sel, focused: bool, placeholder: &str, password: bool) {
    let resp = ui.interact(rect, egui::Id::new(id), Sense::click());
    let _ = resp.on_hover_cursor(egui::CursorIcon::Text);
    // TextField.qml: `color: Theme.track; border.width: 1; border.color: activeFocus ? accent : line`
    ui.painter().rect_filled(rect, RADIUS, theme.track);
    ui.painter().rect_stroke(rect, RADIUS, egui::Stroke::new(1.0_f32, if focused { theme.accent } else { theme.line }), egui::StrokeKind::Inside);
    let inner = Rect::from_min_max(pos2(rect.left() + 10.0, rect.top()), pos2(rect.right() - 10.0, rect.bottom()));
    // what the field shows, which is also what the selection and the caret are measured against
    let shown: String = if password { "•".repeat(text.chars().count()) } else { text.clone() };
    text_model::draw_selection(ui, inner, &shown, sel, 13.0, theme.accent_soft);
    if text.is_empty() {
        t::t_placeholder(ui.painter(), inner, placeholder, 13.0, theme.dim);
    } else {
        t::t_field(ui.painter(), inner, shown.as_str(), 13.0, theme.text);
    }
    if focused && !text.is_empty() {
        let caret_x = text_model::index_x(ui, inner, &shown, sel.caret, 13.0);
        let now = ui.ctx().input(|i| i.time);
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(250));
        if (now * 2.0) as i64 % 2 == 0 {
            ui.painter().rect_filled(Rect::from_min_size(pos2(caret_x, rect.top() + 9.0), vec2(1.0, 16.0)), 0.0, theme.text);
        }
    }
    text_model::mouse(ui, inner, &shown, sel, 13.0, focused);
    text_model::keys(ui, text, sel, focused, password);
}

/// The status the dialog shows when it opens, before anything is typed: the reference runs `run()` on open, which
/// says "not available in this build" when there is no key (SearchSubs.qml `onOpened: run()`).
pub fn status_on_open() -> String {
    if online() {
        String::new()
    } else {
        crate::i18n::tr(E_NOKEY).to_string()
    }
}

/// SearchSubs.qml `run()`.
pub(crate) fn run(dlg: &mut SearchSubs) {
    let Some(key) = open_subs::key() else {
        dlg.status = crate::i18n::tr(E_NOKEY).to_string();
        return;
    };
    let codes = crate::subtitles::lang_codes(&dlg.langs);
    if !dlg.langs.trim().is_empty() && codes.is_empty() {
        dlg.status = crate::i18n::tr(E_UNKNOWN_LANG).to_string();
        return;
    }
    if !codes.is_empty() {
        dlg.langs = codes.join(", ");
    }
    dlg.status = crate::i18n::tr(E_SEARCHING).to_string();
    dlg.results.clear();
    let (tx, rx) = std::sync::mpsc::channel();
    dlg.rx = Some(rx);
    let session = dlg.session.clone();
    let query = dlg.title.trim().to_string();
    let langs = codes.join(",");
    let src = dlg.src.clone();
    std::thread::spawn(move || {
        let r = open_subs::search(&session, &key, &query, &langs, &src);
        let _ = tx.send(Msg::Searched(r));
    });
}

pub(crate) fn start_download(dlg: &mut SearchSubs, index: usize) {
    let Some(key) = open_subs::key() else {
        dlg.status = crate::i18n::tr(E_NOKEY).to_string();
        return;
    };
    let Some(row) = dlg.results.get(index).cloned() else { return };
    dlg.busy = index as i32;
    let (tx, rx) = std::sync::mpsc::channel();
    dlg.rx = Some(rx);
    let mut session = dlg.session.clone();
    let src = dlg.src.clone();
    std::thread::spawn(move || {
        let r = open_subs::download(&mut session, &key, row.file_id, &src, &row.lang);
        let _ = tx.send(Msg::Downloaded(r));
    });
}

pub(crate) fn start_login(dlg: &mut SearchSubs) {
    let Some(key) = open_subs::key() else {
        dlg.status = crate::i18n::tr(E_NOKEY).to_string();
        return;
    };
    dlg.login_msg = E_LOGGING_IN.to_string();
    let (tx, rx) = std::sync::mpsc::channel();
    dlg.rx = Some(rx);
    let mut session = dlg.session.clone();
    let user = dlg.user_in.trim().to_string();
    let pass = dlg.pass_in.clone();
    std::thread::spawn(move || {
        let r = open_subs::login(&mut session, &key, &user, &pass);
        let _ = tx.send(Msg::LoggedIn(r));
    });
}

impl SearchSubs {
    /// What the login worker has reported since the last frame. The account block on the settings page and the
    /// dialog share one state, so the answer is taken where it is drawn: a message that is not the login's is put
    /// back for the dialog, which is the one that started it.
    pub fn poll_login(&mut self) {
        let Some(rx) = self.rx.take() else { return };
        let mut keep = true;
        while let Ok(m) = rx.try_recv() {
            keep = false;
            match m {
                Msg::LoggedIn(Ok(())) => {
                    self.session = open_subs::Session::load();
                    self.pass_in.clear();
                    self.login_msg.clear();
                    self.status.clear();
                }
                Msg::LoggedIn(Err(e)) => self.login_msg = open_subs::error_text(&e),
                other => {
                    // the dialog's own traffic: back in the channel for show() to take next frame
                    let (tx, rx2) = std::sync::mpsc::channel();
                    let _ = tx.send(other);
                    drop(tx);
                    self.rx = Some(rx2);
                    return;
                }
            }
        }
        if keep {
            self.rx = Some(rx);
        }
    }
}

pub fn show(ui: &mut Ui, cache: &mut IconCache, theme: &Theme, screen: Rect, dlg: &mut SearchSubs) -> Out {
    let mut out = Out::None;

    // what the worker threads have reported since the last frame
    if let Some(rx) = dlg.rx.take() {
        let mut keep = true;
        while let Ok(m) = rx.try_recv() {
            keep = false;
            match m {
                Msg::Searched(Ok(rows)) => {
                    dlg.status = if rows.is_empty() {
                        crate::i18n::tr(E_NONE).to_string()
                    } else {
                        crate::i18n::tr("%1 subtitles found").replace("%1", &rows.len().to_string())
                    };
                    dlg.results = rows;
                }
                Msg::Searched(Err(e)) => dlg.status = open_subs::error_text(&e),
                Msg::Downloaded(Ok((path, remaining))) => {
                    dlg.busy = -1;
                    // Settings.values.subLang is saved when the dialog closes on a download
                    out = Out::Loaded(path, remaining);
                }
                Msg::Downloaded(Err(e)) => {
                    dlg.busy = -1;
                    dlg.status = open_subs::error_text(&e);
                }
                Msg::LoggedIn(Ok(())) => {
                    dlg.session = open_subs::Session::load();
                    dlg.pass_in.clear();
                    dlg.login_msg.clear();
                    dlg.status.clear();
                }
                Msg::LoggedIn(Err(e)) => dlg.login_msg = open_subs::error_text(&e),
            }
        }
        if keep {
            dlg.rx = Some(rx);
        }
    }

    let _blocker = ui.interact(screen, egui::Id::new("osub-scrim"), Sense::click());
    ui.painter().rect_filled(screen, 0.0, Color32::from_black_alpha(153));

    let w = MAX_WIDTH.min(screen.width() - 32.0);
    let pad = 18.0;
    let account = online();
    // SearchSubs.qml:70-72 gives the list `Math.min(contentHeight, Math.min(460, parent.height * 0.45))` and no
    // background, so with no results it is zero high and nothing is drawn between the status and the account block.
    let results_h = if dlg.results.is_empty() {
        0.0
    } else {
        let content = dlg.results.len() as f32 * 52.0 + (dlg.results.len().saturating_sub(1)) as f32 * 2.0;
        content.min(460.0_f32.min(screen.height() * 0.45))
    };
    // the account block, when the dialog is online: the line, the two fields (or Log out), then the message
    let account_h = if account { 18.0 + 8.0 + if dlg.session.user.is_empty() { 32.0 } else { 32.0 } + 8.0 + 18.0 } else { 0.0 };
    let body_h = 32.0 + 8.0 + 18.0 + 8.0 + 18.0
        + if results_h > 0.0 { 8.0 + results_h } else { 0.0 }
        + if account { 8.0 + account_h } else { 0.0 }
        + 18.0;
    let h = 50.0 + body_h + 1.0 + 56.0;
    let rect = Rect::from_center_size(screen.center(), vec2(w, h));
    // DialogBox.qml: closePolicy: C.Popup.CloseOnEscape | C.Popup.CloseOnPressOutside. The panel takes its own
    // presses, so the scrim is left holding only the presses around it.
    let _panel = ui.interact(rect, egui::Id::new("osub-panel"), Sense::click());
    let rect = crate::ui::panel::surface(ui, theme, rect, 10.0, theme.panel, theme.line);

    // the head: DialogBox.qml's own band, title at the leading edge and the close mark at the trailing one
    let head = Rect::from_min_size(rect.min, vec2(rect.width(), 50.0));
    if crate::ui::dialog::head(ui, cache, theme, rect, crate::i18n::tr("Search subtitles online"), 13.0, theme.text2) {
        out = Out::Close;
    }

    // the body: its own edge, and the alignment that lays a line there
    let body = Rect::from_min_max(pos2(rect.left() + pad, head.bottom() + pad), pos2(rect.right() - pad, rect.bottom() - 57.0 - pad));
    let (edge_x, ea) = crate::ui::dialog::edge(rect, pad);
    let mut y = body.top();
    // .osbar: the title field, the 130px languages field, the primary Search button
    // SearchSubs.qml:65: the title field takes what is left, then the 130px languages field, then Search - a Row, so
    // in yPlayerRTL the field that comes first in the reference starts at the leading edge and the button ends the row
    let btn_w = 90.0;
    let title_w = (body.width() - 130.0 - 8.0 - btn_w - 8.0).max(80.0);
    let mut bar = Dir::leading(body.left(), body.right(), 8.0);
    let title_rect = bar.take(title_w, 32.0, y + 16.0);
    let langs_rect = bar.take(130.0, 32.0, y + 16.0);
    let search_rect = bar.take(btn_w, 32.0, y + 16.0);
    if ui.interact(title_rect, egui::Id::new("osub-t0"), Sense::click()).clicked() {
        dlg.focus = 0;
    }
    if ui.interact(langs_rect, egui::Id::new("osub-t1"), Sense::click()).clicked() {
        dlg.focus = 1;
    }
    field(ui, theme, "osub-title", title_rect, &mut dlg.title, &mut dlg.title_sel, dlg.focus == 0, crate::i18n::tr("Title, e.g. The Show S01E05"), false);
    field(ui, theme, "osub-langs", langs_rect, &mut dlg.langs, &mut dlg.langs_sel, dlg.focus == 1, crate::i18n::tr("e.g. en, nl"), false);
    let s = ui.interact(search_rect, egui::Id::new("osub-search"), Sense::click());
    let s_hot = s.hovered();
    let s_click = s.clicked();
    let _ = s.on_hover_cursor(egui::CursorIcon::PointingHand);
    ui.painter().rect_filled(search_rect, RADIUS, if s_hot { theme.accent2() } else { theme.accent });
    t::t(ui.painter(), search_rect.center(), Align2::CENTER_CENTER, crate::i18n::tr("Search"), 13.0, theme.accent_text);
    let entered = dlg.focus <= 1 && ui.ctx().input(|i| i.key_pressed(egui::Key::Enter));
    if s_click || entered {
        run(dlg);
    }
    y += 32.0 + 8.0;
    // the hint, then the status (both 12px muted, wrapping in the reference; one line fits at 720)
    t::t(ui.painter(), pos2(edge_x, y + 6.0), ea, crate::i18n::tr("Languages as two-letter codes (en, nl, de …) or names (English, Dutch), separated by commas."), 12.0, theme.muted);
    y += 18.0 + 8.0;
    if !dlg.status.is_empty() {
        t::t(ui.painter(), pos2(edge_x, y + 6.0), ea, crate::i18n::tr(&dlg.status), 12.0, theme.muted);
    }
    y += 18.0;
    // .osresults: rows 52 tall, 2 apart, panel2 under the pointer; no background of its own
    if results_h > 0.0 {
        y += 8.0;
        // SearchSubs.qml:74-76: the ListView is `Math.min(contentHeight, Math.min(460, parent.height * 0.45))` high
        // and `clip: true`, with its own scroll bar. The rows past that height are scrolled to, not drawn on top of
        // the account block and the buttons below.
        let content_h = dlg.results.len() as f32 * 52.0 + (dlg.results.len().saturating_sub(1)) as f32 * 2.0;
        let list = Rect::from_min_size(pos2(body.left(), y), vec2(body.width(), results_h));
        if ui.rect_contains_pointer(list) {
            let dy = ui.ctx().input(|i| i.raw_scroll_delta.y);
            if dy != 0.0 {
                dlg.scroll = (dlg.scroll - dy).clamp(0.0, (content_h - results_h).max(0.0));
            }
        }
        let was = ui.clip_rect();
        ui.set_clip_rect(list.intersect(was));
        let rows = dlg.results.clone();
        for (i, row) in rows.iter().enumerate() {
            let top = list.top() - dlg.scroll + i as f32 * 54.0;
            if top + 52.0 < list.top() || top > list.bottom() {
                continue;
            }
            let r = Rect::from_min_size(pos2(body.left(), top), vec2(body.width(), 52.0));
            let resp = ui.interact(r, egui::Id::new(("osub-row", i)), Sense::click());
            if resp.hovered() {
                ui.painter().rect_filled(r, 6.0, theme.panel2);
            }
            // SearchSubs.qml:83-84: the column is anchored left 10 and right 12 from the Download button; read from
            // the other side, the name and its details start 10 in from the leading edge
            let name_x = if Edge::Start.is_left() { r.left() + 10.0 } else { r.right() - 10.0 };
            let name_anchor = layout::anchor(Edge::Start, layout::Vert::Middle);
            let name = if row.name.is_empty() { row.file.clone() } else { row.name.clone() };
            t::t(ui.painter(), pos2(name_x, r.top() + 14.0), name_anchor, &name, 13.0, theme.text);
            // LANG · title (year) · N downloads
            let mut parts = vec![row.lang.to_uppercase()];
            if !row.title.is_empty() {
                parts.push(if row.year.is_empty() { row.title.clone() } else { format!("{} ({})", row.title, row.year) });
            }
            parts.push(format!("{} downloads", row.downloads));
            let line = parts.join(" · ");
            t::t(ui.painter(), pos2(name_x, r.top() + 32.0), name_anchor, &line, 12.0, theme.muted);
            // the "Fits this file" pill and the "HI" pill
            // the two pills follow the details line, so they start where it ends and run on towards the trailing edge
            let w_muted = ui.painter().layout_no_wrap(line.clone(), t::font(12.0), theme.muted).size().x;
            let mut pills = Dir::leading(r.left() + 10.0 + w_muted + 6.0, r.right() - 10.0 - w_muted - 6.0, 6.0);
            if row.fits {
                let g = ui.painter().layout_no_wrap(crate::shape::shape(crate::i18n::tr("Fits this file")).into_owned(), t::font(10.0), theme.accent);
                let pill = pills.take(g.size().x + 12.0, 16.0, r.top() + 32.0);
                ui.painter().rect_filled(pill, 8.0, theme.accent_soft);
                ui.painter().galley(pos2(pill.center().x - g.size().x / 2.0, pill.center().y - g.size().y / 2.0), g, theme.accent);
            }
            if row.hi {
                let pill = pills.take(26.0, 16.0, r.top() + 32.0);
                ui.painter().rect_filled(pill, 8.0, theme.panel3);
                t::t(ui.painter(), pill.center(), Align2::CENTER_CENTER, "HI", 10.0, theme.text2);
            }
            // the Download button: SearchSubs.qml:91 anchors it right 10, which reads from the trailing edge here
            let dl = crate::ui::dialog::field_end(r, 10.0, r.center().y - 16.0, vec2(110.0, 32.0));
            let d = ui.interact(dl, egui::Id::new(("osub-dl", i)), Sense::click());
            let hot = d.hovered();
            let d_click = d.clicked();
            let enabled = dlg.busy < 0;
            ui.painter().rect_filled(dl, RADIUS, if !enabled { theme.panel3 } else if hot { theme.accent2() } else { theme.accent });
            let label = if dlg.busy == i as i32 { crate::i18n::tr("Downloading…") } else { crate::i18n::tr("Download") };
            t::t(ui.painter(), dl.center(), Align2::CENTER_CENTER, label, 13.0, theme.accent_text);
            if d_click && enabled {
                start_download(dlg, i);
            }
        }
        ui.set_clip_rect(was);
        // the scroll bar the reference's ListView carries: a thin track at the trailing edge, only when it scrolls
        if content_h > results_h {
            let track = Rect::from_min_size(pos2(list.right() - 4.0, list.top()), vec2(4.0, results_h));
            ui.painter().rect_filled(track, 2.0, theme.panel3);
            let th = (results_h * results_h / content_h).max(24.0);
            let t0 = list.top() + (results_h - th) * (dlg.scroll / (content_h - results_h).max(1.0));
            ui.painter().rect_filled(Rect::from_min_size(pos2(track.left(), t0), vec2(4.0, th)), 2.0, theme.muted);
        }
        y += results_h;
    }
    // the OpenSubtitles account (SearchSubs.qml:100 `visible: dlg.subs.online`)
    if account {
        y += 8.0;
        let line = if dlg.session.user.is_empty() {
            crate::i18n::tr("Downloading subtitles needs a free OpenSubtitles.com account (20 downloads per day). Searching works without one. Your password is not stored.").to_string()
        } else {
            crate::i18n::tr("Logged in to OpenSubtitles as {}.").replace("{}", &dlg.session.user)
        };
        t::t(ui.painter(), pos2(edge_x, y + 6.0), ea, &line, 12.0, theme.muted);
        y += 18.0 + 8.0;
        if dlg.session.user.is_empty() {
            let mut acc = Dir::leading(body.left(), body.right(), 8.0);
            let user_rect = acc.take(200.0, 32.0, y + 16.0);
            let pass_rect = acc.take(200.0, 32.0, y + 16.0);
            let login_rect = acc.take(90.0, 32.0, y + 16.0);
            if ui.interact(user_rect, egui::Id::new("osub-u0"), Sense::click()).clicked() {
                dlg.focus = 2;
            }
            if ui.interact(pass_rect, egui::Id::new("osub-p0"), Sense::click()).clicked() {
                dlg.focus = 3;
            }
            field(ui, theme, "osub-user", user_rect, &mut dlg.user_in, &mut dlg.user_sel, dlg.focus == 2, crate::i18n::tr("Username"), false);
            field(ui, theme, "osub-pass", pass_rect, &mut dlg.pass_in, &mut dlg.pass_sel, dlg.focus == 3, crate::i18n::tr("Password"), true);
            let l = ui.interact(login_rect, egui::Id::new("osub-login"), Sense::click());
            let hot = l.hovered();
            let l_click = l.clicked();
            ui.painter().rect_filled(login_rect, RADIUS, if hot { theme.accent2() } else { theme.accent });
            t::t(ui.painter(), login_rect.center(), Align2::CENTER_CENTER, crate::i18n::tr("Log in"), 13.0, theme.accent_text);
            let pass_enter = dlg.focus == 3 && ui.ctx().input(|i| i.key_pressed(egui::Key::Enter));
            if l_click || pass_enter {
                start_login(dlg);
            }
        } else {
            // Log out: a ghost button - transparent until hovered, its word in the DemiBold face Button.qml:37 gives it
            let out_rect = crate::ui::dialog::field_at(edge_x, y, vec2(90.0, 32.0));
            let o = ui.interact(out_rect, egui::Id::new("osub-logout"), Sense::click());
            let hot = o.hovered();
            let o_click = o.clicked();
            if hot {
                ui.painter().rect_filled(out_rect, RADIUS, theme.panel2);
            }
            t::t_bold(ui.painter(), out_rect.center(), Align2::CENTER_CENTER, crate::i18n::tr("Log out"), 13.0, theme.text);
            if o_click {
                if let Some(key) = open_subs::key() {
                    open_subs::logout(&mut dlg.session, &key);
                }
            }
        }
        y += 32.0 + 8.0;
        if !dlg.login_msg.is_empty() {
            t::t(ui.painter(), pos2(edge_x, y + 6.0), ea, crate::i18n::tr(&dlg.login_msg), 12.0, theme.muted);
        }
    }

    // the foot: one Close button, on the right, as DialogBox draws a single button
    let rule = Rect::from_min_size(pos2(rect.left(), rect.bottom() - 57.0), vec2(rect.width(), 1.0));
    ui.painter().rect_filled(rule, 0.0, theme.line);
    let foot = Rect::from_min_size(pos2(rect.left(), rect.bottom() - 56.0), vec2(rect.width(), 56.0));
    // DialogBox.qml:57-59: with one button the model is [null, button], so the leading gap takes the width and the
    // button lands on the right
    let close = crate::ui::dialog::field_end(foot, 18.0, foot.center().y - 16.0, vec2(90.0, 32.0));
    let c = ui.interact(close, egui::Id::new("osub-close"), Sense::click());
    let c_hot = c.hovered();
    let c_click = c.clicked();
    let _ = c.on_hover_cursor(egui::CursorIcon::PointingHand);
    ui.painter().rect_filled(close, RADIUS, if c_hot { theme.panel3 } else { theme.panel2 });
    t::t(ui.painter(), close.center(), Align2::CENTER_CENTER, crate::i18n::tr("Close"), 13.0, theme.text);
    if c_click {
        out = Out::Close;
    }
    if ui.ctx().input(|i| i.key_pressed(egui::Key::Escape)) {
        out = Out::Close;
    }
    // DialogBox.qml: CloseOnPressOutside - a press on the scrim around the panel closes the dialog
    if _blocker.clicked() {
        out = Out::Close;
    }
    out
}
