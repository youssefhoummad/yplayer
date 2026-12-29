// settings.cpp - the settings, kept in settings.json next to the app's data (the reference's Settings).
//
// The reference reads and writes a flat JSON object and QML asks for a key by name. The same shape is
// kept here, so a key the reference writes can be read back by name and nothing has to be re-modelled.
use std::collections::BTreeMap;
use std::path::PathBuf;

use serde_json::{Map, Value};

pub struct Settings {
    path: PathBuf,
    values: Map<String, Value>,
    dirty: bool,
}

impl Settings {
    pub fn load() -> Self {
        let dir = data_dir();
        let path = dir.join("settings.json");
        let mut values = Map::new();
        if let Ok(text) = std::fs::read_to_string(&path) {
            match serde_json::from_str::<Value>(&text) {
                Ok(Value::Object(map)) => values = map,
                // the file is kept aside before the defaults take its place
                _ => crate::proc::keep_corrupt(&path),
            }
        }
        Self { path, values, dirty: false }
    }

    pub fn get_bool(&self, key: &str, default: bool) -> bool {
        match self.values.get(key) {
            Some(Value::Bool(b)) => *b,
            _ => default,
        }
    }

    /// Whether the key is in the file at all - used to write a default once without ever overwriting a choice.
    pub fn has(&self, key: &str) -> bool {
        self.values.contains_key(key)
    }

    pub fn get_str(&self, key: &str, default: &str) -> String {
        match self.values.get(key) {
            Some(Value::String(s)) => s.clone(),
            _ => default.to_string(),
        }
    }

    pub fn get_str_list(&self, key: &str) -> Vec<String> {
        match self.values.get(key) {
            Some(Value::Array(items)) => items.iter().filter_map(|v| v.as_str().map(|s| s.to_string())).collect(),
            _ => Vec::new(),
        }
    }

    pub fn set_str_list(&mut self, key: &str, items: &[String]) {
        let array: Vec<Value> = items.iter().map(|s| Value::String(s.clone())).collect();
        self.values.insert(key.to_string(), Value::Array(array));
        self.dirty = true;
    }

    pub fn set_bool(&mut self, key: &str, value: bool) {
        if self.get_bool(key, !value) != value {
            self.values.insert(key.to_string(), Value::Bool(value));
            self.dirty = true;
        }
    }

    pub fn set_str(&mut self, key: &str, value: &str) {
        if self.get_str(key, "\u{0}") != value {
            self.values.insert(key.to_string(), Value::String(value.to_string()));
            self.dirty = true;
        }
    }

    /// ControlsPage.qml #109 / System::setScrollSpeed: how far a notch of the wheel scrolls, against the system's
    /// own (Main.qml:1332's own fallback is 150%). The port's lists take egui's wheel delta, so the same percentage
    /// scales that: 100% is egui's own notch.
    pub fn scroll_factor(&self) -> f32 {
        let percent: f32 = self.get_str("scrollSpeed", "150").parse().unwrap_or(150.0);
        percent.clamp(25.0, 500.0) / 100.0
    }

    /// Settings → Controls: `keys` is an object of action id → its keys (Playback.qml setKeys), so a key that is
    /// not in it keeps the action's default keys.
    pub fn get_keys(&self) -> BTreeMap<String, Vec<String>> {
        let mut out = BTreeMap::new();
        if let Some(Value::Object(map)) = self.values.get("keys") {
            for (id, list) in map {
                if let Some(items) = list.as_array() {
                    let keys: Vec<String> = items.iter().filter_map(|v| v.as_str().map(|s| s.to_string())).collect();
                    out.insert(id.clone(), keys);
                }
            }
        }
        out
    }

    pub fn set_keys(&mut self, map: &BTreeMap<String, Vec<String>>) {
        let mut obj = Map::new();
        for (id, list) in map {
            obj.insert(id.clone(), Value::Array(list.iter().map(|k| Value::String(k.clone())).collect()));
        }
        self.values.insert("keys".to_string(), Value::Object(obj));
        self.dirty = true;
    }

