// System::keepAwake (system.cpp:508-...) and Main.qml:1335-1337 (#61): while something plays the computer stays
// awake, and with a video the screen stays on too. A song leaves the screen to sleep (level 1), a video does not
// (level 2), and nothing playing releases both (level 0).
//
// The reference's own guard comes with it: `if (level == m_awake) return;` - the call is made when the level
// changes, not once a frame, so the log has one line each way instead of sixty a second.
use std::sync::atomic::{AtomicI32, Ordering};

/// The level the machine was last asked for, so an unchanged level is not asked for again.
static AWAKE: AtomicI32 = AtomicI32::new(0);

#[cfg(windows)]
#[link(name = "kernel32")]
extern "system" {
    /// The call the reference makes from the UI thread; ES_CONTINUOUS makes the flags hold until they change again.
    fn SetThreadExecutionState(flags: u32) -> u32;
}

/// Main.qml:1336 `readonly property int awake: player.playing ? (current && current.type === "audio" ? 1 : 2) : 0`
pub fn level_for(playing: bool, audio: bool) -> i32 {
    if !playing {
        0
    } else if audio {
        1
    } else {
        2
    }
}

/// Asks the system for `level`, if it is not already the level in force.
pub fn keep_awake(level: i32) {
    if AWAKE.swap(level, Ordering::SeqCst) == level {
        return;
    }
    #[cfg(windows)]
    {
        // ES_CONTINUOUS | ES_SYSTEM_REQUIRED (level >= 1) | ES_DISPLAY_REQUIRED (level >= 2)
        const ES_CONTINUOUS: u32 = 0x8000_0000;
        const ES_SYSTEM_REQUIRED: u32 = 0x0000_0001;
        const ES_DISPLAY_REQUIRED: u32 = 0x0000_0002;
        let mut flags = ES_CONTINUOUS;
        if level >= 1 {
            flags |= ES_SYSTEM_REQUIRED;
        }
        if level >= 2 {
            flags |= ES_DISPLAY_REQUIRED;
        }
        // SAFETY: SetThreadExecutionState takes a flag word and returns the previous state; it touches no memory.
        // It is called from the UI thread (MainWindow::update), which is the thread whose state it sets.
        let previous = unsafe { SetThreadExecutionState(flags) };
        crate::log::line(&format!("keepAwake: level {level} (0x{flags:08x}) previous=0x{previous:08x}"));
    }
    #[cfg(not(windows))]
    {
        // the reference has macOS IOKit, Android and a DBus screensaver inhibitor here; this port is delivered for
        // Windows, so the level is recorded and logged and no call is made
        crate::log::line(&format!("keepAwake: level {level} (no platform call on this build)"));
    }
}
