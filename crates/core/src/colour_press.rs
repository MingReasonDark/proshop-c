//! A press on a colour that can be dragged out, the colour button or a palette's swatch, told
//! apart as the apps' colour button and swatches see their pointer: a tap, a hold, or a drag that
//! pulls the colour out (ColorDrop). The apps feed it the pointer and the time and do what it says.
//!
//! The colour button:
//! - **Dragged** [`DRAG_AFTER`] points from where it went down, the colour comes out at once, however
//!   slowly or with whatever pauses on the way: a pause never gives the drag up, and how far it
//!   has scrubbed to and fro doesn't count, only how far from where it went down it now is.
//! - **Held** still for [`COLOUR_HOLD_MS`] the press is armed (see [`ColourPress::armed`]): from
//!   then dragging only [`ARMED_DRAG_AFTER`] points pulls the colour out, and letting go without
//!   dragging that far is the hold (the previous colour). Still means having moved under [`STILL`]
//!   points since the wait began: each time the press has moved that far the wait starts again, so
//!   a slow drag that keeps moving is never armed by accident, and one that pauses is armed where
//!   it paused and drags out on its next move.
//! - Otherwise, let go, it is a **tap**.
//!
//! A swatch is armed after its own hold time the same way (let go then, it is a hold; dragged past
//! its slop from where it went down, before or after arming, it drags), and a tap when let go
//! before either.
//!
//! The hold is only told when the press is let go, never while it is still down: a press held and
//! then dragged out drags the colour that was showing when it went down, not the one a hold would
//! have brought in.
//!
//! A pen, a finger or a mouse press alike. Positions are points, times milliseconds on one clock.

use std::sync::{Arc, Mutex, MutexGuard};

use crate::history::COLOUR_HOLD_MS;

/// Moving less than this (points, all told) since a wait began, a press keeps still: each time it
/// has moved this far the wait starts again.
pub const STILL: f32 = 3.0;
/// Moved this far from where it went down (points), the colour button's colour comes out.
pub const DRAG_AFTER: f32 = 12.0;
/// Armed by being held still, moved this far from where it went down (points), the colour
/// button's colour comes out: the hold has already said the press means it.
pub const ARMED_DRAG_AFTER: f32 = 6.0;

/// What a press turned out to be, said once.
#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum PressTurn {
    /// Nothing yet, or nothing more.
    None,
    Tap,
    Hold,
    /// The colour began being dragged out.
    Drag,
}

/// A wait for the press to keep still: when it is due, and how far it has moved since it began.
#[derive(Clone, Copy, Debug)]
struct Wait {
    due: f64,
    moved: f32,
}

impl Wait {
    fn from(ms: f64) -> Wait {
        Wait { due: ms + f64::from(COLOUR_HOLD_MS), moved: 0.0 }
    }

    /// The press moved `step` at `ms`: moved far enough, the wait starts again.
    fn moved(&mut self, step: f32, ms: f64) {
        self.moved += step;
        if self.moved > STILL {
            *self = Wait::from(ms);
        }
    }
}

#[derive(Clone, Copy, Debug)]
enum Rules {
    Button {
        /// The hold's wait, until the press is armed.
        hold: Option<Wait>,
        /// Held still long enough: a short drag pulls the colour out, letting go is the hold.
        armed: bool,
    },
    Swatch {
        hold_due: Option<f64>,
        armed: bool,
        slop: f32,
    },
}

impl Rules {
    fn armed(&self) -> bool {
        match self {
            Rules::Button { armed, .. } | Rules::Swatch { armed, .. } => *armed,
        }
    }
}

#[derive(Debug)]
struct Press {
    rules: Rules,
    from: (f32, f32),
    last: (f32, f32),
    /// It turned out to be something, or was let go.
    told: bool,
}

/// One press, made as it goes down and told each move, the time passing, and the lift.
#[derive(uniffi::Object)]
pub struct ColourPress {
    press: Mutex<Press>,
}

#[uniffi::export]
impl ColourPress {
    /// The colour button pressed at (`x`, `y`) at `ms`.
    #[uniffi::constructor]
    pub fn button(x: f32, y: f32, ms: f64) -> Arc<ColourPress> {
        let rules = Rules::Button { hold: Some(Wait::from(ms)), armed: false };
        ColourPress::with(rules, x, y)
    }

