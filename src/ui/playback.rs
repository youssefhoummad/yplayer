// Playback.qml (the parts the control bar needs): the time format, the volume and what is being played.
use crate::settings::Settings;

pub struct Playback {
    pub volume: f32,   // 0…1, as Settings → volume (0.8 by default)
    /// AudioPage.qml:29-31 (#139): "Volume boost" (gain, percent) and "Maximum volume" (maxVolume, percent)
    pub gain: f32,
    pub max_out: f32,
    pub muted: bool,
    /// Playback.qml:260 (#138) `property real duck: 1`: the film's own sound while a subtitle line is read aloud
    /// (ReadAloud.qml:62-63 writes it; the volume the player gets is the one multiplied by it)
    pub duck: f32,
    /// ControlBar.qml:130 `onReleased: root.pb.volOsd()` - the bar asks for the OSD when the drag ends; the main
    /// window owns the OSD, so the flag carries the request out of the bar
    pub vol_osd: bool,
    pub show_remaining: bool, // #69: the length, or the time left ("-00:53")
    pub dragging: Option<f32>, // the seek bar while it is dragged (0…1)
    pub rate: f32,             // Settings → speed: the picture's rate ("[" and "]" change it)
    /// Playback.qml #46: the hold at 2x. `fast_key` is the key that is held (0: the mouse).
    pub fast: bool,
    pub fast_key: u32,
    pub fast_since: Option<std::time::Instant>,
}

/// Playback.qml:17-28 qualityLabel(sz): the picture's quality in the reference's own words. The height it judges is
/// the smaller side, or the larger side's 9/16 when that is bigger (so a 1920x1080 file reads 1080 and a rotated
/// 1080x1920 one reads the same), then the bands are the reference's, and below them the nearest of its standards.
pub fn quality_label(w: u32, h: u32) -> String {
    if w == 0 || h == 0 {
        return String::new();
    }
    let (w, h) = (w as f64, h as f64);
    let hh = w.min(h).max((w.max(h) * 9.0 / 16.0).round());
    if hh >= 2000.0 {
        return if hh >= 4000.0 { "8K".to_string() } else { "4K".to_string() };
    }
    if hh >= 1400.0 {
        return "1440p QHD".to_string();
    }
    if hh >= 1000.0 {
        return "1080p Full HD".to_string();
    }
    if hh >= 700.0 {
        return "720p HD".to_string();
    }
    let std = [576.0, 480.0, 360.0, 240.0, 144.0];
    let mut best = std[0];
    for v in std {
        if (v - hh).abs() < (best - hh).abs() {
            best = v;
        }
    }
    format!("{}p SD", best as i32)
}

impl Playback {
    pub fn new(settings: &Settings) -> Self {
        let volume = match settings.get_str("volume", "0.8").parse::<f32>() {
            Ok(v) => v.clamp(0.0, 1.0),
            Err(_) => 0.8,
        };
        let rate = settings.get_str("speed", "1").parse::<f32>().unwrap_or(1.0).clamp(0.25, 4.0);
        // Playback.qml:247-248: the ceiling is 0.1…2 of full scale, and the bar's top is where the boost meets it
        let gain = settings.get_str("gain", "100").parse::<f32>().unwrap_or(100.0);
        let max_out = (settings.get_str("maxVolume", "200").parse::<f32>().unwrap_or(200.0) / 100.0).clamp(0.1, 2.0);
        Self { volume, gain, max_out, muted: false, duck: 1.0, vol_osd: false, show_remaining: settings.get_bool("showRemaining", false), dragging: None, rate, fast: false, fast_key: 0, fast_since: None }
    }

    /// Playback.qml fmt(): HH:MM:SS
    pub fn fmt(seconds: f64) -> String {
        let s = if seconds.is_finite() && seconds > 0.0 { seconds.floor() as i64 } else { 0 };
        format!("{:02}:{:02}:{:02}", s / 3600, (s % 3600) / 60, s % 60)
    }

    /// Playback.qml:248 `volTop`: the highest the volume bar goes - where the boost meets the ceiling
    pub fn vol_top(&self) -> f32 {
        (self.max_out * 100.0 / self.gain.max(1.0)).min(1.0)
    }

    /// Playback.qml:253 `outLevel`: what actually leaves the app - the volume with the boost, never above the ceiling
    pub fn out_level(&self) -> f32 {
        self.max_out.min(self.volume * self.gain / 100.0)
    }

    /// libVLC's volume: 100 is normal, the bar is 0…1. Playback.qml:249 binds the player to
    /// `Math.round(Math.min(maxOut, volume * gain / 100) * duck * 100)`.
    pub fn libvlc_volume(&self) -> i32 {
        (self.out_level() * self.duck * 100.0).round() as i32
    }
}
