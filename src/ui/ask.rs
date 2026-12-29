// dialogs/Ask.qml in DialogBox.qml's frame: the three modes the reference has - a choice from a list
// ("choose", Main.qml:304-308's Add to playlist), a text field ("prompt", the rename) and a question with
// Cancel / its own ok label ("confirm", the delete). Head 50, body padding 18, a 1px line, foot 56.
use egui::{pos2, vec2, Align2, Color32, Rect, Sense, Ui};

use crate::controls::t;
use crate::icon::IconCache;
use crate::theme::Theme;

#[derive(PartialEq, Clone, Copy)]
pub enum Mode {
    /// Ask.qml `mode: "choose"`: the Select of options
    Choose,
    /// `mode: "prompt"`: a text field, focused and selected when it opens
    Prompt,
    /// `mode: "confirm"`: the question only
    Confirm,
}

pub struct Ask {
    pub open: bool,
    pub title: String,
    pub mode: Mode,
    /// the line above the field (Ask.qml's `text`)
    pub text: String,
    pub ok_label: String,
    pub cancel_label: String,
    /// the field's own text in prompt mode (Ask.qml's `value`)
    pub value: String,
    /// TextInput's caret and selection, from the shared model
    pub sel: crate::ui::text_model::Sel,
    pub focus: bool,
    /// Ask.qml's `field.input.selectAll()` when a prompt opens: the first typed character replaces the value
    pub select_all: bool,
    pub options: Vec<String>,
    pub pick: usize,
    pub select_open: bool,
    /// the sources the answer applies to (the reference's addToPlaylist(srcs))
    pub srcs: Vec<String>,
}

impl Default for Ask {
    fn default() -> Self {
        Self {
            open: false,
            title: String::new(),
            mode: Mode::Choose,
            text: String::new(),
            ok_label: "OK".to_string(),
            cancel_label: "Cancel".to_string(),
            value: String::new(),
            sel: crate::ui::text_model::Sel::default(),
            focus: false,
            select_all: false,
            options: Vec::new(),
            pick: 0,
            select_open: false,
            srcs: Vec::new(),
        }
    }
}

pub enum Out {
    None,
    Close,
    /// the chosen index, in "choose" mode
    Ok(usize),
    /// the text, in "prompt" mode
    Text(String),
    /// the ok button, in "confirm" mode
    Confirm,
}