    /// A swatch pressed at (`x`, `y`) at `ms`: held still `hold_ms` (if given) it is armed (let go
    /// then, a hold), moved further than `slop` (points) from here it drags.
    #[uniffi::constructor]
    pub fn swatch(x: f32, y: f32, ms: f64, hold_ms: Option<u32>, slop: f32) -> Arc<ColourPress> {
        let rules = Rules::Swatch { hold_due: hold_ms.map(|h| ms + f64::from(h)), armed: false, slop };
        ColourPress::with(rules, x, y)
    }

    /// The pointer moved to (`x`, `y`) at `ms` (a hold that came due before then arms it first, so
    /// a press held and then moved out in one go still drags).
    pub fn moved(&self, x: f32, y: f32, ms: f64) -> PressTurn {
        let mut p = self.lock();
        p.arm(ms);
        if p.told {
            return PressTurn::None;
        }
        let step = (x - p.last.0).hypot(y - p.last.1);
        p.last = (x, y);
        let away = (x - p.from.0).hypot(y - p.from.1);
        let turn = match &mut p.rules {
            Rules::Button { hold, armed } => {
                if away >= if *armed { ARMED_DRAG_AFTER } else { DRAG_AFTER } {
                    PressTurn::Drag
                } else {
                    // still short of dragging out: keeping still from here arms it, moving on
                    // starts that wait again; pausing never gives the drag up
                    if let Some(wait) = hold {
                        wait.moved(step, ms);
                    }
                    PressTurn::None
                }
            }
            Rules::Swatch { slop, .. } => {
                if away > *slop {
                    PressTurn::Drag
                } else {
                    PressTurn::None
                }
            }
        };
        p.tell(turn)
    }

    /// The time is `ms` and the pointer hasn't moved: a hold due by then arms the press (nothing
    /// is told until it is dragged out or let go).
    pub fn tick(&self, ms: f64) -> PressTurn {
        self.lock().arm(ms);
        PressTurn::None
    }

    /// Whether the press has been held still long enough to be armed: a short drag now pulls the
    /// colour out, and letting go without one is the hold. The apps show it while it lasts.
    pub fn armed(&self) -> bool {
        let p = self.lock();
        !p.told && p.rules.armed()
    }

    /// Let go at `ms`: the hold if it was armed (a hold that came due before then counts), else a
    /// tap, unless it already turned out to be a drag.
    pub fn lifted(&self, ms: f64) -> PressTurn {
        let mut p = self.lock();
        p.arm(ms);
        if p.told {
            return PressTurn::None;
        }
        let turn = if p.rules.armed() { PressTurn::Hold } else { PressTurn::Tap };
        p.tell(turn)
    }

    /// When (ms) the press, kept still, is armed; none once it is, or when nothing is waited for.
    pub fn due(&self) -> Option<f64> {
        let p = self.lock();
        if p.told || p.rules.armed() {
            return None;
        }
        match p.rules {
            Rules::Button { hold: Some(wait), .. } => Some(wait.due),
            Rules::Button { .. } => None,
            Rules::Swatch { hold_due, .. } => hold_due,
        }
    }
}

impl ColourPress {
    fn with(rules: Rules, x: f32, y: f32) -> Arc<ColourPress> {
        Arc::new(ColourPress { press: Mutex::new(Press { rules, from: (x, y), last: (x, y), told: false }) })
    }

    fn lock(&self) -> MutexGuard<'_, Press> {
        self.press.lock().unwrap_or_else(|e| e.into_inner())
    }
}

impl Press {
    /// Arms the press if its hold came due by `ms`.
    fn arm(&mut self, ms: f64) {
        if self.told {
            return;
        }
        match &mut self.rules {
            Rules::Button { hold, armed } => {
                if hold.is_some_and(|w| ms >= w.due) {
                    *hold = None;
                    *armed = true;
                }
            }
            Rules::Swatch { hold_due, armed, .. } => {
                if hold_due.is_some_and(|due| ms >= due) {
                    *armed = true;
                }
            }
        }
    }

