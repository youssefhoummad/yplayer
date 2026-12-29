// crashlog.cpp: a crash on Windows leaves its call stack in crash.log in the app's data folder (with the module, the
// offset and, where symbols are known, the function), so a bug report can say where it happened.
//
// The reference installs a SetUnhandledExceptionFilter that walks up to 40 frames with DbgHelp's StackWalk64. That is
// what this does, with the Windows calls declared here rather than through a bindings crate: the shapes below are the
// Win64 ones (STACKFRAME64, SYMBOL_INFO, and the offsets of Rip/Rsp/Rbp inside CONTEXT), and the file itself is
// written by `write_report`, which is the part that can be checked on any machine.
use std::path::{Path, PathBuf};

/// One line of the stack: `#02 module!function+0x1f`, or `#02 module+0x1f` when no symbol was found
pub struct Frame {
    pub index: usize,
    pub module: String,
    pub symbol: String,
    pub offset: u64,
}

/// The reference's `fprintf` lines, one for the crash and one per frame, then a blank line. `code` and `address` are
/// the exception's own; the time is the local time it happened.
pub fn report_text(when: &str, code: u32, address: u64, frames: &[Frame]) -> String {
    let mut out = format!("{when} crash: exception 0x{code:08x} at 0x{address:x}\n");
    for f in frames {
        if f.symbol.is_empty() {
            out.push_str(&format!("  #{:02} {}+0x{:x}\n", f.index, f.module, f.offset));
        } else {
            out.push_str(&format!("  #{:02} {}!{}+0x{:x}\n", f.index, f.module, f.symbol, f.offset));
        }
    }
    out.push('\n');
    out
}

/// Appends a report to `file` (the reference opens the file in "a" mode, so several crashes are all kept)
pub fn append(file: &Path, text: &str) -> bool {
    use std::io::Write;
    if let Some(dir) = file.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    match std::fs::OpenOptions::new().create(true).append(true).open(file) {
        Ok(mut f) => f.write_all(text.as_bytes()).is_ok(),
        Err(_) => false,
    }
}

#[cfg(windows)]
mod win {
    use super::{append, report_text, Frame};
    use std::ffi::c_void;
    use std::path::PathBuf;
    use std::sync::OnceLock;

    type Hmodule = *mut c_void;
    type Handle = *mut c_void;

    #[repr(C)]
    struct ExceptionRecord {
        code: u32,
        flags: u32,
        record: *mut ExceptionRecord,
        address: *mut c_void,
        number_parameters: u32,
        information: [usize; 15],
    }

    #[repr(C)]
    struct ExceptionPointers {
        record: *mut ExceptionRecord,
        context: *mut c_void, // CONTEXT, kept opaque: only three offsets are read from it
    }

    #[repr(C)]
    struct Address {
        offset: u64,
        segment: u16,
        mode: u32,
    }

    /// STACKFRAME64, Win64 layout
    #[repr(C)]
    struct StackFrame {
        addr_pc: Address,
        addr_return: Address,
        addr_frame: Address,
        addr_stack: Address,
        addr_b_store: Address,
        func_table_entry: *mut c_void,
        params: [u64; 4],
        far: u8,
        virtual_frame: u8,
        reserved: [u64; 3],
    }

    #[repr(C)]
    struct SymbolInfo {
        size_of_struct: u32,
        type_index: u32,
        reserved: [u64; 2],
        index: u32,
        size: u32,
        mod_base: u64,
        flags: u32,
        value: u64,
        address: u64,
        register_: u32,
        scope: u32,
        tag: u32,
        name_len: u32,
        max_name_len: u32,
        name: [u8; 1],
    }

    #[repr(C)]
    struct SystemTime {
        year: u16,
        month: u16,
        day_of_week: u16,
        day: u16,
        hour: u16,
        minute: u16,
        second: u16,
        milliseconds: u16,
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn SetUnhandledExceptionFilter(filter: Option<unsafe extern "system" fn(*mut ExceptionPointers) -> i32>) -> *mut c_void;
        fn GetLocalTime(t: *mut SystemTime);
        fn GetCurrentProcess() -> Handle;
        fn GetCurrentThread() -> Handle;
        fn GetModuleFileNameA(module: Hmodule, name: *mut u8, size: u32) -> u32;
    }

    #[link(name = "dbghelp")]
    extern "system" {
        fn SymSetOptions(options: u32) -> u32;
        fn SymInitialize(process: Handle, path: *const u8, invade: i32) -> i32;
        fn SymFromAddr(process: Handle, address: u64, displacement: *mut u64, symbol: *mut SymbolInfo) -> i32;
        fn SymGetModuleBase64(process: Handle, address: u64) -> u64;
        fn StackWalk64(
            machine: u32,
            process: Handle,
            thread: Handle,
            frame: *mut StackFrame,
            context: *mut c_void,
            read_memory: *const c_void,
            function_table_access: *const c_void,
            get_module_base: *const c_void,
            translate_address: *const c_void,
        ) -> i32;
    }

    const EXCEPTION_CONTINUE_SEARCH: i32 = 0;
    const IMAGE_FILE_MACHINE_AMD64: u32 = 0x8664;
    const SYMOPT_UNDNAME: u32 = 0x2;
    const SYMOPT_DEFERRED_LOADS: u32 = 0x4;
    const ADDR_MODE_FLAT: u32 = 3;
    const MAX_PATH: u32 = 260;

    /// Offsets inside CONTEXT for x64, which is what this build is
    const CONTEXT_RSP: usize = 0x98;
    const CONTEXT_RBP: usize = 0xa0;
    const CONTEXT_RIP: usize = 0xf8;

    static FILE: OnceLock<PathBuf> = OnceLock::new();

