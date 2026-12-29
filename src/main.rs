#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")] // no console window in a release build
#![allow(dead_code)] // the modules land chunk by chunk; what a later chunk uses is written here already

// main.cpp - starts yPlayer: settings, the window, and the interface.
//
// Port of github.com/stanotermans/vlcmediaplayerv2, qt/src/main.cpp. One Qt/C++ class (or QML
// component) becomes one Rust module of the same name; see docs/port-map.md.
mod channels;
mod crashlog; // crashlog.cpp: a crash on Windows leaves its stack in crash.log beside the settings
mod decoder_guard; // vlcplayer.cpp checkPicture() (#171): the decoder that stopped, and a stream that waits for data
mod dvd; // Playback.qml:36-41 dvdMrl(): a DVD as libVLC wants it
mod clean; // library.cpp:62-100 cleanTitle(): a file name as a title
mod extensions;
// the reference release this port follows (extensions.rs), for anything compared with the reference's own versions
pub use extensions::REFERENCE_VERSION;
mod fonts;
mod controls;
mod icon;
mod icons;
mod i18n;
mod keys;
mod links; // system.cpp:332-342 (#177): what counts as a link, and the links on the clipboard
mod library;
mod logos;
mod probe;
mod proc;
mod log;
mod keep_awake; // system.cpp:508 System::keepAwake + Main.qml:1336 awake
mod gpu; // system.cpp:203-224 System::gpuPreference/setGpuPreference: Windows' per-app graphics choice
mod default_player; // system.cpp:305-336 System::setDefaultPlayer
mod watchdog;
mod settings;
mod theme;
mod sys_theme; // the system's light/dark choice, for the Automatic theme
mod trash; // system.cpp:249 System::moveToTrash (#172), through the `trash` crate
mod mirror; // UAX #9 L4's BidiMirroring table (src/mirror.rs)
mod shape;
mod tts; // ReadAloud.qml (#138): the computer's own voices read the subtitle line
mod livesubs; // livesubs.cpp (#132): Whisper listens to what plays and writes it as subtitles
mod text_break;
mod arabic_forms; // the standard positional codepoints, by letter and position (src/shape.rs)
mod glyph_mesh; // the same shaped run drawn as glyph quads, instead of back as characters
mod open_subs; // qt/src/subtitles.cpp's OpenSubtitles.com client
mod ui;
mod converter;
mod tc_source;
mod vlc_player;
mod vlc_facts; // file facts from libVLC instead of the ffmpeg probe (her direction, 2026-12-24)
mod subtitles;
mod subsync;
mod vsync;
mod window_frame;

// Windows 11 rounds a window itself (DwmSetWindowAttribute, DWMWA_WINDOW_CORNER_PREFERENCE): that gives the
// frame the system's own radius, its shadow and its edge on every monitor. Windows 10 has no such attribute;
// there the call fails and the window stays square, which is what the reference gets there too.
/// Her icon as the window's own: `assets/icon/icon-64.png`, one of the frames she drew.
#[cfg(feature = "icon")]
fn window_icon() -> Option<egui::IconData> {
    let bytes = include_bytes!("../assets/icon/icon-64.png");
    let img = image::load_from_memory(bytes).ok()?.to_rgba8();
    let (w, h) = img.dimensions();
    Some(egui::IconData { rgba: img.into_raw(), width: w, height: h })
}

/// The same icon on Windows' own window: WM_SETICON at both sizes the shell asks for, ICON_SMALL for the title bar
/// and ICON_BIG for Alt-Tab and the taskbar, loaded from the exe's own resource (assets/icon.rc, id 1) so the running
/// window and the file in Explorer show the same picture.
#[cfg(all(target_os = "windows", feature = "icon"))]
mod win_icon {
    #[link(name = "user32")]
    extern "system" {
        fn LoadImageW(instance: isize, name: *const u16, kind: u32, cx: i32, cy: i32, load: u32) -> isize;
        fn SendMessageW(hwnd: isize, msg: u32, wparam: usize, lparam: isize) -> isize;
        fn GetSystemMetrics(index: i32) -> i32;
    }
    #[link(name = "kernel32")]
    extern "system" {
        fn GetModuleHandleW(name: *const u16) -> isize;
    }

