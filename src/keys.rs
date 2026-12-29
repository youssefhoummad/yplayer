// KeyFilter (qt/src/keyfilter.cpp) + Playback.qml's action table: the reference's own key names, its own keys,
// and the order it tests them in. A key name is what the reference calls the key ("Space", "k", "L" for shift+L,
// "Shift+ArrowLeft", "Ctrl+ArrowRight", ">", "[", "F5"); the actions are Playback.qml `actions` copied as they are,
// so a key we have not built an effect for stays unbound instead of doing something invented.
use egui::{Key, Modifiers};

pub struct Action {
    pub id: &'static str,
    pub label: &'static str,
    pub keys: &'static [&'static str],
}

/// Playback.qml actions, in its order (the first action that owns a key wins, as `keyMap` does).
pub const ACTIONS: &[Action] = &[
    Action { id: "playPause", label: "Play / pause", keys: &["Space", "k", "MediaPlayPause"] },
    Action { id: "stop", label: "Stop", keys: &["s", "MediaStop"] },
    Action { id: "next", label: "Next", keys: &["n", ">", "MediaTrackNext"] },
    Action { id: "prev", label: "Previous", keys: &["p", "<", "MediaTrackPrevious"] },
    Action { id: "fastHold", label: "Hold for 2× speed", keys: &["Shift+Space"] },
    Action { id: "seekFwd", label: "Seek forward", keys: &["ArrowRight"] },
    Action { id: "seekBack", label: "Seek backward", keys: &["ArrowLeft"] },
    Action { id: "seekFwdShort", label: "Seek 3 s forward", keys: &["Shift+ArrowRight"] },
    Action { id: "seekBackShort", label: "Seek 3 s backward", keys: &["Shift+ArrowLeft"] },
    Action { id: "seekFwdMin", label: "Seek 1 min forward", keys: &["Ctrl+ArrowRight"] },
    Action { id: "seekBackMin", label: "Seek 1 min backward", keys: &["Ctrl+ArrowLeft"] },
    Action { id: "seekFwd5Min", label: "Seek 5 min forward", keys: &["Alt+ArrowRight"] },
    Action { id: "seekBack5Min", label: "Seek 5 min backward", keys: &["Alt+ArrowLeft"] },
    Action { id: "volUp", label: "Volume up", keys: &["ArrowUp"] },
    Action { id: "volDown", label: "Volume down", keys: &["ArrowDown"] },
    Action { id: "mute", label: "Mute", keys: &["m"] },
    Action { id: "fullscreen", label: "Fullscreen", keys: &["f"] },
    Action { id: "pip", label: "Picture-in-picture on / off", keys: &["i"] },
    Action { id: "library", label: "Library / player", keys: &["l"] },
    Action { id: "queue", label: "Show / hide queue", keys: &["q"] },
    Action { id: "sidebar", label: "Show / hide sidebar", keys: &["L"] },
    Action { id: "rescan", label: "Rescan", keys: &["F5"] },
    Action { id: "lyrics", label: "Show lyrics", keys: &["y"] },
    Action { id: "subs", label: "Cycle subtitle track", keys: &["v"] },
    Action { id: "liveSubs", label: "Live subtitles on / off", keys: &["V"] },
    Action { id: "readAloud", label: "Read subtitles aloud on / off", keys: &["t"] },
    Action { id: "audio", label: "Cycle audio track", keys: &["b"] },
    Action { id: "subMinus", label: "Subtitle delay −", keys: &["g"] },
    Action { id: "subPlus", label: "Subtitle delay +", keys: &["h"] },
    // Playback.qml:405 `["subSync", "Sync subtitles automatically", ["G"], …]` - the capital is the shift, which is how
    // this table writes every shifted letter; "Shift+G" drew the modifier twice (Shift and SHIFT) on that one row
    Action { id: "subSync", label: "Sync subtitles automatically", keys: &["G"] },
    Action { id: "snapshot", label: "Snapshot", keys: &["S"] },
    Action { id: "record", label: "Record", keys: &["r", "R"] },
    Action { id: "slower", label: "Slower", keys: &["["] },
    Action { id: "faster", label: "Faster", keys: &["]"] },
    Action { id: "normalSpeed", label: "Normal speed", keys: &["="] },
    Action { id: "frameNext", label: "Next frame", keys: &["."] },
    Action { id: "framePrev", label: "Previous frame", keys: &[","] },
    Action { id: "nextChapter", label: "Next chapter / bookmark", keys: &["N"] },
    Action { id: "prevChapter", label: "Previous chapter / bookmark", keys: &["P"] },
    Action { id: "bookmark", label: "Add bookmark", keys: &["Ctrl+b"] },
    // Playback.qml:415 binds abRepeat to lowercase "a", while the menu row that shows the hint draws the capital
    // "A" (Main.qml:1215). One key, two spellings, both the reference's own - do not "fix" either one.
    Action { id: "abRepeat", label: "A-B repeat (set A, set B, off)", keys: &["a"] },
    Action { id: "bookmarks", label: "Chapters and bookmarks", keys: &["Ctrl+B"] },
    Action { id: "dvdMenu", label: "DVD menu", keys: &["M"] },
    Action { id: "audioEarlier", label: "Audio delay − (sound earlier)", keys: &["j"] },
    Action { id: "audioLater", label: "Audio delay + (sound later)", keys: &["J"] },
];