    pub fn save(&mut self) {
        if !self.dirty {
            return;
        }
        if let Some(parent) = self.path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let sorted: BTreeMap<&String, &Value> = self.values.iter().collect();
        if let Ok(text) = serde_json::to_string_pretty(&sorted) {
            if crate::proc::write_atomic(&self.path, &text).is_ok() {
                self.dirty = false;
            }
        }
    }
}

/// Library::builtinSoundfont() (library.cpp:756-759): `VLCR_SOUNDFONT` when it is set, else the reference's own
/// `FluidR3Mono_GM.sf3` **next to the program** - the same place the reference ships it, and the same file
/// (14,563,174 bytes). Her decision of 28 December 2026: the SoundFont leaves the exe and sits beside it, so the
/// program is two files and the exe is small again. Nothing is written anywhere: a missing file is a MIDI that plays
/// without its instruments, said in one line, not a program that stops (her rule: a missing dependency never stops
/// the app).
pub fn builtin_soundfont() -> Option<String> {
    if let Ok(p) = std::env::var("VLCR_SOUNDFONT") {
        return Some(p);
    }
    let beside = std::env::current_exe().ok()?.parent()?.join("FluidR3Mono_GM.sf3");
    if beside.exists() {
        return Some(beside.to_string_lossy().to_string());
    }
    crate::log::line(&format!("soundfont: {} is not next to the program, MIDI plays without it", beside.display()));
    None
}

/// Library::recordingsDir() (library.cpp:714): the OS Movies folder + "/Vela Player". Like snapshots_dir this port
/// writes its own name in the same place, and YPLAYER_MOVIES overrides it for the harness.
pub fn recordings_dir() -> String {
    if let Ok(dir) = std::env::var("YPLAYER_MOVIES") {
        return dir;
    }
    #[cfg(target_os = "windows")]
    if let Ok(profile) = std::env::var("USERPROFILE") {
        return format!("{profile}\\Videos\\yPlayer");
    }
    if let Ok(xdg) = std::env::var("XDG_VIDEOS_DIR") {
        return format!("{xdg}/yPlayer");
    }
    let home = std::env::var("HOME").unwrap_or_else(|_| ".".to_string());
    format!("{home}/Videos/yPlayer")
}

/// Library::videosDir() (library.cpp:712): the OS Movies folder itself - the welcome step fills its field with the
/// first media folder, or this one when there is none yet.
pub fn movies_dir() -> String {
    if let Ok(dir) = std::env::var("YPLAYER_MOVIES_DIR") {
        return dir;
    }
    #[cfg(target_os = "windows")]
    if let Ok(profile) = std::env::var("USERPROFILE") {
        return format!("{profile}\\Videos");
    }
    if let Ok(xdg) = std::env::var("XDG_VIDEOS_DIR") {
        return xdg;
    }
    let home = std::env::var("HOME").unwrap_or_else(|_| ".".to_string());
    format!("{home}/Videos")
}

pub fn snapshots_dir() -> String {
    if let Ok(dir) = std::env::var("YPLAYER_PICTURES") {
        return dir;
    }
    #[cfg(target_os = "windows")]
    if let Ok(profile) = std::env::var("USERPROFILE") {
        return format!("{profile}\\Pictures\\yPlayer");
    }
    if let Ok(xdg) = std::env::var("XDG_PICTURES_DIR") {
        return format!("{xdg}/yPlayer");
    }
    let home = std::env::var("HOME").unwrap_or_else(|_| ".".to_string());
    format!("{home}/Pictures/yPlayer")
}

/// The app's data folder, as QStandardPaths::AppDataLocation gave the reference.
pub fn data_dir() -> PathBuf {
    if let Ok(dir) = std::env::var("YPLAYER_USER_DATA") {
        return PathBuf::from(dir);
    }
    // Windows: the user's own settings folder, %APPDATA%\yPlayer - never next to the exe
    #[cfg(target_os = "windows")]
    if let Ok(appdata) = std::env::var("APPDATA") {
        return PathBuf::from(appdata).join("yPlayer");
    }
    let base = std::env::var("XDG_DATA_HOME")
        .ok()
        .map(PathBuf::from)
        .or_else(|| std::env::var("HOME").ok().map(|h| PathBuf::from(h).join(".local/share")))
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("yPlayer")
}
