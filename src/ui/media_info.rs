// dialogs/MediaInfo.qml in DialogBox.qml's frame: the file, its size, container, duration, the video stream,
// the audio tracks and the subtitle tracks. DialogBox: maxWidth 560, head 50 on bg2, body padding 18, a 1px
// line, foot 56 with one primary button on the right. MediaInfo.qml's own rows:
//
//   ["File", it.src], ["Size", !it.remote ? Lib.sizeFmt(System.fileSize(it.src)) : "—"],
//   ["Container", it.format || "?"], ["Duration", fmt(it.duration)],
//   ["Video", it.vcodec ? it.vcodec + " " + it.width + "×" + it.height : "—"],
//   ["Audio", (it.audio || []).map(a => a.label + " (" + a.codec + ")").join(", ") || "—"],
//   ["Subtitles", (it.subs || []).map(s => s.label + " (" + s.codec + ")").join(", ") || "—"]
use egui::{pos2, vec2, Align2, Color32, Rect, Sense, Ui};

use crate::controls::icon_button::{self, IconButton};
use crate::controls::t;
use crate::icon::IconCache;
use crate::theme::Theme;

#[derive(Default)]
pub struct MediaInfo {
    pub open: bool,
    /// the seven rows of MediaInfo.qml, in its order: (label, value)
    pub rows: Vec<(String, String)>,
}

impl MediaInfo {
    /// library.item(src) as MediaInfo.qml reads it: the probe's own facts about the file
    pub fn from_item(path: &std::path::Path, size: u64, info: &crate::probe::Info) -> Self {
        let fmt = |s: f64| {
            let s = s.max(0.0).floor() as i64;
            format!("{:02}:{:02}:{:02}", s / 3600, (s % 3600) / 60, s % 60)
        };
        let tracks = |v: &[crate::probe::Track]| {
            let s: Vec<String> = v.iter().map(|t| format!("{} ({})", t.label, t.codec)).collect();
            if s.is_empty() {
                "—".to_string()
            } else {
                s.join(", ")
            }
        };
        let rows = vec![
            ("File".to_string(), path.to_string_lossy().to_string()),
            ("Size".to_string(), crate::library::size_fmt(size)),
            ("Container".to_string(), if info.format.is_empty() { "?".to_string() } else { info.format.clone() }),
            ("Duration".to_string(), fmt(info.duration)),
            (
                "Video".to_string(),
                match &info.vcodec {
                    Some(c) => format!("{} \u{2066}{}×{}\u{2069}", c, info.width, info.height),
                    None => "—".to_string(),
                },
            ),
            ("Audio".to_string(), tracks(&info.audio)),
            ("Subtitles".to_string(), tracks(&info.subs)),
        ];
        Self { open: true, rows }
    }
}

