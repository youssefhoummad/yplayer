// dialogs/WhatsNew.qml (#71): "What's new" - the parts of CHANGELOG.md (built into the app) newer than `since`, or
// all of it, drawn the way `textFormat: Text.MarkdownText` draws them (WhatsNew.qml:26): "### Version x" headings,
// **bold**, *italic* and "- " bullets, body in Theme.text2 at lineHeight 1.25. DialogBox.qml is the frame;
// maxWidth: 620, one primary OK.
use egui::text::{LayoutJob, TextFormat};
use egui::{pos2, vec2, Align2, Color32, FontFamily, FontId, Rect, Sense, Ui};

use crate::controls::icon_button::{self, IconButton};
use crate::controls::t;
use crate::icon::IconCache;
use crate::theme::{Theme, RADIUS};

pub const MAX_WIDTH: f32 = 620.0;

/// system.cpp:288: `QFile f(":/qt/qml/VLCR/CHANGELOG.md")` - the repository's own file, unchanged
pub const CHANGELOG: &str = include_str!("../../CHANGELOG.md");

/// The same release notes in Arabic, version by version. A version not translated yet is shown in the reference's
/// English, so the dialog is never half empty while the file is being filled in.
pub const CHANGELOG_AR: &str = include_str!("../../CHANGELOG.ar.md");

/// The Arabic body of one version, when there is one
fn arabic_for(v: &str) -> Option<String> {
    let mut out: Option<String> = None;
    let mut inside = false;
    for raw in CHANGELOG_AR.lines() {
        if let Some(rest) = raw.strip_prefix("## ") {
            inside = rest.trim() == v;
            continue;
        }
        if inside {
            out.get_or_insert_with(String::new).push_str(raw);
            out.as_mut().unwrap().push('\n');
        }
    }
    out.filter(|t| !t.trim().is_empty())
}

#[derive(Default)]
pub struct WhatsNew {
    pub open: bool,
    /// WhatsNew.qml `since`: the version that was installed before ("" = everything)
    pub since: String,
    pub scroll: f32,
}

/// WhatsNew.qml `newer(a, b)`: version a is newer than b
fn newer(a: &str, b: &str) -> bool {
    let x: Vec<i64> = a.split('.').map(|p| p.trim().parse().unwrap_or(0)).collect();
    let y: Vec<i64> = b.split('.').map(|p| p.trim().parse().unwrap_or(0)).collect();
    for i in 0..x.len().max(y.len()) {
        let (xa, yb) = (*x.get(i).unwrap_or(&0), *y.get(i).unwrap_or(&0));
        if xa != yb {
            return xa > yb;
        }
    }
    false
}

/// A run of text with its emphasis, as the Markdown reader sees it
type Span = (String, bool, bool);

/// `**bold**` and `*italic*` inside one line, the markers dropped the way a Markdown reader drops them
fn spans(line: &str) -> Vec<Span> {
    let mut out: Vec<Span> = Vec::new();
    let mut buf = String::new();
    let (mut bold, mut italic) = (false, false);
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '*' {
            if chars.peek() == Some(&'*') {
                chars.next();
                if !buf.is_empty() {
                    out.push((std::mem::take(&mut buf), bold, italic));
                }
                bold = !bold;
                continue;
            }
            if !buf.is_empty() {
                out.push((std::mem::take(&mut buf), bold, italic));
            }
            italic = !italic;
            continue;
        }
        buf.push(c);
    }
    if !buf.is_empty() {
        out.push((buf, bold, italic));
    }
    out
}

/// The second newest release in this port's own numbering (0.9.x), which is what an install that has never stored a
/// version is shown as "what's new": the entry the build in hand added.
pub fn previous_port_version() -> String {
    let mut seen = 0;
    for raw in CHANGELOG.lines() {
        if let Some(rest) = raw.strip_prefix("## ") {
            let v = rest.trim();
            if v.starts_with("0.") {
                seen += 1;
                if seen == 2 {
                    return v.to_string();
                }
            }
        }
    }
    String::new()
}

