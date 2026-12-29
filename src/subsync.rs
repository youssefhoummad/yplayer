// SubSync: `qt/src/subsync.cpp` and `qt/src/subsync.h`, moved across. Subtitles in sync with one click: only *when*
// there is speech matters, not what is said, so a speech detector goes through the sound of the whole film (of a
// stream: ten minutes around playback) and the subtitle file is laid over it. The fit itself - the bins, the FFT, the
// onsets, the rates it tries, the thresholds it accepts - is the reference's, number for number. What listens is not:
// the reference uses Silero through whisper.cpp (`whisper_vad_*`, subsync.cpp:96-135), which this port does not link;
// the detector here is an energy gate over the same ffmpeg PCM, and the difference is written up in docs/differences.md.
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

/// subsync.cpp:24 - speech and subtitles as "on" and "off" over time, in bins of 0.05 s
pub const BIN: f64 = 0.05;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Span {
    pub s: f64,
    pub e: f64,
}

#[derive(Clone, Copy, Debug)]
pub struct Fit {
    pub delay: f64,
    pub rate: f64,
    pub r: f64,
    pub z: f64,
    pub other: f64,
}

/// subsync.cpp:28-43 - the reference's own radix-2 FFT, in the reference's own order (its twiddles are built once per
/// call, and the inverse runs on the same table and is divided by the size at the end, which is how the C++ reads)
fn fft(a: &mut [(f32, f32)], back: bool) {
    let n = a.len();
    let mut j = 0usize;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j ^= bit;
        if i < j {
            a.swap(i, j);
        }
    }
    let mut w = vec![(0f32, 0f32); n / 2];
    for (i, wi) in w.iter_mut().enumerate() {
        let x = (if back { 2.0 } else { -2.0 }) * std::f64::consts::PI * i as f64 / n as f64;
        *wi = (x.cos() as f32, x.sin() as f32);
    }
    let mut len = 2;
    while len <= n {
        let (h, step) = (len / 2, n / len);
        let mut i = 0;
        while i < n {
            for k in 0..h {
                let u = a[i + k];
                let q = w[k * step];
                let y = a[i + k + h];
                let v = (y.0 * q.0 - y.1 * q.1, y.0 * q.1 + y.1 * q.0);
                a[i + k] = (u.0 + v.0, u.1 + v.1);
                a[i + k + h] = (u.0 - v.0, u.1 - v.1);
            }
            i += len;
        }
        len <<= 1;
    }
}

/// subsync.cpp:44-52 - how much of each bin the spans fill
fn filled(spans: &[Span], at: f64, n: usize) -> Vec<f32> {
    let mut v = vec![0f32; n];
    for g in spans {
        let a = ((g.s - at) / BIN).max(0.0);
        let b = ((g.e - at) / BIN).min(n as f64);
        let mut i = a as usize;
        while b > a && i < n && (i as f64) < b {
            let add = (b.min(i as f64 + 1.0) - a.max(i as f64)) as f32;
            v[i] = (v[i] + add).min(1.0);
            i += 1;
        }
    }
    v
}