    pub fn set(hwnd: isize) -> (bool, bool) {
        const IMAGE_ICON: u32 = 1;
        const LR_SHARED: u32 = 0x8000;
        const WM_SETICON: u32 = 0x0080;
        const ICON_BIG: usize = 1;
        const ICON_SMALL: usize = 0;
        const SM_CXICON: i32 = 11;
        const SM_CXSMICON: i32 = 49;
        unsafe {
            let instance = GetModuleHandleW(std::ptr::null());
            let name = 1 as *const u16; // MAKEINTRESOURCE(1): the icon resource in assets/icon.rc
            let big = GetSystemMetrics(SM_CXICON);
            let small = GetSystemMetrics(SM_CXSMICON);
            let hi = LoadImageW(instance, name, IMAGE_ICON, big, big, LR_SHARED);
            let lo = LoadImageW(instance, name, IMAGE_ICON, small, small, LR_SHARED);
            if hi != 0 {
                SendMessageW(hwnd, WM_SETICON, ICON_BIG, hi);
            }
            if lo != 0 {
                SendMessageW(hwnd, WM_SETICON, ICON_SMALL, lo);
            }
            (hi != 0, lo != 0)
        }
    }
}

#[cfg(target_os = "windows")]
mod dwm {
    #[repr(C)]
    struct Margins {
        left: i32,
        right: i32,
        top: i32,
        bottom: i32,
    }
    #[link(name = "dwmapi")]
    extern "system" {
        fn DwmSetWindowAttribute(hwnd: isize, attribute: u32, value: *const core::ffi::c_void, size: u32) -> i32;
        fn DwmExtendFrameIntoClientArea(hwnd: isize, margins: *const Margins) -> i32;
    }
    pub fn round_corners(hwnd: isize) -> bool {
        const DWMWA_WINDOW_CORNER_PREFERENCE: u32 = 33;
        const DWMWCP_ROUND: i32 = 2;
        let value: i32 = DWMWCP_ROUND;
        unsafe { DwmSetWindowAttribute(hwnd, DWMWA_WINDOW_CORNER_PREFERENCE, &value as *const i32 as *const _, 4) == 0 }
    }
    /// A window whose frame is hidden in WM_NCCALCSIZE has no frame for DWM to hang its shadow on, so it gets
    /// none (the soft shadow every other Windows 11 window has). Extending the frame one pixel into the client
    /// gives DWM that frame back: it draws the shadow and the rounded corner itself, and the pixel it draws stays
    /// behind our own opaque picture. This is the cure winit's own source carries commented out where the window
    /// is created, and it is what WindowFrame.cpp gets from keeping WS_CAPTION/WS_THICKFRAME.
    pub fn shadow(hwnd: isize) -> bool {
        let margins = Margins { left: 1, right: 1, top: 1, bottom: 1 };
        unsafe { DwmExtendFrameIntoClientArea(hwnd, &margins) == 0 }
    }
    /// WindowFrame.cpp setFullscreen: the frame's own 1px line is Windows' default colour windowed (DWMWA_COLOR_DEFAULT),
    /// and none at all in full screen (DWMWA_COLOR_NONE).
    pub fn border(hwnd: isize, fullscreen: bool) -> bool {
        const DWMWA_BORDER_COLOR: u32 = 34;
        const DWMWA_COLOR_NONE: u32 = 0xFFFF_FFFE;
        const DWMWA_COLOR_DEFAULT: u32 = 0xFFFF_FFFF;
        let value: u32 = if fullscreen { DWMWA_COLOR_NONE } else { DWMWA_COLOR_DEFAULT };
        unsafe { DwmSetWindowAttribute(hwnd, DWMWA_BORDER_COLOR, &value as *const u32 as *const _, 4) == 0 }
    }
}

