// player/PixelCat.qml: the pixel cat of the idle player (v2.x catSVG). Its pixels are grouped (body, eyes, mouth,
// tail) so a click can animate them (#48): it blinks, wags, jumps, spins, says meow or sends hearts. The rows, the
// colours and the grouping are the reference's own; the tricks keep its pivots, angles and timings.
use egui::{pos2, vec2, Color32, Rect, Sense, Ui};

/// The cat's pixels, row by row, as the reference writes them (18 wide, 17 tall).
const ROWS: [&str; 17] = [
    "..K..........K....",
    "..KW........WK....",
    "..KWW......WWK....",
    "..KWWWWWWWWWWK....",
    "..KWWWWWWWWWWK....",
    "KKWKKWWWWWWKKWKK..",
    "..WWWWWWWWWWWWW...",
    "KKWPPWKWWKWPPWKK..",
    "..WWWWWKKKWWWWW...",
    "....WWWWWWWWW.....",
    "....WWWWWWWWW.....",
    "....WWWWWWWWW..W..",
    "....WGWWWWWWW...W.",
    "....WGWWWWWWWW..W.",
    "....WGWWWGWWWW.WW.",
    "....WGWWWGWWWWWW..",
    "....W.W.W.W.WW....",
];

#[derive(PartialEq, Eq, Clone, Copy)]
enum Part {
    Body,
    Eyes,
    Mouth,
    Tail,
}

/// PixelCat.qml `part(x, y)`: the eyes, the mouth, the tail, and everything else the body
fn part(x: usize, y: usize) -> Part {
    if y == 7 && (x == 6 || x == 9) {
        Part::Eyes
    } else if y == 8 && (7..=9).contains(&x) {
        Part::Mouth
    } else if (x >= 15 && y >= 11) || (y == 15 && x == 14) {
        Part::Tail
    } else {
        Part::Body
    }
}

/// The reference's palette: W white, K black, P pink, G grey
fn ink(c: char) -> Option<Color32> {
    Some(match c {
        'W' => Color32::from_rgb(0xec, 0xec, 0xec),
        'K' => Color32::from_rgb(0x11, 0x11, 0x11),
        'P' => Color32::from_rgb(0xf6, 0xb8, 0xc4),
        'G' => Color32::from_rgb(0xa8, 0xa8, 0xa8),
        _ => return None,
    })
}

fn out_quad(u: f32) -> f32 {
    1.0 - (1.0 - u) * (1.0 - u)
}
fn in_quad(u: f32) -> f32 {
    u * u
}
fn in_out_quad(u: f32) -> f32 {
    if u < 0.5 {
        2.0 * u * u
    } else {
        1.0 - (-2.0 * u + 2.0).powi(2) / 2.0
    }
}
fn in_out_sine(u: f32) -> f32 {
    0.5 - 0.5 * (std::f32::consts::PI * u).cos()
}
fn in_quart(u: f32) -> f32 {
    u * u * u * u
}

/// A piecewise timeline: (end of the step in seconds, from, to, easing)
type Step = (f32, f32, f32, fn(f32) -> f32);

/// The value of a step list at `t` seconds; the last step's `to` holds afterwards
fn at(steps: &[Step], t: f32) -> f32 {
    let mut start = 0.0;
    let mut from = steps.first().map(|s| s.1).unwrap_or(0.0);
    for &(end, f, to, ease) in steps {
        if t < end {
            let u = if end > start { ((t - start) / (end - start)).clamp(0.0, 1.0) } else { 1.0 };
            return f + (to - f) * ease(u);
        }
        start = end;
        from = to;
        let _ = f;
    }
    from
}

/// Where the cat is drawn, one per reference call site: each has its own size and its own place inside `rect`.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Spot {
    /// PlayerView.qml:228-235 - the now-playing panel, `min(32 % of the width, 260)`, 6 % of its height above the middle
    PlayerPanel,
    /// MiniPlayer.qml:27 - the mini player's picture area, 26 % of its width, centred
    MiniCanvas,
    /// SeekBar.qml:169 - inside the preview box, 42 % of the box's height wide, sitting on the floor at 68 % of it
    PreviewBox,
}

