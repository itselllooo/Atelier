//! Time spent playing, without the time the PC was asleep.

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use windows_sys::Win32::System::WindowsProgramming::QueryUnbiasedInterruptTime;

/// Smaller differences between the two clocks are only rounding.
const SLEEP: Duration = Duration::from_secs(60);

/// The same moment on two clocks.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Moment {
    /// The calendar's clock, in seconds since 1970.
    pub at: i64,
    /// A clock that stands still while the PC sleeps.
    awake: Duration,
}

#[derive(Debug, PartialEq)]
pub enum Passed {
    Awake(Duration),
    /// The PC slept, or someone changed the time. What was played before that
    /// belongs to one session, and what comes now to another.
    Slept {
        played: Duration,
        until: i64,
    },
}

impl Moment {
    pub fn now() -> Self {
        let mut ticks = 0u64;
        // SAFETY: `ticks` is a valid place to write. The call only fails for
        // a bad pointer.
        unsafe { QueryUnbiasedInterruptTime(&mut ticks) };
        Self {
            at: SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map_or(0, |time| time.as_secs() as i64),
            // It counts in steps of 100 nanoseconds.
            awake: Duration::from_nanos(ticks.saturating_mul(100)),
        }
    }

    pub fn awake_since(self, earlier: Self) -> Duration {
        self.awake.saturating_sub(earlier.awake)
    }

    pub fn since(self, earlier: Self) -> Passed {
        let played = self.awake_since(earlier);
        let expected = earlier.at + played.as_secs() as i64;
        if (self.at - expected).unsigned_abs() > SLEEP.as_secs() {
            Passed::Slept {
                played,
                until: expected,
            }
        } else {
            Passed::Awake(played)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn moment(at: i64, awake: u64) -> Moment {
        Moment {
            at,
            awake: Duration::from_secs(awake),
        }
    }

    #[test]
    fn time_awake_counts() {
        assert_eq!(
            moment(1_060, 560).since(moment(1_000, 500)),
            Passed::Awake(Duration::from_secs(60))
        );
        assert_eq!(
            moment(1_061, 560).since(moment(1_000, 500)),
            Passed::Awake(Duration::from_secs(60)),
            "clocks round differently"
        );
    }

    #[test]
    fn time_asleep_does_not() {
        assert_eq!(
            moment(30_000, 540).since(moment(1_000, 500)),
            Passed::Slept {
                played: Duration::from_secs(40),
                until: 1_040
            }
        );
    }

    #[test]
    fn a_clock_set_back_starts_over_too() {
        assert_eq!(
            moment(400, 520).since(moment(1_000, 500)),
            Passed::Slept {
                played: Duration::from_secs(20),
                until: 1_020
            }
        );
    }

    #[test]
    fn the_real_clocks_move() {
        let start = Moment::now();
        std::thread::sleep(Duration::from_millis(60));
        assert!(Moment::now().awake_since(start) >= Duration::from_millis(30));
        assert!(start.at > 1_700_000_000);
    }
}
