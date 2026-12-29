// dialogs/Convert.qml (#150) in DialogBox.qml's frame: compress a file to a lower resolution, under a target size,
// into another video format, or its sound into an audio file. The new file goes next to the original; the original
// stays. The arguments and the passes are converter.rs's (qt/src/converter.cpp).
use crate::ui::layout::{Dir, Edge};
use egui::{pos2, vec2, Align2, Color32, Rect, Sense, Ui};

use crate::controls::t;
use crate::converter::{Converter, Job};
use crate::icon::IconCache;
use crate::theme::Theme;

#[derive(Default)]
pub struct Convert {
    pub open: bool,
    pub src: String,
    pub name: String,
    pub bytes: u64,
    pub duration: f64,
    pub src_height: i32,
    pub audio: bool,
    /// resolution | size | video | audio
    pub mode: String,
    pub height: i32,
    pub fps: i32,
    pub vformat: String,
    pub aformat: String,
    pub sformat: String,
    pub size_text: String,
    pub job: Converter,
    pub made: String,
    pub failed: String,
    pub summary: String,
    pub open_select: Option<&'static str>,
    pub formats: Vec<(&'static str, bool)>,
    /// a line for the window's OSD, raised by the dialog ("Still working in the background: …")
    pub note: Option<String>,
    /// SettingRow.qml's ⓘ (#150): which row's explanation is open, and where that row starts
    pub open_info: Option<&'static str>,
    pub info_y: f32,
    /// Convert.qml `property real most: 0`: the tallest body this dialog has shown. The window only ever grows, so a
    /// tab with more rows does not jump it shorter when you go back, and on first open it hugs its own content.
    pub most: f32,
    /// Convert.qml's `estimates`: about how large each height makes the file, from Converter::estimate's trial
    pub estimates: std::collections::HashMap<i32, u64>,
    pub est: crate::converter::Estimator,
}

impl Convert {
    /// Convert.qml onItChanged: a file opened for conversion, with the reference's own starting choices
    pub fn open_for(&mut self, src: &str, name: &str, bytes: u64, duration: f64, height: i32, audio: bool) {
        self.open = true;
        self.src = src.to_string();
        self.name = name.to_string();
        self.bytes = bytes;
        self.duration = duration;
        self.src_height = height;
        self.audio = audio;
        self.mode = if audio { "audio" } else { "resolution" }.to_string();
        self.fps = 0;
        self.size_text = "10".to_string();
        self.open_info = None;
        self.made.clear();
        self.failed.clear();
        self.summary.clear();
        self.open_select = None;
        self.formats = crate::converter::formats();
        let has = |f: &str| self.formats.iter().any(|(n, ok)| *n == f && *ok);
        self.vformat = ["mp4", "mkv", "mov"].iter().find(|f| has(f)).map(|s| s.to_string()).unwrap_or_default();
        self.aformat = ["mp3", "m4a", "flac", "wav"].iter().find(|f| has(f)).map(|s| s.to_string()).unwrap_or_default();
        self.sformat = ["mp3", "m4a"].iter().find(|f| has(f)).map(|s| s.to_string()).unwrap_or_default();
        // Convert.qml `probed`: a file the library has not looked at yet gets its length and height from FFmpeg, because
        // a target size and the list of resolutions need them
        if !audio && (self.duration <= 0.0 || self.src_height <= 0) {
            let (dur, height, _) = crate::converter::probe(std::path::Path::new(src));
            if self.duration <= 0.0 {
                self.duration = dur;
            }
            if self.src_height <= 0 {
                self.src_height = height;
            }
            crate::log::line(&format!("convert: probed {src} - {:.1}s {}p", self.duration, self.src_height));
        }
        self.height = self.heights().first().map(|(h, _)| *h).unwrap_or(0);
        // onItChanged: Qt.callLater(runEstimate)
        self.run_estimate();
    }

    /// Convert.qml runEstimate(): the trial runs for the resolution mode only, with the length and the height known
    pub fn run_estimate(&mut self) {
        self.estimates.clear();
        if self.audio || self.mode != "resolution" || self.job.busy() || !(self.duration > 0.0) {
            self.est.stop();
            return;
        }
        let heights: Vec<i32> = self.heights().into_iter().map(|(h, _)| h).collect();
        self.est.start(&self.src, self.duration, self.src_height, self.fps, &heights);
    }

    /// heightList: 1080, 720, 480, 360, 240, 144 — never one as tall as the source or taller
    fn heights(&self) -> Vec<(i32, String)> {
        [1080, 720, 480, 360, 240, 144]
            .iter()
            .filter(|h| self.src_height <= 0 || **h < self.src_height)
            .map(|h| {
                // #150: each height with about how large it makes the file
                let label = match self.estimates.get(h) {
                    Some(b) => format!("{h}p  ·  ≈ {}", crate::library::size_fmt(*b)),
                    None => format!("{h}p"),
                };
                (*h, label)
            })
            .collect()
    }