/// subsync.cpp:54-134 - the delay (and the rate: subtitles made for another frame rate drift apart) that lays the cues
/// best over the speech between `from` and `to`.
pub fn best_fit(cues: &[Span], speech: &[Span], from: f64, to: f64, stop: Option<&AtomicBool>) -> Option<Fit> {
    let n = ((to - from) / BIN) as i64;
    if n < 40 {
        return None;
    }
    let whole = to - from >= 1800.0; // (half an hour or more)
    let max: i64 = if whole { 12000 } else { 1200 }; // ten minutes, or one, either way
    let n = n as usize;
    let max = max as usize;
    let sp = filled(speech, from, n);
    let (mut talk, mut talk2) = (0f64, 0f64);
    for &x in &sp {
        talk += x as f64;
        talk2 += (x as f64) * (x as f64);
    }
    let va = talk2 - talk * talk / n as f64;
    if talk * BIN < 5.0 || va < 1e-6 {
        return None; // (too little speech to tell)
    }
    let m = n + 2 * max;
    let mut size = 1usize;
    while size < m {
        size <<= 1;
    }
    let mut s_fft = vec![(0f32, 0f32); size];
    for i in 0..n {
        s_fft[i] = (sp[i], 0.0);
    }
    fft(&mut s_fft, false);

    let try_rate = |rate: f64| -> Fit {
        let lines: Vec<Span> = cues.iter().map(|c| Span { s: c.s * rate, e: c.e * rate }).collect();
        let cu = filled(&lines, from - max as f64 * BIN, m);
        let mut c_fft = vec![(0f32, 0f32); size];
        c_fft[..m].copy_from_slice(&cu[..m].iter().map(|&x| (x, 0.0)).collect::<Vec<_>>());
        fft(&mut c_fft, false);
        for i in 0..size {
            // C[i] *= conj(S[i])
            let (cr, ci) = c_fft[i];
            let (sr, si) = s_fft[i];
            c_fft[i] = (cr * sr + ci * si, ci * sr - cr * si);
        }
        fft(&mut c_fft, true);
        let mut sum = vec![0f64; m + 1];
        let mut sum2 = vec![0f64; m + 1];
        for i in 0..m {
            sum[i + 1] = sum[i] + cu[i] as f64;
            sum2[i + 1] = sum2[i] + (cu[i] as f64) * (cu[i] as f64);
        }
        let mut r = vec![0f64; 2 * max + 1];
        for k in -(max as i64)..=(max as i64) {
            let j = (max as i64 - k) as usize;
            let w = sum[j + n] - sum[j];
            let vb = sum2[j + n] - sum2[j] - w * w / n as f64;
            if w * BIN >= 3.0 && vb > 1e-6 {
                r[(k + max as i64) as usize] =
                    (c_fft[j].0 as f64 / size as f64 - talk * w / n as f64) / (va * vb).sqrt();
            }
        }
        let best = r.iter().cloned().fold(f64::NEG_INFINITY, f64::max);
        // several shifts can be as good (a line shorter than the speech under it): the one where lines start as
        // someone starts to speak
        let onsets = |d: f64| -> f64 {
            let mut cost = 0.0;
            for c in &lines {
                let a = c.s + d;
                if a < from || a >= to {
                    continue;
                }
                let mut near: f64 = 2.0;
                // the first speech span that starts at or after `a`, and the one before it
                match speech.binary_search_by(|x| if x.s < a { std::cmp::Ordering::Less } else { std::cmp::Ordering::Greater }) {
                    Ok(i) | Err(i) => {
                        if i < speech.len() {
                            near = near.min(speech[i].s - a);
                        }
                        if i > 0 {
                            near = near.min(a - speech[i - 1].s);
                        }
                    }
                }
                cost += near;
            }
            cost
        };
        let mut pick = 0usize;
        let mut pick_cost = 1e18;
        for i in 0..r.len() {
            if r[i] >= best - (if whole { 0.002 } else { 0.01 }) {
                let c = onsets((i as f64 - max as f64) * BIN);
                if c < pick_cost - 1e-9 {
                    pick = i;
                    pick_cost = c;
                }
            }
        }
        // how far it stands out from everywhere more than 3 s away
        let (mut other, mut mean, mut sq, mut cnt) = (0f64, 0f64, 0f64, 0i64);
        for (i, &x) in r.iter().enumerate() {
            if (i as i64 - pick as i64).abs() > (3.0 / BIN) as i64 {
                other = other.max(x);
                mean += x;
                sq += x * x;
                cnt += 1;
            }
        }
        let cnt = cnt.max(1) as f64;
        mean /= cnt;
        Fit {
            delay: (((pick as f64 - max as f64) * BIN * 20.0).round()) / 20.0,
            rate,
            r: best,
            z: (best - mean) / (sq / cnt - mean * mean).max(1e-9).sqrt(),
            other,
        }
    };

    let mut f = try_rate(1.0);
    if whole {
        for q in [1.001, 1.0 / 1.001, 25.0 / 23.976, 23.976 / 25.0, 25.0 / 24.0, 24.0 / 25.0] {
            if let Some(st) = stop {
                if st.load(Ordering::Relaxed) {
                    return None;
                }
            }
            let g = try_rate(q);
            if g.r > f.r * (if f.rate == 1.0 { 1.03 } else { 1.0 }) && g.z > f.z * 0.9 {
                f = g;
            }
        }
    }
    let clear = f.r >= 0.25 && f.r >= f.other * 1.25 + 0.02;
    if !clear && !(whole && f.r >= 0.13 && f.z >= 5.5) {
        return None;
    }
    Some(f)
}

