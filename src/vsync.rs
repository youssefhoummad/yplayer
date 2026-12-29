// VSync (#140), after vsync.cpp: the refreshes of the screen the video window is on, as a grid on the steady
// clock, so a frame can be handed to the window right after the refresh before the one it belongs to.
// Windows: a thread waits for each refresh of that screen (DXGI's IDXGIOutput::WaitForVBlank); it runs only
// while pictures come in (touch) and stops two seconds after the last one. Elsewhere there is no grid and the
// player keeps its own estimate from the pictures' arrival, as the reference does.
use std::sync::atomic::{AtomicI64, Ordering};

static LAST: AtomicI64 = AtomicI64::new(0);
static PERIOD: AtomicI64 = AtomicI64::new(0);
static TOUCHED: AtomicI64 = AtomicI64::new(0);

/// nanoseconds on the steady clock (std::chrono::steady_clock in the reference). One origin for the whole
/// process: LAST, PERIOD and TOUCHED are shared between threads, so a per-thread zero made every comparison
/// between them meaningless as soon as the waiting thread was restarted (her finding, 2026-12-23).
pub fn now_ns() -> i64 {
    use std::sync::OnceLock;
    use std::time::Instant;
    static ORIGIN: OnceLock<Instant> = OnceLock::new();
    ORIGIN.get_or_init(Instant::now).elapsed().as_nanos() as i64
}

/// VSync::touch(): pictures come in: keep (or start) waiting for the refreshes
pub fn touch() {
    TOUCHED.store(now_ns(), Ordering::Relaxed);
    imp::start();
}

/// VSync::grid(): the last refresh and their interval, in nanoseconds; None when there is no grid (not known,
/// or not waiting now - more than four intervals since the last refresh)
pub fn grid() -> Option<(i64, i64)> {
    // (testing, off Windows where there is no DXGI to wait on: a synthetic grid at YPLAYER_FAKE_HZ, so the paced
    // path can be measured here. The reference has no such hook - its grid exists only on Windows.)
    if let Ok(hz) = std::env::var("YPLAYER_FAKE_HZ") {
        if let Ok(hz) = hz.parse::<f64>() {
            if hz > 1.0 {
                let vp = (1e9 / hz) as i64;
                let now = now_ns();
                return Some((now - now % vp, vp));
            }
        }
    }
    let last = LAST.load(Ordering::Relaxed);
    let period = PERIOD.load(Ordering::Relaxed);
    if last == 0 || period == 0 || now_ns() - last > 4 * period {
        return None;
    }
    Some((last, period))
}

pub fn stop() {
    imp::stop();
}

#[cfg(not(target_os = "windows"))]
mod imp {
    pub fn start() {}
    pub fn stop() {}
    pub fn follow(_hwnd: isize) {}
}

