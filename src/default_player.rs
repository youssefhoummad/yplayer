// System::setDefaultPlayer (qt/src/system.cpp:305-336), the row GeneralPage.qml:27-28 puts on the General page: the
// button answers with a sentence, and the page draws it under the row (`defNote`). The reference registers no file
// associations of its own on any system. On Windows it opens Windows' own Default apps page; on macOS it tells you
// what to do in Finder; on Linux it runs `xdg-mime default` on the app's .desktop file and says what happened.
//
// The port keeps the reference's words. Only the program's own name changes, which is the whole point of this build.

/// What the row answers: the address to open (Windows only, `None` elsewhere) and the sentence to draw under it.
pub fn set_default() -> (Option<String>, String) {
    #[cfg(windows)]
    {
        // system.cpp:307-318. The reference's Store build opens its package's own page; this port is portable and
        // registers nothing, so it takes the reference's own "not registered" answer and the plain page.
        let note = crate::i18n::tr("Windows Settings is open on Default apps. Search for a file type such as .mp4 and choose yPlayer. (The portable version does not appear there; use the installer for that.)").to_string();
        (Some("ms-settings:defaultapps".to_string()), note)
    }
    #[cfg(target_os = "macos")]
    {
        // system.cpp:320
        let note = crate::i18n::tr("In Finder, select a video or song, press ⌘I (Get Info), choose yPlayer under “Open with” and click “Change All…”. Do this once for each file type, for example .mp4, .mkv and .mp3.").to_string();
        (None, note)
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        // system.cpp:322-336: the app's own .desktop file, the types it claims, and `xdg-mime default` on them
        let mut desktop = std::path::PathBuf::new();
        let home = std::env::var("HOME").unwrap_or_default();
        for d in [
            format!("{home}/.local/share/applications"),
            "/usr/local/share/applications".to_string(),
            "/usr/share/applications".to_string(),
        ] {
            let Ok(rd) = std::fs::read_dir(&d) else { continue };
            for e in rd.flatten() {
                let name = e.file_name().to_string_lossy().to_lowercase();
                if name.ends_with(".desktop") && name.contains("yplayer") {
                    desktop = e.path();
                    break;
                }
            }
            if !desktop.as_os_str().is_empty() {
                break;
            }
        }
        if desktop.as_os_str().is_empty() {
            return (None, crate::i18n::tr("yPlayer is not in your app menu yet. Install the .deb, .rpm or Arch package, or add the AppImage to your app menu first (for example with Gear Lever or AppImageLauncher).").to_string());
        }
        let text = std::fs::read_to_string(&desktop).unwrap_or_default();
        let types: Vec<String> = text
            .lines()
            .find_map(|l| l.strip_prefix("MimeType="))
            .map(|v| v.split(';').filter(|s| !s.is_empty()).map(|s| s.to_string()).collect())
            .unwrap_or_default();
        if types.is_empty() {
            return (None, crate::i18n::tr("yPlayer is not in your app menu yet. Install the .deb, .rpm or Arch package, or add the AppImage to your app menu first (for example with Gear Lever or AppImageLauncher).").to_string());
        }
        let file_name = desktop.file_name().map(|f| f.to_string_lossy().into_owned()).unwrap_or_default();
        let mut cmd = std::process::Command::new("xdg-mime");
        cmd.arg("default").arg(&file_name);
        for t in &types {
            cmd.arg(t);
        }
        let ok = cmd.status().map(|s| s.success()).unwrap_or(false);
        let note = if ok {
            crate::i18n::fill("Done: yPlayer now opens {} kinds of video and audio files.", &[&types.len().to_string()])
        } else {
            crate::i18n::tr("That did not work here (xdg-mime is missing). Choose yPlayer under Default applications in your system settings.").to_string()
        };
        (None, note)
    }
}
