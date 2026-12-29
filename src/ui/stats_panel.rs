// player/StatsPanel.qml (#171): the numbers while something plays - what libVLC decoded, showed and lost, what
// yPlayer handed to the window and left out, damaged data, the input's rate, the frames' format and the screen's
// refreshes. Rates are per second, from two readings a second apart.
use egui::{pos2, vec2, Align2, Color32, Rect, Sense, Ui};

use crate::controls::t;
use crate::theme::Theme;
use crate::vlc_player::Stats;

/// StatsPanel.qml `rate`: the difference between two readings, undefined until there are two
#[derive(Default, Clone, Copy)]
pub struct Rates {
    decoded: Option<i64>,
    displayed: Option<i64>,
    lost: Option<i64>,
    from_vlc: Option<i64>,
    to_window: Option<i64>,
    skipped: Option<i64>,
    corrupted: Option<i64>,
    lost_audio: Option<i64>,
}

#[derive(Default)]
pub struct StatsPanel {
    /// Main.qml `statsOn`
    pub open: bool,
    /// the reading a second ago (StatsPanel.qml `before`), cleared when the panel is hidden
    before: Option<Stats>,
    /// the reading now (`now`)
    now: Stats,
    /// whether there has been a reading at all: `now` is {} until the first timer tick, so `total()` prints nothing
    read: bool,
    rates: Rates,
    last_read: Option<std::time::Instant>,
}

/// the reference's `n(k)`: "–" while there is no rate yet
fn n(v: Option<i64>) -> String {
    match v {
        Some(v) => v.to_string(),
        None => "–".to_string(),
    }
}

impl StatsPanel {
    /// StatsPanel.qml read(): the difference from the reading before, then keep this one
    fn read(&mut self, now: Stats) {
        let mut r = Rates::default();
        if let Some(b) = self.before.clone() {
            let d = |a: i64, b: i64| (a - b).max(0);
            r.decoded = Some(d(now.decoded, b.decoded));
            r.displayed = Some(d(now.displayed, b.displayed));
            r.lost = Some(d(now.lost, b.lost));
            r.from_vlc = Some(d(now.from_vlc, b.from_vlc));
            r.to_window = Some(d(now.to_window, b.to_window));
            r.skipped = Some(d(now.skipped, b.skipped));
            r.corrupted = Some(d(now.corrupted, b.corrupted));
            r.lost_audio = Some(d(now.lost_audio, b.lost_audio));
        }
        self.before = Some(now.clone());
        self.now = now;
        self.rates = r;
        self.read = true;
        self.last_read = Some(std::time::Instant::now());
    }

    /// the timer: every 1000 ms while the panel shows (StatsPanel.qml's Timer, triggeredOnStart)
    pub fn tick(&mut self, source: Option<&crate::vlc_player::VlcPlayer>) {
        if !self.open {
            return;
        }
        let due = match self.last_read {
            None => true,
            Some(t) => t.elapsed() >= std::time::Duration::from_millis(1000),
        };
        if due {
            let now = source.map(|p| p.stats()).unwrap_or_default();
            self.read(now);
        }
    }

    pub fn close(&mut self) {
        // onVisibleChanged: `if (!visible) before = null`
        self.open = false;
        self.before = None;
        self.rates = Rates::default();
        self.last_read = None;
        self.read = false;
    }

    /// the ten rows of StatsPanel.qml, in its order
    fn rows(&self) -> Vec<(String, String)> {
        let now = &self.now;
        let total = |v: i64| if self.read { format!("  ({v})") } else { String::new() };
        let fps = if now.fps > 0.0 {
            // Number(fps).toFixed(3).replace(/\.?0+$/, "")
            let s = format!("{:.3}", now.fps);
            let s = s.trim_end_matches('0').trim_end_matches('.').to_string();
            format!("  {s} fps")
        } else {
            String::new()
        };
        let codec = if now.codec.is_empty() { "?".to_string() } else { now.codec.clone() };
        // the file's own size, from its video track; the sink's size only when the track did not answer
        let size = if now.size.0 > 0 && now.size.1 > 0 { now.size } else { now.frame };
        vec![
            (crate::i18n::tr("Video").to_string(), format!("{}  {} × {}{}", codec, size.0, size.1, fps)),
            (crate::i18n::tr("Decoder output").to_string(), if now.chroma.is_empty() { "?".to_string() } else { now.chroma.clone() }),
            (crate::i18n::tr("Decoded").to_string(), format!("{} /s{}", n(self.rates.decoded), total(now.decoded))),
            (crate::i18n::tr("Shown by libVLC").to_string(), format!("{} /s{}", n(self.rates.displayed), total(now.displayed))),
            (crate::i18n::tr("Lost (late)").to_string(), format!("{} /s{}", n(self.rates.lost), total(now.lost))),
            (crate::i18n::tr("To the window").to_string(), format!("{} /s{}", n(self.rates.to_window), total(now.to_window))),
            (crate::i18n::tr("Left out by yPlayer").to_string(), format!("{} /s{}", n(self.rates.skipped), total(now.skipped))),
            (crate::i18n::tr("Damaged data").to_string(), format!("{}  ·  {} {}", now.corrupted, crate::i18n::tr("audio lost"), now.lost_audio)),
            (crate::i18n::tr("Input").to_string(), if self.read { format!("{} kb/s", now.input_kbps.round() as i64) } else { "–".to_string() }),
            (crate::i18n::tr("Screen").to_string(), if now.hz > 0.0 { format!("{:.1} Hz", now.hz) } else { crate::i18n::tr("refreshes not known").to_string() }),
        ]
    }

