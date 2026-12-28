//! The view moves while the pointer rests at the window's edge, as the original's does when it
//! fills the screen (`RT3.lng` 1899). An option of the menu lets it be.

use crate::chrome::Chrome;
use crate::host::SessionHost;
use crate::PointerState;

/// Declared: how near the edge counts, in pixels of the frame.
const RIM: f32 = 3.0;
/// Declared: how far inside the window a button still takes the edge beside it.
const BESIDE: f32 = 16.0;
/// Declared: how long the pointer rests there first, so that one that leaves the window, or
/// goes to a button at its edge, moves nothing.
const RESTS_MS: u64 = 200;
/// Declared: the part of the window's width that goes by in a second.
const WIDTHS_A_SECOND: f64 = 0.5;
/// A picture that took longer than this moves the view no further.
const LONGEST_MS: u64 = 100;

/// Since when the pointer rests at the edge, and when that was looked at last.
#[derive(Debug, Clone, Copy, Default)]
pub struct Edge(Option<(u64, u64)>);

/// To which side of a window the pointer lies at its edge: right and down are more than 0.
fn side((x, y): (f32, f32), (width, height): (u32, u32)) -> [f64; 2] {
    let one = |at: f32, size: u32| {
        if at < RIM {
            -1.0
        } else if at >= size as f32 - RIM {
            1.0
        } else {
            0.0
        }
    };
    [one(x, width), one(y, height)]
}

impl Edge {
    /// Looks at the pointer once a poll, before the host is polled: what it says of the view is
    /// done then. `active` is whether the window is in front.
    pub fn look(
        &mut self,
        chrome: &Chrome,
        host: &mut SessionHost,
        (pointer, now): (&PointerState, u64),
        active: bool,
    ) {
        let size = chrome.size();
        let held = pointer.primary || pointer.middle || pointer.secondary;
        let free = active && !held && chrome.options().edge && chrome.open().is_empty();
        let to = pointer.position.filter(|_| free).filter(|(x, y)| {
            // Someone who means a button there, or one just inside of it, does not mean the view.
            let within = |at: f32, size: u32| at.clamp(BESIDE, size as f32 - BESIDE);
            let near = (within(*x, size.0), within(*y, size.1));
            [(*x, *y), near].iter().all(|(x, y)| {
                let on = chrome.control_at(f64::from(*x), f64::from(*y));
                on.is_none()
            })
        });
        let to = to.map(|at| side(at, size)).filter(|to| *to != [0.0; 2]);
        let Some([right, down]) = to else {
            self.0 = None;
            return;
        };
        let (since, last) = self.0.unwrap_or((now, now));
        self.0 = Some((since, now));
        if now < since + RESTS_MS {
            return;
        }
        let gone = now.saturating_sub(last).min(LONGEST_MS) as f64 / 1_000.0;
        let step = f64::from(size.0) * WIDTHS_A_SECOND * gone;
        // The content goes the other way.
        host.slide(-right * step, -down * step);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_corner_is_two_sides_and_the_middle_none() {
        let size = (800, 600);
        assert_eq!(side((400.0, 300.0), size), [0.0, 0.0]);
        assert_eq!(side((0.0, 599.0), size), [-1.0, 1.0]);
        assert_eq!(side((798.0, 300.0), size), [1.0, 0.0]);
        assert_eq!(side((4.0, 1.0), size), [0.0, -1.0]);
    }
}