    /// Says `turn` once: after it, nothing more.
    fn tell(&mut self, turn: PressTurn) -> PressTurn {
        if turn != PressTurn::None {
            self.told = true;
            // the colour button's press, as it was taken, in the actions trail
            let said = match turn {
                PressTurn::Tap => "the colour button tapped",
                PressTurn::Hold => "the colour button held: the previous colour",
                _ => "the colour button's colour dragged out",
            };
            if matches!(self.rules, Rules::Button { .. }) {
                crate::trail::note_named(crate::trail::Act::Gesture, crate::trail::Name::of(said), [0; 3]);
            }
        }
        turn
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use PressTurn::{Drag, Hold, None as Nothing, Tap};

    /// The colour button pressed at (100, 20) at 0 ms.
    fn button() -> Arc<ColourPress> {
        ColourPress::button(100.0, 20.0, 0.0)
    }

    /// `press` moved straight down `by` points a step from `from_y`, every 16 ms from `ms`,
    /// `steps` times: what each step made of it.
    fn down(press: &ColourPress, from_y: f32, by: f32, ms: f64, steps: usize) -> Vec<PressTurn> {
        (1..=steps).map(|k| press.moved(100.0, from_y + by * k as f32, ms + 16.0 * k as f64)).collect()
    }

    #[test]
    fn a_tap_opens_the_colours() {
        let press = button();
        assert_eq!(press.due(), Some(300.0));
        assert!(!press.armed());
        assert_eq!(press.moved(101.0, 21.0, 60.0), Nothing);
        assert_eq!(press.lifted(120.0), Tap);
        // said once
        assert_eq!(press.lifted(130.0), Nothing);
        assert_eq!(press.due(), None);
        assert!(!press.armed());
    }

    #[test]
    fn a_quick_drag_pulls_the_colour_out_once_it_is_12_points_from_where_it_went_down() {
        let press = button();
        // 11 points down: nothing yet, and no hold armed on the way
        assert_eq!(down(&press, 20.0, 5.5, 0.0, 2), vec![Nothing; 2]);
        assert!(!press.armed());
        assert_eq!(press.moved(100.0, 32.0, 48.0), Drag);
        // said once, and no tap when let go
        assert_eq!(press.moved(100.0, 90.0, 64.0), Nothing);
        assert_eq!(press.lifted(200.0), Nothing);
        // any way out counts, not only down
        let press = button();
        assert_eq!(press.moved(88.0, 20.0, 40.0), Drag);
    }

    #[test]
    fn held_still_it_is_armed_and_then_a_short_drag_pulls_the_colour_out() {
        let press = button();
        // the hold coming due tells nothing while the press is still down
        assert_eq!(press.tick(299.0), Nothing);
        assert!(!press.armed());
        assert_eq!(press.tick(300.0), Nothing);
        assert!(press.armed());
        assert_eq!(press.due(), None);
        // five points is not out yet; six is
        assert_eq!(press.moved(100.0, 25.0, 400.0), Nothing);
        assert!(press.armed());
        assert_eq!(press.moved(100.0, 26.0, 416.0), Drag);
        assert!(!press.armed(), "told, it is no longer merely armed");
        assert_eq!(press.lifted(500.0), Nothing);
    }

    #[test]
    fn held_still_and_let_go_without_dragging_it_is_the_hold() {
        let press = button();
        assert_eq!(press.tick(300.0), Nothing);
        assert_eq!(press.lifted(450.0), Hold);
        assert_eq!(press.lifted(500.0), Nothing);
        // nor need the host wake for the hold: let go after it was due, it is still the hold
        let press = button();
        assert_eq!(press.lifted(320.0), Hold);
        // moved a little while armed, but not out: still the hold when let go
        let press = button();
        assert_eq!(press.tick(300.0), Nothing);
        assert_eq!(press.moved(102.0, 23.0, 400.0), Nothing);
        assert_eq!(press.lifted(450.0), Hold);
    }

    #[test]
    fn a_hold_that_came_due_before_the_next_move_arms_that_move() {
        // the host never woke for it: held past its time, then moved out in one go, it drags
        // (six points is enough once armed) instead of swapping the colour first
        let press = button();
        assert_eq!(press.moved(100.0, 26.0, 350.0), Drag);
        let press = button();
        assert_eq!(press.moved(160.0, 20.0, 350.0), Drag);
    }

    #[test]
    fn a_finger_s_jitter_is_still_and_each_three_points_of_moving_starts_the_wait_again() {
        let press = button();
        // a point this way and that, three all told: still, due at 300
        for (k, x) in [101.0, 100.0, 101.0].into_iter().enumerate() {
            assert_eq!(press.moved(x, 20.0, 50.0 + 20.0 * k as f64), Nothing);
        }
        assert_eq!(press.due(), Some(300.0));
        // a little more: past three, the wait starts again from there
        assert_eq!(press.moved(101.5, 20.0, 120.0), Nothing);
        assert_eq!(press.due(), Some(420.0));
        assert_eq!(press.tick(300.0), Nothing);
        assert!(!press.armed());
        assert_eq!(press.tick(420.0), Nothing);
        assert!(press.armed());
        assert_eq!(press.lifted(500.0), Hold);
    }

    #[test]
    fn a_slow_drag_that_keeps_moving_never_arms_and_drags_out_at_12_points() {
        // two points every 16 ms: never three points still for the hold's time
        let press = button();
        let turns = down(&press, 20.0, 2.0, 0.0, 10);
        assert_eq!(turns.iter().position(|t| *t == Drag), Some(5), "out at 12 points, the 6th step");
        assert!(!press.armed());
    }

    #[test]
    fn a_drag_that_pauses_on_the_way_still_drags_out() {
        // eight points out, then kept still far past the hold's time: armed where it paused,
        // and the next move, however small, pulls the colour out
        let press = button();
        assert_eq!(down(&press, 20.0, 4.0, 0.0, 2), vec![Nothing; 2]);
        assert_eq!(press.tick(2000.0), Nothing);
        assert!(press.armed());
        assert_eq!(press.moved(100.0, 29.0, 2016.0), Drag);
        // a pause too short to arm it gives nothing up either: on to 12 points, it drags
        let press = button();
        assert_eq!(down(&press, 20.0, 4.0, 0.0, 2), vec![Nothing; 2]);
        assert_eq!(press.tick(200.0), Nothing);
        assert!(!press.armed());
        assert_eq!(down(&press, 28.0, 2.0, 200.0, 2), vec![Nothing, Drag]);
    }

    #[test]
    fn scrubbing_to_and_fro_does_not_drag_it_out() {
        // five points down and back, over and over: far more than 12 points all told, never
        // more than five from where it went down
        let press = button();
        for k in 1..=10 {
            let y = if k % 2 == 1 { 25.0 } else { 20.0 };
            assert_eq!(press.moved(100.0, y, 16.0 * f64::from(k)), Nothing);
        }
        assert_eq!(press.lifted(200.0), Tap);
    }

    #[test]
    fn a_swatch_arms_after_its_time_and_drags_past_its_slop_from_where_it_went_down() {
        let swatch = ColourPress::swatch(50.0, 50.0, 0.0, Some(400), 8.0);
        assert_eq!(swatch.due(), Some(400.0));
        // eight points to and fro: within its slop
        assert_eq!(swatch.moved(58.0, 50.0, 16.0), Nothing);
        assert_eq!(swatch.moved(50.0, 50.0, 32.0), Nothing);
        assert_eq!(swatch.moved(58.0, 50.0, 48.0), Nothing);
        assert_eq!(swatch.tick(399.0), Nothing);
        assert!(!swatch.armed());
        assert_eq!(swatch.tick(400.0), Nothing);
        assert!(swatch.armed());
        assert_eq!(swatch.due(), None);
        // let go armed: the hold
        assert_eq!(swatch.lifted(450.0), Hold);
        // armed and then dragged past its slop: a drag, not the hold
        let swatch = ColourPress::swatch(50.0, 50.0, 0.0, Some(400), 8.0);
        assert_eq!(swatch.tick(400.0), Nothing);
        assert_eq!(swatch.moved(50.0, 58.5, 450.0), Drag);
        assert_eq!(swatch.lifted(500.0), Nothing);
        // past its slop before arming: a drag at once
        let swatch = ColourPress::swatch(50.0, 50.0, 0.0, Some(400), 8.0);
        assert_eq!(swatch.moved(50.0, 58.5, 16.0), Drag);
        // with no hold, it waits for nothing; let go, a tap
        let swatch = ColourPress::swatch(50.0, 50.0, 0.0, None, 8.0);
        assert_eq!(swatch.due(), None);
        assert_eq!(swatch.tick(5000.0), Nothing);
        assert!(!swatch.armed());
        assert_eq!(swatch.lifted(5000.0), Tap);
    }
}
