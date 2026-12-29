//! ReadAloud.qml (#138): the computer's own voices read the subtitle line aloud. The reference asks Qt
//! TextToSpeech, which is a seam over the system's engines - Windows' narrator voices, macOS' voices,
//! speech-dispatcher on Linux (ReadAloud.qml:1-2) - and sends nothing anywhere. This module is that seam: the same
//! state, the same voices, the same speed and volume, on the engine the system has.
//!
//! The engines themselves land one at a time: `Mock` speaks without sound, as the reference's own
//! `VLCR_TTS_ENGINE=mock` does (ReadAloud.qml:25-26), and it is what the tests and this box use. SAPI and
//! speech-dispatcher follow; the difference from the reference's Windows engine (WinRT) is recorded in
//! docs/differences.md.
use std::sync::{Mutex, OnceLock};

/// TextToSpeech's own states (ReadAloud.qml:15, :29): the reference reads `Speaking` for the duck and shows an OSD
/// line when the engine reports `Error`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum State {
    Ready,
    Speaking,
    Error,
}

pub struct Tts {
    state: State,
    /// the last line given to the voice (ReadAloud.qml:19 `spoken`)
    pub spoken: String,
    /// the voices the engine has, as name and what the select shows: `name (language)` (ReadAloud.qml:17)
    voices: Vec<(String, String)>,
    backend: Backend,
}

/// Which engine the run got: the mock, speech-dispatcher (Linux), SAPI (Windows), or none at all.
enum Backend {
    Mock,
    #[cfg(target_os = "linux")]
    Spd(spd::Spd),
    #[cfg(target_os = "windows")]
    Sapi(sapi::Sapi),
    None,
}

impl Tts {
    /// A mock engine for the tests: it speaks without sound, as the reference's own mock does.
    #[cfg(test)]
    fn mock() -> Self {
        Tts { state: State::Ready, spoken: String::new(), voices: Vec::new(), backend: Backend::Mock }
    }

    fn new() -> Self {
        // the reference's own switch: a mock engine that speaks without sound, for testing
        // (ReadAloud.qml:25-26, VLCR_TTS_ENGINE=mock)
        if std::env::var("YPLAYER_TTS_ENGINE").map(|v| v == "mock").unwrap_or(false) {
            crate::log::line("tts: mock engine, it speaks without sound");
            return Tts { state: State::Ready, spoken: String::new(), voices: Vec::new(), backend: Backend::Mock };
        }
        let (backend, voices) = open_engine();
        Tts { state: State::Ready, spoken: String::new(), voices, backend }
    }

    /// ReadAloud.qml:15 `speaking`
    pub fn speaking(&self) -> bool {
        self.state == State::Speaking
    }

    pub fn state(&self) -> State {
        self.state
    }

    /// ReadAloud.qml:17 `voiceOptions`: the system's own voice first, then every voice the engine has.
    pub fn voice_options(&self) -> Vec<(String, String)> {
        let mut out: Vec<(String, String)> = vec![(String::new(), crate::i18n::tr("System default").to_string())];
        out.extend(self.voices.iter().cloned());
        out
    }

    /// ReadAloud.qml:43-47 `say`: a new line stops the one before, so the reading keeps up with the picture.
    /// ReadAloud.qml:43-47 `say`. The reference's `TextToSpeech.Error` reaches the OSD through `errorString()`
    /// (:29); here the engine's own refusal comes back as its message, and the caller puts it on the OSD.
    pub fn say(&mut self, text: &str) -> Option<String> {
        self.stop();
        self.spoken = text.to_string();
        if text.is_empty() {
            return None;
        }
        let failed = match &mut self.backend {
            Backend::Mock => {
                crate::log::line(&format!("tts: mock speaks \"{}\"", text));
                None
            }
            #[cfg(target_os = "linux")]
            Backend::Spd(engine) => engine.say(text),
            #[cfg(target_os = "windows")]
            Backend::Sapi(engine) => engine.say(text),
            // no engine at all: the reference has no item to speak with (Main.qml:664-669), and its own sentence
            // was already shown when the switch was turned on, so a line is not an error
            Backend::None => return None,
        };
        if failed.is_some() {
            self.state = State::Error;
        } else {
            self.state = State::Speaking;
        }
        failed
    }