/// yPlayerRTL: in Arabic the horizontal arrows run with the text - LEFT is forward, RIGHT is back - so the two are
/// exchanged at every step (plain, Shift, Ctrl, Alt). The swap is applied to the key that arrives AND to the key a
/// row shows, so a menu can never advertise a key that does something else. Vertical arrows, and the caret in a text
/// field (text_model.rs), are not touched: a caret moves the way the text runs.
pub fn arrow_swap(name: &str) -> std::borrow::Cow<'_, str> {
    if !crate::i18n::rtl() {
        return std::borrow::Cow::Borrowed(name);
    }
    const R: &str = "ArrowRight";
    const L: &str = "ArrowLeft";
    // her decision, 23 December 2026 («بدلهم»): the two characters swap as well - ">" is previous and "<" is next in
    // Arabic, the same mirroring as the arrows, because the character that points left moves forward in the list
    if name == ">" {
        return std::borrow::Cow::Borrowed("<");
    }
    if name == "<" {
        return std::borrow::Cow::Borrowed(">");
    }
    if name.contains(R) {
        std::borrow::Cow::Owned(name.replace(R, L))
    } else if name.contains(L) {
        std::borrow::Cow::Owned(name.replace(L, R))
    } else {
        std::borrow::Cow::Borrowed(name)
    }
}

/// The reference's name for a key press (KeyFilter's names): letters carry their case, arrows carry their
/// modifier, ">" and "<" are shift with the full stop and the comma.
pub fn name_of(key: Key, mods: Modifiers) -> Option<String> {
    name_of_raw(key, mods).map(|n| arrow_swap(&n).into_owned())
}

fn name_of_raw(key: Key, mods: Modifiers) -> Option<String> {
    // a letter is written as it is typed: shift makes it the capital letter (the reference's "L", "S", "Ctrl+B")
    let c = match key {
        Key::A => Some('a'), Key::B => Some('b'), Key::C => Some('c'), Key::D => Some('d'),
        Key::E => Some('e'), Key::F => Some('f'), Key::G => Some('g'), Key::H => Some('h'),
        Key::I => Some('i'), Key::J => Some('j'), Key::K => Some('k'), Key::L => Some('l'),
        Key::M => Some('m'), Key::N => Some('n'), Key::O => Some('o'), Key::P => Some('p'),
        Key::Q => Some('q'), Key::R => Some('r'), Key::S => Some('s'), Key::T => Some('t'),
        Key::U => Some('u'), Key::V => Some('v'), Key::W => Some('w'), Key::X => Some('x'),
        Key::Y => Some('y'), Key::Z => Some('z'),
        _ => None,
    };
    if let Some(c) = c {
        let name = if mods.shift { c.to_ascii_uppercase().to_string() } else { c.to_string() };
        return Some(if mods.ctrl {
            format!("Ctrl+{name}")
        } else if mods.alt {
            format!("Alt+{name}")
        } else {
            name
        });
    }
    let base: &str = match key {
        Key::Space => "Space",
        Key::ArrowLeft => "ArrowLeft",
        Key::ArrowRight => "ArrowRight",
        Key::ArrowUp => "ArrowUp",
        Key::ArrowDown => "ArrowDown",
        Key::Escape => "Escape",
        Key::Delete => "Delete",
        Key::F1 => "F1",
        Key::F5 => "F5",
        Key::F11 => "F11",
        Key::Num0 => "0",
        Key::Num1 => "1",
        Key::Num2 => "2",
        Key::Num3 => "3",
        Key::Num4 => "4",
        Key::Num5 => "5",
        Key::Num6 => "6",
        Key::Num7 => "7",
        Key::Num8 => "8",
        Key::Num9 => "9",
        Key::OpenBracket => "[",
        Key::CloseBracket => "]",
        Key::Equals => "=",
        Key::Backslash => "\\",
        Key::Period => if mods.shift { ">" } else { "." },
        Key::Comma => if mods.shift { "<" } else { "," },
        _ => return None,
    };
    if mods.ctrl {
        return Some(format!("Ctrl+{base}"));
    }
    if mods.alt {
        return Some(format!("Alt+{base}"));
    }
    if mods.shift && base != ">" && base != "<" {
        return Some(format!("Shift+{base}"));
    }
    Some(base.to_owned())
}

