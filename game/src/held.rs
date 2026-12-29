//! The window's input between the game's ticks: what is held, what was
//! pressed and let go again before a tick could see it, and the mouse's
//! motion - by the cursor's place, or in the game's mouse-look by the
//! mouse itself, as the DOS driver's motion knew no screen edge.

use daggerfall::engine::Input;
use std::time::{Duration, Instant};

/// A press let go again before the game looked still counts for so long:
/// a tap, not one made while a place was loading.
const TAP: Duration = Duration::from_millis(150);
/// The game's screen.
const SCREEN: (i32, i32) = (320, 200);

/// What a press can be of.
#[derive(Clone, Copy, PartialEq)]
pub enum Press {
    Key(u8),
    Left,
    Right,
}

#[derive(Default)]
pub struct Held {
    input: Input,
    /// The presses no tick has seen, and when they came.
    taps: Vec<(Press, Instant)>,
    /// The cursor's last window position (a small move's rest kept).
    last: Option<(f64, f64)>,
    /// The mouse's own motion not yet a whole pixel of the game's.
    rest: (f64, f64),
}

impl Held {
    pub fn press(&mut self, p: Press, down: bool, now: Instant) {
        match p {
            Press::Key(c) => {
                self.input.keys.retain(|&x| x != c);
                if down {
                    self.input.keys.push(c);
                }
            }
            Press::Left => self.input.left = down,
            Press::Right => self.input.right = down,
        }
        if down {
            self.taps.retain(|t| t.0 != p);
            self.taps.push((p, now));
        }
    }

    /// The cursor at window position `pos`, over the picture whose left
    /// top is `at` and whose pixels are `scale` of the game's.
    pub fn cursor(&mut self, pos: (f64, f64), at: (f64, f64), scale: (f64, f64)) {
        let x = ((pos.0 - at.0) * scale.0).floor() as i32;
        let y = ((pos.1 - at.1) * scale.1).floor() as i32;
        self.input.at = Some((x.clamp(0, SCREEN.0 - 1), y.clamp(0, SCREEN.1 - 1)));
        // whole pixels, taken each tick: the rest of a small move is kept
        let (lx, ly) = self.last.unwrap_or(pos);
        let (dx, dy) = (((pos.0 - lx) * scale.0).trunc(), ((pos.1 - ly) * scale.1).trunc());
        self.input.dx += dx as i32;
        self.input.dy += dy as i32;
        self.last = Some((lx + dx / scale.0, ly + dy / scale.1));
    }

    /// The mouse moved by `by` window pixels while the cursor is held in
    /// its place (mouse-look): the game's cursor goes along to the
    /// screen's edge, the motion goes on.
    pub fn motion(&mut self, by: (f64, f64), scale: (f64, f64)) {
        let (x, y) = (self.rest.0 + by.0 * scale.0, self.rest.1 + by.1 * scale.1);
        let (dx, dy) = (x.trunc(), y.trunc());
        self.rest = (x - dx, y - dy);
        self.input.dx += dx as i32;
        self.input.dy += dy as i32;
        let (cx, cy) = self.input.at.unwrap_or((SCREEN.0 / 2, SCREEN.1 / 2));
        self.input.at = Some(((cx + dx as i32).clamp(0, SCREEN.0 - 1), (cy + dy as i32).clamp(0, SCREEN.1 - 1)));
    }

    /// The cursor left the window, or is let go or held: where it shows up
    /// next is no motion.
    pub fn lost_cursor(&mut self) {
        self.last = None;
        self.rest = (0.0, 0.0);
    }

    /// Another window has the keyboard: it gets the releases of what is
    /// held, so all is let go now.
    pub fn let_go(&mut self) {
        self.input = Input { at: self.input.at, ..Input::default() };
        self.taps.clear();
        self.lost_cursor();
    }

    /// A tick's input: all held, and the taps since the last.
    pub fn take(&mut self, now: Instant) -> Input {
        let mut inp = self.input.clone();
        for (p, at) in self.taps.drain(..) {
            if now.saturating_duration_since(at) > TAP {
                continue;
            }
            match p {
                Press::Key(c) if !inp.keys.contains(&c) => inp.keys.push(c),
                Press::Key(_) => {}
                Press::Left => inp.left = true,
                Press::Right => inp.right = true,
            }
        }
        (self.input.dx, self.input.dy) = (0, 0);
        inp
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tap_between_ticks_is_seen_once() {
        let (mut h, t) = (Held::default(), Instant::now());
        for p in [Press::Key(0x3F), Press::Left, Press::Right] {
            h.press(p, true, t);
            h.press(p, false, t);
        }
        let i = h.take(t);
        assert!(i.keys == [0x3F] && i.left && i.right);
        let i = h.take(t);
        assert!(i.keys.is_empty() && !i.left && !i.right);
        // one from before a long load is not
        h.press(Press::Left, true, t);
        h.press(Press::Left, false, t);
        assert!(!h.take(t + Duration::from_secs(1)).left);
        // and one still held is, however long ago
        h.press(Press::Key(0x48), true, t);
        for _ in 0..3 {
            assert_eq!(h.take(t + Duration::from_secs(1)).keys, [0x48]);
        }
    }

    #[test]
    fn nothing_stays_held_without_the_keyboard() {
        let (mut h, t) = (Held::default(), Instant::now());
        h.cursor((10.0, 10.0), (0.0, 0.0), (0.5, 0.5));
        h.press(Press::Key(0x38), true, t);
        h.press(Press::Right, true, t);
        h.let_go();
        let i = h.take(t);
        assert!(i.keys.is_empty() && !i.right && i.at == Some((5, 5)));
        // the cursor back elsewhere: no motion
        h.cursor((600.0, 300.0), (0.0, 0.0), (0.5, 0.5));
        let i = h.take(t);
        assert!((i.dx, i.dy) == (0, 0) && i.at == Some((300, 150)));
    }

    #[test]
    fn mouse_look_goes_past_the_edge() {
        let (mut h, t) = (Held::default(), Instant::now());
        h.cursor((960.0, 540.0), (0.0, 0.0), (1.0 / 6.0, 1.0 / 5.4));
        let mut dx = 0;
        for _ in 0..1000 {
            h.motion((7.0, 0.0), (1.0 / 6.0, 1.0 / 5.4));
            dx += h.take(t).dx;
        }
        assert!((1166..=1167).contains(&dx), "{dx}");
        assert_eq!(h.take(t).at, Some((319, 100)));
    }
}