/// The cat's rect for a spot, as the reference computes it from the parent's size.
fn cat_rect(spot: Spot, rect: Rect) -> Rect {
    match spot {
        Spot::PlayerPanel => {
            let w = (rect.width() * 0.32).min(260.0);
            let h = w * 17.0 / 18.0;
            Rect::from_center_size(pos2(rect.center().x, rect.center().y - h * 0.06), vec2(w, h))
        }
        Spot::MiniCanvas => {
            let w = rect.width() * 0.26;
            let h = w * 17.0 / 18.0;
            Rect::from_center_size(rect.center(), vec2(w, h))
        }
        Spot::PreviewBox => {
            let w = rect.height() * 0.42 * 18.0 / 17.0;
            let h = w * 17.0 / 18.0;
            let bottom = rect.top() + rect.height() * 0.68;
            Rect::from_min_size(pos2(rect.center().x - w / 2.0, bottom - h), vec2(w, h))
        }
    }
}

pub struct PixelCat {
    /// the trick that runs: "" when the cat rests
    trick: &'static str,
    /// the meow trick asked for its sound
    meow: bool,
    /// when it started (seconds on the ui clock)
    t0: f64,
    last: &'static str,
    /// the hearts that fly: (x in the cat's width, when each one started)
    hearts: Vec<(f32, f64)>,
    seed: u64,
}

impl Default for PixelCat {
    fn default() -> Self {
        Self { trick: "", meow: false, t0: 0.0, last: "", hearts: Vec::new(), seed: 0x2545F4914F6CDD1D }
    }
}

impl PixelCat {
    fn random(&mut self, n: usize) -> usize {
        // xorshift: the same small generator the rest of the port uses, no dependency
        self.seed ^= self.seed << 13;
        self.seed ^= self.seed >> 7;
        self.seed ^= self.seed << 17;
        (self.seed % n as u64) as usize
    }

    /// PixelCat.qml:42: the meow sounds only in the meow trick, and only when the film is not silent
    /// (`if (!cat.muted && cat.volume > 0) meowSound.play()`)
    pub fn meow_sounds(trick: &str, muted: bool, volume: f32) -> bool {
        trick == "meow" && !muted && volume > 0.0
    }

    /// the meow the last trick asked for, once: the caller plays it (the sound is libVLC's, not the drawing's)
    pub fn take_meow(&mut self) -> bool {
        std::mem::take(&mut self.meow)
    }

