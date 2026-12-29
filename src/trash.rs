//! #172: System::moveToTrash (qt/src/system.cpp:249) - a file played to its end, or picked from the menu, goes into
//! the Recycle Bin (Windows) or the Trash, and the way back is kept for Undo. The reference asks Qt for it; here the
//! `trash` crate does the same two jobs (IFileOperation with FOF_ALLOWUNDO on Windows, the freedesktop trash on Linux),
//! so the interface speaks to one function on both platforms.
use std::path::{Path, PathBuf};

/// Playback.qml:191 `trashName`: the platform's own name for where a deleted file goes
pub fn name() -> &'static str {
    if cfg!(windows) {
        crate::i18n::tr("Recycle Bin")
    } else {
        crate::i18n::tr("Trash")
    }
}

/// Playback.qml:192 canTrash(): a real file on this computer - not a stream, not a link, not an empty file
pub fn can_trash(src: &str) -> bool {
    if src.is_empty() {
        return false;
    }
    // a URL of any kind (http, rtsp, smb, file:): nothing on this computer to move
    if src.contains("://") || src.starts_with("file:") {
        return false;
    }
    // a Windows share (\\server\share): the trash belongs to the drive, not to the share
    if src.starts_with("\\\\") || src.starts_with("//") {
        return false;
    }
    let p = Path::new(src);
    match std::fs::metadata(p) {
        Ok(m) => m.is_file() && m.len() > 0,
        Err(_) => false,
    }
}

/// The paths that must never reach the trash call: empty, a drive root, a system folder, a network path. Her
/// conditions (2026-12-24): check before the call, and refuse a share outright rather than risk it.
pub fn refuse(src: &str) -> Option<&'static str> {
    if src.trim().is_empty() {
        return Some("the path is empty");
    }
    if src.contains("://") || src.starts_with("file:") {
        return Some("it is a link, not a file on this computer");
    }
    if src.starts_with("\\\\") || src.starts_with("//") {
        return Some("it is a network path");
    }
    let p = PathBuf::from(src);
    // a drive root (C:\ or /) and a folder are not files
    if p.parent().is_none() || p.file_name().is_none() {
        return Some("it is a drive root");
    }
    if !p.is_file() {
        return Some("it is not a file");
    }
    // the system's own folders: Windows, Program Files, the user's own system folders on Linux
    let low = src.to_lowercase();
    for bad in ["\\windows", "\\program files", "\\programdata", "/etc/", "/usr/", "/bin/", "/sbin/", "/boot/", "/sys/", "/proc/", "/dev/"] {
        if low.starts_with(bad) || low.contains(bad) {
            return Some("it is a system folder");
        }
    }
    None
}

/// System::moveToTrash(): the crate does the platform's job. The call runs on a thread of its own: the Windows side
/// starts COM, and a thread whose apartment was set up differently is where the known panic comes from (her note).
/// No fallback to deleting: if the trash refuses, the file stays where it is and the caller says so.
pub fn move_to_trash(src: &str) -> Result<(), String> {
    if let Some(why) = refuse(src) {
        return Err(why.to_string());
    }
    let p = PathBuf::from(src);
    let handle = std::thread::spawn(move || trash::delete(&p));
    match handle.join() {
        Ok(Ok(())) => Ok(()),
        Ok(Err(e)) => Err(e.to_string()),
        Err(_) => Err("the trash call stopped".to_string()),
    }
}

/// System::restoreFromTrash(): the item whose original path is this one goes back where it was (Undo)
pub fn restore(src: &str) -> bool {
    let want = PathBuf::from(src);
    let items = match trash::os_limited::list() {
        Ok(v) => v,
        Err(_) => return false,
    };
    let mine: Vec<trash::TrashItem> = items.into_iter().filter(|i| i.original_path() == want).collect();
    if mine.is_empty() {
        return false;
    }
    trash::os_limited::restore_all(mine).is_ok()
}
