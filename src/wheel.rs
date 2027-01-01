//! The wheel of the mouse as whole steps, whatever the system sends for them. (From ExoImageViewer, src/app.rs: what was measured there counts here, too.)
use std::time::{Duration, Instant};

/// Smaller values come from a touchpad.
const LEAST: f32 = 10.0;
/// After a pause like this a new turn begins.
const PAUSE: Duration = Duration::from_millis(300);

/// How much one notch is here. Slint gives 60 on Windows and macOS. Qt gives 120 on Wayland, and a wheel with a fine resolution sends that in pieces (eight times
/// 15: joe's laptop, 2026-12-31). On X11 a whole notch is 15 (libinput), with an older driver 120.
fn notch(delta: f32) -> f32 {
    if !cfg!(target_os = "linux") {
        60.0
    } else if (LEAST..60.0).contains(&delta.abs()) && std::env::var_os("WAYLAND_DISPLAY").is_none() {
        15.0
    } else {
        120.0
    }
}

#[derive(Default)]
pub struct Wheel {
    sum: f32,
    /// Those of this turn that were given already.
    done: i32,
    last: Option<Instant>,
}

impl Wheel {
    /// The steps that this event brings; positive: away from the user.
    pub fn turned(&mut self, delta: f32) -> i32 {
        self.add(delta, notch(delta), Instant::now())
    }

    /// A turn gives its first step at once, the next ones as the notches come together, however many pieces they are sent in. The small values of a touchpad have to
    /// make half a notch first. A pause or a change of direction starts a new turn.
    fn add(&mut self, delta: f32, notch: f32, now: Instant) -> i32 {
        let pause = self.last.is_none_or(|last| now.duration_since(last) > PAUSE);
        if pause || self.sum * delta < 0.0 {
            (self.sum, self.done) = (0.0, 0);
        }
        self.last = Some(now);
        self.sum += delta;
        let mut steps = (self.sum / notch).round() as i32;
        if steps == 0 && delta.abs() >= LEAST {
            steps = delta.signum() as i32;
        }
        // (Never back within a turn: the first step may have come before its notch was full.)
        let new = if delta < 0.0 { (steps - self.done).min(0) } else { (steps - self.done).max(0) };
        self.done += new;
        new
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_notch_is_one_step() {
        let begin = Instant::now();
        let mut at = 0;
        let mut turn = |wheel: &mut Wheel, delta: f32, pieces: usize, wait: u64| -> i32 {
            at += wait;
            (0..pieces)
                .map(|_| {
                    at += 5;
                    wheel.add(delta, 120.0, begin + Duration::from_millis(at))
                })
                .sum()
        };
        let mut wheel = Wheel::default();
        // Wayland with a fine wheel: eight pieces; the next notch of the same turn; back again.
        assert_eq!(turn(&mut wheel, 15.0, 8, 0), 1);
        assert_eq!(turn(&mut wheel, 15.0, 16, 50), 2);
        assert_eq!(turn(&mut wheel, -15.0, 8, 50), -1);
        // A whole notch at once.
        assert_eq!(turn(&mut wheel, 120.0, 1, 1000), 1);
        // A touchpad: a little is nothing.
        assert_eq!(turn(&mut wheel, 2.0, 20, 1000), 0);
        assert_eq!(turn(&mut wheel, 2.0, 20, 0), 1);
    }
}