#[cfg(target_os = "windows")]
mod imp {
    use super::{now_ns, LAST, PERIOD, TOUCHED};
    use std::ffi::c_void;
    use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicUsize, Ordering};
    use std::sync::Mutex;

    static HWND: AtomicIsize = AtomicIsize::new(0);
    static RUNNING: AtomicBool = AtomicBool::new(false);
    static STOP: AtomicBool = AtomicBool::new(false);
    static START: Mutex<()> = Mutex::new(());
    static THREAD: AtomicUsize = AtomicUsize::new(0);

    #[repr(C)]
    struct Guid {
        data1: u32,
        data2: u16,
        data3: u16,
        data4: [u8; 8],
    }
    #[repr(C)]
    struct Rect {
        left: i32,
        top: i32,
        right: i32,
        bottom: i32,
    }
    /// DXGI_OUTPUT_DESC, in the header's own order: the name first, then the rectangle, then whether it is
    /// attached, the rotation, and the monitor handle (getting this order wrong reads the handle from the wrong
    /// offset, the monitor never matches, and the grid silently stays empty)
    #[repr(C)]
    struct OutputDesc {
        device_name: [u16; 32],
        desktop_coordinates: Rect,
        attached_to_desktop: i32,
        rotation: u32,
        monitor: isize,
    }

    // {770aae78-f26f-4dba-a829-253c83d1b387}: IDXGIFactory1
    const IID_FACTORY1: Guid = Guid { data1: 0x770aae78, data2: 0xf26f, data3: 0x4dba, data4: [0xa8, 0x29, 0x25, 0x3c, 0x83, 0xd1, 0xb3, 0x87] };

    #[link(name = "dxgi")]
    extern "system" {
        fn CreateDXGIFactory1(riid: *const Guid, factory: *mut *mut c_void) -> i32;
    }
    #[link(name = "user32")]
    extern "system" {
        fn MonitorFromWindow(hwnd: isize, flags: u32) -> isize;
    }

    /// the vtable of a COM object: its methods, in the header's order
    unsafe fn method(ptr: *mut c_void, index: usize) -> *mut c_void {
        let vtable = *(ptr as *mut *mut *mut c_void);
        *vtable.add(index)
    }
    unsafe fn release(ptr: *mut c_void) {
        let f: unsafe extern "system" fn(*mut c_void) -> u32 = std::mem::transmute(method(ptr, 2));
        f(ptr);
    }
    // IDXGIFactory1::EnumAdapters1 is 12 (IUnknown 3 + IDXGIObject 4 + IDXGIFactory 5, then EnumAdapters1);
    // IDXGIAdapter1::EnumOutputs is 7 (IUnknown 3 + IDXGIObject 4); IDXGIOutput::WaitForVBlank is 10
    // (IDXGIOutput: GetDesc 7, GetDisplayModeList 8, FindClosestMatchingMode 9, WaitForVBlank 10)
    unsafe fn enum_adapters1(factory: *mut c_void, index: u32, out: *mut *mut c_void) -> i32 {
        let f: unsafe extern "system" fn(*mut c_void, u32, *mut *mut c_void) -> i32 = std::mem::transmute(method(factory, 12));
        f(factory, index, out)
    }
    unsafe fn enum_outputs(adapter: *mut c_void, index: u32, out: *mut *mut c_void) -> i32 {
        let f: unsafe extern "system" fn(*mut c_void, u32, *mut *mut c_void) -> i32 = std::mem::transmute(method(adapter, 7));
        f(adapter, index, out)
    }
    unsafe fn output_desc(output: *mut c_void, desc: *mut OutputDesc) -> i32 {
        let f: unsafe extern "system" fn(*mut c_void, *mut OutputDesc) -> i32 = std::mem::transmute(method(output, 7));
        f(output, desc)
    }
    unsafe fn wait_vblank(output: *mut c_void) -> i32 {
        let f: unsafe extern "system" fn(*mut c_void) -> i32 = std::mem::transmute(method(output, 10));
        f(output)
    }

    /// vsync.cpp outputFor(): the DXGI output (screen) a monitor handle is, or null
    unsafe fn output_for(mon: isize) -> *mut c_void {
        let mut factory: *mut c_void = std::ptr::null_mut();
        if CreateDXGIFactory1(&IID_FACTORY1, &mut factory) != 0 || factory.is_null() {
            return std::ptr::null_mut();
        }
        let mut found: *mut c_void = std::ptr::null_mut();
        let mut i = 0u32;
        while found.is_null() {
            let mut adapter: *mut c_void = std::ptr::null_mut();
            if enum_adapters1(factory, i, &mut adapter) != 0 || adapter.is_null() {
                break;
            }
            let mut j = 0u32;
            while found.is_null() {
                let mut output: *mut c_void = std::ptr::null_mut();
                if enum_outputs(adapter, j, &mut output) != 0 || output.is_null() {
                    break;
                }
                let mut desc = OutputDesc { device_name: [0; 32], desktop_coordinates: Rect { left: 0, top: 0, right: 0, bottom: 0 }, attached_to_desktop: 0, rotation: 0, monitor: 0 };
                if output_desc(output, &mut desc) == 0 && desc.monitor == mon {
                    found = output;
                } else {
                    release(output);
                }
                j += 1;
            }
            release(adapter);
            i += 1;
        }
        release(factory);
        found
    }

    /// a DXGI device name (UTF-16, zero terminated) as text
    fn wide(s: &[u16]) -> String {
        let end = s.iter().position(|c| *c == 0).unwrap_or(s.len());
        String::from_utf16_lossy(&s[..end])
    }

    fn run() {
        unsafe {
            let mut out: *mut c_void = std::ptr::null_mut();
            let mut mon: isize = 0;
            let mut n: u32 = 0;
            let (mut last, mut period) = (0i64, 0i64);
            while !STOP.load(Ordering::Relaxed) && now_ns() - TOUCHED.load(Ordering::Relaxed) < 2_000_000_000 {
                // (which screen the window is on, now and then: it can be moved to another one)
                n += 1;
                if out.is_null() || n % 64 == 0 {
                    let m = MonitorFromWindow(HWND.load(Ordering::Relaxed), 2); // MONITOR_DEFAULTTONEAREST
                    if m != mon || out.is_null() {
                        if !out.is_null() {
                            release(out);
                        }
                        out = output_for(m);
                        mon = m;
                        last = 0;
                        period = 0;
                        LAST.store(0, Ordering::Relaxed);
                        PERIOD.store(0, Ordering::Relaxed);
                        if out.is_null() {
                            // (no screen for this window: no grid, and the log says so)
                            crate::log::line(&format!("vsync: no DXGI output for monitor {mon:#x}, no grid"));
                            std::thread::sleep(std::time::Duration::from_millis(250));
                            continue;
                        }
                        let mut d = OutputDesc { device_name: [0; 32], desktop_coordinates: Rect { left: 0, top: 0, right: 0, bottom: 0 }, attached_to_desktop: 0, rotation: 0, monitor: 0 };
                        let named = if output_desc(out, &mut d) == 0 {
                            format!(
                                "{} attached {} rotation {} {}x{} at ({},{})",
                                wide(&d.device_name),
                                d.attached_to_desktop,
                                d.rotation,
                                d.desktop_coordinates.right - d.desktop_coordinates.left,
                                d.desktop_coordinates.bottom - d.desktop_coordinates.top,
                                d.desktop_coordinates.left,
                                d.desktop_coordinates.top
                            )
                        } else {
                            "description failed".to_string()
                        };
                        crate::log::line(&format!("vsync: waiting on monitor {mon:#x} ({named})"));
                    }
                }
                if wait_vblank(out) != 0 {
                    release(out);
                    out = std::ptr::null_mut();
                    std::thread::sleep(std::time::Duration::from_millis(16));
                    continue;
                }
                let mut t = now_ns();
                if last != 0 {
                    let d = t - last;
                    if period == 0 {
                        if d > 2_000_000 && d < 60_000_000 {
                            period = d;
                        }
                    } else {
                        let k = (d + period / 2) / period;
                        let off = d - k * period;
                        if k == 1 && off.abs() < period / 4 {
                            period += off / 32; // (the interval, smoothed)
                        } else if k < 1 || k > 30 {
                            period = 0; // (another refresh rate, or a long stop: again)
                        }
                        // (the wait came back late: the refresh was still on the grid)
                        if period != 0 && k >= 1 && off > period / 8 {
                            t = last + k * period;
                        }
                    }
                }
                if period != 0 && PERIOD.load(Ordering::Relaxed) == 0 {
                    // the grid is up: one line, so a log can show whether the pacing runs at all
                    crate::log::line(&format!("vsync: grid {} ns ({} Hz)", period, if period > 0 { 1_000_000_000 / period } else { 0 }));
                }
                last = t;
                PERIOD.store(period, Ordering::Relaxed);
                LAST.store(t, Ordering::Relaxed);
            }
            if !out.is_null() {
                release(out);
            }
            crate::log::line("vsync: thread stopped");
            LAST.store(0, Ordering::Relaxed);
            PERIOD.store(0, Ordering::Relaxed);
            RUNNING.store(false, Ordering::Relaxed);
        }
    }

    pub fn follow(hwnd: isize) {
        HWND.store(hwnd, Ordering::Relaxed);
    }

    pub fn start() {
        if RUNNING.load(Ordering::Relaxed) || HWND.load(Ordering::Relaxed) == 0 || STOP.load(Ordering::Relaxed) {
            return;
        }
        crate::log::line(&format!("vsync: starting the refresh thread for window {:#x}", HWND.load(Ordering::Relaxed)));
        let _guard = START.lock().unwrap_or_else(|e| e.into_inner());
        if RUNNING.load(Ordering::Relaxed) || STOP.load(Ordering::Relaxed) {
            return;
        }
        RUNNING.store(true, Ordering::Relaxed);
        let handle = std::thread::spawn(run);
        // The thread ends by itself two seconds after the last picture, and then nobody is left to join it: its
        // handle sat in THREAD until the next start overwrote the pointer, and the Windows handle leaked with it
        // (her finding, 2026-12-23). The previous thread is finished by now (RUNNING is false only at its end), so
        // dropping the handle detaches it and closes the OS handle.
        let old = THREAD.swap(Box::into_raw(Box::new(handle)) as usize, Ordering::Relaxed);
        if old != 0 {
            drop(unsafe { Box::from_raw(old as *mut std::thread::JoinHandle<()>) });
        }
    }

    pub fn stop() {
        STOP.store(true, Ordering::Relaxed);
        let _guard = START.lock().unwrap_or_else(|e| e.into_inner());
        let ptr = THREAD.swap(0, Ordering::Relaxed);
        if ptr != 0 {
            unsafe {
                let handle = Box::from_raw(ptr as *mut std::thread::JoinHandle<()>);
                let _ = handle.join();
            }
        }
    }
}

#[cfg(target_os = "windows")]
pub use imp::follow;

#[cfg(not(target_os = "windows"))]
pub fn follow(_hwnd: isize) {}
