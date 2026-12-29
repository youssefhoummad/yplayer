//! A measurement, not a feature: names the libVLC call the main loop is stuck in.
//!
//! On 0.8.220 a sound file recorded fine until the media ended, and then the app stopped drawing, stopped
//! logging its once-a-second state line, and stayed alive as a process - a hang, not a crash. The port polls
//! libVLC from the UI thread (`libvlc_media_player_get_time`, `libvlc_media_player_get_state`), so the likeliest
//! shape is that one of those calls does not return while the record sout tears down at the end of the input.
//!
//! This module records which call was entered last and how long ago the loop last moved, and a watchdog thread
//! prints the answer when the loop has not moved for two seconds. It is inert unless YPLAYER_WATCHDOG is set, so
//! a shipped build carries nothing but two atomic stores.

use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::OnceLock;
use std::time::Instant;

const NAMES: [&str; 13] = [
    "tick",
    "entering get_time",
    "entering get_state",
    "entering open",
    "entering record start",
    "entering record stop",
    "entering stop",
    "entering release",
    "library scan",
    "apply_cached_probes",
    "start_probe",
    "poll_probe",
    "apply_probe (thumbnail)",
];

static START: OnceLock<Instant> = OnceLock::new();
static LAST: AtomicU64 = AtomicU64::new(0);
static PHASE: AtomicUsize = AtomicUsize::new(0);
static ENABLED: OnceLock<bool> = OnceLock::new();

fn enabled() -> bool {
    *ENABLED.get_or_init(|| std::env::var("YPLAYER_WATCHDOG").is_ok())
}

fn now_ms() -> u64 {
    START.get_or_init(Instant::now).elapsed().as_millis() as u64
}

/// Mark the phase the main loop is entering. Cheap enough for the tick.
pub fn mark(phase: usize) {
    if !enabled() {
        return;
    }
    LAST.store(now_ms(), Ordering::Relaxed);
    PHASE.store(phase, Ordering::Relaxed);
}

/// A phase the loop has entered and returned from: same as mark, for symmetry at call sites.
pub fn done(phase: usize) {
    mark(phase);
}

/// Start the watchdog thread. Called once, from main, after the log is open.
pub fn start() {
    if !enabled() {
        return;
    }
    START.get_or_init(Instant::now);
    mark(0);
    std::thread::spawn(|| {
        // Two states only: quiet (the loop is moving) and stalled (reported once, until it moves again). The earlier
        // version compared against the value it had just stored and so stayed quiet through the recovery.
        let mut stalled_since: Option<u64> = None;
        loop {
            std::thread::sleep(std::time::Duration::from_millis(250));
            let last = LAST.load(Ordering::Relaxed);
            let now = now_ms();
            let idle = now.saturating_sub(last);
            match stalled_since {
                None if idle >= 2000 => {
                    stalled_since = Some(last);
                    let phase = PHASE.load(Ordering::Relaxed);
                    let name = NAMES.get(phase).copied().unwrap_or("unknown");
                    crate::log::line(&format!(
                        "watchdog: main loop has not moved for {} ms, last phase: {} (phase {})",
                        idle, name, phase
                    ));
                }
                Some(from) if idle < 2000 => {
                    let phase = PHASE.load(Ordering::Relaxed);
                    let name = NAMES.get(phase).copied().unwrap_or("unknown");
                    crate::log::line(&format!(
                        "watchdog: main loop moved again after {} ms stuck on {} (phase {})",
                        now.saturating_sub(from), name, phase
                    ));
                    stalled_since = None;
                }
                _ => {}
            }
        }
    });
}