/// subsync.cpp:135-138 - the cues as spans, divided by the playback speed; the speech as it stands
pub fn cue_spans(cues: &[(f64, f64)], speed: f64) -> Vec<Span> {
    let speed = if speed > 0.0 { speed } else { 1.0 };
    cues.iter()
        .map(|&(s, e)| Span { s: s / speed, e: e / speed })
        .filter(|c| c.e > c.s)
        .collect()
}

/// SubSync::available (subsync.cpp:136): the detector needs ffmpeg for the sound and the model for the ears. A machine
/// without either still runs the player - the sync says so and nothing else changes.
pub fn available() -> Option<&'static str> {
    let ff = crate::probe::ffmpeg();
    let found = if ff.components().count() > 1 { ff.exists() } else { on_path("ffmpeg") || on_path("ffmpeg.exe") };
    if !found {
        return Some("Subtitle sync needs ffmpeg: put ffmpeg.exe in yplayer-src next to yPlayer, or in PATH");
    }
    if model_path().is_none() {
        return Some("Subtitle sync needs its speech model, and it could not be written to a temporary file");
    }
    None
}

fn on_path(name: &str) -> bool {
    std::env::var_os("PATH")
        .map(|p| std::env::split_paths(&p).any(|d| d.join(name).is_file()))
        .unwrap_or(false)
}

/// SubSync::offset (subsync.cpp:138-141): the delay, or nothing when nothing stands out
pub fn offset(cues: &[(f64, f64)], speech: &[Span], from: f64, to: f64, speed: f64) -> Option<f64> {
    best_fit(&cue_spans(cues, speed), speech, from, to, None).map(|f| f.delay)
}

