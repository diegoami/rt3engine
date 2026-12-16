//! Input events and the click recogniser (design section 4, *Input
//! events*).
//!
//! Hosts map mouse, keyboard and touch onto [`InputEvent`], with pointer
//! positions already turned into world points and timestamps from their own
//! clock. The recogniser is pure: the same events give the same gestures.

use crate::WorldPoint;

/// Declared: a press and release this close, in logical pixels, is a click.
pub const CLICK_SLOP_PX: f64 = 8.0;
/// Declared: a second click this soon after the first, in milliseconds, and
/// within [`CLICK_SLOP_PX`] of it, completes a double click.
pub const DOUBLE_CLICK_MS: u64 = 400;

/// A pointer button.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Button {
    Primary,
    Middle,
    Secondary,
}

/// A key the core acts on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    Enter,
    Escape,
    Other(u32),
}

/// Modifier keys held with a key.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Mods {
    pub ctrl: bool,
    pub shift: bool,
    pub alt: bool,
}

/// One input event for every host.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum InputEvent {
    PointerDown {
        id: u32,
        world: WorldPoint,
        button: Button,
        t_ms: u64,
    },
    PointerMove {
        id: u32,
        world: WorldPoint,
        t_ms: u64,
    },
    PointerUp {
        id: u32,
        world: WorldPoint,
        t_ms: u64,
    },
    Cancel,
    Key {
        key: Key,
        mods: Mods,
    },
    Zoom {
        steps: i32,
        anchor_world: WorldPoint,
    },
    Pan {
        dx_world: f64,
        dz_world: f64,
    },
    /// The camera turned by whole yaw and pitch steps (milestone 10).
    Turn {
        yaw: i32,
        pitch: i32,
    },
}

/// What the recogniser makes of the input.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Gesture {
    /// A click at the press point; `count` is 1, or 2 for the second click
    /// of a double click.
    Click { world: WorldPoint, count: u8 },
    /// `Enter` or the Commit button.
    Commit,
    /// `Esc`, a right click or the host's `Cancel`.
    Cancel,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Press {
    id: u32,
    world: WorldPoint,
    button: Button,
    dragged: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct LastClick {
    world: WorldPoint,
    t_ms: u64,
    count: u8,
}

/// Turns pointer events into clicks. One pointer at a time: a second
/// pointer's events are ignored while the first is down. A press whose
/// pointer moves more than [`CLICK_SLOP_PX`] from the press point at any
/// time before release is a drag, not a click, even if it is released back
/// at the press point.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ClickRecogniser {
    press: Option<Press>,
    last: Option<LastClick>,
}

impl ClickRecogniser {
    /// Feeds one event. `world_per_px` converts the pixel thresholds at the
    /// current zoom.
    pub fn feed(&mut self, event: &InputEvent, world_per_px: f64) -> Option<Gesture> {
        let slop = CLICK_SLOP_PX * world_per_px;
        match *event {
            InputEvent::PointerDown {
                id, world, button, ..
            } => {
                if self.press.is_none() {
                    self.press = Some(Press {
                        id,
                        world,
                        button,
                        dragged: false,
                    });
                }
                None
            }
            InputEvent::PointerMove { id, world, .. } => {
                if let Some(press) = self.press.as_mut().filter(|press| press.id == id) {
                    if distance(press.world, world) > slop {
                        press.dragged = true;
                    }
                }
                None
            }
            InputEvent::PointerUp { id, world, t_ms } => {
                let press = self.press.filter(|press| press.id == id)?;
                self.press = None;
                if press.dragged || distance(press.world, world) > slop {
                    return None;
                }
                match press.button {
                    Button::Secondary => {
                        self.last = None;
                        Some(Gesture::Cancel)
                    }
                    Button::Middle => None,
                    Button::Primary => {
                        let count = match self.last {
                            Some(last)
                                if last.count == 1
                                    && t_ms.saturating_sub(last.t_ms) <= DOUBLE_CLICK_MS
                                    && distance(last.world, press.world) <= slop =>
                            {
                                2
                            }
                            _ => 1,
                        };
                        self.last = Some(LastClick {
                            world: press.world,
                            t_ms,
                            count,
                        });
                        Some(Gesture::Click {
                            world: press.world,
                            count,
                        })
                    }
                }
            }
            // Cancelling forgets the press in flight and the last click, so
            // only a fresh click starts anything after it.
            InputEvent::Cancel
            | InputEvent::Key {
                key: Key::Escape, ..
            } => {
                self.press = None;
                self.last = None;
                Some(Gesture::Cancel)
            }
            InputEvent::Key {
                key: Key::Enter, ..
            } => Some(Gesture::Commit),
            InputEvent::Zoom { .. } | InputEvent::Pan { .. } | InputEvent::Turn { .. } => {
                self.view_changed();
                None
            }
            InputEvent::Key { .. } => None,
        }
    }

