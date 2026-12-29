// vlcplayer.cpp:351-371 (TcSource): a file played through FFmpeg. The reference starts its own ffmpeg and feeds the
// bytes to libVLC through media_new_callbacks, because libVLC cannot open some of the containers the files use. The
// three callbacks are the reference's: open starts the process, read hands over what it has buffered, close kills it.
use std::ffi::c_void;
use std::io::Read;
use std::process::{Child, Command, Stdio};

/// the callback types libvlc_media_new_callbacks takes
pub type OpenCb = unsafe extern "C" fn(*mut c_void, *mut *mut c_void, *mut u64) -> i32;
pub type ReadCb = unsafe extern "C" fn(*mut c_void, *mut u8, usize) -> isize;
pub type CloseCb = unsafe extern "C" fn(*mut c_void);

/// what the callbacks need: the arguments of one ffmpeg run
pub struct TcArgs {
    pub args: Vec<String>,
}

/// the running process, the handle libVLC keeps as its own data
pub struct TcSource {
    child: Child,
}

/// tcOpen(): ffmpeg started with the reference's arguments, ReadOnly, and a stream of unknown length
pub extern "C" fn tc_open(opaque: *mut c_void, data: *mut *mut c_void, size: *mut u64) -> i32 {
    let args = unsafe { &*(opaque as *const TcArgs) };
    let mut cmd = Command::new(crate::probe::ffmpeg());
    cmd.args(&args.args);
    // stderr kept, not thrown away: a file FFmpeg cannot read used to look like a short file, because its error
    // went to null and the reader read the error as the end of the stream (her finding, 2026-12-23)
    cmd.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    // hidden: this child is started from libVLC's own thread, where a console window would flash over the video
    crate::proc::hidden(&mut cmd);
    match cmd.spawn() {
        Ok(mut child) => {
            // one thread per stream, reading FFmpeg's own words into the log: that is where a broken file says why
            if let Some(err) = child.stderr.take() {
                std::thread::spawn(move || {
                    use std::io::BufRead;
                    let mut r = std::io::BufReader::new(err);
                    let mut line = String::new();
                    while r.read_line(&mut line).unwrap_or(0) > 0 {
                        let t = line.trim_end();
                        if !t.is_empty() {
                            crate::log::line(&format!("ffmpeg stream: {t}"));
                        }
                        line.clear();
                    }
                });
            }
            let boxed = Box::into_raw(Box::new(TcSource { child }));
            unsafe {
                *data = boxed as *mut c_void;
                *size = u64::MAX; // a stream of unknown length
            }
            0
        }
        Err(e) => {
            crate::log::line(&format!("ffmpeg: could not start ({e})"));
            -1
        }
    }
}

/// tcRead(): the next bytes of the stream; 0 at the end
pub extern "C" fn tc_read(data: *mut c_void, buf: *mut u8, len: usize) -> isize {
    let src = unsafe { &mut *(data as *mut TcSource) };
    let Some(out) = src.child.stdout.as_mut() else { return 0 };
    let slice = unsafe { std::slice::from_raw_parts_mut(buf, len) };
    match out.read(slice) {
        Ok(0) => 0, // the end
        Ok(n) => n as isize,
        // -1, not 0: libVLC's read callback tells a failure from the end by the sign, and reporting a failure as
        // the end made a broken file look like a short one (her finding, 2026-12-23)
        Err(e) => {
            crate::log::line(&format!("ffmpeg stream: read failed ({e})"));
            -1
        }
    }
}

/// tcClose(): the process killed and waited for, as the reference does (2 s at most)
pub extern "C" fn tc_close(data: *mut c_void) {
    if data.is_null() {
        return;
    }
    let src = unsafe { Box::from_raw(data as *mut TcSource) };
    let mut src = src;
    let _ = src.child.kill();
    let _ = src.child.wait();
}