pub fn show(ui: &mut Ui, cache: &mut IconCache, theme: &Theme, screen: Rect, ask: &mut Ask) -> Out {
    let mut out = Out::None;
    let _blocker = ui.interact(screen, egui::Id::new("ask-scrim"), Sense::click());
    ui.painter().rect_filled(screen, 0.0, Color32::from_black_alpha(153));
    // DialogBox: maxWidth 460, head 50, body padding 18, foot 56
    let w = 460.0_f32.min(screen.width() - 32.0);
    let inner = w - 36.0;
    // the question, wrapped to the body's width (Ask.qml's T with wrapMode: Text.Wrap)
    let label = if ask.text.is_empty() {
        None
    } else {
        // Ask.qml's title, question and two buttons are handed to this dialog by the caller as English literals - the
    // reference's own words. They are drawn through the table here, once, in the drawing call and in the measuring
    // call beside it, so a caller can pass the reference's literal and still get the Arabic the table already has.
        // shaped before it is laid out: the question is Arabic, and a wrapped layout of the raw characters draws
        // unjoined, disconnected letters (found on the remove-folder question in 0.8.342, the first Arabic body this
        // dialog carried). The same rule as everywhere else: ask the shaper first, then measure or wrap.
        // An Arabic question is broken in LOGICAL order and each line shaped on its own (the same rule the "What's
        // new" notes follow): shaping the paragraph first turns it into visual order and egui then chops that visual
        // string at the box's width, so the lines stack bottom-up and the sentence starts on the last line.
        // Each line keeps its own text and size: the marks (harakat) are painted by `t::t_left_top`, which is the
        // only way a damma lands on its letter - a galley laid out here would leave them out of the string.
        let text = crate::i18n::tr(&ask.text).to_string();
        if crate::shape::starts_rtl(&text) {
            Some(
                crate::text_break::paragraph(&text, inner, crate::controls::t::draw_px(13.0))
                    .into_iter()
                    .map(|line| {
                        let size = ui.painter().layout_no_wrap(crate::shape::shape(&line).into_owned(), t::font(13.0), theme.text2).size();
                        (line, size)
                    })
                    .collect::<Vec<_>>(),
            )
        } else {
            let size = ui.painter().layout(crate::shape::shape(&text).into_owned(), t::font(13.0), theme.text2, inner).size();
            Some(vec![(text, size)])
        }
    };
    let field_h = if ask.mode == Mode::Confirm { 0.0 } else { 32.0 };
    let mut body = 0.0;
    if let Some(lines) = label.as_ref() {
        body += lines.iter().map(|(_, sz)| sz.y).sum::<f32>();
    }
    if field_h > 0.0 {
        if body > 0.0 {
            body += 12.0;
        }
        body += field_h;
    }
    let h = 50.0 + 18.0 + body + 18.0 + 1.0 + 56.0;
    let rect = Rect::from_center_size(screen.center(), vec2(w, h));
    // DialogBox.qml: closePolicy: C.Popup.CloseOnEscape | C.Popup.CloseOnPressOutside. The panel takes its own
    // presses, so the scrim is left holding only the presses around it.
    let _panel = ui.interact(rect, egui::Id::new("ask-panel"), Sense::click());
    let rect = crate::ui::panel::surface(ui, theme, rect, 10.0, theme.panel, theme.line);
    // DialogBox.qml's head, from the one place that draws it
    let head = Rect::from_min_size(rect.min, vec2(rect.width(), 50.0));
    if crate::ui::dialog::head(ui, cache, theme, rect, crate::i18n::tr(&ask.title), 13.0, theme.text2) {
        out = Out::Close;
    }
    // the body
    let body_rect = Rect::from_min_max(pos2(rect.left() + 18.0, head.bottom() + 18.0), pos2(rect.right() - 18.0, rect.bottom() - 57.0 - 18.0));
    let (ex, ea) = crate::ui::dialog::edge(body_rect, 0.0);
    let _ = ea;
    let mut y = body_rect.top();
    if let Some(lines) = label {
        for (line, size) in lines {
            let h = size.y;
            t::t_left_top(ui.painter(), pos2(crate::ui::layout::line_start(body_rect, size.x), y), &line, 13.0, theme.text2);
            y += h;
        }
        y += 12.0;
    }
    if ask.mode == Mode::Prompt {
        let field = crate::ui::dialog::field_at(ex, y, vec2(inner, 32.0));
        ui.painter().rect_filled(field, crate::theme::RADIUS, theme.track);
        ui.painter().rect_stroke(field, crate::theme::RADIUS, egui::Stroke::new(1.0_f32, if ask.focus { theme.accent } else { theme.line }), egui::StrokeKind::Inside);
        let inner = Rect::from_min_max(pos2(field.left() + 10.0, field.top()), pos2(field.right() - 10.0, field.bottom()));
        // Ask.qml's `field.input.selectAll()` when the prompt opens, as a real selection so the first typed
        // character replaces the whole value
        if ask.select_all {
            ask.sel.anchor = 0;
            ask.sel.caret = ask.value.chars().count();
            ask.select_all = false;
        }
        crate::ui::text_model::draw_selection(ui, inner, &ask.value, &ask.sel, 13.0, theme.accent_soft);
        if ask.value.is_empty() {
            t::t_placeholder(ui.painter(), inner, crate::i18n::tr("Name"), 13.0, theme.dim);
        } else {
            t::t_field(ui.painter(), inner, &ask.value, 13.0, theme.text);
        }
        if ui.interact(field, egui::Id::new("ask-field"), Sense::click()).clicked() {
            ask.focus = true;
        }
        crate::ui::text_model::mouse(ui, inner, &ask.value, &mut ask.sel, 13.0, ask.focus);
        if ask.focus {
            let _ = crate::ui::text_model::keys(ui, &mut ask.value, &mut ask.sel, true, false);
            if ui.ctx().input(|i| i.key_pressed(egui::Key::Enter)) {
                out = Out::Text(ask.value.clone());
            }
            ui.ctx().request_repaint();
        }
    } else if ask.mode == Mode::Choose {
        let field = crate::ui::dialog::field_at(ex, y, vec2(inner, 32.0));
        let opts: Vec<(String, String)> = ask.options.iter().enumerate().map(|(i, n)| (i.to_string(), n.clone())).collect();
        let shown = ask.options.get(ask.pick).cloned().unwrap_or_default();
        let (clicked, picked, dismissed) = crate::ui::settings_window::select(ui, cache, theme, field, "ask-select", &shown, ask.select_open, &opts, true);
        if clicked {
            ask.select_open = !ask.select_open;
        }
        if dismissed {
            ask.select_open = false;
        }
        if let Some(v) = picked {
            if let Ok(i) = v.parse::<usize>() {
                ask.pick = i;
            }
            ask.select_open = false;
        }
    }
    // the foot: Cancel on the left, the ok label on the right (DialogBox.qml's space-between row)
    ui.painter().rect_filled(Rect::from_min_size(pos2(rect.left(), rect.bottom() - 57.0), vec2(rect.width(), 1.0)), 0.0, theme.line);
    let foot = Rect::from_min_size(pos2(rect.left(), rect.bottom() - 56.0), vec2(rect.width(), 56.0));
    // Button.qml sizes a button to its own text; a long label ("Keep going in the background") must not spill out
    let cg = ui.painter().layout_no_wrap(crate::shape::shape(crate::i18n::tr(&ask.cancel_label)).into_owned(), t::font(13.0), theme.text);
    let cw = (cg.size().x + 32.0).max(90.0);
    let og = ui.painter().layout_no_wrap(crate::shape::shape(crate::i18n::tr(&ask.ok_label)).into_owned(), t::font(13.0), theme.accent_text);
    let ow = (og.size().x + 32.0).max(90.0);
    // space-between, read from the interface's own side: Cancel at the leading edge, the primary at the trailing one
    let cancel = crate::ui::dialog::field_at(crate::ui::layout::inset(crate::ui::layout::Edge::Start, foot, 18.0), foot.center().y - 16.0, vec2(cw, 32.0));
    let ok = crate::ui::dialog::field_end(foot, 18.0, foot.center().y - 16.0, vec2(ow, 32.0));
    let c = ui.interact(cancel, egui::Id::new("ask-cancel"), Sense::click());
    ui.painter().rect_filled(cancel, crate::theme::RADIUS, if c.hovered() { theme.panel3 } else { theme.panel2 });
    t::t(ui.painter(), cancel.center(), Align2::CENTER_CENTER, crate::i18n::tr(&ask.cancel_label), 13.0, theme.text);
    let o = ui.interact(ok, egui::Id::new("ask-ok"), Sense::click());
    ui.painter().rect_filled(ok, crate::theme::RADIUS, if o.hovered() { theme.accent2() } else { theme.accent });
    t::t(ui.painter(), ok.center(), Align2::CENTER_CENTER, crate::i18n::tr(&ask.ok_label), 13.0, theme.accent_text);
    let c_hit = c.clicked();
    let o_hit = o.clicked();
    let _ = c.on_hover_cursor(egui::CursorIcon::PointingHand);
    let _ = o.on_hover_cursor(egui::CursorIcon::PointingHand);
    if c_hit {
        out = Out::Close;
    }
    if o_hit {
        out = match ask.mode {
            Mode::Prompt => Out::Text(ask.value.clone()),
            Mode::Choose => Out::Ok(ask.pick),
            Mode::Confirm => Out::Confirm,
        };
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