/// Playback.qml keyMap: the first action that lists the key owns it (a rebound key belongs to the action the
/// user gave it to).
pub fn action_for(settings: &crate::settings::Settings, name: &str) -> Option<&'static str> {
    key_map(settings).get(name).copied()
}

// ---- Settings → Controls: the reference's keysFor / setKeys / keyMap over Settings.values.keys ----

pub fn default_keys(id: &str) -> &'static [&'static str] {
    ACTIONS.iter().find(|a| a.id == id).map(|a| a.keys).unwrap_or(&[])
}

/// Playback.qml:411 `keysFor(id)`: the settings' keys for the action, or its defaults when it has none of its own.
pub fn keys_for(settings: &crate::settings::Settings, id: &str) -> Vec<String> {
    match settings.get_keys().get(id) {
        Some(list) => list.clone(),
        None => default_keys(id).iter().map(|k| (*k).to_string()).collect(),
    }
}

/// Playback.qml:412 `keyMap`: the first action (in `actions` order) that owns a key keeps it.
pub fn key_map(settings: &crate::settings::Settings) -> std::collections::BTreeMap<String, &'static str> {
    let custom = settings.get_keys();
    let mut m = std::collections::BTreeMap::new();
    for action in ACTIONS {
        let keys: Vec<String> = match custom.get(action.id) {
            Some(list) => list.clone(),
            None => action.keys.iter().map(|k| (*k).to_string()).collect(),
        };
        for k in keys {
            m.entry(k).or_insert(action.id);
        }
    }
    m
}

/// Playback.qml:406 `setKeys(id, list)`: the key leaves any other action that had it, and [] removes the
/// action's keys.
pub fn set_keys(settings: &mut crate::settings::Settings, id: &str, list: Vec<String>) {
    let mut c = settings.get_keys();
    for k in &list {
        for action in ACTIONS {
            if action.id == id {
                continue;
            }
            let theirs: Vec<String> = match c.get(action.id) {
                Some(l) => l.clone(),
                None => action.keys.iter().map(|x| (*x).to_string()).collect(),
            };
            if theirs.iter().any(|x| x == k) {
                c.insert(action.id.to_string(), theirs.into_iter().filter(|x| x != k).collect());
            }
        }
    }
    c.insert(id.to_string(), list);
    settings.set_keys(&c);
}

#[cfg(test)]
mod rebind_tests {
    use super::*;

    /// The whole path of a changed shortcut: the settings hold it, the key map follows it at once, the old key is
    /// free, a key belongs to one action only, and the next run reads the same thing back.
    #[test]
    fn a_changed_key_is_the_one_that_works() {
        let dir = std::env::temp_dir().join(format!("yplayer-keys-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        std::env::set_var("YPLAYER_USER_DATA", &dir);
        let mut s = crate::settings::Settings::load();
        // the defaults: f is fullscreen, x belongs to nobody
        assert_eq!(action_for(&s, "f"), Some("fullscreen"), "the default key");
        assert_eq!(action_for(&s, "x"), None, "x is free to begin with");
        // what the Controls page does when Change is pressed and x is typed
        set_keys(&mut s, "fullscreen", vec!["x".to_string()]);
        assert_eq!(action_for(&s, "x"), Some("fullscreen"), "the new key works at once");
        assert_eq!(action_for(&s, "f"), None, "the old key is free");
        // a key belongs to one action only: giving x to mute takes it away from fullscreen
        set_keys(&mut s, "mute", vec!["x".to_string()]);
        assert_eq!(action_for(&s, "x"), Some("mute"));
        assert!(keys_for(&s, "fullscreen").is_empty(), "fullscreen lost the key it shared");
        // stored, and read back by the next run
        s.save();
        let s2 = crate::settings::Settings::load();
        assert_eq!(action_for(&s2, "x"), Some("mute"), "the next run has the same keys");
        // Reset to defaults puts everything back
        let mut s3 = s2;
        s3.set_keys(&std::collections::BTreeMap::new());
        assert_eq!(action_for(&s3, "f"), Some("fullscreen"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
