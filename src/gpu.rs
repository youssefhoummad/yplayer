// PerformancePage.qml:15-19 and System::setGpuPreference / System::gpuPreference (src/system.cpp:203-224): the
// reference's "Graphics card" row is not a setting of its own. It reads and writes Windows' own per-app graphics
// preference, which lives in the current user's registry under
// `Software\Microsoft\DirectX\UserGpuPreferences`, one string value per program, named by the program's path and
// holding `GpuPreference=1;` (power saving) or `GpuPreference=2;` (high performance). 0, "Let Windows decide", is
// the absence of that value, which is why the reference deletes the value for it (system.cpp:209).
//
// The reference reads the value back by matching `GpuPreference=(\d)` in that string (system.cpp:221), and so does
// this: the registry may hold other words in the same value, written by other tools.
//
// Off Windows the reference answers 0 and false (system.cpp:214, :223): nothing is read, nothing is written. The
// same here, so the row shows "Let Windows decide" and a pick changes nothing.

/// PerformancePage.qml:17: the three options, in the reference's order, with the numbers it stores for them.
pub const OPTIONS: [(i32, &str); 3] = [
    (0, "Let Windows decide"),
    (1, "Power saving"),
    (2, "High performance"),
];

#[cfg(windows)]
mod win {
    use std::os::windows::ffi::OsStrExt;

    // HKEY is a handle: the same `usize` the Win32 metadata gives it, so the declaration matches the ones other
    // crates in this tree already link against
    type Hkey = usize;
    /// system.cpp:203 `HKEY_CURRENT_USER`
    const HKEY_CURRENT_USER: Hkey = 0x8000_0001usize;
    /// system.cpp:203 `GPU_KEY`
    const GPU_KEY: &str = "Software\\Microsoft\\DirectX\\UserGpuPreferences";
    const REG_SZ: u32 = 1;
    /// RRF_RT_REG_SZ: only a string value is read, as the reference asks (system.cpp:219)
    const RRF_RT_REG_SZ: u32 = 2;
    const ERROR_SUCCESS: i32 = 0;
    const ERROR_FILE_NOT_FOUND: i32 = 2;

    #[link(name = "advapi32")]
    extern "system" {
        fn RegSetKeyValueW(
            hkey: Hkey,
            sub: *const u16,
            name: *const u16,
            ty: u32,
            data: *const core::ffi::c_void,
            len: u32,
        ) -> i32;
        fn RegDeleteKeyValueW(hkey: Hkey, sub: *const u16, name: *const u16) -> i32;
        fn RegGetValueW(
            hkey: Hkey,
            sub: *const u16,
            name: *const u16,
            flags: u32,
            ty: *mut u32,
            data: *mut core::ffi::c_void,
            len: *mut u32,
        ) -> i32;
    }

    fn wide(s: &str) -> Vec<u16> {
        std::ffi::OsStr::new(s).encode_wide().chain(std::iter::once(0)).collect()
    }

    /// system.cpp:205 `gpuExe`: the program's own path in native separators, which is the value's name.
    fn exe() -> String {
        std::env::current_exe()
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_default()
    }

    /// system.cpp:216-224 `System::gpuPreference`.
    pub fn preference() -> i32 {
        let key = wide(GPU_KEY);
        let name = wide(&exe());
        let mut buf = [0u16; 128];
        let mut size = (buf.len() * 2) as u32;
        // SAFETY: the key and value names are NUL-terminated wide strings that outlive the call, and `buf`/`size`
        // describe the buffer RegGetValueW may fill; it writes at most `size` bytes and sets the real size.
        let r = unsafe {
            RegGetValueW(
                HKEY_CURRENT_USER,
                key.as_ptr(),
                name.as_ptr(),
                RRF_RT_REG_SZ,
                std::ptr::null_mut(),
                buf.as_mut_ptr() as *mut core::ffi::c_void,
                &mut size,
            )
        };
        if r != ERROR_SUCCESS {
            return 0;
        }
        let text: String = String::from_utf16_lossy(&buf);
        // system.cpp:221: `QRegularExpression("GpuPreference=(\\d)")`
        match text.find("GpuPreference=") {
            Some(i) => text[i + 14..]
                .chars()
                .next()
                .and_then(|c| c.to_digit(10))
                .map(|d| d as i32)
                .unwrap_or(0),
            None => 0,
        }
    }

    /// system.cpp:206-215 `System::setGpuPreference`.
    pub fn set(pref: i32) -> bool {
        let key = wide(GPU_KEY);
        let name = wide(&exe());
        if pref <= 0 {
            // SAFETY: both wide strings are NUL-terminated and outlive the call; it only touches the registry.
            let r = unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr()) };
            return r == ERROR_SUCCESS || r == ERROR_FILE_NOT_FOUND;
        }
        let data = wide(&format!("GpuPreference={};", pref.min(2)));
        // SAFETY: as above; `data` holds `data.len()` wide chars including its NUL, which is the byte count given.
        let r = unsafe {
            RegSetKeyValueW(
                HKEY_CURRENT_USER,
                key.as_ptr(),
                name.as_ptr(),
                REG_SZ,
                data.as_ptr() as *const core::ffi::c_void,
                (data.len() * 2) as u32,
            )
        };
        r == ERROR_SUCCESS
    }
}

/// system.cpp:216 `System::gpuPreference`: the preference Windows holds for this program, 0 when there is none.
#[cfg(windows)]
pub fn preference() -> i32 {
    win::preference()
}

/// system.cpp:206 `System::setGpuPreference`: writes the preference, or removes it for 0.
#[cfg(windows)]
pub fn set(pref: i32) -> bool {
    win::set(pref)
}

/// system.cpp:214 `#else Q_UNUSED(pref); return false;`
#[cfg(not(windows))]
pub fn preference() -> i32 {
    0
}

/// system.cpp:214 `#else ... return false;`
#[cfg(not(windows))]
pub fn set(_pref: i32) -> bool {
    false
}