/// One line of a version's body
pub struct Line {
    pub bullet: bool,
    pub spans: Vec<Span>,
}

/// The dialog's text: each "## x" block that is newer than `since`, headed "Version x" (WhatsNew.qml's
/// `keep.map(p => "### " + p.replace(/^([^\n]*)/, qsTr("Version %1").arg("$1")))`).
pub fn blocks(since: &str) -> Vec<(String, Vec<Line>)> {
    let mut out: Vec<(String, Vec<Line>)> = Vec::new();
    let mut cur: Option<(String, Vec<Line>)> = None;
    // true while the lines of the current version come from CHANGELOG.ar.md, so its English body is skipped
    let mut from_arabic = false;
    let mut push_line = |lines: &mut Vec<Line>, raw: &str| {
        let line = raw.trim();
        if line.is_empty() {
            return;
        }
        let (bullet, body) = match line.strip_prefix("- ") {
            Some(b) => (true, b),
            None => (false, line),
        };
        lines.push(Line { bullet, spans: spans(body) });
    };
    for raw in CHANGELOG.split('\n') {
        if let Some(rest) = raw.strip_prefix("## ") {
            if let Some(c) = cur.take() {
                out.push(c);
            }
            let v = rest.trim().to_string();
            // Two numbering systems share this file: the reference's own releases (3.2.x, kept as the reference wrote
            // them) and this port's (0.9.x). A version is only "newer" against one of its own family - without this,
            // every reference entry counted as newer than any port version and the dialog showed the reference's
            // history instead of what changed in yPlayer.
            let keep = since.is_empty() || (newer(&v, since) && v.starts_with("0.") == since.starts_with("0."));
            let ar = if keep && crate::i18n::rtl() { arabic_for(&v) } else { None };
            cur = Some((if keep { v } else { String::new() }, Vec::new()));
            from_arabic = false;
            if let (Some(text), Some((_, lines))) = (ar, cur.as_mut()) {
                for line in text.lines() {
                    push_line(lines, line);
                }
                from_arabic = true;
            }
            continue;
        }
        if from_arabic {
            continue;
        }
        if let Some((_, lines)) = cur.as_mut() {
            push_line(lines, raw);
        }
    }
    if let Some(c) = cur.take() {
        out.push(c);
    }
    out.into_iter().filter(|(v, l)| !v.is_empty() && !l.is_empty()).collect()
}

fn face(px: f32, bold: bool, italic: bool) -> FontId {
    let name = if bold {
        "bold"
    } else if italic {
        "italic"
    } else {
        ""
    };
    if name.is_empty() {
        t::font(px)
    } else {
        FontId::new(px + 1.0, FontFamily::Name(name.into()))
    }
}