    fn label(f: &str) -> String {
        match f {
            "mp4" => "MP4".into(),
            "mkv" => "MKV".into(),
            "mov" => "MOV".into(),
            "mp3" => "MP3".into(),
            "m4a" => "M4A".into(),
            "flac" => "FLAC".into(),
            "wav" => "WAV".into(),
            other => other.to_uppercase(),
        }
    }

    fn format(&self) -> String {
        match self.mode.as_str() {
            "audio" => self.aformat.clone(),
            "size" if self.audio => self.sformat.clone(),
            _ => self.vformat.clone(),
        }
    }

    /// `doing`: what it is doing, in words
    fn doing(&self) -> String {
        match self.mode.as_str() {
            "resolution" => crate::i18n::fill("Compressing {} to {}p", &[&self.name, &self.height.to_string()]),
            "size" => crate::i18n::fill("Compressing {} to under {} MB", &[&self.name, &self.size_text.parse::<f64>().unwrap_or(0.0).to_string()]),
            "video" => crate::i18n::fill("Converting {} to {}", &[&self.name, &Self::label(&self.vformat)]),
            _ => crate::i18n::fill("Saving the sound of {} as {}", &[&self.name, &Self::label(&self.aformat)]),
        }
    }

    /// Convert.qml start(): the checks first, then the job
    fn start(&mut self) {
        // guess.estimate({}, []): the trial stops, the real job needs the processor
        self.est.stop();
        self.made.clear();
        self.failed.clear();
        self.summary.clear();
        let size_mb = self.size_text.parse::<f64>().unwrap_or(0.0);
        if self.mode == "size" && !(size_mb > 0.0) {
            self.failed = crate::i18n::tr("Type a size in MB").to_string();
            return;
        }
        if self.mode == "size" && self.bytes > 0 && size_mb * 1048576.0 >= self.bytes as f64 {
            self.failed = crate::i18n::fill("The file is already smaller than that ({})", &[&crate::library::size_fmt(self.bytes)]);
            return;
        }
        let job = Job {
            src: self.src.clone(),
            mode: self.mode.clone(),
            duration: self.duration,
            src_height: self.src_height,
            fps: if self.mode == "audio" || self.audio { 0 } else { self.fps },
            format: self.format(),
            height: if self.mode == "resolution" { self.height } else { 0 },
            size_mb,
        };
        let formats = self.formats.clone();
        match self.job.start(&job, &formats) {
            Ok(_) => crate::log::line(&format!("convert: {} -> {} ({} pass(es))", self.name, self.job.output.to_string_lossy(), if self.mode == "size" && !self.audio { 2 } else { 1 })),
            Err(e) => self.failed = e,
        }
    }