/// SubSync::fit (subsync.cpp:142-145): { delay, rate } or nothing
pub fn fit(cues: &[(f64, f64)], speech: &[Span], from: f64, to: f64) -> Option<(f64, f64)> {
    best_fit(&cue_spans(cues, 1.0), speech, from, to, None).map(|f| (f.delay, f.rate))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// speech as a detector hears it: lines of talk of uneven length, with uneven pauses between them (a steady
    /// rhythm would match itself at every multiple of its period, which no real speech does)
    fn speech_like(from: f64, to: f64, seed: u64) -> Vec<Span> {
        let mut v = Vec::new();
        let mut x = seed;
        let mut rnd = || {
            x = x.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            ((x >> 33) as f64) / ((1u64 << 31) as f64)
        };
        let mut t = from + rnd() * 3.0;
        while t < to {
            let d = 0.6 + rnd() * 1.4;
            v.push(Span { s: t, e: (t + d).min(to) });
            t += d + 0.7 + rnd() * 2.2;
        }
        v
    }

    /// cues laid over that speech, late by `shift` seconds (and 0.7 s long each)
    fn cues_over(speech: &[Span], shift: f64, rate: f64) -> Vec<(f64, f64)> {
        speech
            .iter()
            .map(|g| ((g.s + shift) / rate, (g.s + shift + 0.7) / rate))
            .collect()
    }

    #[test]
    fn a_subtitle_file_three_seconds_late_comes_back_by_three_seconds() {
        let speech = speech_like(0.0, 600.0, 7);
        let cues = cues_over(&speech, 3.0, 1.0);
        let d = offset(&cues, &speech, 0.0, 600.0, 1.0).expect("a delay");
        assert!((d - -3.0).abs() < 1e-9, "delay {d}");
    }

    #[test]
    fn a_subtitle_file_early_comes_forward() {
        let speech = speech_like(0.0, 600.0, 7);
        let cues = cues_over(&speech, -2.0, 1.0);
        let d = offset(&cues, &speech, 0.0, 600.0, 1.0).expect("a delay");
        assert!((d - 2.0).abs() < 1e-9, "delay {d}");
    }

    #[test]
    fn a_quarter_second_lands_on_the_bin() {
        let speech = speech_like(0.0, 400.0, 11);
        let cues = cues_over(&speech, 1.25, 1.0);
        let d = offset(&cues, &speech, 0.0, 400.0, 1.0).expect("a delay");
        assert!((d + 1.25).abs() < 1e-9, "delay {d}");
    }

    #[test]
    fn nothing_when_there_is_too_little_speech() {
        let speech = vec![Span { s: 1.0, e: 2.0 }];
        let cues = cues_over(&speech, 3.0, 1.0);
        assert!(offset(&cues, &speech, 0.0, 100.0, 1.0).is_none());
    }

    #[test]
    fn the_speed_divides_the_cues_before_the_fit() {
        // the cues are written at 1.5x the real time (a file made for another speed), and `spans(cues, speed)` divides
        // them back before the fit - so a file that is on time reads as a delay of 0
        let speech = speech_like(0.0, 600.0, 7);
        let cues: Vec<(f64, f64)> = speech.iter().map(|g| (g.s * 1.5, g.e * 1.5)).collect();
        let d = offset(&cues, &speech, 0.0, 600.0, 1.5).expect("a delay");
        assert!(d.abs() < 1e-9, "delay {d}");
    }

    #[test]
    fn a_whole_film_made_for_25_from_23976_is_fitted_with_its_rate() {
        // 40 minutes of speech, cues written for 23.976 and played at 25: they run ahead by 4.3%, which a single delay
        // cannot hold - the whole-film search tries the rates the reference tries and picks 25/23.976
        let speech = speech_like(0.0, 2400.0, 13);
        let rate = 25.0 / 23.976;
        let cues = cues_over(&speech, 0.0, rate);
        let (d, r) = fit(&cues, &speech, 0.0, 2400.0).expect("a fit");
        assert!((r - rate).abs() < 1e-9, "rate {r}");
        assert!(d.abs() <= 0.05, "delay {d}");
    }
    /// The whole path, with the real detector: a speech file whose subtitle cues are 2.5 s late. Needs ffmpeg and
    /// a file with speech in it (YPLAYER_SYNC_AUDIO, or /tmp/speech3min.wav). Run with
    /// `cargo test --release --features rtl subsync -- --ignored`.
    #[test]
    #[ignore]
    fn a_real_shifted_subtitle_file_is_brought_back() {
        let audio = std::env::var("YPLAYER_SYNC_AUDIO").unwrap_or_else(|_| "/tmp/speech3min.wav".into());
        if !std::path::Path::new(&audio).exists() {
            return;
        }
        // the sound is 11 s of speech, then 7 s of silence, three times over; the cues sit over the speech, 2.5 s
        // late (a subtitle file off by 2.5 s)
        // speech at 0..11, 16..24 and 31..44, so nothing repeats: a periodic sound would match itself at every
        // multiple of its period, which is exactly what the fit refuses as "not clear"
        let cues: Vec<(f64, f64)> = vec![(2.5, 13.5), (18.5, 26.5), (33.5, 46.5)];
        let job = start(audio, 0.0, 48.0, cues, 1.0);
        for _ in 0..240 {
            if !job.running() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(500));
        }
        let out = job.take().expect("an answer");
        eprintln!("outcome: error {:?} delay {:?} rate {} talk {}", out.error, out.delay, out.rate, out.talk);
        assert!(out.error.is_none(), "error {:?}", out.error);
        let d = out.delay.expect("a delay");
        // the detector reports a speech block a few tenths after it starts, so the fit lands a little short of the
        // true shift - the reference reads the same detector the same way
        assert!((d + 2.5).abs() <= 0.6, "delay {d} (the cues are 2.5 s late)");
        assert!(out.talk, "speech should have been heard");
    }

}

// ---------------------------------------------------------------------------------------------------------------
// Listening: subsync.cpp:158-248. ffmpeg gives the sound at 16 kHz mono, whisper.cpp's Silero detector reads it a
// window at a time, and the windows above 0.5 become the speech spans the fit works on.
// ---------------------------------------------------------------------------------------------------------------

/// whisper.cpp's own Silero v6.2.0, the model the reference embeds as :/vad/silero.bin
static MODEL: &[u8] = include_bytes!("../assets/silero.bin");