    /// ReadAloud.qml:44 / :59 / :64 `tts.stop()`
    pub fn stop(&mut self) {
        if self.state == State::Speaking {
            match &mut self.backend {
                Backend::Mock => {}
                #[cfg(target_os = "linux")]
                Backend::Spd(engine) => engine.stop(),
                #[cfg(target_os = "windows")]
                Backend::Sapi(engine) => engine.stop(),
                Backend::None => {}
            }
            self.state = State::Ready;
        }
    }

    /// ReadAloud.qml:27-28 and :31-36: the speed, the volume and the voice the engine is given. The QML binds them to
    /// Settings.values, so they are handed to the engine before every line.
    pub fn configure(&mut self, rate: f32, volume: f32, voice: &str) {
        match &mut self.backend {
            Backend::Mock => {}
            #[cfg(target_os = "linux")]
            Backend::Spd(engine) => engine.configure(Self::rate(rate), Self::volume(volume), voice),
            #[cfg(target_os = "windows")]
            Backend::Sapi(engine) => engine.configure(Self::rate(rate), Self::volume(volume), voice),
            Backend::None => {}
        }
    }

    /// Whether the run has an engine at all: without one the reference says "Reading aloud is not available on this
    /// system" (Main.qml:669) and the section's rows have nothing to drive.
    pub fn available(&self) -> bool {
        !matches!(self.backend, Backend::None)
    }

    /// Whether the engine of this run has voices to choose from: the settings page asks, so the Voice row can say
    /// it has no engine behind it instead of standing there as an empty field (difference #11 of 0.9.9).
    pub fn has_voices(&self) -> bool {
        self.available() && !self.voices.is_empty()
    }

    /// ReadAloud.qml:42 `plain`: the line without its formatting - the markup, then the five entities the reference
    /// replaces, then every run of whitespace as one space.
    pub fn plain(html: &str) -> String {
        let mut s = String::with_capacity(html.len());
        let lower = html.to_ascii_lowercase();
        let bytes = html.as_bytes();
        let mut i = 0;
        while i < bytes.len() {
            if bytes[i] == b'<' {
                // "<br>", "<br/>", "<br />" are a space; any other tag is dropped
                let rest = &lower[i..];
                if rest.starts_with("<br") {
                    let end = rest.find('>').map(|e| i + e + 1).unwrap_or(bytes.len());
                    s.push(' ');
                    i = end;
                    continue;
                }
                if let Some(e) = rest.find('>') {
                    i += e + 1;
                    continue;
                }
            }
            s.push(bytes[i] as char);
            i += 1;
        }
        let s = s
            .replace("&lt;", "<")
            .replace("&gt;", ">")
            .replace("&quot;", "\"")
            .replace("&#39;", "'")
            .replace("&amp;", "&");
        s.split_whitespace().collect::<Vec<_>>().join(" ")
    }

    /// ReadAloud.qml:27 `rate: Math.max(-1, Math.min(1, (Settings.values.readRate ?? 0) / 10))`
    pub fn rate(setting: f32) -> f32 {
        (setting / 10.0).clamp(-1.0, 1.0)
    }

    /// ReadAloud.qml:28 `volume: Math.max(0, Math.min(1, (Settings.values.readVolume ?? 100) / 100))`
    pub fn volume(setting: f32) -> f32 {
        (setting / 100.0).clamp(0.0, 1.0)
    }

    /// ReadAloud.qml:62 `duck`: the film's own sound while a line is read.
    pub fn duck(speaking: bool, setting: f32) -> f32 {
        if speaking {
            (setting / 100.0).clamp(0.0, 1.0)
        } else {
            1.0
        }
    }
}