    /// The view panned or zoomed: world points no longer map to the same
    /// pixels, so the pixel thresholds cannot be checked across the change.
    /// The last click is forgotten and a press in flight becomes a drag.
    pub fn view_changed(&mut self) {
        self.last = None;
        if let Some(press) = self.press.as_mut() {
            press.dragged = true;
        }
    }
}

pub(crate) fn distance(a: WorldPoint, b: WorldPoint) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

#[cfg(test)]
mod tests {
    use super::*;

    const PX: f64 = 1.0;

    fn click(r: &mut ClickRecogniser, at: WorldPoint, t: u64) -> Option<Gesture> {
        r.feed(
            &InputEvent::PointerDown {
                id: 1,
                world: at,
                button: Button::Primary,
                t_ms: t,
            },
            PX,
        );
        r.feed(
            &InputEvent::PointerUp {
                id: 1,
                world: at,
                t_ms: t + 50,
            },
            PX,
        )
    }

    #[test]
    fn a_second_click_in_time_and_place_is_a_double_click() {
        let mut r = ClickRecogniser::default();
        let at = [10.0, 10.0];
        assert_eq!(
            click(&mut r, at, 0),
            Some(Gesture::Click {
                world: at,
                count: 1
            })
        );
        assert_eq!(
            click(&mut r, [15.0, 10.0], 300),
            Some(Gesture::Click {
                world: [15.0, 10.0],
                count: 2
            })
        );
        // A third click starts a new pair.
        assert_eq!(
            click(&mut r, at, 500),
            Some(Gesture::Click {
                world: at,
                count: 1
            })
        );
    }

    #[test]
    fn late_or_distant_second_clicks_are_single_clicks() {
        let mut r = ClickRecogniser::default();
        click(&mut r, [0.0, 0.0], 0);
        // Release-to-release 401 ms.
        assert_eq!(
            click(&mut r, [0.0, 0.0], 401),
            Some(Gesture::Click {
                world: [0.0, 0.0],
                count: 1
            })
        );
        // 9 px away.
        assert_eq!(
            click(&mut r, [9.0, 0.0], 600),
            Some(Gesture::Click {
                world: [9.0, 0.0],
                count: 1
            })
        );
    }

    #[test]
    fn a_drag_is_not_a_click_and_thresholds_scale_with_zoom() {
        let mut r = ClickRecogniser::default();
        let down = InputEvent::PointerDown {
            id: 1,
            world: [0.0, 0.0],
            button: Button::Primary,
            t_ms: 0,
        };
        r.feed(&down, PX);
        r.feed(
            &InputEvent::PointerMove {
                id: 1,
                world: [20.0, 0.0],
                t_ms: 10,
            },
            PX,
        );
        let up = InputEvent::PointerUp {
            id: 1,
            world: [0.0, 0.0],
            t_ms: 20,
        };
        assert_eq!(r.feed(&up, PX), None);

        // 20 world units is within 8 px when a pixel is 2.875 world units.
        let mut r = ClickRecogniser::default();
        r.feed(&down, 2.875);
        let up = InputEvent::PointerUp {
            id: 1,
            world: [20.0, 0.0],
            t_ms: 20,
        };
        assert!(matches!(
            r.feed(&up, 2.875),
            Some(Gesture::Click { count: 1, .. })
        ));
    }

    /// Z2: a pixel is 2.875 world units, so the 8 px slop is 23 units.
    const Z2: f64 = 2.875;