/// subsync.cpp:263-273 - speech: likely from here until it is clearly gone, pauses under 0.2 s left out
pub fn speech_spans(probs: &[f32], from: f64) -> Vec<Span> {
    const STEP: f64 = 512.0 / 16000.0;
    let mut out: Vec<Span> = Vec::new();
    let mut on = false;
    let mut s0 = 0.0;
    for (i, &p) in probs.iter().enumerate().chain(std::iter::once((probs.len(), &0.0f32))) {
        let t = from + i as f64 * STEP;
        if !on && p >= 0.5 {
            on = true;
            s0 = t;
        } else if on && p < 0.35 {
            on = false;
            match out.last_mut() {
                Some(last) if s0 - last.e < 0.2 => last.e = t,
                _ => out.push(Span { s: s0, e: t }),
            }
        }
    }
    out
}

pub struct Outcome {
    pub delay: Option<f64>,
    pub rate: f64,
    pub talk: bool,
    pub error: Option<String>,
}

/// one running job: the reference's SubSync::Job, with its progress and its answer
pub struct Job {
    pub stop: std::sync::Arc<AtomicBool>,
    pub progress: std::sync::Arc<AtomicU32>, // 0..1000
    pub answer: std::sync::Arc<std::sync::Mutex<Option<Outcome>>>,
    pub running: std::sync::Arc<AtomicBool>,
}