/// The engine the system has, and the voices it reports: speech-dispatcher on Linux (ReadAloud.qml:1-2), SAPI on
/// Windows. A system without one gets no engine, and the reference's own sentence.
fn open_engine() -> (Backend, Vec<(String, String)>) {
    #[cfg(target_os = "linux")]
    {
        match spd::Spd::open() {
            Some(engine) => {
                let voices = engine.voices();
                crate::log::line(&format!("tts: speech-dispatcher, {} voices", voices.len()));
                return (Backend::Spd(engine), voices);
            }
            None => crate::log::line("tts: no speech-dispatcher (libspeechd.so.2 not found), reading aloud is off"),
        }
    }
    #[cfg(target_os = "windows")]
    {
        if let Some(engine) = sapi::Sapi::open() {
            let voices = engine.voices();
            crate::log::line(&format!("tts: SAPI, {} voices", voices.len()));
            return (Backend::Sapi(engine), voices);
        }
        crate::log::line("tts: SAPI is not available on this system, reading aloud is off");
    }
    (Backend::None, Vec::new())
}

/// speech-dispatcher, the engine Qt uses on Linux (qtspeech's speechd plugin): the same library, loaded the way
/// libVLC is loaded here rather than linked, so a system without it still starts.
#[cfg(target_os = "linux")]
mod spd {
    use std::ffi::{c_char, c_int, c_void, CStr, CString};

    /// libspeechd.h: `SPDMode { SPD_MODE_SINGLE, SPD_MODE_THREADED }`, and the priority of a sentence
    /// `SPDPriority { SPD_IMPORTANT = 1, SPD_MESSAGE, SPD_TEXT, SPD_NOTIFICATION, SPD_PROGRESS }`
    const SPD_MODE_THREADED: c_int = 1;
    const SPD_TEXT: c_int = 3;

    /// libspeechd.h `SPDVoice { char *name; char *language; char *variant; }`
    #[repr(C)]
    struct SpdVoice {
        name: *const c_char,
        language: *const c_char,
        variant: *const c_char,
    }

    type Open = unsafe extern "C" fn(*const c_char, *const c_char, *const c_char, c_int) -> *mut c_void;
    type Say = unsafe extern "C" fn(*mut c_void, c_int, *const c_char) -> c_int;
    type Stop = unsafe extern "C" fn(*mut c_void) -> c_int;
    type SetVoice = unsafe extern "C" fn(*mut c_void, *const c_char) -> c_int;
    type SetRate = unsafe extern "C" fn(*mut c_void, c_int) -> c_int;
    type SetVolume = unsafe extern "C" fn(*mut c_void, c_int) -> c_int;
    type ListVoices = unsafe extern "C" fn(*mut c_void) -> *mut *mut SpdVoice;
    type Free = unsafe extern "C" fn(*mut c_void);

    pub struct Spd {
        _lib: libloading::Library,
        conn: *mut c_void,
        say: Say,
        stop: Stop,
        set_voice: SetVoice,
        set_rate: SetRate,
        set_volume: SetVolume,
        list_voices: ListVoices,
        free: Free,
    }

    // the connection is a handle into speech-dispatcher's own client library; the engine lives behind a mutex in
    // tts::shared(), so nothing reaches it from two threads at once
    unsafe impl Send for Spd {}

    impl Spd {
        pub fn open() -> Option<Spd> {
            let mut last: Option<String> = None;
            for name in ["libspeechd.so.2", "libspeechd.so"] {
                match unsafe { libloading::Library::new(name) } {
                    Ok(lib) => return Self::from_lib(lib),
                    Err(e) => last = Some(e.to_string()),
                }
            }
            if let Some(e) = last {
                crate::log::line(&format!("tts: libspeechd not loaded: {e}"));
            }
            None
        }

        fn from_lib(lib: libloading::Library) -> Option<Spd> {
            unsafe {
                let open: Open = *lib.get(b"spd_open\0").ok()?;
                let say: Say = *lib.get(b"spd_say\0").ok()?;
                let stop: Stop = *lib.get(b"spd_stop\0").ok()?;
                let set_voice: SetVoice = *lib.get(b"spd_set_synthesis_voice\0").ok()?;
                let set_rate: SetRate = *lib.get(b"spd_set_rate\0").ok()?;
                let set_volume: SetVolume = *lib.get(b"spd_set_volume\0").ok()?;
                let list_voices: ListVoices = *lib.get(b"spd_list_synthesis_voices\0").ok()?;
                let free: Free = *lib.get(b"spd_free\0").ok()?;
                let client = CString::new("yPlayer").ok()?;
                let conn = open(client.as_ptr(), std::ptr::null(), std::ptr::null(), SPD_MODE_THREADED);
                if conn.is_null() {
                    return None;
                }
                Some(Spd { _lib: lib, conn, say, stop, set_voice, set_rate, set_volume, list_voices, free })
            }
        }