    /// PixelCat.qml play(): a trick that is not the one before it, then 1.4 s of it
    fn play(&mut self, now: f64) {
        if !self.trick.is_empty() {
            return;
        }
        let names: [&'static str; 6] = ["meow", "blink", "wag", "jump", "spin", "hearts"];
        let rest: Vec<&'static str> = names.iter().copied().filter(|n| *n != self.last).collect();
        let pick = rest[self.random(rest.len())];
        self.trick = pick;
        self.meow = pick == "meow";
        crate::log::line(&format!("cat: trick {pick}"));
        self.last = pick;
        self.t0 = now;
        if pick == "hearts" {
            self.hearts = (0..5).map(|i| (0.15 + self.random(1000) as f32 / 1000.0 * 0.7, now + i as f64 * 0.12)).collect();
        }
    }

    /// The cat in `rect`, sized and placed by `spot` (one per reference call site). Only the player view's cat takes
    /// a click; the mini player's and the preview box's are drawn at rest, as in the reference.
    pub fn show(&mut self, ui: &Ui, rect: Rect, spot: Spot, clickable: bool, now: f64) {
        let mut cat = cat_rect(spot, rect);
        let (w, h) = (cat.width(), cat.height());
        if clickable {
            // the cat's own MouseArea: a click anywhere on it is a trick, and the stage under it does not take that
            // click (PlayerView.qml:230 sits above the stage's area). egui gives an overlapping click to the widget
            // registered first, so the click is read from the input here, where the cat's rect decides.
            let resp = ui.interact(cat, egui::Id::new("pixelCat"), Sense::hover());
            let _ = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
            let clicked = ui.input(|i| i.pointer.primary_clicked());
            if clicked && ui.ctx().pointer_interact_pos().map_or(false, |p| cat.contains(p)) {
                self.play(now);
            }
        }
        let t = (now - self.t0) as f32;
        // the done timer: 1400 ms and the cat rests again
        if !self.trick.is_empty() && now - self.t0 > 1.4 {
            self.trick = "";
            self.hearts.clear();
        }
        let trick = self.trick;
        // the layers' own transforms
        let tail_angle = if trick == "wag" {
            at(&[(0.35, -14.0, 16.0, in_out_sine), (0.7, 16.0, -14.0, in_out_sine), (1.05, -14.0, 16.0, in_out_sine), (1.06, 16.0, 0.0, |_| 1.0)], t)
        } else {
            0.0
        };
        let eye_sy = if trick == "blink" {
            at(&[(0.09, 1.0, 0.0, |_| 1.0), (0.26, 0.0, 0.0, |_| 1.0), (0.35, 0.0, 1.0, |_| 1.0), (0.5, 1.0, 1.0, |_| 1.0), (0.59, 1.0, 0.0, |_| 1.0), (0.76, 0.0, 0.0, |_| 1.0), (0.85, 0.0, 1.0, |_| 1.0)], t)
        } else {
            1.0
        };
        let mouth_sy = if trick == "meow" {
            at(&[(0.11, 1.0, 3.4, |_| 1.0), (0.53, 3.4, 3.4, |_| 1.0), (0.69, 3.4, 1.0, |_| 1.0)], t)
        } else {
            1.0
        };
        // the body's: jump (squash, stretch, up 28%, land squashed), the blink's tilt, the spin
        let (mut sx, mut sy, mut dy) = (1.0, 1.0, 0.0);
        if trick == "jump" {
            sx = at(&[(0.0, 1.08, 1.08, |_| 1.0), (0.12, 1.08, 0.94, in_out_quad), (0.36, 0.94, 1.0, out_quad), (0.6, 1.0, 1.1, in_quad), (0.8, 1.1, 1.0, |_| 1.0)], t);
            sy = at(&[(0.0, 0.9, 0.9, |_| 1.0), (0.12, 0.9, 1.08, in_out_quad), (0.36, 1.08, 1.0, out_quad), (0.6, 1.0, 0.88, in_quad), (0.8, 0.88, 1.0, |_| 1.0)], t);
            dy = at(&[(0.36, 0.0, -0.28, out_quad), (0.6, -0.28, 0.0, in_quad)], t) * h;
        }
        let tilt = if trick == "blink" {
            at(&[(0.25, 0.0, -8.0, out_quad), (0.75, -8.0, -8.0, |_| 1.0), (1.0, -8.0, 0.0, in_out_quad)], t)
        } else {
            0.0
        };
        let spin = if trick == "spin" { at(&[(0.9, 0.0, 360.0, in_out_quad)], t) } else { 0.0 };
        let (cx, cy) = (cat.center().x, cat.center().y);
        let (bx, by) = (cat.center().x, cat.max.y);
        // local pixel → screen: the layer's own transform, then the jump, then the tilt, then the spin
        let place = |p: egui::Pos2| -> egui::Pos2 {
            let mut p = p;
            // the jump: about the bottom centre, then the rise
            p.x = bx + (p.x - bx) * sx;
            p.y = by + (p.y - by) * sy + dy;
            // the tilt: about the bottom centre
            if tilt != 0.0 {
                let a = tilt.to_radians();
                let (dx, dyy) = (p.x - bx, p.y - by);
                p.x = bx + dx * a.cos() - dyy * a.sin();
                p.y = by + dx * a.sin() + dyy * a.cos();
            }
            // the spin: about the middle
            if spin != 0.0 {
                let a = spin.to_radians();
                let (dx, dyy) = (p.x - cx, p.y - cy);
                p.x = cx + dx * a.cos() - dyy * a.sin();
                p.y = cy + dx * a.sin() + dyy * a.cos();
            }
            p
        };
        let painter = ui.painter().clone();
        let layer = |which: Part, own: &dyn Fn(egui::Pos2) -> egui::Pos2| {
            for (y, row) in ROWS.iter().enumerate() {
                for (x, c) in row.chars().enumerate() {
                    let Some(colour) = ink(c) else { continue };
                    let p = part(x, y);
                    // `fill = p === which ? C[c] : which === "body" && (p === "eyes" || p === "mouth") ? C.W : ""`
                    let colour = if p == which {
                        colour
                    } else if which == Part::Body && (p == Part::Eyes || p == Part::Mouth) {
                        ink('W').unwrap_or_default()
                    } else {
                        continue;
                    };
                    let px = cat.left() + x as f32 * w / 18.0;
                    let py = cat.top() + y as f32 * h / 17.0;
                    let pw = w / 18.0 * 1.02;
                    let ph = h / 17.0 * 1.02;
                    let a = own(pos2(px, py));
                    let b = own(pos2(px + pw, py));
                    let c = own(pos2(px, py + ph));
                    let d = own(pos2(px + pw, py + ph));
                    let (a, b, c, d) = (place(a), place(b), place(c), place(d));
                    // a square pixel stays a rect while nothing turns; a turn makes it a quad
                    if (a.y - b.y).abs() < 0.01 && (a.x - c.x).abs() < 0.01 {
                        painter.rect_filled(Rect::from_min_max(a, d), 0.0, colour);
                    } else {
                        painter.add(egui::Shape::convex_polygon(vec![a, b, d, c], colour, egui::Stroke::NONE));
                    }
                }
            }
        };
        // the body, then the tail (turning about its bottom left), the eyes and the mouth (scaling about their own line)
        layer(Part::Body, &|p| p);
        let tail_o = pos2(cat.left() + w * 14.0 / 18.0, cat.top() + h * 16.0 / 17.0);
        layer(Part::Tail, &|p| {
            if tail_angle == 0.0 {
                return p;
            }
            let a = tail_angle.to_radians();
            let (dx, dyy) = (p.x - tail_o.x, p.y - tail_o.y);
            pos2(tail_o.x + dx * a.cos() - dyy * a.sin(), tail_o.y + dx * a.sin() + dyy * a.cos())
        });
        let eye_o = cat.top() + h * 7.5 / 17.0;
        layer(Part::Eyes, &|p| pos2(p.x, eye_o + (p.y - eye_o) * eye_sy));
        let mouth_o = cat.top() + h * 8.0 / 17.0;
        layer(Part::Mouth, &|p| pos2(p.x, mouth_o + (p.y - mouth_o) * mouth_sy));
        cat = Rect::from_center_size(cat.center(), vec2(w, h));

        // the hearts (#48): five of them, each rising from 20% of the height to -30%, fading in and out
        for (i, &(hx, start)) in self.hearts.clone().iter().enumerate() {
            let age = now - start;
            if age < 0.0 {
                continue;
            }
            let u = (age as f32 / 1.2).clamp(0.0, 1.0);
            let y = cat.top() + h * 0.2 + (-0.3 - 0.2) * h * out_quad(u);
            let alpha = if age < 0.2 {
                age as f32 / 0.2
            } else {
                1.0 - ((age as f32 - 0.2) / 1.0).clamp(0.0, 1.0)
            };
            let px = (w / 9.0).clamp(14.0, 24.0);
            let colour = Color32::from_rgba_unmultiplied(0xf6, 0xb8, 0xc4, (alpha.clamp(0.0, 1.0) * 255.0) as u8);
            let g = painter.layout_no_wrap("♥".to_string(), crate::controls::t::font(px), colour);
            painter.galley(pos2(cat.left() + hx * w, y), g, colour);
            let _ = i;
        }

        // .cat-say: the "Meow!" bubble, up and to the right of the cat, gone 1.3 s after the trick began
        if trick == "meow" && t < 1.3 {
            let alpha = 1.0 - in_quart((t / 1.3).clamp(0.0, 1.0));
            let a8 = (alpha * 255.0) as u8;
            let px = (w / 12.0).clamp(12.0, 18.0);
            let say = crate::shape::shape(crate::i18n::tr("Meow!")).into_owned();
            let g = painter.layout_no_wrap(say, crate::controls::t::font(px), Color32::from_rgb(0x11, 0x11, 0x11));
            let size = g.size();
            let rect = Rect::from_min_size(pos2(cat.left() + w * 0.85, cat.top() - h * 0.1), vec2(size.x + 20.0, size.y + 8.0));
            painter.rect_filled(rect, 10.0, Color32::from_rgba_unmultiplied(255, 255, 255, a8));
            // the little triangle under it (Canvas 12 x 6)
            let (x0, y0) = (rect.left() + 10.0, rect.bottom() - 1.0);
            painter.add(egui::Shape::convex_polygon(
                vec![pos2(x0, y0), pos2(x0 + 12.0, y0), pos2(x0 + 6.0, y0 + 6.0)],
                Color32::from_rgba_unmultiplied(255, 255, 255, a8),
                egui::Stroke::NONE,
            ));
            painter.galley(pos2(rect.center().x - size.x / 2.0, rect.center().y - size.y / 2.0), g, Color32::from_rgb(0x11, 0x11, 0x11));
        }
    }
}

/// PixelCat.qml:12 `source: Qt.resolvedUrl("../../assets/meow.wav")`: the sound ships inside the program (as the
/// icons do) and is written out once, where libVLC can open it
pub fn meow_file() -> Option<std::path::PathBuf> {
    const WAV: &[u8] = include_bytes!("../../assets/meow.wav");
    let dir = crate::settings::data_dir();
    let path = dir.join("meow.wav");
    if std::fs::metadata(&path).map(|m| m.len() as usize == WAV.len()).unwrap_or(false) {
        return Some(path);
    }
    let _ = std::fs::create_dir_all(&dir);
    match std::fs::write(&path, WAV) {
        Ok(()) => Some(path),
        Err(e) => {
            crate::log::line(&format!("meow: {} could not be written: {e}", path.display()));
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sound_is_in_the_program_and_can_be_written_out() {
        let p = meow_file().expect("the wav is embedded");
        assert!(p.exists());
        assert_eq!(std::fs::metadata(&p).unwrap().len(), 54_728, "the reference's own meow.wav");
    }

    #[test]
    fn only_the_meow_trick_sounds() {
        for trick in ["blink", "wag", "jump", "spin", "hearts", ""] {
            assert!(!PixelCat::meow_sounds(trick, false, 1.0), "{trick} must be silent");
        }
        assert!(PixelCat::meow_sounds("meow", false, 1.0));
    }

    #[test]
    fn a_silent_film_never_meows() {
        assert!(!PixelCat::meow_sounds("meow", true, 1.0), "muted");
        assert!(!PixelCat::meow_sounds("meow", false, 0.0), "volume 0");
        assert!(PixelCat::meow_sounds("meow", false, 0.01), "any volume above 0");
    }

    #[test]
    fn a_clicked_cat_asks_for_the_meow_only_on_that_trick() {
        let mut cat = PixelCat::default();
        let (mut meows, mut meow_tricks) = (0, 0);
        // a click every two seconds, until every trick has come up many times
        for i in 0..400 {
            cat.play(i as f64 * 2.0);
            let is_meow = cat.trick == "meow";
            if is_meow {
                meow_tricks += 1;
            }
            if cat.take_meow() {
                assert!(is_meow, "a sound asked for by {}", cat.trick);
                meows += 1;
            }
            // the done timer (1400 ms), which show() runs: the cat rests, ready for the next click
            cat.trick = "";
        }
        assert_eq!(meows, meow_tricks, "one sound per meow trick and none for the others");
        assert!(meows > 0, "the meow never came up in 400 clicks");
    }
}
