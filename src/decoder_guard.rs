// vlcplayer.cpp checkPicture() (#171): a decoder on the graphics card can stop for good (no room for a picture, its
// driver was restarted, the card went to sleep ...): the sound goes on and the picture stands still, also after a
// seek. libVLC goes on showing the last picture, twelve times a second, so its calls say nothing: what counts is how
// many pictures it decoded. When the decoder said it gave up, and no new picture came in 1.5 s, or when none came for
// 8 s in a video that gave them all the time: the picture stopped, and Playback opens the file again. And, for a
// stream: whether it waits for data (stalled: the spinner).
//
// The state machine lives here, away from libVLC, so every branch can be stepped through with made-up statistics.

/// what the guard is told, once every 200 ms
pub struct Sample {
    /// milliseconds on the steady clock
    pub now: i64,
    /// libVLC's own media statistics: `decoded_video`
    pub decoded: i32,
    /// the pictures libVLC handed over
    pub frames: i32,
    /// the player's time, ms
    pub time: i64,
    /// the file's length, ms (0: unknown)
    pub length: i64,
    /// state == 3
    pub playing: bool,
    /// a URL, not a file on disk
    pub stream: bool,
    /// libVLC's own "the decoder gave up" lines so far (avcodec_send_packet / avcodec_receive_frame critical error,
    /// Failed to map source surface)
    pub died: i32,
    /// libVLC's own "for hardware decoding" lines so far
    pub hw_used: i32,
    /// the picture's size, for the one-thread rule
    pub width: i32,
    pub height: i32,
}

/// what the guard asks for
#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum Out {
    Nothing,
    /// the picture stopped; true when the graphics card's own decoder is the one that gave up
    Stopped(bool),
    /// the card turns out not to decode this video after all: open it again with all the processor's threads
    ReopenThreads,
}

#[derive(Default)]
pub struct Guard {
    counted_at: i64,
    seen_frames: i32,
    seen_at: i64,
    seen_time: i64,
    longest: i64,
    moved_at: i64,
    moved_time: i64,
    died: i32,
    died_at: i32,
    hw_at: i32,
    one_thread: bool,
    /// testing: the decoder never gives a new picture (VlcPlayer::testFreeze)
    pub test_frozen: bool,
    stalled: bool,
    /// the last reading's two numbers, for the log: how long without a picture, and how far the time went
    last_still: i64,
    last_went: i64,
}

impl Guard {
    /// VlcPlayer::open(): what the file starts from
    pub fn opened(&mut self, now: i64, hw_used: i32, died: i32, one_thread: bool) {
        self.counted_at = 0;
        self.seen_frames = 0;
        self.seen_at = 0;
        self.seen_time = 0;
        self.longest = 0;
        self.moved_at = now;
        self.moved_time = -1;
        self.died = 0;
        self.hw_at = hw_used;
        self.died_at = died;
        self.one_thread = one_thread;
        self.test_frozen = false;
        self.stalled = false;
    }

    pub fn stalled(&self) -> bool {
        self.stalled
    }

    /// (still, went) from the last reading: ms without a new picture, and ms the player's time moved
    pub fn last(&self) -> (i64, i64) {
        (self.last_still, self.last_went)
    }