        /// `tts.availableVoices()`, each as "name (language)" (ReadAloud.qml:17)
        pub fn voices(&self) -> Vec<(String, String)> {
            let mut out = Vec::new();
            unsafe {
                let list = (self.list_voices)(self.conn);
                if list.is_null() {
                    return out;
                }
                let mut i = 0;
                loop {
                    let v = *list.add(i);
                    if v.is_null() {
                        break;
                    }
                    let name = CStr::from_ptr((*v).name).to_string_lossy().into_owned();
                    let lang = CStr::from_ptr((*v).language).to_string_lossy().into_owned();
                    out.push((name.clone(), format!("{name} ({lang})")));
                    i += 1;
                }
                (self.free)(list as *mut c_void);
            }
            out
        }

        pub fn configure(&mut self, rate: f32, volume: f32, voice: &str) {
            unsafe {
                // SPDConnection's own ranges: rate -100…100, volume -100…100
                (self.set_rate)(self.conn, (rate * 100.0).round() as c_int);
                (self.set_volume)(self.conn, (volume * 100.0).round() as c_int);
                if !voice.is_empty() {
                    if let Ok(v) = CString::new(voice) {
                        (self.set_voice)(self.conn, v.as_ptr());
                    }
                }
            }
        }

        pub fn say(&mut self, text: &str) -> Option<String> {
            let Ok(t) = CString::new(text.replace('\0', "")) else {
                return Some("the line could not be handed to the engine".to_string());
            };
            let reply = unsafe { (self.say)(self.conn, SPD_TEXT, t.as_ptr()) };
            if reply < 0 {
                Some(format!("speech-dispatcher answered {reply}"))
            } else {
                None
            }
        }

        pub fn stop(&mut self) {
            unsafe {
                (self.stop)(self.conn);
            }
        }
    }

    impl Drop for Spd {
        fn drop(&mut self) {
            unsafe {
                (self.stop)(self.conn);
            }
        }
    }
}

/// SAPI, the engine Qt's own module falls back to on Windows (Qt calls the WinRT engine on an MSVC build; see
/// docs/differences.md). The interfaces are called through their vtables exactly as sapi51.h orders them:
/// ISpVoice Speak is 20, SetVoice 18, SetRate 28, SetVolume 30; ISpObjectToken SetId is 15. The voices are the ones
/// Windows registers, read from the registry, and their locale comes from the token id (TTS_MS_EN-US_DAVID_11.0).
#[cfg(target_os = "windows")]
mod sapi {
    use std::ffi::c_void;

    type HResult = i32;
    type Handle = isize;

    #[repr(C)]
    struct Guid {
        d1: u32,
        d2: u16,
        d3: u16,
        d4: [u8; 8],
    }

    const CLSID_SPVOICE: Guid =
        Guid { d1: 0x96749377, d2: 0x3391, d3: 0x11d2, d4: [0x9e, 0xe3, 0x00, 0xc0, 0x4f, 0x79, 0x73, 0x96] };
    const IID_ISPVOICE: Guid =
        Guid { d1: 0x6c44df74, d2: 0x72b9, d3: 0x4992, d4: [0xa1, 0xec, 0xef, 0x99, 0x6e, 0x04, 0x22, 0xd4] };
    const CLSID_SPOBJECTTOKEN: Guid =
        Guid { d1: 0xef411752, d2: 0x3736, d3: 0x4cb4, d4: [0x9c, 0x8c, 0x8e, 0xf4, 0xcc, 0xb5, 0x8e, 0xfe] };
    const IID_ISPDOBJECTTOKEN: Guid =
        Guid { d1: 0x14056589, d2: 0xe16c, d3: 0x11d2, d4: [0xbb, 0x90, 0x00, 0xc0, 0x4f, 0x8e, 0xe6, 0xc0] };

    const CLSCTX_ALL: u32 = 0x17;
    const COINIT_APARTMENTTHREADED: u32 = 0x2;
    /// SAPI's own flags: speak while returning, and drop whatever is queued (sapi.h SPEAKFLAGS)
    const SPF_ASYNC: u32 = 1;
    const SPF_PURGEBEFORESPEAK: u32 = 2;

