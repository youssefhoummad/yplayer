// PlayerView.qml, the overlays: the spinner while a file opens or buffers, the play/pause flash, and holding
// the button to play at 2x (#46).
use std::time::{Duration, Instant};

#[derive(Default)]
pub struct Stage {
    pub flash_until: Option<Instant>,
    pub flash_playing: bool,
    pub press_at: Option<Instant>,
    pub holding: bool,
    /// When the stage itself last saw a click, so a double click is two clicks on the picture and not the
    /// second half of a double click that began on a card in the library.
    pub last_click_at: Option<Instant>,
    /// Playback.qml fastStart(0) / fastEnd(): the hold on the picture asked for 2x, or for the end of it
    pub fast_start: bool,
    pub fast_end: bool,
    /// PlayerView.qml:264-266 `skipClick`: the press that closed the quick settings on the picture is not a click,
    /// a menu or a hold. It stays set until the button comes up, so holding the button down after the panel closes
    /// does not turn into the 2x either.
    pub swallow_press: bool,
}

impl Stage {
    /// The click the stage saw: a short press plays or pauses (and flashes), a long one was the 2x hold.
    pub fn clicked(&mut self, playing: bool) {
        self.flash_until = Some(Instant::now() + Duration::from_millis(450));
        self.flash_playing = !playing;
    }

    /// Is the flash still showing, and how strongly (1 at once, 0 when it has gone)
    pub fn flash(&self) -> Option<(bool, f32)> {
        let until = self.flash_until?;
        let now = Instant::now();
        if now >= until {
            return None;
        }
        let left = (until - now).as_secs_f32() / 0.45;
        Some((self.flash_playing, left.min(1.0)))
    }
}