    /// one reading; the reference's checkPicture(), step for step
    pub fn step(&mut self, s: &Sample) -> Out {
        if s.now - self.counted_at < 200 {
            return Out::Nothing;
        }
        self.counted_at = s.now;
        let mut n = s.decoded;
        if self.test_frozen {
            n = self.seen_frames;
        }
        let video = n > 0 || s.frames > 0;
        let died = s.died;
        let hw = s.hw_used != self.hw_at;
        if hw && s.playing && n >= 48 && died != self.died_at {
            self.died_at = died;
            self.died = died;
            self.seen_at = s.now;
            self.seen_time = s.time;
            return Out::Stopped(true);
        }
        // one thread is for the graphics card (Engine.options): when the processor turns out to decode this video after
        // all, a large one is opened again with all its threads, right after its start
        if self.one_thread && !hw && s.playing && n >= 6 {
            self.one_thread = false;
            if s.width as i64 * s.height as i64 > 1000 * 600 {
                return Out::ReopenThreads;
            }
        }
        if !s.playing || self.seen_at == 0 || s.time < self.seen_time {
            self.seen_frames = n;
            self.seen_at = s.now;
            self.seen_time = s.time;
            self.died = died;
        } else if n != self.seen_frames {
            if n > 48 {
                self.longest = self.longest.max(s.now - self.seen_at);
            }
            self.seen_frames = n;
            self.seen_at = s.now;
            self.seen_time = s.time;
            self.died = died;
        }
        if s.time != self.moved_time {
            self.moved_time = s.time;
            self.moved_at = s.now;
        }
        let still = s.now - self.seen_at;
        let went = s.time - self.seen_time;
        self.last_still = still;
        self.last_went = went;
        // waiting for data: no picture, and the time stands still too, or no picture for longer (not in the last
        // seconds: all is read)
        let end = s.length > 0 && s.time > s.length - 3000;
        let wait = s.stream && s.playing && !end && ((s.now - self.moved_at > 700 && (!video || still > 700)) || (video && still > 1500 && self.longest < 1000));
        self.stalled = wait;
        if !s.playing || n < 48 {
            return Out::Nothing;
        }
        if !(died != self.died && still >= 1500 && went > 700) && !(still >= 8000 && went > 6000 && n > 200 && self.longest < 1000) {
            return Out::Nothing;
        }
        self.seen_at = s.now;
        self.seen_time = s.time;
        self.died = died;
        Out::Stopped(false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// a film that plays: 25 pictures a second, one reading every 200 ms
    fn playing(step: i64) -> Sample {
        Sample {
            now: step * 200,
            decoded: (5 * step) as i32,
            frames: (5 * step) as i32,
            time: step * 200,
            length: 600_000,
            playing: true,
            stream: false,
            died: 0,
            hw_used: 0,
            width: 1920,
            height: 1080,
        }
    }

    #[test]
    fn a_film_that_plays_is_never_called_stopped() {
        let mut g = Guard::default();
        g.opened(0, 0, 0, false);
        for step in 1..=300 {
            assert_eq!(g.step(&playing(step)), Out::Nothing, "step {step}");
            assert!(!g.stalled());
        }
    }

    #[test]
    fn a_decoder_that_died_stops_the_picture_at_one_and_a_half_seconds() {
        let mut g = Guard::default();
        g.opened(0, 0, 0, false);
        // sixty steps of healthy playback (12 s)
        for step in 1..=60 {
            assert_eq!(g.step(&playing(step)), Out::Nothing);
        }
        // the decoder gives up: libVLC says so, and no picture comes any more while the sound goes on
        let mut s = playing(60);
        let mut out = Out::Nothing;
        let mut at = 0;
        for step in 61..=90 {
            s.now = step * 200;
            s.time = step * 200;
            s.died = 1;
            // the pictures stop at the moment the decoder died
            s.decoded = 5 * 60;
            out = g.step(&s);
            if out != Out::Nothing {
                at = s.now;
                break;
            }
        }
        assert_eq!(out, Out::Stopped(false));
        // 1500 ms after the last picture: 300 ms of slack for the 200 ms readings
        assert!((at - 13_500).abs() <= 300, "stopped at {at} ms, 1500 ms after the last picture at 12000");
    }

    #[test]
    fn a_video_that_had_been_giving_pictures_stops_at_eight_seconds() {
        let mut g = Guard::default();
        g.opened(0, 0, 0, false);
        for step in 1..=60 {
            assert_eq!(g.step(&playing(step)), Out::Nothing);
        }
        // no word from the decoder, but no picture either (n > 200, and it never stopped before)
        let mut s = playing(60);
        let mut out = Out::Nothing;
        let mut at = 0;
        for step in 61..=110 {
            s.now = step * 200;
            s.time = step * 200;
            s.decoded = 5 * 60;
            out = g.step(&s);
            if out != Out::Nothing {
                at = s.now;
                break;
            }
        }
        assert_eq!(out, Out::Stopped(false));
        assert!((at - 20_000).abs() <= 400, "stopped at {at} ms, the last picture was at 12000");
    }

    #[test]
    fn a_dead_graphics_card_decoder_is_announced_once() {
        let mut g = Guard::default();
        g.opened(0, 0, 0, true);
        for step in 1..=20 {
            let mut s = playing(step);
            s.hw_used = 1; // the card decoded it
            assert_eq!(g.step(&s), Out::Nothing);
        }
        let mut s = playing(21);
        s.hw_used = 1;
        s.died = 1;
        s.decoded = 5 * 20;
        assert_eq!(g.step(&s), Out::Stopped(true), "the card's decoder gave up");
        // the same death is not announced again
        let mut again = 0;
        for step in 22..=40 {
            s.now = step * 200;
            s.time = step * 200;
            again += match g.step(&s) {
                Out::Stopped(true) => 1,
                _ => 0,
            };
        }
        assert_eq!(again, 0, "announced more than once");
    }

    #[test]
    fn a_card_that_does_not_decode_gives_the_threads_back() {
        let mut g = Guard::default();
        g.opened(0, 0, 0, true);
        let mut s = playing(10);
        s.hw_used = 0; // no "for hardware decoding" line: the processor decoded it
        s.decoded = 30;
        assert_eq!(g.step(&s), Out::ReopenThreads);
    }
}