fn main() -> eframe::Result<()> {
    // library.cpp g_quitting: a running ffmpeg read stops at once when the app closes
    let _ = &probe::QUITTING;
    // a Windows GUI build has no console: everything worth knowing goes to yplayer.log next to the exe
    let log_path = log::init();
    // crashlog.cpp: `installCrashLog(dataDir + "/crash.log")`, before anything can go wrong
    crashlog::install(settings::data_dir().join("crash.log"));
    watchdog::start();
    log::line(&format!("yplayer {} starting, log at {}", env!("CARGO_PKG_VERSION"), log_path.display()));
    log::line(&format!("exe: {:?}", std::env::current_exe()));
    log::line(&format!("args: {:?}", std::env::args().collect::<Vec<_>>()));
    // a file on the command line opens in the player, as the reference does with a double-clicked file
    // (#176) `--new-window` is a flag, not a file: a copy started by "Play in a new window" carries it, and this
    // program has no single-instance hand-over for the flag to turn off, so it is read and dropped
    let open_path = std::env::args().skip(1).find(|a| !a.starts_with('-'));
    // a diagnostic that compares the two ways of reading a file's facts, one line each, then exits: the comparison
    // her rule asks for before ffmpeg is removed from either path (2026-12-24)
    if let Ok(list) = std::env::var("YPLAYER_FACTS") {
        for path in list.split('\n').filter(|p| !p.trim().is_empty()) {
            let t0 = std::time::Instant::now();
            let vlc = vlc_facts::facts(path, 5000);
            let vlc_ms = t0.elapsed().as_millis();
            let t1 = std::time::Instant::now();
            let ff = probe::probe_path(path);
            let ff_ms = t1.elapsed().as_millis();
            let show = |i: &Option<probe::Info>| match i {
                Some(i) => format!(
                    "{:.1}s {}x{} {} audio[{}] subs[{}]",
                    i.duration,
                    i.width,
                    i.height,
                    i.vcodec.clone().unwrap_or_default(),
                    i.audio.iter().map(|t| t.codec.clone()).collect::<Vec<_>>().join(","),
                    i.subs.len()
                ),
                None => "none".to_string(),
            };
            println!("{path}\n  vlc    {vlc_ms:>5} ms  {}\n  ffmpeg {ff_ms:>5} ms  {}", show(&vlc), show(&ff));
        }
        std::process::exit(0);
    }
    if std::env::var("YPLAYER_FORMDUMP").is_ok() {
        for w in ["محليًا", "لا", "كل شيء", "لا يجمع yPlayer أي بيانات. كل شيء محفوظ محليًا على هذا الجهاز."] {
            print!("{}", shape::form_dump(w));
        }
        std::process::exit(0);
    }
    if std::env::var("YPLAYER_SHAPEDUMP").is_ok() {
        // temporary diagnostic: the shaped codepoints for a fixed list of words, then exit
        let words = ["لا", "إلا", "على", "الذي", "إلى", "في", "شيء", "يوم", "يتكلم", "شاشة", "لا شيء في هذا اليوم الذي على الشاشة"];
        for w in words {
            let (shaped, marks, _upem) = shape::shape_marks(w);
            let cps: Vec<String> = shaped.chars().map(|c| format!("U+{:04X}", c as u32)).collect();
            println!("{w}\n  shaped: {}\n  cps: {}", shaped, cps.join(" "));
            if !marks.is_empty() {
                println!("  marks: {:?}", marks.iter().map(|m| (m.ch, m.base)).collect::<Vec<_>>());
            }
        }
        std::process::exit(0);
    }
    let mut settings = settings::Settings::load();
    // Video -> the colour work on the graphics card (`gpuFilters`): written once, so the key is there to be found and
    // turned on by hand. Off unless it says otherwise; there is no interface element for it.
    if !settings.has("gpuFilters") {
        settings.set_bool("gpuFilters", false);
        settings.save();
    }
    // Settings → General → Interface language: Arabic unless this build's default or the saved choice says otherwise.
    // Read before anything is drawn, because the direction is asked for on every frame from here on.
    crate::i18n::set_lang(&settings.get_str("uiLang", crate::i18n::DEFAULT_LANG));
    // Theme.qml reads the theme and the accent colour from the settings, so they are read before the window
    let exts = extensions::Extensions::load();
    let theme = theme::Theme::new(&settings, &exts.installed);
    let app_name = format!("yPlayer {}", env!("CARGO_PKG_VERSION")); // the version string in the title
    // Main.qml:751-765 (#148): "Window at start" - "last" is the size and place the window was left at, kept only when
    // that place is still on a screen and the size is at least 400x300; "maximized" starts maximised; "normal" starts at
    // the app's own size. The reference's own start is 1600x1000, and the user asked for a smaller one.
    let start_mode = settings.get_str("startWindow", "last");
    let mut start_size = [1280.0_f32, 800.0];
    let mut start_pos: Option<[f32; 2]> = None;
    if start_mode == "last" {
        let r: Vec<f32> = settings.get_str("winRect", "").split(',').filter_map(|v| v.trim().parse().ok()).collect();
        if r.len() == 4 && r[2] >= 400.0 && r[3] >= 300.0 {
            start_size = [r[2], r[3]];
            start_pos = Some([r[0], r[1]]);
        }
    }
    let start_maximized = start_mode == "maximized" || (start_mode == "last" && settings.get_bool("winMaximized", false));
    let mut viewport = egui::ViewportBuilder::default()
        .with_inner_size(start_size)
        .with_maximized(start_maximized)
        .with_min_inner_size([360.0, 240.0]) // (#102: never a window of a few pixels)
        .with_title(app_name)
        .with_decorations(false); // the app draws its own title bar (WindowFrame)
    if let Some(p) = start_pos {
        viewport = viewport.with_position(p);
    }
    // the window's own icon, her artwork: the 64 frame, the size the window managers ask for (held until accepted)
    #[cfg(feature = "icon")]
    match window_icon() {
        Some(icon) => viewport = viewport.with_icon(icon),
        None => log::line("window icon: the 64 px frame could not be read"),
    }
    let options = eframe::NativeOptions { viewport, ..Default::default() };
    eframe::run_native(
        crate::i18n::APP_NAME,
        options,
        Box::new(move |cc| {
            // the graphics side: a context that came up as OpenGL 1.1 (no driver) draws nothing
            log::line(&format!("gl context: {}", if cc.gl.is_some() { "created" } else { "none" }));
            if let Some(gl) = &cc.gl {
                unsafe {
                    use eframe::glow::{self, HasContext};
                    log::line(&format!("GL_VERSION: {}", gl.get_parameter_string(glow::VERSION)));
                    log::line(&format!("GL_RENDERER: {}", gl.get_parameter_string(glow::RENDERER)));
                }
            }
            log::line(&format!("pixels_per_point: {}", cc.egui_ctx.pixels_per_point()));
            #[cfg(target_os = "windows")]
            {
                use raw_window_handle::{HasWindowHandle, RawWindowHandle};
                match cc.window_handle().map(|h| h.as_raw()) {
                    Ok(RawWindowHandle::Win32(handle)) => {
                        let hwnd = handle.hwnd.get();
                        // #140: the refreshes of the screen this window is on (vsync.cpp follow())
                        crate::vsync::follow(hwnd);
                        #[cfg(feature = "icon")]
                        {
                            let (big, small) = win_icon::set(hwnd);
                            log::line(&format!("window icon: big {}, small {}", if big { "set" } else { "missing" }, if small { "set" } else { "missing" }));
                        }
                        let rounded = dwm::round_corners(hwnd);
                        let shadow = dwm::shadow(hwnd);
                        let border = dwm::border(hwnd, false);
                        // the system's light/dark notice, for the Automatic theme
                        sys_theme::watch(hwnd);
                        log::line(&format!(
                            "window handle {hwnd:#x}, rounded corners: {}, frame for the shadow: {}, border colour: {}",
                            if rounded { "yes" } else { "no (Windows 10?)" },
                            if shadow { "yes" } else { "no" },
                            if border { "set" } else { "no" }
                        ));
                    }
                    other => log::line(&format!("window handle: {other:?}")),
                }
            }
            sys_theme::set_ctx(&cc.egui_ctx);
            #[cfg(not(target_os = "windows"))]
            sys_theme::watch(0);
            theme::install_fonts(&cc.egui_ctx);
            // GeneralPage.qml:20 `Interface size`: the interface's scale is a setting, 75-150%, and the window
            // opens at it - the same thing Qt does for the reference with its own scale factor
            let ui_scale: f32 = settings.get_str("uiScale", "100").parse::<f32>().unwrap_or(100.0).clamp(75.0, 150.0);
            cc.egui_ctx.set_pixels_per_point(ui_scale / 100.0);
            log::line(&format!("interface size: {ui_scale}%"));
            // FontSelect.qml's list of the machine's fonts, read on its own thread: the first launch on a machine
            // reads every font file on it, which must not hold up the window or the first picture (0.8.98)
            crate::fonts::start();
            cc.egui_ctx.set_visuals(egui::Visuals::dark());
            Ok(Box::new(ui::main_window::MainWindow::new(settings, theme, open_path)))
        }),
    )
}

/// library.cpp:769 openPath(): the system's own program for a folder (QDesktopServices::openUrl)
pub fn open_path(path: &str) {
    #[cfg(target_os = "windows")]
    let _ = std::process::Command::new("explorer").arg(path).spawn();
    #[cfg(target_os = "macos")]
    let _ = std::process::Command::new("open").arg(path).spawn();
    #[cfg(all(unix, not(target_os = "macos")))]
    let _ = std::process::Command::new("xdg-open").arg(path).spawn();
}