    const HKEY_CURRENT_USER: Handle = 0x80000001u32 as isize;
    const HKEY_LOCAL_MACHINE: Handle = 0x80000002u32 as isize;
    const KEY_READ: u32 = 0x20019;
    const REG_SZ: u32 = 1;

    type Speak = unsafe extern "system" fn(*mut c_void, *const u16, u32, *mut c_void, *mut *mut u16) -> HResult;
    type SetVoice = unsafe extern "system" fn(*mut c_void, *mut c_void) -> HResult;
    type SetRate = unsafe extern "system" fn(*mut c_void, i32) -> HResult;
    type SetVolume = unsafe extern "system" fn(*mut c_void, u16) -> HResult;
    type Release = unsafe extern "system" fn(*mut c_void) -> u32;
    type SetId = unsafe extern "system" fn(*mut c_void, *const u16, *const u16, i32) -> HResult;

    #[link(name = "ole32")]
    extern "system" {
        fn CoInitializeEx(reserved: *mut c_void, coinit: u32) -> HResult;
        fn CoCreateInstance(clsid: *const Guid, outer: *mut c_void, clsctx: u32, iid: *const Guid, out: *mut *mut c_void) -> HResult;
    }

    #[link(name = "advapi32")]
    extern "system" {
        fn RegOpenKeyExW(key: Handle, sub: *const u16, opts: u32, sam: u32, out: *mut Handle) -> i32;
        fn RegEnumKeyExW(key: Handle, index: u32, name: *mut u16, len: *mut u32, reserved: *mut u32, class: *mut u16, class_len: *mut u32, last_write: *mut u64) -> i32;
        fn RegQueryValueExW(key: Handle, name: *const u16, reserved: *mut u32, kind: *mut u32, data: *mut u8, len: *mut u32) -> i32;
        fn RegCloseKey(key: Handle) -> i32;
    }

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    /// One registered voice: the name Windows gives it, its token id, and the locale inside that id.
    struct Token {
        name: String,
        id: String,
        locale: String,
    }

    pub struct Sapi {
        voice: *mut c_void,
        tokens: Vec<Token>,
    }

    // the COM object is apartment-bound and only reached behind tts::shared()'s mutex
    unsafe impl Send for Sapi {}

    impl Sapi {
        pub fn open() -> Option<Sapi> {
            unsafe {
                let hr = CoInitializeEx(std::ptr::null_mut(), COINIT_APARTMENTTHREADED);
                // S_FALSE (1) and RPC_E_CHANGED_MODE are both "COM is already up on this thread"
                if hr < 0 && hr != -2147417850 {
                    crate::log::line(&format!("tts: CoInitializeEx failed: {hr}"));
                    return None;
                }
                let mut voice: *mut c_void = std::ptr::null_mut();
                let hr = CoCreateInstance(&CLSID_SPVOICE, std::ptr::null_mut(), CLSCTX_ALL, &IID_ISPVOICE, &mut voice);
                if hr < 0 || voice.is_null() {
                    crate::log::line(&format!("tts: CoCreateInstance(SpVoice) failed: {hr}"));
                    return None;
                }
                let tokens = read_tokens();
                Some(Sapi { voice, tokens })
            }
        }

        pub fn voices(&self) -> Vec<(String, String)> {
            self.tokens.iter().map(|t| (t.name.clone(), format!("{} ({})", t.name, t.locale))).collect()
        }

        pub fn configure(&mut self, rate: f32, volume: f32, voice: &str) {
            unsafe {
                let vt = *(self.voice as *mut *mut usize);
                // Qt's own SAPI mapping: the rate is -10…10 there, -1…1 here; the volume is 0…100
                let set_rate: SetRate = std::mem::transmute(*vt.add(28));
                let _ = set_rate(self.voice, (rate * 10.0).round() as i32);
                let set_volume: SetVolume = std::mem::transmute(*vt.add(30));
                let _ = set_volume(self.voice, (volume * 100.0).round().clamp(0.0, 100.0) as u16);
                if !voice.is_empty() {
                    if let Some(t) = self.tokens.iter().find(|t| t.name == voice) {
                        if let Some(token) = make_token(&t.id) {
                            let set_voice: SetVoice = std::mem::transmute(*vt.add(18));
                            let _ = set_voice(self.voice, token);
                        }
                    }
                }
            }
        }