/// draws the dialog; returns true when it was closed this frame
pub fn show(ui: &mut Ui, cache: &mut IconCache, theme: &Theme, screen: Rect, mi: &mut MediaInfo) -> bool {
    let mut close = false;
    let _blocker = ui.interact(screen, egui::Id::new("media-info-scrim"), Sense::click());
    ui.painter().rect_filled(screen, 0.0, Color32::from_black_alpha(153));
    let w = 560.0_f32.min(screen.width() - 32.0);
    let inner = w - 36.0;
    // each row is max(40, the value's wrapped height + 16); the value gets 68% of the body's width, right aligned
    let val_w = inner * 0.68;
    let mut heights: Vec<f32> = Vec::new();
    let mut galleys = Vec::new();
    for (_, v) in mi.rows.iter() {
        let g = ui.painter().layout(crate::shape::shape(v).into_owned(), t::font(13.0), theme.text, val_w);
        heights.push(40.0_f32.max(g.size().y + 16.0));
        galleys.push(g);
    }
    let body: f32 = heights.iter().sum();
    let h = 50.0 + 18.0 + body + 18.0 + 1.0 + 56.0;
    let rect = Rect::from_center_size(screen.center(), vec2(w, h));
    // DialogBox.qml: closePolicy: C.Popup.CloseOnEscape | C.Popup.CloseOnPressOutside. The panel takes its own
    // presses, so the scrim is left holding only the presses around it.
    let _panel = ui.interact(rect, egui::Id::new("mediainfo-panel"), Sense::click());
    let rect = crate::ui::panel::surface(ui, theme, rect, 10.0, theme.panel, theme.line);
    let head = Rect::from_min_size(rect.min, vec2(rect.width(), 50.0));
    ui.painter().rect_filled(head, 10.0, theme.bg2);
    ui.painter().rect_filled(Rect::from_min_size(pos2(head.left(), head.bottom() - 10.0), vec2(rect.width(), 10.0)), 0.0, theme.bg2);
    // DialogBox's head: the title at the head's left and the close button at its right; mirrored in yPlayerRTL
    let rtl = crate::i18n::rtl();
    let _ = rtl;
    let (title_x, title_a) = (crate::ui::layout::inset(crate::ui::layout::Edge::Start, head, 18.0), crate::ui::layout::anchor(crate::ui::layout::Edge::Start, crate::ui::layout::Vert::Middle));
    t::t(ui.painter(), pos2(title_x, head.center().y), title_a, crate::i18n::tr("Media information"), 13.0, theme.text2);
    let close_x = if rtl { head.left() + 10.0 } else { head.right() - 40.0 };
    if icon_button::show(ui, cache, theme, Rect::from_min_size(pos2(close_x, head.center().y - 15.0), vec2(30.0, 30.0)), &IconButton::new("x").tip("Close")) {
        close = true;
    }
    // the body: label on the left, value right aligned and wrapped, a 1px line under all but the last row
    let body_rect = Rect::from_min_max(pos2(rect.left() + 18.0, head.bottom() + 18.0), pos2(rect.right() - 18.0, rect.bottom() - 57.0 - 18.0));
    let mut y = body_rect.top();
    for (i, (label, _)) in mi.rows.iter().enumerate() {
        let rh = heights[i];
        let row = Rect::from_min_size(pos2(body_rect.left(), y), vec2(body_rect.width(), rh));
        // MediaInfo.qml's .frow: the label at the row's left and the value right aligned at its right; mirrored, the
        // label sits at the row's right and the value starts at its left
        let (label_x, label_a) = if rtl { (row.right(), Align2::RIGHT_CENTER) } else { (row.left(), Align2::LEFT_CENTER) };
        t::t(ui.painter(), pos2(label_x, row.center().y), label_a, crate::i18n::tr(label), 13.0, theme.text2);
        let g = galleys[i].clone();
        let gy = row.center().y - g.size().y / 2.0;
        let gx = if rtl { row.left() } else { row.right() - g.size().x };
        ui.painter().galley(pos2(gx, gy), g.clone(), theme.text);
        // the value's marks, each over its own letter
        t::galley_marks(ui.painter(), pos2(gx, gy), &g, &mi.rows[i].1, 13.0, theme.text);
        if i < mi.rows.len() - 1 {
            ui.painter().rect_filled(Rect::from_min_size(pos2(row.left(), row.bottom()), vec2(row.width(), 1.0)), 0.0, theme.line);
        }
        y += rh;
    }
    // the foot: DialogBox puts a single button on the right (space-between with one button)
    ui.painter().rect_filled(Rect::from_min_size(pos2(rect.left(), rect.bottom() - 57.0), vec2(rect.width(), 1.0)), 0.0, theme.line);
    let foot = Rect::from_min_size(pos2(rect.left(), rect.bottom() - 56.0), vec2(rect.width(), 56.0));
    let ok_x = if rtl { foot.left() + 18.0 } else { foot.right() - 18.0 - 90.0 };
    let ok = Rect::from_min_size(pos2(ok_x, foot.center().y - 16.0), vec2(90.0, 32.0));
    let o = ui.interact(ok, egui::Id::new("media-info-close"), Sense::click());
    let hovered = o.hovered();
    let clicked = o.clicked();
    let _ = o.on_hover_cursor(egui::CursorIcon::PointingHand);
    ui.painter().rect_filled(ok, crate::theme::RADIUS, if hovered { theme.accent2() } else { theme.accent });
    t::t(ui.painter(), ok.center(), Align2::CENTER_CENTER, crate::i18n::tr("Close"), 13.0, theme.accent_text);
    if clicked {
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
