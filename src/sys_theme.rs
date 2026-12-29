// The system's light or dark choice, for the Automatic theme (her words, 24 December 2026: «في المظهر أضف تلقائي»,
// built as she confirmed on 25 December 2026). Windows keeps it in the registry, under
// HKCU\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize\AppsUseLightTheme, and says it changed with a
// WM_SETTINGCHANGE message whose lParam is the string "ImmersiveColorSet". Nothing here polls: the value is read
// when a theme is built, and a theme is built when that message arrives.
//
// The reference has no Automatic: Theme.qml reads `theme` from the settings and nothing else. This is a departure,
// and it is in docs/differences.md with her words and the date.
use std::sync::atomic::{AtomicBool, Ordering};

/// Set when the system says the light/dark choice changed; taken once by the interface, which then builds the theme
/// again.
static CHANGED: AtomicBool = AtomicBool::new(false);

/// true once after the system said the choice changed.
pub fn take_changed() -> bool {
    CHANGED.swap(false, Ordering::SeqCst)
}

/// Where the interface is asked to draw again: a Windows message can arrive while the window sits still, and
/// without this it would keep its colours until the next mouse move.
static CTX: std::sync::OnceLock<egui::Context> = std::sync::OnceLock::new();

pub fn set_ctx(ctx: &egui::Context) {
    let _ = CTX.set(ctx.clone());
}

fn repaint() {
    if let Some(ctx) = CTX.get() {
        ctx.request_repaint();
    }
}

/// The system's own answer: light when it asks for light. Windows reads the registry; on the other systems, where
/// this program is not shipped, there is no such setting to read and the answer is dark - the value then comes from
/// the file YPLAYER_APPS_LIGHT_FILE holds "1" or "0", so a switch can be shown in the capture box.
#[cfg(target_os = "windows")]
pub fn system_is_light() -> bool {
    win::apps_use_light_theme().unwrap_or(false)
}

#[cfg(not(target_os = "windows"))]
pub fn system_is_light() -> bool {
    std::env::var("YPLAYER_APPS_LIGHT_FILE")
        .ok()
        .and_then(|p| std::fs::read_to_string(p).ok())
        .map(|v| v.trim() == "1")
        .unwrap_or(false)
}

/// Starts listening for the system's change notice. `hwnd` is the window's handle on Windows.
#[cfg(target_os = "windows")]
pub fn watch(hwnd: isize) {
    if hwnd == 0 {
        return;
    }
    let ok = unsafe { win::SetWindowSubclass(hwnd, win::subclass, 1, 0) };
    crate::log::line(&format!(
        "theme: listening for the system's light/dark change on window {hwnd:#x} ({}), it is {} now",
        if ok != 0 { "installed" } else { "not installed" },
        if system_is_light() { "light" } else { "dark" }
    ));
}

/// On the other systems the change notice is SIGUSR1, which is what the capture box sends (`kill -USR1`); nothing in
/// the shipped program uses this branch.
#[cfg(not(target_os = "windows"))]
pub fn watch(_hwnd: isize) {
    unsafe extern "C" fn on_usr1(_sig: i32) {
        CHANGED.store(true, Ordering::SeqCst);
    }
    unsafe extern "C" {
        fn signal(signum: i32, handler: usize) -> usize;
    }
    unsafe {
        signal(10, on_usr1 as *const () as usize); // SIGUSR1
    }
    crate::log::line(&format!(
        "theme: SIGUSR1 stands in for the system's change notice here, it is {} now",
        if system_is_light() { "light" } else { "dark" }
    ));
}

#[cfg(target_os = "windows")]
mod win {
    use super::{repaint, CHANGED};
    use std::sync::atomic::Ordering;

    const HKEY_CURRENT_USER: usize = 0x8000_0001;
    const RRF_RT_REG_DWORD: u32 = 0x0000_0010;
    const WM_SETTINGCHANGE: u32 = 0x001A;

    #[link(name = "advapi32")]
    extern "system" {
        fn RegGetValueW(
            hkey: usize,
            subkey: *const u16,
            value: *const u16,
            flags: u32,
            typ: *mut u32,
            data: *mut core::ffi::c_void,
            size: *mut u32,
        ) -> i32;
    }

    type SubclassProc = unsafe extern "system" fn(isize, u32, usize, isize, usize, usize) -> isize;

    #[link(name = "comctl32")]
    extern "system" {
        pub fn SetWindowSubclass(hwnd: isize, proc: SubclassProc, id: usize, data: usize) -> i32;
        fn DefSubclassProc(hwnd: isize, msg: u32, wparam: usize, lparam: isize) -> isize;
    }

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    /// AppsUseLightTheme: 1 when Windows is set to light, 0 when it is set to dark. A key that is not there (a
    /// Windows older than 10, or a machine that never chose) reads as dark, which is the reference's own default.
    pub fn apps_use_light_theme() -> Option<bool> {
        let sub = wide("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize");
        let name = wide("AppsUseLightTheme");
        let mut value: u32 = 0;
        let mut size = std::mem::size_of::<u32>() as u32;
        let rc = unsafe {
            RegGetValueW(
                HKEY_CURRENT_USER,
                sub.as_ptr(),
                name.as_ptr(),
                RRF_RT_REG_DWORD,
                std::ptr::null_mut(),
                &mut value as *mut u32 as *mut core::ffi::c_void,
                &mut size,
            )
        };
        if rc != 0 {
            return None;
        }
        Some(value != 0)
    }

    /// The window's own procedure, with ours in front of it: every message goes on to the window's own handler, and
    /// only the system's "the colours changed" notice is acted on.
    pub unsafe extern "system" fn subclass(hwnd: isize, msg: u32, wparam: usize, lparam: isize, _id: usize, _data: usize) -> isize {
        if msg == WM_SETTINGCHANGE && wparam == 0 && lparam != 0 {
            // lParam is a wide string naming the area that changed; the colours are "ImmersiveColorSet"
            let p = lparam as *const u16;
            let mut text = String::new();
            for i in 0..64 {
                let c = *p.add(i);
                if c == 0 {
                    break;
                }
                text.push(char::from_u32(c as u32).unwrap_or('?'));
            }
            if text == "ImmersiveColorSet" {
                CHANGED.store(true, Ordering::SeqCst);
                repaint();
            }
        }
        DefSubclassProc(hwnd, msg, wparam, lparam)
    }
}