    /// every frame: the job's progress, and its end
    pub fn poll(&mut self) {
        // guess.onEstimated: the trials that finished since the last frame
        for (h, b) in self.est.take() {
            self.estimates.insert(h, b);
        }
        if !self.job.busy() && !self.job.done {
            return;
        }
        self.job.poll(self.duration);
        if self.job.done {
            let ok = self.job.error.is_empty();
            let err = self.job.error.clone();
            if self.job.error.is_empty() {
                let out = self.job.output.to_string_lossy().to_string();
                let size = std::fs::metadata(&out).map(|m| crate::library::size_fmt(m.len())).unwrap_or_default();
                self.summary = match self.mode.as_str() {
                    "resolution" => crate::i18n::tr("Done — compressed to {}p ({size})").replace("{}", &self.height.to_string()).replace("{size}", &size),
                    "size" => crate::i18n::tr("Done — compressed to {size} (under {} MB)").replace("{}", &self.size_text.parse::<f64>().unwrap_or(0.0).to_string()).replace("{size}", &size),
                    _ => crate::i18n::tr("Done — converted to {} ({size})").replace("{}", &Self::label(&self.format())).replace("{size}", &size),
                };
                crate::log::line(&format!("convert: {out}"));
                self.made = out;
            } else if self.job.error != "Cancelled" {
                self.failed = self.job.error.clone();
                crate::log::line(&format!("convert: failed ({})", self.job.error));
            } else {
                crate::log::line("convert: cancelled");
            }
            // Convert.qml:82 -> Main.qml:655 convertEnded: a job that ran in the background says how it ended
            if !self.open {
                self.note = Some(if ok {
                    // Main.qml:655 convertEnded: `osd(qsTr("Saved: %1").arg(<the file's name>))`
                    let name = std::path::Path::new(&self.made).file_name().map(|f| f.to_string_lossy().to_string()).unwrap_or_default();
                    crate::i18n::fill("Saved: {}", &[&name])
                } else {
                    crate::i18n::tr("Could not make it: {err}").replace("{err}", &err)
                });
            }
            self.job.done = false;
        }
    }
}

/// Button.qml:38 / IconButton.qml:28: a 2px accent border 3 out from the control while Tab focus is on it
fn focus_ring(ui: &Ui, r: Rect, rad: f32, on: bool, col: Color32) {
    if on {
        ui.painter().rect_stroke(r.expand(3.0), rad + 3.0, egui::Stroke::new(2.0_f32, col), egui::StrokeKind::Middle);
    }
}

/// draws the dialog; true when it was closed this frame
pub fn show(ui: &mut Ui, cache: &mut IconCache, theme: &Theme, screen: Rect, cv: &mut Convert) -> bool {
    let mut close = false;
    let _blocker = ui.interact(screen, egui::Id::new("convert-scrim"), Sense::click());
    ui.painter().rect_filled(screen, 0.0, Color32::from_black_alpha(153));
    // DialogBox: maxWidth 540, head 50, body padding 18, foot 56
    let w = 540.0_f32.min(screen.width() - 32.0);
    let inner = w - 36.0;
    let busy = cv.job.busy();
    // the line that says what the mode does (12px muted, wrapped)
    let text = match cv.mode.as_str() {
        "resolution" => "A lower resolution: a much smaller file that still looks good on a phone or in a chat.",
        "size" if cv.audio => "Under this size, for upload limits (Discord, WhatsApp, e-mail). The sound quality follows from the size and the length.",
        "size" => "Under this size, for upload limits (Discord, WhatsApp, e-mail). The quality and resolution follow from the size and the length.",
        "video" => "The same picture in another video format.",
        _ if cv.audio => "The same sound in another audio format.",
        _ => "Only the sound, as an audio file.",
    };
    let g = crate::ui::layout::paragraph(ui, crate::i18n::tr(text), t::font(12.0), theme.muted, inner);
    let gh = g.size().y;
    // the line under the progress bar: the error, what was made, or what it is doing
    let status = if !cv.failed.is_empty() {
        cv.failed.clone()
    } else if !cv.made.is_empty() {
        format!("{}\n{}", cv.summary, std::path::Path::new(&cv.made).file_name().map(|f| f.to_string_lossy().to_string()).unwrap_or_default())
    } else if busy {
        format!(
            "{}… {}%{}",
            cv.doing(),
            (cv.job.progress * 100.0).round() as i32,
            if cv.mode == "size" && !cv.audio { crate::i18n::tr(" (two passes)") } else { "" }
        )
    } else {
        String::new()
    };
    let status_h = if status.is_empty() { 0.0 } else { crate::ui::layout::paragraph(ui, crate::i18n::tr(&status), t::font(12.0), theme.muted, inner).size().y };
    let rows = match cv.mode.as_str() {
        "resolution" => 3,
        "size" => 2,
        "video" => 2,
        _ => 1,
    } as f32;
    // Convert.qml: the body is `Math.max(dlg.most, upper.height)`, and `most` only ever rises to a height the dialog
    // has actually shown - so it opens hugging its content and grows with a taller tab, never the other way round
    let content = 18.0 + 20.0 + 24.0 + 38.0 + gh + 12.0 + rows * 42.0
        + if busy || !cv.made.is_empty() { 18.0 } else { 0.0 }
        + status_h
        + 12.0 + 32.0 + 18.0;
    let body_h = cv.most.max(content);
    cv.most = body_h;
    let rect = Rect::from_center_size(screen.center(), vec2(w, 50.0 + body_h));
    // DialogBox.qml: closePolicy: C.Popup.CloseOnEscape | C.Popup.CloseOnPressOutside. The panel takes its own
    // presses, so the scrim is left holding only the presses around it.
    let _panel = ui.interact(rect, egui::Id::new("convert-panel"), Sense::click());
    ui.painter().rect_filled(rect, crate::theme::RADIUS, theme.panel);
    // DialogBox's .dlg-head through the one place that draws it: the title at the leading edge, the close mark at the
    // trailing one. Convert.qml sets `beforeClose`, so a press while the job runs does not close the dialog.
    if crate::ui::dialog::head(ui, cache, theme, rect, crate::i18n::tr("Compress or convert"), 14.0, theme.text) && !busy {
        close = true;
    }
    // Convert.qml sets `buttons: []` and keeps its own Row inside the body: there is no DialogBox foot band and no
    // rule above the buttons, which is why none is drawn here.

    // Convert.qml is a Popup: Tab cycles inside it and does not reach the window behind it
    let order: std::cell::RefCell<Vec<egui::Id>> = std::cell::RefCell::new(Vec::new());
    let mut y = rect.top() + 50.0 + 18.0;
    // the body reads from one edge now, and every line and row takes its start from it
    let (edge_x, _ea) = crate::ui::dialog::edge(rect, 18.0);
    let ea_top = crate::ui::layout::anchor(Edge::Start, crate::ui::layout::Vert::Top);
    // the file, then what it is now
    t::t(ui.painter(), pos2(edge_x, y), ea_top, &cv.name, 13.0, theme.text);
    y += 20.0;
    let original = format!(
        "{}{}{}",
        crate::i18n::tr("Original: {}").replace("{}", &crate::library::size_fmt(cv.bytes)),
        if cv.src_height > 0 { format!(" · {}p", cv.src_height) } else { String::new() },
        if cv.duration > 0.0 { format!(" · {}", crate::library::short_fmt((cv.duration * 1000.0) as i64)) } else { String::new() }
    );
    t::t(ui.painter(), pos2(edge_x, y), ea_top, &original, 12.0, theme.muted);
    y += 24.0;

    // the choices: Segmented (locked while it works)
    let modes: Vec<(&str, &str)> = if cv.audio {
        vec![("audio", "Convert"), ("size", "Target size")]
    } else {
        vec![("resolution", "Smaller"), ("size", "Target size"), ("video", "Video format"), ("audio", "Audio only")]
    };
    // Segmented.qml is a Row: its choices start at the body's leading edge, in the reference's own order
    let mut seg = Dir::leading(edge_x, rect.right() - 18.0, 6.0);
    for (key, label) in &modes {
        let gal = ui.painter().layout_no_wrap(crate::shape::shape(crate::i18n::tr(label)).into_owned(), t::font(12.0), theme.text);
        let wdt = gal.size().x + 22.0;
        let pill = seg.take(wdt, 26.0, y + 13.0);
        let on = cv.mode == *key;
        // Segmented.qml: its choices are plain Rectangles with a MouseArea - not focusable, so Tab skips them
        let r = ui.interact(pill, egui::Id::new(("cv-mode", *key)), Sense::click());
        let hovered = r.hovered();
        let clicked = r.clicked();
        let _ = r.on_hover_cursor(egui::CursorIcon::PointingHand);
        let back = if on { theme.accent } else if hovered { theme.panel3 } else { theme.track };
        ui.painter().rect_filled(pill, 13.0, back);
        let ink = if on { theme.accent_text } else { theme.text2 };
        ui.painter().galley(pos2(pill.center().x - gal.size().x / 2.0, pill.center().y - gal.size().y / 2.0), gal, ink);
        if clicked && !busy {
            cv.mode = key.to_string();
            cv.open_select = None;
            cv.open_info = None;
            // onModeChanged: Qt.callLater(runEstimate)
            cv.run_estimate();
        }
    }
    y += 38.0;

    // the line that says what the mode does (measured above, for the body's height)
    // a paragraph with halign set ends each row at the galley's own origin, so it is drawn at the edge it reads from
    let band = Rect::from_min_size(pos2(rect.left() + 18.0, y), vec2(inner, 0.0));
    ui.painter().galley(pos2(if Edge::Start.is_left() { band.left() } else { band.right() }, y), g, theme.muted);
    y += gh + 12.0;

    // the rows: label on the left, a Select on the right (SettingRow, 42 tall). The closure only draws and reports;
    // the caller owns the dialog's state, so nothing is borrowed twice.
    // the ⓘ sits after the label, which means inwards from the edge the row starts at
    let info_x = |band: Rect, label_w: f32| -> f32 {
        if Edge::Start.is_left() {
            band.left() + label_w + 8.0
        } else {
            band.right() - label_w - 8.0 - 15.0
        }
    };
    let mut info_hit: Option<(&'static str, f32)> = None;
    let mut size_info_hit: Option<(&'static str, f32)> = None;
    let mut row = |ui: &mut Ui, cache: &mut IconCache, open_sel: Option<&'static str>, y: f32, label: &str, id: &'static str, shown: &str, options: &[(String, String)], open_info: Option<&'static str>| -> (bool, Option<String>, bool) {
        let row_rect = Rect::from_min_size(pos2(rect.left() + 18.0, y), vec2(inner, 42.0));
        // SettingRow.qml's label is a literal in Convert.qml, handed to this helper as one; the table is asked here, in
        // the drawing call and in the measuring call beside it, so no caller can draw an English row label again
        let label = crate::i18n::tr(label);
        // and shaped, because the table answers in Arabic: a label laid out as raw characters draws its letters
        // unjoined and in writing order, which is what the first cut of this did
        let lg = ui.painter().layout_no_wrap(crate::shape::shape(label).into_owned(), t::font(13.0), theme.text);
        ui.painter().galley(pos2(crate::ui::layout::line_start(row_rect, lg.size().x), row_rect.center().y - lg.size().y / 2.0), lg.clone(), theme.text);
        // SettingRow.qml: the ⓘ sits 8 after the label, dim, and accent while its explanation is open
        let ib = Rect::from_min_size(pos2(info_x(row_rect, lg.size().x), row_rect.center().y - 7.5), vec2(15.0, 15.0));
        order.borrow_mut().push(egui::Id::new(("select", id)));
        let ir = ui.interact(ib, egui::Id::new(("cv-info", id)), Sense::click());
        order.borrow_mut().push(egui::Id::new(("cv-info", id)));
        let ih = ir.hovered();
        let ic = ir.clicked();
        // a click leaves the ⓘ focused, as SettingRow.qml's infoBtn does (activeFocusOnTab)
        if ic {
            ir.request_focus();
        }
        let focused = ir.has_focus();
        // SettingRow.qml's Keys.onPressed: Enter or Space on a focused ⓘ opens/closes it
        let typed = focused && ui.input(|i| i.key_pressed(egui::Key::Enter) || i.key_pressed(egui::Key::Space));
        let _ = ir.on_hover_cursor(egui::CursorIcon::PointingHand);
        if focused {
            // SettingRow.qml: a 2px accent ring, 2 out from the icon
            ui.painter().circle_stroke(ib.center(), 9.5, egui::Stroke::new(2.0_f32, theme.accent));
        }
        let col = if open_info == Some(id) || ih { theme.accent } else { theme.dim };
        if let Some(tex) = cache.icon(ui.ctx(), "info", col, 15.0) {
            crate::icon::draw(ui.painter(), tex, ib);
        }
        if ic || typed {
            info_hit = Some((id, y));
        }
        // the Select is as wide as its own text (SettingRow's holder is content-sized), so "1080p · ≈ 29.4 MB" fits
        let sg = ui.painter().layout_no_wrap(shown.to_owned(), t::font(13.0), theme.text);
        let fw = (sg.size().x + 42.0).max(150.0).min(240.0);
        let field = crate::ui::dialog::field_end(row_rect, 0.0, row_rect.center().y - 16.0, vec2(fw, 32.0));
        crate::ui::settings_window::select(ui, cache, theme, field, id, shown, open_sel == Some(id), options, true)
    };
    let locked = busy;
    if cv.mode == "resolution" {
        let opts: Vec<(String, String)> = cv.heights().into_iter().map(|(h, l)| (h.to_string(), l)).collect();
        // the Select's own text is the option's label, the estimate included (Convert.qml heights)
        let shown = cv.heights().into_iter().find(|(h, _)| *h == cv.height).map(|(_, l)| l).unwrap_or_default();
        let (clicked, picked, dismissed) = row(ui, cache, cv.open_select, y, "Resolution", "cv-height", &shown, &opts, cv.open_info);
        if clicked {
            cv.open_select = if cv.open_select == Some("cv-height") { None } else { Some("cv-height") };
        }
        if dismissed {
            cv.open_select = None;
        }
        if let Some(v) = picked {
            cv.open_select = None;
            if !locked {
                cv.height = v.parse().unwrap_or(cv.height);
            }
        }
        y += 42.0;
    }
    if cv.mode == "size" {
        let row_rect = Rect::from_min_size(pos2(rect.left() + 18.0, y), vec2(inner, 42.0));
        let lg = ui.painter().layout_no_wrap(crate::shape::shape(crate::i18n::tr("Size (MB)")).into_owned(), t::font(13.0), theme.text);
        ui.painter().galley(pos2(crate::ui::layout::line_start(row_rect, lg.size().x), row_rect.center().y - lg.size().y / 2.0), lg.clone(), theme.text);
        let ib = Rect::from_min_size(pos2(info_x(row_rect, lg.size().x), row_rect.center().y - 7.5), vec2(15.0, 15.0));
        let ir = ui.interact(ib, egui::Id::new("cv-info-size"), Sense::click());
        // Convert.qml's Size (MB) row holds a TextField, and a Qt TextField is not activeFocusOnTab: only the ⓘ is a stop
        order.borrow_mut().push(egui::Id::new("cv-info-size"));
        let ih = ir.hovered();
        let ic = ir.clicked();
        if ic {
            ir.request_focus();
        }
        let focused = ir.has_focus();
        let typed = focused && ui.input(|i| i.key_pressed(egui::Key::Enter) || i.key_pressed(egui::Key::Space));
        let _ = ir.on_hover_cursor(egui::CursorIcon::PointingHand);
        if focused {
            ui.painter().circle_stroke(ib.center(), 9.5, egui::Stroke::new(2.0_f32, theme.accent));
        }
        let col = if cv.open_info == Some("cv-size") || ih { theme.accent } else { theme.dim };
        if let Some(tex) = cache.icon(ui.ctx(), "info", col, 15.0) {
            crate::icon::draw(ui.painter(), tex, ib);
        }
        if ic || typed {
            size_info_hit = Some(("cv-size", y));
        }
        let field = crate::ui::dialog::field_end(row_rect, 0.0, row_rect.center().y - 16.0, vec2(90.0, 32.0));
        ui.painter().rect_filled(field, crate::theme::RADIUS, theme.track);
        ui.painter().rect_stroke(field, crate::theme::RADIUS, egui::Stroke::new(1.0_f32, theme.line), egui::StrokeKind::Inside);
        // a plain single-line field: the reference has its own TextField, this is egui's (logged in differences.md)
        let te = egui::TextEdit::singleline(&mut cv.size_text).desired_width(70.0).margin(vec2(6.0, 6.0));
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(field.shrink(4.0)));
        child.add(te);
        y += 42.0;
    }
    let fmt_row = |cv: &Convert| -> Option<(&'static str, Vec<(String, String)>, String)> {
        if cv.mode == "audio" {
            Some(("cv-aformat", ["mp3", "m4a", "flac", "wav"].iter().filter(|f| cv.formats.iter().any(|(n, ok)| n == *f && *ok)).map(|f| (f.to_string(), Convert::label(f))).collect(), Convert::label(&cv.aformat)))
        } else if cv.mode == "size" && cv.audio {
            Some(("cv-sformat", ["mp3", "m4a"].iter().filter(|f| cv.formats.iter().any(|(n, ok)| n == *f && *ok)).map(|f| (f.to_string(), Convert::label(f))).collect(), Convert::label(&cv.sformat)))
        } else if cv.mode == "resolution" || cv.mode == "video" || cv.mode == "size" {
            Some(("cv-vformat", ["mp4", "mkv", "mov"].iter().filter(|f| cv.formats.iter().any(|(n, ok)| n == *f && *ok)).map(|f| (f.to_string(), Convert::label(f))).collect(), Convert::label(&cv.vformat)))
        } else {
            None
        }
    };
    if let Some((id, opts, shown)) = fmt_row(cv) {
        let (clicked, picked, dismissed) = row(ui, cache, cv.open_select, y, "Format", id, &shown, &opts, cv.open_info);
        if clicked {
            cv.open_select = if cv.open_select == Some(id) { None } else { Some(id) };
        }
        if dismissed {
            cv.open_select = None;
        }
        if let Some(v) = picked {
            cv.open_select = None;
            if !locked {
                match id {
                    "cv-aformat" => cv.aformat = v,
                    "cv-sformat" => cv.sformat = v,
                    _ => cv.vformat = v,
                }
            }
        }
        y += 42.0;
    }
    if !cv.audio && (cv.mode == "video" || cv.mode == "resolution") {
        let opts: Vec<(String, String)> = [(0, "As it is"), (24, "24"), (25, "25"), (30, "30"), (60, "60")].iter().map(|(v, l)| (v.to_string(), l.to_string())).collect();
        let shown = if cv.fps == 0 { "As it is".to_string() } else { cv.fps.to_string() };
        let (clicked, picked, dismissed) = row(ui, cache, cv.open_select, y, "Frame rate", "cv-fps", &shown, &opts, cv.open_info);
        if clicked {
            cv.open_select = if cv.open_select == Some("cv-fps") { None } else { Some("cv-fps") };
        }
        if dismissed {
            cv.open_select = None;
        }
        if let Some(v) = picked {
            cv.open_select = None;
            if !locked {
                cv.fps = v.parse().unwrap_or(0);
                // onFpsChanged: Qt.callLater(runEstimate)
                cv.run_estimate();
            }
        }
        y += 42.0;
    }

    // SettingRow.qml: one explanation at a time, and a second click on the same ⓘ closes it
    if let Some((id, y)) = info_hit.or(size_info_hit) {
        cv.open_info = if cv.open_info == Some(id) { None } else { Some(id) };
        cv.info_y = y;
    }

    // the progress bar, then the line under it
    if busy || !cv.made.is_empty() {
        let bar = Rect::from_min_size(pos2(rect.left() + 18.0, y), vec2(inner, 6.0));
        ui.painter().rect_filled(bar, 3.0, theme.track);
        let part = if !cv.made.is_empty() { 1.0 } else { cv.job.progress };
        ui.painter().rect_filled(crate::ui::layout::fill(bar, part), 3.0, theme.accent);
        y += 18.0;
    }
    if !status.is_empty() {
        let colour = if !cv.failed.is_empty() { theme.danger } else if !cv.made.is_empty() { theme.text } else { theme.muted };
        let g = crate::ui::layout::paragraph(ui, crate::i18n::tr(&status), t::font(12.0), colour, inner);
        let band = Rect::from_min_size(pos2(rect.left() + 18.0, y), vec2(inner, 0.0));
        ui.painter().galley(pos2(if Edge::Start.is_left() { band.left() } else { band.right() }, y), g, colour);
    }

    // the buttons: Convert.qml's own Row inside the body, right aligned, Show in folder · Minimize · Run in
    // background · Stop / Close, then Start / Again as the primary
    let cy = rect.bottom() - 18.0 - 32.0;
    let mut right = rect.right() - 18.0;
    let primary_label = if busy {
        "Stop"
    } else if !cv.made.is_empty() {
        "Again"
    } else {
        "Start"
    };
    let pw = 90.0;
    // Convert.qml:157: "Show in folder" is the Row's first child, and Qt lays a Row out from the side the interface
    // reads from - so in yPlayerRTL it is the one at the physical right and the primary ends at the physical left,
    // the same side the other three dialogs put theirs on. Only a visible button takes a slot: an invisible item in
    // the reference's Row takes no room, so the row never runs past the dialog's own edge.
    let show = if !cv.made.is_empty() {
        let r = Rect::from_min_size(pos2(right - 120.0, cy), vec2(120.0, 32.0));
        right -= 128.0;
        Some(r)
    } else {
        None
    };
    // Convert.qml:158: "Minimize" (the window, not the job) next to that
    let mini = if busy {
        let r = Rect::from_min_size(pos2(right - 100.0, cy), vec2(100.0, 32.0));
        right -= 108.0;
        Some(r)
    } else {
        None
    };
    // Convert.qml:159: while it works, "Run in background" (the dialog hides, the job goes on) sits next to Stop.
    let back = if busy {
        let r = Rect::from_min_size(pos2(right - 150.0, cy), vec2(150.0, 32.0));
        right -= 158.0;
        Some(r)
    } else {
        None
    };
    let ghost_label = if busy { "Stop" } else { "Close" };
    let ghost_w = if busy { 80.0 } else { 90.0 };
    let ghost = Rect::from_min_size(pos2(right - ghost_w, cy), vec2(ghost_w, 32.0));
    right -= ghost_w + 8.0;
    // Convert.qml:161: the primary is the Row's last child and `visible: !job.busy`, so while a job runs its slot is
    // gone, not left empty
    let primary = Rect::from_min_size(pos2(right - pw, cy), vec2(pw, 32.0));
    // the primary: accent, disabled while the format is empty
    let enabled = !cv.format().is_empty();
    let p = ui.interact(primary, egui::Id::new("cv-primary"), Sense::click());
    order.borrow_mut().push(egui::Id::new("cv-primary"));
    if !busy {
        // Convert.qml: the primary is hidden while the job runs; only the ghost's "Stop" is there
        ui.painter().rect_filled(primary, crate::theme::RADIUS, if p.hovered() && enabled { theme.accent2() } else { theme.accent });
        focus_ring(ui, primary, crate::theme::RADIUS, p.has_focus(), theme.accent);
        t::t(ui.painter(), primary.center(), Align2::CENTER_CENTER, crate::i18n::tr(primary_label), 13.0, theme.accent_text);
    }
    // the ghost: Stop while it works, Close otherwise
    let gresp = ui.interact(ghost, egui::Id::new("cv-ghost"), Sense::click());
    order.borrow_mut().push(egui::Id::new("cv-ghost"));
    ui.painter().rect_filled(ghost, crate::theme::RADIUS, if gresp.hovered() { theme.panel3 } else { theme.panel2 });
    focus_ring(ui, ghost, crate::theme::RADIUS, gresp.has_focus(), theme.accent);
    t::t(ui.painter(), ghost.center(), Align2::CENTER_CENTER, crate::i18n::tr(ghost_label), 13.0, theme.text);
    if p.clicked() && !busy && enabled {
        cv.start();
    }
    if gresp.clicked() {
        if busy {
            cv.job.cancel();
        } else {
            close = true;
        }
    }
    if let Some(back) = back {
        let b = ui.interact(back, egui::Id::new("cv-background"), Sense::click());
        order.borrow_mut().push(egui::Id::new("cv-background"));
        let bh = b.hovered();
        let bf = b.has_focus();
        let bc = b.clicked();
        let _ = b.on_hover_cursor(egui::CursorIcon::PointingHand);
        ui.painter().rect_filled(back, crate::theme::RADIUS, if bh { theme.panel3 } else { theme.panel2 });
        focus_ring(ui, back, crate::theme::RADIUS, bf, theme.accent);
        t::t(ui.painter(), back.center(), Align2::CENTER_CENTER, crate::i18n::tr("Run in background"), 13.0, theme.text);
        if bc {
            // Convert.qml:88 hideToBackground: the dialog closes and the window says so
            cv.note = Some(crate::i18n::fill("Still working in the background: {}", &[&cv.name]));
            close = true;
        }
    }
    if let Some(mini) = mini {
        let m = ui.interact(mini, egui::Id::new("cv-minimize"), Sense::click());
        order.borrow_mut().push(egui::Id::new("cv-minimize"));
        let mh = m.hovered();
        let mf = m.has_focus();
        let mc = m.clicked();
        let _ = m.on_hover_cursor(egui::CursorIcon::PointingHand);
        ui.painter().rect_filled(mini, crate::theme::RADIUS, if mh { theme.panel3 } else { theme.panel2 });
        focus_ring(ui, mini, crate::theme::RADIUS, mf, theme.accent);
        t::t(ui.painter(), mini.center(), Align2::CENTER_CENTER, crate::i18n::tr("Minimize"), 13.0, theme.text);
        if mc {
            // Convert.qml:158: `onClicked: dlg.ctl.minimizeWin()` - the window goes down, the job keeps running
            crate::window_frame::minimize(ui.ctx());
        }
    }
    // Convert.qml:157 `dlg.ctl.library.reveal(dlg.made)`
    if let Some(show) = show {
        let s = ui.interact(show, egui::Id::new("cv-show"), Sense::click());
        order.borrow_mut().push(egui::Id::new("cv-show"));
        let sh = s.hovered();
        let sf = s.has_focus();
        let sc = s.clicked();
        let _ = s.on_hover_cursor(egui::CursorIcon::PointingHand);
        ui.painter().rect_filled(show, crate::theme::RADIUS, if sh { theme.panel3 } else { theme.panel2 });
        focus_ring(ui, show, crate::theme::RADIUS, sf, theme.accent);
        t::t(ui.painter(), show.center(), Align2::CENTER_CENTER, crate::i18n::tr("Show in folder"), 13.0, theme.text);
        if sc {
            let made = cv.made.clone();
            crate::library::reveal(std::path::Path::new(&made));
        }
    }

    // SettingRow.qml's popover (#150): the explanation floats over the window - under its row, or above it when the
    // row sits in the lower half (the buttons are below it) or there is no room - and a click on it closes it
    if let Some(id) = cv.open_info {
        let note = match id {
            "cv-height" => "How many lines high the new video is. 1080p and 720p look sharp on a laptop or TV; 480p and 360p are fine on a phone and in chats; 240p and 144p are only for the smallest files (the picture gets blurry). The size after each is an estimate, from a short trial of this video.",
            "cv-size" => "The new file stays just under this size. The smaller the size and the longer the video, the lower the quality: a few minutes fit well in 10 MB, a whole film needs a few hundred.",
            "cv-fps" => "Pictures per second. As it is keeps the original (best). 24 and 25 suit films and series, 30 most phone videos, 60 games and sport (smooth, but a bigger file). A lower rate than the original makes the file a little smaller.",
            "cv-aformat" => "MP3 plays everywhere. M4A (AAC) sounds a little better at the same size (Apple devices). FLAC keeps every detail but is several times bigger. WAV is uncompressed: the biggest, for editing.",
            "cv-sformat" => "MP3 plays everywhere. M4A (AAC) sounds a little better at the same size.",
            _ => "MP4 plays everywhere (phones, browsers, chats, TVs): the safe choice. MKV keeps more inside (several audio and subtitle tracks) and suits players on a computer. MOV is Apple's own: for iPhone, iMovie and Final Cut.",
        };
        let g = crate::ui::layout::paragraph(ui, crate::i18n::tr(note), t::font(12.5), theme.text, inner - 24.0);
        let h = g.size().y + 20.0;
        let below = cv.info_y + 44.0;
        let above = cv.info_y - 2.0 - h;
        let y = if (below > screen.center().y || below + h > screen.bottom() - 8.0) && above >= screen.top() + 8.0 { above } else { below };
        let pop = Rect::from_min_size(pos2(edge_x, y), vec2(inner, h));
        let pr = ui.interact(pop, egui::Id::new("cv-pop"), Sense::click());
        ui.painter().rect_filled(pop, crate::theme::RADIUS, theme.panel2);
        ui.painter().rect_stroke(pop, crate::theme::RADIUS, egui::Stroke::new(1.0_f32, theme.accent), egui::StrokeKind::Inside);
        ui.painter().galley(pos2(pop.left() + 12.0, pop.top() + 10.0), g, theme.text);
        if pr.clicked() {
            cv.open_info = None;
        }
    }
    if ui.ctx().input(|i| i.key_pressed(egui::Key::Escape)) {
        // an open Select list is a menu over the dialog and takes Escape first, then the explanation, then the dialog
        if cv.open_select.is_some() {
            cv.open_select = None;
        } else if cv.open_info.is_some() {
            cv.open_info = None;
        } else if !busy {
            close = true;
        }
    }
    if ui.input(|i| i.key_pressed(egui::Key::Tab)) {
        let back = ui.input(|i| i.modifiers.shift);
        // the last stop is remembered by id, not by position: the rows change with the mode, and a position would land
        // somewhere else in a shorter list
        let key = egui::Id::new("cv-focus-last");
        let last: Option<egui::Id> = ui.ctx().data(|d| d.get_temp(key));
        let order = order.borrow();
        let n = order.len();
        if n > 0 {
            let cur = last.and_then(|l| order.iter().position(|&x| x == l));
            let next = match cur {
                Some(i) => if back { (i + n - 1) % n } else { (i + 1) % n },
                None => if back { n - 1 } else { 0 },
            };
            ui.memory_mut(|m| m.request_focus(order[next]));
            ui.ctx().data_mut(|d| d.insert_temp(key, order[next]));
        }
    }
    let _ = (Align2::CENTER_CENTER, cache);
    // Convert.qml: closePolicy: job.busy ? C.Popup.NoAutoClose : CloseOnEscape | CloseOnPressOutside
    if _blocker.clicked() && !busy {
        close = true;
    }
    close
}