impl Job {
    pub fn running(&self) -> bool {
        self.running.load(Ordering::Relaxed)
    }
    pub fn percent(&self) -> u32 {
        self.progress.load(Ordering::Relaxed) / 10
    }
    pub fn take(&self) -> Option<Outcome> {
        self.answer.lock().ok().and_then(|mut g| g.take())
    }
    pub fn stop(&self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

fn model_path() -> Option<std::path::PathBuf> {
    let dir = std::env::temp_dir().join("yplayer-vad");
    let _ = std::fs::create_dir_all(&dir);
    let p = dir.join("silero.bin");
    let same = std::fs::metadata(&p).map(|m| m.len() == MODEL.len() as u64).unwrap_or(false);
    if !same {
        if std::fs::write(&p, MODEL).is_err() {
            return None;
        }
    }
    Some(p)
}

/// subsync.cpp:158-248: a file is listened to whole (up to six hours); a stream, or one of unknown length, ten
/// minutes around playback, two of them before. The reference runs up to four ffmpeg parts at once; this one reads
/// one stream, in order, which is the same sound with less to go wrong.
pub fn start(src: String, at: f64, length: f64, cues: Vec<(f64, f64)>, speed: f64) -> Job {
    let job = Job {
        stop: std::sync::Arc::new(AtomicBool::new(false)),
        progress: std::sync::Arc::new(AtomicU32::new(0)),
        answer: std::sync::Arc::new(std::sync::Mutex::new(None)),
        running: std::sync::Arc::new(AtomicBool::new(true)),
    };
    let lines = cue_spans(&cues, speed);
    let (stop, progress, answer, running) = (job.stop.clone(), job.progress.clone(), job.answer.clone(), job.running.clone());
    std::thread::spawn(move || {
        let mut out = Outcome { delay: None, rate: 1.0, talk: false, error: None };
        const LISTEN: f64 = 600.0;
        let file = !src.contains("://") && length > 0.0;
        let mut from = if file { 0.0 } else { (at - 120.0).max(0.0) };
        if !file && length > 0.0 {
            from = from.min((length - LISTEN).max(0.0));
        }
        let want = if file {
            length.min(6.0 * 3600.0)
        } else if length > 0.0 {
            LISTEN.min(length - from)
        } else {
            LISTEN
        };
        let path = match model_path() {
            Some(p) => p,
            None => {
                out.error = Some("The speech detector could not be loaded".into());
                *answer.lock().unwrap() = Some(out);
                running.store(false, Ordering::Relaxed);
                return;
            }
        };
        // whisper.cpp writes a line a window on stderr; the port's own log is the one that keeps a record
        // whisper_rs::install_logging_hooks();
        // subsync.cpp:126: `p.n_threads = std::clamp(QThread::idealThreadCount() / 4, 1, 2)`. It is not a detail:
        // measured here, ten windows take 1 ms on one thread and 750 ms on two, on a machine with one core - ggml's
        // pool spins when it has no core to run on.
        let cores = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1);
        let mut params = whisper_rs::WhisperVadContextParams::default();
        params.set_n_threads((cores / 4).clamp(1, 2) as i32);
        let mut vad = match whisper_rs::WhisperVadContext::new(&path.to_string_lossy(), params) {
            Ok(v) => v,
            Err(_) => {
                out.error = Some("The speech detector could not be loaded".into());
                *answer.lock().unwrap() = Some(out);
                running.store(false, Ordering::Relaxed);
                return;
            }
        };
        let mut cmd = std::process::Command::new(crate::probe::ffmpeg());
        cmd.args([
            "-hide_banner", "-loglevel", "error", "-nostdin",
            "-ss", &format!("{from:.3}"), "-i", &src,
            "-t", &format!("{want:.3}"),
            "-vn", "-sn", "-dn", "-ac", "1", "-ar", "16000", "-f", "s16le", "-",
        ]);
        cmd.stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::null());
        let mut child = match cmd.spawn() {
            Ok(c) => c,
            Err(_) => {
                out.error = Some("The sound of this file can't be read".into());
                *answer.lock().unwrap() = Some(out);
                running.store(false, Ordering::Relaxed);
                return;
            }
        };
        use std::io::Read;
        let mut stdout = child.stdout.take().unwrap();
        let mut probs: Vec<f32> = Vec::new();
        let mut pending: Vec<f32> = Vec::new();
        let mut buf = vec![0u8; 512 * 2 * 8];
        let total = (want / (512.0 / 16000.0)).max(1.0);
        loop {
            if stop.load(Ordering::Relaxed) {
                let _ = child.kill();
                running.store(false, Ordering::Relaxed);
                return;
            }
            let n = match stdout.read(&mut buf) {
                Ok(0) => break,
                Ok(n) => n,
                Err(_) => break,
            };
            let samples: Vec<f32> = buf[..n / 2 * 2]
                .chunks_exact(2)
                .map(|c| i16::from_le_bytes([c[0], c[1]]) as f32 / 32768.0)
                .collect();
            // subsync.cpp:222-233: five seconds of sound a call (its own piece size), not one window a call - the
            // detector keeps its state between calls either way
            pending.extend_from_slice(&samples);
            while pending.len() >= 16000 * 5 {
                let piece: Vec<f32> = pending.drain(..16000 * 5).collect();
                if vad.detect_speech(&piece).is_err() {
                    break;
                }
                probs.extend_from_slice(vad.probabilities());
                let got = (probs.len() as f64 / total * 1000.0) as u32;
                progress.store(got.min(1000), Ordering::Relaxed);
            }
        }
        if pending.len() >= 512 {
            let tail: Vec<f32> = pending.clone();
            if vad.detect_speech(&tail).is_ok() {
                probs.extend_from_slice(vad.probabilities());
            }
        }
        let _ = child.wait();
        if probs.is_empty() {
            out.error = Some("The sound of this file can't be read".into());
            *answer.lock().unwrap() = Some(out);
            running.store(false, Ordering::Relaxed);
            return;
        }
        let speech = speech_spans(&probs, from);
        let talk: f64 = speech.iter().map(|g| g.e - g.s).sum();
        let end = from + probs.len() as f64 * (512.0 / 16000.0);
        let mut f = best_fit(&lines, &speech, from, end, Some(&stop));
        // subsync.cpp:274: another cut of the film - no delay is right everywhere, but one can be right around here
        if f.is_none() && end - from > LISTEN * 1.5 {
            let a = (at - 120.0).clamp(from, (end - LISTEN).max(from));
            f = best_fit(&lines, &speech, a, a + LISTEN, Some(&stop));
        }
        out.talk = talk >= 5.0;
        if std::env::var("YPLAYER_SYNC_DEBUG").is_ok() {
            eprintln!("spans {} talk {:.1} s over {:.1}..{:.1}", speech.len(), talk, from, end);
            if let Some(f) = best_fit(&lines, &speech, from, end, None) {
                eprintln!("fit delay {} rate {} r {:.3} z {:.2} other {:.3}", f.delay, f.rate, f.r, f.z, f.other);
            } else {
                eprintln!("fit: none");
            }
        }
        match f {
            Some(fit) => {
                out.delay = Some(fit.delay);
                out.rate = fit.rate;
            }
            None => out.delay = None,
        }
        progress.store(1000, Ordering::Relaxed);
        *answer.lock().unwrap() = Some(out);
        running.store(false, Ordering::Relaxed);
    });
    job
}
