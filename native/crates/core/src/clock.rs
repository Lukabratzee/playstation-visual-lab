use std::fmt;

/// Seed used when the caller does not choose one ("PSVL" in ASCII).
pub const DEFAULT_SEED: u64 = 0x5053_564C;

/// How [`AnimationClock::advance`] turns elapsed real time into animation time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClockMode {
    /// Animation time follows the measured real-time delta each frame.
    RealTime,
    /// Every frame moves time by exactly `1 / hz` seconds, whatever the real
    /// delta was. Used for reference captures and reproducible comparisons
    /// (docs/ARCHITECTURE.md: "fixed-reference capture mode: 60 Hz target and
    /// locked time").
    FixedStep { hz: u32 },
}

/// Animation time source for scenes.
///
/// Call [`advance`](Self::advance) once per presented frame, *after* drawing.
/// [`time`](Self::time) and [`frame`](Self::frame) always describe the frame
/// about to be drawn, so the first frame is frame 0 at time 0.
///
/// In fixed-step mode time is computed as `frame / hz` instead of being
/// accumulated, so it carries no floating-point drift however long it runs.
#[derive(Clone, Debug)]
pub struct AnimationClock {
    mode: ClockMode,
    seed: u64,
    frame: u64,
    time: f64,
    paused: bool,
}

impl AnimationClock {
    /// A clock that follows real elapsed time.
    pub fn real_time(seed: u64) -> Self {
        Self { mode: ClockMode::RealTime, seed, frame: 0, time: 0.0, paused: false }
    }

    /// A deterministic clock stepping `1 / hz` seconds per frame.
    ///
    /// # Panics
    /// If `hz` is zero (a programming error, not a runtime condition).
    pub fn fixed_step(hz: u32, seed: u64) -> Self {
        assert!(hz > 0, "fixed-step clock needs a non-zero rate");
        Self { mode: ClockMode::FixedStep { hz }, seed, frame: 0, time: 0.0, paused: false }
    }

    pub fn mode(&self) -> ClockMode {
        self.mode
    }

    /// Seconds since the clock started (or was reset), for the current frame.
    pub fn time(&self) -> f64 {
        self.time
    }

    /// Index of the current frame, starting at 0.
    pub fn frame(&self) -> u64 {
        self.frame
    }

    /// Seed for scene randomness. Scenes must derive all "random" variation
    /// from this, never from the OS, so the same seed reproduces the same frame.
    pub fn seed(&self) -> u64 {
        self.seed
    }

    pub fn is_paused(&self) -> bool {
        self.paused
    }

    /// While paused, time and frame index are frozen.
    pub fn set_paused(&mut self, paused: bool) {
        self.paused = paused;
    }

    /// Move to the next frame. `real_dt` is the measured seconds since the
    /// previous frame; fixed-step clocks ignore it. Non-finite or negative
    /// deltas (a clock glitch) are treated as zero in real-time mode.
    pub fn advance(&mut self, real_dt: f64) {
        if self.paused {
            return;
        }
        self.frame += 1;
        match self.mode {
            ClockMode::RealTime => {
                if real_dt.is_finite() && real_dt > 0.0 {
                    self.time += real_dt;
                }
            }
            ClockMode::FixedStep { hz } => self.time = self.frame as f64 / f64::from(hz),
        }
    }

    /// Return to frame 0 at time 0. Mode, seed and pause state are kept.
    pub fn reset(&mut self) {
        self.frame = 0;
        self.time = 0.0;
    }
}

impl fmt::Display for AnimationClock {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "frame {} t={:.3}s", self.frame, self.time)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fixed_step_ignores_real_delta_and_never_drifts() {
        let mut clock = AnimationClock::fixed_step(60, DEFAULT_SEED);
        // One simulated hour of frames with wildly irregular real deltas.
        for i in 0..216_000u32 {
            clock.advance(if i % 2 == 0 { 0.001 } else { 5.0 });
        }
        assert_eq!(clock.frame(), 216_000);
        assert_eq!(clock.time(), 3600.0, "frame/hz must be exact, not accumulated");
    }

    #[test]
    fn first_frame_is_frame_zero_at_time_zero() {
        let clock = AnimationClock::fixed_step(60, 1);
        assert_eq!((clock.frame(), clock.time()), (0, 0.0));
    }

    #[test]
    fn real_time_follows_deltas_and_ignores_glitches() {
        let mut clock = AnimationClock::real_time(1);
        clock.advance(0.5);
        clock.advance(-3.0);
        clock.advance(f64::NAN);
        clock.advance(f64::INFINITY);
        clock.advance(0.25);
        assert_eq!(clock.time(), 0.75);
        assert_eq!(clock.frame(), 5);
    }

    #[test]
    fn pause_freezes_time_and_frame_then_resumes() {
        let mut clock = AnimationClock::fixed_step(10, 1);
        clock.advance(0.0);
        clock.set_paused(true);
        clock.advance(0.0);
        clock.advance(0.0);
        assert_eq!((clock.frame(), clock.time()), (1, 0.1));
        clock.set_paused(false);
        clock.advance(0.0);
        assert_eq!((clock.frame(), clock.time()), (2, 0.2));
    }

    #[test]
    fn reset_rewinds_but_keeps_seed_mode_and_pause() {
        let mut clock = AnimationClock::fixed_step(60, 42);
        for _ in 0..10 {
            clock.advance(0.0);
        }
        clock.set_paused(true);
        clock.reset();
        assert_eq!((clock.frame(), clock.time(), clock.seed()), (0, 0.0, 42));
        assert_eq!(clock.mode(), ClockMode::FixedStep { hz: 60 });
        assert!(clock.is_paused());
    }

    #[test]
    #[should_panic(expected = "non-zero rate")]
    fn zero_rate_is_rejected() {
        let _ = AnimationClock::fixed_step(0, 1);
    }
}