/// Returns true when the dialog should close.
pub fn show(ui: &mut Ui, cache: &mut IconCache, theme: &Theme, screen: Rect, dlg: &mut WhatsNew) -> bool {
    let mut close = false;
    let _blocker = ui.interact(screen, egui::Id::new("whatsnew-scrim"), Sense::click());
    ui.painter().rect_filled(screen, 0.0, Color32::from_black_alpha(153));

    let w = MAX_WIDTH.min(screen.width() - 32.0);
    let pad = 18.0;
    let inner = w - 2.0 * pad;
    let body_w = inner - 12.0;
    let line_h = 12.0 * 1.25;

    // every line laid out once: the heading of a version, then its body, bullets 12 in
    // one laid line: the galley, where it sits, its size, and its runs - (how many glyphs come before it, the
    // logical text) - so each run's harakat are painted over their own letters (t::galley_marks_from)
    struct Laid {
        g: std::sync::Arc<egui::Galley>,
        y: f32,
        px: f32,
        runs: Vec<(usize, String)>,
    }
    let mut laid: Vec<Laid> = Vec::new();
    let mut total = 0.0;
    for (v, lines) in blocks(&dlg.since) {
        let mut job = LayoutJob::default();
        job.wrap.max_width = body_w;
        let head = crate::i18n::tr("Version %1").replace("%1", &v);
        job.append(&crate::shape::shape(&head), 0.0, TextFormat { font_id: face(14.0, true, false), color: theme.text, line_height: Some(15.0 * 1.25), ..Default::default() });
        let g = ui.painter().layout_job(job);
        let h = g.size().y + 8.0;
        laid.push(Laid { g, y: total, px: 14.0, runs: vec![(0, head)] });
        total += h;
        for l in &lines {
            let wrap_w = if l.bullet { body_w - 12.0 } else { body_w };
            // An Arabic line is broken in LOGICAL order and each of its lines shaped on its own, one galley per
            // line. Shaping the paragraph first turns it into visual order, and egui then chops that visual string at
            // the box's width: the words of a drawn line come from different places in the paragraph and the lines
            // stack bottom-up (the 0.9.46 notes read backwards until this).
            let mut logical = String::new();
            let mut plain = false;
            for (text, bold, italic) in &l.spans {
                logical.push_str(text);
                if !*bold || *italic {
                    plain = true;
                }
            }
            if crate::shape::starts_rtl(&logical) {
                let fmt = TextFormat { font_id: face(12.0, !plain, false), color: theme.text2, line_height: Some(line_h), ..Default::default() };
                let bullet_fmt = TextFormat { font_id: face(12.0, false, false), color: theme.text2, line_height: Some(line_h), ..Default::default() };
                for (i, line) in crate::text_break::paragraph(&logical, wrap_w, crate::controls::t::draw_px(12.0)).into_iter().enumerate() {
                    let mut job = LayoutJob::default();
                    let bullet = l.bullet && i == 0;
                    if bullet {
                        job.append("\u{2022}  ", 0.0, bullet_fmt.clone());
                    }
                    job.append(&crate::shape::shape(&line), 0.0, fmt.clone());
                    let g = ui.painter().layout_job(job);
                    let h = g.size().y + 4.0;
                    // the bullet's three glyphs come before the line, so its marks are looked for after them
                    laid.push(Laid { g, y: total, px: 12.0, runs: vec![(if bullet { 3 } else { 0 }, line)] });
                    total += h;
                }
                continue;
            }
            let mut job = LayoutJob::default();
            job.wrap.max_width = wrap_w;
            if l.bullet {
                // "- " is a bullet, not text: the same dot the Markdown reader draws, 12 in from the body's edge
                job.append("•  ", 0.0, TextFormat { font_id: face(12.0, false, false), color: theme.text2, line_height: Some(line_h), ..Default::default() });
            }
            // each span keeps its own text and its own marks: the galley holds them one after the other, so a span's
            // marks are looked for after the glyphs of the spans before it
            let mut runs: Vec<(usize, String)> = Vec::new();
            let mut before = if l.bullet { 3 } else { 0 };
            for (text, bold, italic) in &l.spans {
                // the Arabic reader: the same `shape()` every other line in the app goes through, or the letters come
                // out unjoined and in the wrong order (egui lays text out in logical order)
                let shaped = crate::shape::shape(text).to_string();
                runs.push((before, text.to_string()));
                before += shaped.chars().count();
                job.append(&shaped, 0.0, TextFormat { font_id: face(12.0, *bold, *italic), color: theme.text2, line_height: Some(line_h), ..Default::default() });
            }
            let g = ui.painter().layout_job(job);
            let h = g.size().y + 4.0;
            laid.push(Laid { g, y: total, px: 12.0, runs });
            total += h;
        }
        total += 6.0;
    }
    let body_h = total.min(420.0);
    let h = 50.0 + pad + body_h + pad + 1.0 + 56.0;
    let rect = Rect::from_center_size(screen.center(), vec2(w, h));
    // DialogBox.qml: closePolicy: C.Popup.CloseOnEscape | C.Popup.CloseOnPressOutside. The panel takes its own
    // presses, so the scrim is left holding only the presses around it.
    let _panel = ui.interact(rect, egui::Id::new("whatsnew-panel"), Sense::click());
    let rect = crate::ui::panel::surface(ui, theme, rect, 10.0, theme.panel, theme.line);

    // the head
    let head = Rect::from_min_size(rect.min, vec2(rect.width(), 50.0));
    ui.painter().rect_filled(head, 10.0, theme.bg2);
    ui.painter().rect_filled(Rect::from_min_size(pos2(head.left(), head.bottom() - 10.0), vec2(rect.width(), 10.0)), 0.0, theme.bg2);
    t::t(ui.painter(), pos2(head.left() + 18.0, head.center().y), Align2::LEFT_CENTER, crate::i18n::tr("What's new"), 13.0, theme.text2);
    if icon_button::show(ui, cache, theme, Rect::from_min_size(pos2(head.right() - 40.0, head.center().y - 15.0), vec2(30.0, 30.0)), &IconButton::new("whatsnewClose").tip("Close")) {
        close = true;
    }

    // the body: the Markdown in its Flickable, clipped, with the wheel and the bar
    let body = Rect::from_min_size(pos2(rect.left() + pad, head.bottom() + pad), vec2(inner, body_h));
    let scrolls = total > body_h;
    let max_off = (total - body_h).max(0.0);
    if scrolls && body.contains(ui.ctx().pointer_interact_pos().unwrap_or(pos2(-1.0, -1.0))) {
        let dy = ui.ctx().input_mut(|i| {
            let d = i.raw_scroll_delta.y + i.smooth_scroll_delta.y;
            i.raw_scroll_delta = egui::Vec2::ZERO;
            i.smooth_scroll_delta = egui::Vec2::ZERO;
            d
        });
        dlg.scroll -= dy;
    }
    dlg.scroll = dlg.scroll.clamp(0.0, max_off);
    let painter = ui.painter().with_clip_rect(body);
    // WhatsNew.qml:26 `T { width: parent.width - 12 }`: the Markdown is 12 narrower than the Flickable, which is the
    // room the scroll bar takes. The bar is on the left in Arabic (`scrollbar::draw`), so the text starts 12 in from
    // that edge; without this the bar drew over the first letters of every line.
    let text_x = if crate::i18n::rtl() { body.left() + 12.0 } else { body.left() };
    for it in &laid {
        let at = pos2(text_x, body.top() + it.y - dlg.scroll);
        if at.y + it.g.size().y < body.top() - 4.0 || at.y > body.bottom() + 4.0 {
            continue;
        }
        painter.galley(at, it.g.clone(), theme.text);
        // the harakat of each run, over their own letters (the 0.9.46 notes drew "يُحذف" without its damma)
        for (start, logical) in &it.runs {
            t::galley_marks_from(&painter, at, &it.g, logical, it.px, theme.text2, *start);
        }
    }
    if scrolls {
        crate::ui::scrollbar::draw(ui, theme, body, body_h, total, dlg.scroll);
    }

    // the foot: one primary OK
    let rule = Rect::from_min_size(pos2(rect.left(), rect.bottom() - 57.0), vec2(rect.width(), 1.0));
    ui.painter().rect_filled(rule, 0.0, theme.line);
    let foot = Rect::from_min_size(pos2(rect.left(), rect.bottom() - 56.0), vec2(rect.width(), 56.0));
    let ok = Rect::from_min_size(pos2(foot.right() - 18.0 - 90.0, foot.center().y - 16.0), vec2(90.0, 32.0));
    let o = ui.interact(ok, egui::Id::new("whatsnew-ok"), Sense::click());
    ui.painter().rect_filled(ok, RADIUS, if o.hovered() { theme.accent2() } else { theme.accent });
    t::t(ui.painter(), ok.center(), Align2::CENTER_CENTER, crate::i18n::tr("OK"), 13.0, theme.accent_text);
    let o_hit = o.clicked();
    let _ = o.on_hover_cursor(egui::CursorIcon::PointingHand);
    if o_hit {
        close = true;
    }
    if ui.ctx().input(|i| i.key_pressed(egui::Key::Escape)) {
        close = true;
    }
    // DialogBox.qml: CloseOnPressOutside - a press on the scrim around the panel closes the dialog
    if _blocker.clicked() {
        close = true;
    }
    close
}