        pub fn say(&mut self, text: &str) -> Option<String> {
            let w = wide(text);
            unsafe {
                let vt = *(self.voice as *mut *mut usize);
                let speak: Speak = std::mem::transmute(*vt.add(20));
                let hr = speak(self.voice, w.as_ptr(), SPF_ASYNC, std::ptr::null_mut(), std::ptr::null_mut());
                if hr < 0 {
                    return Some(format!("SAPI answered 0x{:08X}", hr as u32));
                }
            }
            None
        }

        pub fn stop(&mut self) {
            unsafe {
                let vt = *(self.voice as *mut *mut usize);
                let speak: Speak = std::mem::transmute(*vt.add(20));
                // the reference stops the line before by stopping the voice: Speak(NULL, purge)
                let _ = speak(self.voice, std::ptr::null(), SPF_PURGEBEFORESPEAK, std::ptr::null_mut(), std::ptr::null_mut());
            }
        }
    }

    impl Drop for Sapi {
        fn drop(&mut self) {
            unsafe {
                let vt = *(self.voice as *mut *mut usize);
                let release: Release = std::mem::transmute(*vt.add(2));
                release(self.voice);
            }
        }
    }

    /// The token for a token id, so ISpVoice::SetVoice can take it.
    fn make_token(id: &str) -> Option<*mut c_void> {
        unsafe {
            let mut token: *mut c_void = std::ptr::null_mut();
            let hr = CoCreateInstance(&CLSID_SPOBJECTTOKEN, std::ptr::null_mut(), CLSCTX_ALL, &IID_ISPDOBJECTTOKEN, &mut token);
            if hr < 0 || token.is_null() {
                return None;
            }
            let vt = *(token as *mut *mut usize);
            let set_id: SetId = std::mem::transmute(*vt.add(15));
            let w = wide(id);
            if set_id(token, std::ptr::null(), w.as_ptr(), 0) < 0 {
                let release: Release = std::mem::transmute(*vt.add(2));
                release(token);
                return None;
            }
            Some(token)
        }
    }

    /// Every voice Windows has registered for SAPI, from every place Windows keeps them.
    fn read_tokens() -> Vec<Token> {
        let mut out: Vec<Token> = Vec::new();
        // every place Windows 10 and 11 keep a voice: the SAPI tokens, the OneCore set the narrator speaks with, the
        // 32-bit view of the SAPI set, and the same two under the user (a language pack installs voices there)
        for (root, path) in [
            (HKEY_LOCAL_MACHINE, "SOFTWARE\\Microsoft\\Speech\\Voices\\Tokens"),
            (HKEY_LOCAL_MACHINE, "SOFTWARE\\Microsoft\\Speech_OneCore\\Voices\\Tokens"),
            (HKEY_LOCAL_MACHINE, "SOFTWARE\\WOW6432Node\\Microsoft\\Speech\\Voices\\Tokens"),
            (HKEY_CURRENT_USER, "SOFTWARE\\Microsoft\\Speech\\Voices\\Tokens"),
            (HKEY_CURRENT_USER, "SOFTWARE\\Microsoft\\Speech_OneCore\\Voices\\Tokens"),
        ] {
            unsafe {
                let mut key: Handle = 0;
                let r = wide(path);
                if RegOpenKeyExW(root, r.as_ptr(), 0, KEY_READ, &mut key) != 0 {
                    continue;
                }
                let mut index = 0u32;
                loop {
                    let mut name = [0u16; 256];
                    let mut len = name.len() as u32;
                    let rc = RegEnumKeyExW(key, index, name.as_mut_ptr(), &mut len, std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut());
                    if rc != 0 {
                        break;
                    }
                    index += 1;
                    let mut sub: Handle = 0;
                    if RegOpenKeyExW(key, name.as_ptr(), 0, KEY_READ, &mut sub) != 0 {
                        continue;
                    }
                    // the key's own default value is the token id; "Name" is what the voice is called
                    let id = read_value(sub, std::ptr::null()).unwrap_or_default();
                    let label = read_value(sub, wide("Name").as_ptr()).unwrap_or_else(|| id.clone());
                    RegCloseKey(sub);
                    if id.is_empty() {
                        continue;
                    }
                    let locale = id.split('_').find(|p| p.len() == 5 && p.as_bytes()[2] == b'-').unwrap_or("").to_string();
                    if !out.iter().any(|t| t.id == id) {
                        out.push(Token { name: label, id, locale });
                    }
                }
                RegCloseKey(key);
            }
        }
        out
    }