    fn stamp(t: &SystemTime) -> String {
        format!("{:04}-{:02}-{:02} {:02}:{:02}:{:02}", t.year, t.month, t.day, t.hour, t.minute, t.second)
    }

    fn module_name(base: u64) -> String {
        if base == 0 {
            return "?".to_string();
        }
        let mut buf = [0u8; MAX_PATH as usize];
        let n = unsafe { GetModuleFileNameA(base as Hmodule, buf.as_mut_ptr(), MAX_PATH) };
        if n == 0 {
            return "?".to_string();
        }
        let full = String::from_utf8_lossy(&buf[..n as usize]).to_string();
        full.rsplit('\\').next().unwrap_or(&full).to_string()
    }

    unsafe extern "system" fn on_crash(ep: *mut ExceptionPointers) -> i32 {
        let Some(file) = FILE.get() else { return EXCEPTION_CONTINUE_SEARCH };
        let ep = unsafe { &*ep };
        let rec = unsafe { &*ep.record };
        let mut t = SystemTime { year: 0, month: 0, day_of_week: 0, day: 0, hour: 0, minute: 0, second: 0, milliseconds: 0 };
        unsafe { GetLocalTime(&mut t) };

        let ctx = ep.context as *const u8;
        let read = |off: usize| -> u64 { unsafe { *(ctx.add(off) as *const u64) } };

        unsafe {
            SymSetOptions(SYMOPT_UNDNAME | SYMOPT_DEFERRED_LOADS);
            SymInitialize(GetCurrentProcess(), std::ptr::null(), 1);
        }
        let mut frame = StackFrame {
            addr_pc: Address { offset: read(CONTEXT_RIP), segment: 0, mode: ADDR_MODE_FLAT },
            addr_return: Address { offset: 0, segment: 0, mode: ADDR_MODE_FLAT },
            addr_frame: Address { offset: read(CONTEXT_RBP), segment: 0, mode: ADDR_MODE_FLAT },
            addr_stack: Address { offset: read(CONTEXT_RSP), segment: 0, mode: ADDR_MODE_FLAT },
            addr_b_store: Address { offset: 0, segment: 0, mode: ADDR_MODE_FLAT },
            func_table_entry: std::ptr::null_mut(),
            params: [0; 4],
            far: 0,
            virtual_frame: 0,
            reserved: [0; 3],
        };
        let mut frames: Vec<Frame> = Vec::new();
        let mut buf = [0u8; std::mem::size_of::<SymbolInfo>() + 256];
        for i in 0..40 {
            let walked = unsafe {
                StackWalk64(
                    IMAGE_FILE_MACHINE_AMD64,
                    GetCurrentProcess(),
                    GetCurrentThread(),
                    &mut frame,
                    ep.context,
                    std::ptr::null(),
                    std::ptr::null(),
                    std::ptr::null(),
                    std::ptr::null(),
                )
            };
            if walked == 0 {
                break;
            }
            let pc = frame.addr_pc.offset;
            if pc == 0 {
                break;
            }
            let base = unsafe { SymGetModuleBase64(GetCurrentProcess(), pc) };
            let module = module_name(base);
            let mut disp: u64 = 0;
            let sym = buf.as_mut_ptr() as *mut SymbolInfo;
            unsafe {
                (*sym).size_of_struct = std::mem::size_of::<SymbolInfo>() as u32;
                (*sym).max_name_len = 255;
            }
            let name = if unsafe { SymFromAddr(GetCurrentProcess(), pc, &mut disp, sym) } != 0 {
                let len = unsafe { (*sym).name_len } as usize;
                let bytes = unsafe { std::slice::from_raw_parts((*sym).name.as_ptr(), len.min(255)) };
                String::from_utf8_lossy(bytes).to_string()
            } else {
                String::new()
            };
            frames.push(Frame {
                index: i as usize,
                module,
                symbol: name,
                offset: if base != 0 { pc - base } else { pc },
            });
        }
        let text = report_text(&stamp(&t), rec.code, rec.address as u64, &frames);
        let _ = append(file, &text);
        EXCEPTION_CONTINUE_SEARCH // Windows then ends the app as before
    }

    pub fn install(file: PathBuf) {
        let _ = FILE.set(file);
        unsafe {
            SetUnhandledExceptionFilter(Some(on_crash));
        }
    }
}

/// crashlog.cpp `installCrashLog(file)`: the filter goes on for the life of the program
pub fn install(file: PathBuf) {
    #[cfg(windows)]
    win::install(file);
    #[cfg(not(windows))]
    let _ = file;
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The reference's own lines, with and without a symbol
    #[test]
    fn the_report_reads_like_the_reference_s() {
        let frames = vec![
            Frame { index: 0, module: "yplayer.exe".into(), symbol: "main".into(), offset: 0x1f },
            Frame { index: 1, module: "libvlc.dll".into(), symbol: String::new(), offset: 0x2a },
        ];
        let t = report_text("2026-12-27 22:10:03", 0xc0000005, 0x7ff6a1b2c3d4, &frames);
        assert_eq!(
            t,
            "2026-12-27 22:10:03 crash: exception 0xc0000005 at 0x7ff6a1b2c3d4\n  #00 yplayer.exe!main+0x1f\n  #01 libvlc.dll+0x2a\n\n"
        );
    }

    /// A second crash is added to the file, not written over the first
    #[test]
    fn crashes_are_appended() {
        let dir = std::env::temp_dir().join("yplayer-crash-test");
        let _ = std::fs::remove_dir_all(&dir);
        let file = dir.join("crash.log");
        assert!(append(&file, "first\n"));
        assert!(append(&file, "second\n"));
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "first\nsecond\n");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