    fn click_at_zoom(r: &mut ClickRecogniser, at: WorldPoint, t: u64) -> Option<Gesture> {
        r.feed(
            &InputEvent::PointerDown {
                id: 1,
                world: at,
                button: Button::Primary,
                t_ms: t,
            },
            Z2,
        );
        r.feed(
            &InputEvent::PointerUp {
                id: 1,
                world: at,
                t_ms: t + 50,
            },
            Z2,
        )
    }

    /// #159: the release distance is checked on its own, for a press with no
    /// `PointerMove` in between (a host may send none). At Z2 a release 23
    /// units (8 px) from the press is a click; 24 units is not.
    #[test]
    fn a_release_beyond_the_slop_is_not_a_click_even_without_a_move() {
        let release_at = |x: f64| {
            let mut r = ClickRecogniser::default();
            r.feed(
                &InputEvent::PointerDown {
                    id: 1,
                    world: [0.0, 0.0],
                    button: Button::Primary,
                    t_ms: 0,
                },
                Z2,
            );
            r.feed(
                &InputEvent::PointerUp {
                    id: 1,
                    world: [x, 0.0],
                    t_ms: 10,
                },
                Z2,
            )
        };
        assert_eq!(
            release_at(23.0),
            Some(Gesture::Click {
                world: [0.0, 0.0],
                count: 1
            })
        );
        assert_eq!(release_at(24.0), None);
    }

    /// #159: the double-click distance is 8 px, not 8 world units. At Z2 a
    /// second click 23 units away, 400 ms after the first release, is
    /// `Click{2}`; 24 units away or 401 ms after is `Click{1}`.
    #[test]
    fn the_double_click_bounds_are_eight_pixels_and_400_ms_at_z2() {
        let second = |dx: f64, t: u64| {
            let mut r = ClickRecogniser::default();
            click_at_zoom(&mut r, [0.0, 0.0], 0); // released at 50
            click_at_zoom(&mut r, [dx, 0.0], t)
        };
        let count = |gesture: Option<Gesture>| match gesture {
            Some(Gesture::Click { count, .. }) => count,
            other => panic!("{other:?}"),
        };
        // The second release is `t + 50`: 400 ms after the first at t = 400.
        assert_eq!(count(second(23.0, 400)), 2, "23 units, 400 ms");
        assert_eq!(count(second(24.0, 400)), 1, "24 units");
        assert_eq!(count(second(23.0, 401)), 1, "401 ms");
        assert_eq!(count(second(0.0, 400)), 2, "same place, 400 ms");
    }

    #[test]
    fn right_click_escape_and_cancel_cancel_and_enter_commits() {
        let mut r = ClickRecogniser::default();
        r.feed(
            &InputEvent::PointerDown {
                id: 1,
                world: [0.0, 0.0],
                button: Button::Secondary,
                t_ms: 0,
            },
            PX,
        );
        let up = InputEvent::PointerUp {
            id: 1,
            world: [0.0, 0.0],
            t_ms: 10,
        };
        assert_eq!(r.feed(&up, PX), Some(Gesture::Cancel));
        let key = |key| InputEvent::Key {
            key,
            mods: Mods::default(),
        };
        assert_eq!(r.feed(&key(Key::Escape), PX), Some(Gesture::Cancel));
        assert_eq!(r.feed(&key(Key::Enter), PX), Some(Gesture::Commit));
        assert_eq!(r.feed(&InputEvent::Cancel, PX), Some(Gesture::Cancel));
        assert_eq!(r.feed(&key(Key::Other(7)), PX), None);
    }

    #[test]
    fn a_second_pointer_is_ignored_while_the_first_is_down() {
        let mut r = ClickRecogniser::default();
        let down = |id| InputEvent::PointerDown {
            id,
            world: [0.0, 0.0],
            button: Button::Primary,
            t_ms: 0,
        };
        let up = |id| InputEvent::PointerUp {
            id,
            world: [0.0, 0.0],
            t_ms: 10,
        };
        r.feed(&down(1), PX);
        r.feed(&down(2), PX);
        assert_eq!(r.feed(&up(2), PX), None);
        assert!(matches!(
            r.feed(&up(1), PX),
            Some(Gesture::Click { count: 1, .. })
        ));
    }
}