    fn read_value(key: Handle, name: *const u16) -> Option<String> {
        unsafe {
            let mut kind = 0u32;
            let mut len = 0u32;
            if RegQueryValueExW(key, name, std::ptr::null_mut(), &mut kind, std::ptr::null_mut(), &mut len) != 0 || len == 0 {
                return None;
            }
            let mut buf = vec![0u8; len as usize + 2];
            if RegQueryValueExW(key, name, std::ptr::null_mut(), &mut kind, buf.as_mut_ptr(), &mut len) != 0 {
                return None;
            }
            let words: Vec<u16> = buf.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
            let end = words.iter().position(|&c| c == 0).unwrap_or(words.len());
            Some(String::from_utf16_lossy(&words[..end]))
        }
    }
}

/// ReadAloud.qml: the voice select is the engine's own list, so a system without an engine has nothing to choose.
/// SubtitlesPage.qml:95 `shown: !!readSec.ra`: whether the run has an engine at all - the Voice row is not drawn
/// without one
pub fn engine_available() -> bool {
    shared().lock().map(|t| t.available()).unwrap_or(false)
}

pub fn engine_has_voices() -> bool {
    shared().lock().map(|t| t.has_voices()).unwrap_or(false)
}

static SHARED: OnceLock<Mutex<Tts>> = OnceLock::new();

/// The one engine of the run: ReadAloud.qml is a single item under Main.qml:664-669, and the settings page and the
/// subtitle line both reach it.
pub fn shared() -> &'static Mutex<Tts> {
    SHARED.get_or_init(|| Mutex::new(Tts::new()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_strips_the_formatting_the_reference_strips() {
        assert_eq!(Tts::plain("hello<br>world"), "hello world");
        assert_eq!(Tts::plain("<i>a</i> &amp; <b>b</b>"), "a & b");
        assert_eq!(Tts::plain("  a \n b  "), "a b");
        assert_eq!(Tts::plain("&lt;tag&gt; &quot;q&quot; &#39;s&#39;"), "<tag> \"q\" 's'");
    }

    #[test]
    fn rate_and_volume_are_the_references_clamps() {
        assert_eq!(Tts::rate(0.0), 0.0);
        assert_eq!(Tts::rate(10.0), 1.0);
        assert_eq!(Tts::rate(-6.0), -0.6);
        assert_eq!(Tts::rate(99.0), 1.0);
        assert_eq!(Tts::volume(100.0), 1.0);
        assert_eq!(Tts::volume(50.0), 0.5);
        assert_eq!(Tts::volume(0.0), 0.0);
    }

    #[test]
    fn duck_is_one_until_a_line_is_read() {
        assert_eq!(Tts::duck(false, 40.0), 1.0);
        assert_eq!(Tts::duck(true, 40.0), 0.4);
        assert_eq!(Tts::duck(true, 0.0), 0.0);
    }

    #[test]
    fn the_engine_is_asked_for_and_a_missing_one_is_not_a_failure() {
        // on this box there is no speech-dispatcher: the seam has to come up with no engine rather than not come up
        // at all, which is what the reference's own "not available on this system" branch is for (Main.qml:669)
        let mut t = Tts::new();
        assert!(!t.voice_options().is_empty());
        t.configure(0.0, 100.0, "");
        let _ = t.say("hello");
        t.stop();
        assert!(!t.speaking());
    }

    #[test]
    fn a_new_line_stops_the_one_before() {
        let mut t = Tts::mock();
        let _ = t.say("one");
        assert!(t.speaking());
        let _ = t.say("two");
        assert!(t.speaking());
        assert_eq!(t.spoken, "two");
        t.stop();
        assert!(!t.speaking());
    }
}
