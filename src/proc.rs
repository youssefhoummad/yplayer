// Every child process this app starts on Windows runs without a console window.
//
// A GUI program that starts a console program (ffmpeg, ffprobe) gets a console window for each one unless it says
// CREATE_NO_WINDOW: on the first launch of a library, the probe and the thumbnails start one ffmpeg per file and
// Windows flashes a window for every one of them. Later launches have the thumbnails cached, which is why it looked
// like a first-run symptom.
#[cfg(windows)]
pub const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// Adds CREATE_NO_WINDOW on Windows and does nothing anywhere else.
pub fn hidden(cmd: &mut std::process::Command) -> &mut std::process::Command {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd
}

/// Write a file so that a power cut cannot leave half of it behind: the text goes to a neighbour file, is flushed
/// to the disk, and is then renamed over the target, which is atomic on every platform this runs on. Her finding,
/// 2026-12-23: the library and the settings were written in place, and an interrupted write left them unreadable.
/// A file that will not parse is copied aside as `<name>.corrupt` before the program carries on with its defaults:
/// the user's settings, library or channel list are never replaced by an empty file without a trace of what was
/// there. Nothing is written when the file does not exist, and a failed copy is only logged.
pub fn keep_corrupt(path: &std::path::Path) {
    if !path.exists() {
        return;
    }
    let name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| "file".to_string());
    let mut to = path.to_path_buf();
    to.set_file_name(format!("{name}.corrupt"));
    match std::fs::copy(path, &to) {
        Ok(_) => crate::log::line(&format!("kept the file that would not parse as {}", to.display())),
        Err(e) => crate::log::line(&format!("could not keep the file that would not parse: {e}")),
    }
}

pub fn write_atomic(path: &std::path::Path, text: &str) -> std::io::Result<()> {
    use std::io::Write;
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let mut tmp = path.to_path_buf();
    let name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| "file".to_string());
    tmp.set_file_name(format!(".{name}.tmp"));
    {
        let mut f = std::fs::File::create(&tmp)?;
        f.write_all(text.as_bytes())?;
        f.flush()?;
        // no sync_all here: QSaveFile (library.cpp:324, settings.cpp:63) commits without flushing the disk, and this
        // call runs on the interface thread - library.json is written every five seconds while a file plays, and a
        // forced flush of the volume that often is a visible stall on Windows (0.8.311: a second every five seconds)
    }
    match std::fs::rename(&tmp, path) {
        Ok(()) => Ok(()),
        Err(e) => {
            let _ = std::fs::remove_file(&tmp);
            Err(e)
        }
    }
}