    /// StatsPanel.qml's Rectangle: `width: col.implicitWidth + 24`, `height: col.implicitHeight + 20`
    pub fn show(&mut self, ui: &Ui, _theme: &Theme, area: Rect) -> bool {
        let rows = self.rows();
        let font12 = t::font(12.0);
        let font13 = t::font(13.0);
        let font14 = t::font(14.0);
        // the column's implicit width: the widest of the rows (label 130 + spacing 10 + value) and the head.
        // The reference's label box is 130 wide, cut for its English labels; an Arabic label is longer than the
        // English it replaces ("الإطارات المفكوكة ترميزًا" against "Decoded"), so the box grows to the widest label
        // and never shrinks below the reference's 130. With the English table the number is 130 and nothing moves.
        let label_w = rows
            .iter()
            .fold(130.0_f32, |w, (label, _)| w.max(crate::ui::layout::text_width(ui, label, font12.clone())));
        let mut col_w = crate::ui::layout::text_width(ui, crate::i18n::tr("Statistics"), font13.clone()) + 8.0
            + ui.painter().layout_no_wrap("×".to_string(), font14.clone(), Color32::WHITE).size().x;
        for (_label, value) in &rows {
            let w = label_w + 10.0 + ui.painter().layout_no_wrap(value.clone(), font12.clone(), Color32::WHITE).size().x;
            col_w = col_w.max(w);
        }
        let row_h = ui.painter().layout_no_wrap("Ag".to_string(), font12.clone(), Color32::WHITE).size().y;
        let head_h = ui.painter().layout_no_wrap("Ag".to_string(), font13.clone(), Color32::WHITE).size().y.max(
            ui.painter().layout_no_wrap("×".to_string(), font14.clone(), Color32::WHITE).size().y,
        );
        let col_h = head_h + 3.0 + rows.len() as f32 * row_h + (rows.len() as f32 - 1.0) * 3.0;
        let w = col_w + 24.0;
        let h = col_h + 20.0;
        let rect = Rect::from_min_size(pos2(area.left() + 16.0, area.top() + 16.0), vec2(w, h));
        ui.painter().rect_filled(rect, 8.0, Color32::from_black_alpha(184));
        ui.painter().rect_stroke(rect, 8.0, egui::Stroke::new(1.0_f32, Color32::from_white_alpha(31)), egui::StrokeKind::Inside);
        let mut y = rect.top() + 10.0;
        // The head is StatsPanel.qml's `Row { T(title); T("×") }` and the rows are `Row { T(label, width 130); T(value) }`.
        // Qt mirrors a Row inside a right-to-left item, so in Arabic the title sits at the panel's right edge with
        // its × to its left, and each row puts its 130-wide label at the right edge with the value to the label's left.
        let rtl = crate::i18n::rtl();
        // the head: "Statistics" 13 DemiBold white, then the × that closes it
        let title = crate::i18n::tr("Statistics");
        let title_w = crate::ui::layout::text_width(ui, title, font13.clone());
        let cross = if rtl {
            t::t(ui.painter(), pos2(rect.right() - 12.0, y), Align2::RIGHT_TOP, title, 13.0, Color32::WHITE);
            Rect::from_min_size(pos2(rect.right() - 12.0 - title_w - 8.0 - 14.0, y - 1.0), vec2(14.0, head_h + 2.0))
        } else {
            t::t(ui.painter(), pos2(rect.left() + 12.0, y), Align2::LEFT_TOP, title, 13.0, Color32::WHITE);
            Rect::from_min_size(pos2(rect.left() + 12.0 + title_w + 8.0, y - 1.0), vec2(14.0, head_h + 2.0))
        };
        let hit = Rect::from_min_max(pos2(cross.left() - 6.0, cross.top() - 6.0), pos2(cross.right() + 6.0, cross.bottom() + 6.0));
        let resp = ui.interact(hit, egui::Id::new("stats-close"), Sense::click());
        let clicked = resp.clicked();
        let _ = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
        t::t(ui.painter(), cross.left_top(), Align2::LEFT_TOP, "×", 14.0, Color32::from_rgb(0xbb, 0xbb, 0xbb));
        y += head_h + 3.0;
        for (label, value) in &rows {
            if rtl {
                t::t(ui.painter(), pos2(rect.right() - 12.0, y), Align2::RIGHT_TOP, label, 12.0, Color32::from_rgb(0xbb, 0xbb, 0xbb));
                t::t(ui.painter(), pos2(rect.right() - 12.0 - label_w - 10.0, y), Align2::RIGHT_TOP, value, 12.0, Color32::WHITE);
            } else {
                t::t(ui.painter(), pos2(rect.left() + 12.0, y), Align2::LEFT_TOP, label, 12.0, Color32::from_rgb(0xbb, 0xbb, 0xbb));
                t::t(ui.painter(), pos2(rect.left() + 12.0 + label_w + 10.0, y), Align2::LEFT_TOP, value, 12.0, Color32::WHITE);
            }
            y += row_h + 3.0;
        }
        clicked
    }
}
