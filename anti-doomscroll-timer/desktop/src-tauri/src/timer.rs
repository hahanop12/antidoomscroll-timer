//! Timer logic: countdown, video counter and limits.
//!
//! The logic is pure: every method takes the current [`Instant`], so tests can
//! drive the clock. The caller (see `lib.rs`) owns the lock, the ticker thread
//! and runs the actions that a [`Finished`] value asks for.

use std::collections::HashSet;
use std::time::{Duration, Instant};

use serde::Serialize;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum EndReason {
    /// Stopped by hand: no actions.
    Stopped,
    /// The time ran out.
    Time,
    /// The video after the last allowed one was opened.
    Limit,
}

/// What to do when a run ends with [`EndReason::Time`] or [`EndReason::Limit`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Actions {
    pub close_browser: bool,
    pub standby: bool,
}

/// A run that just ended. `actions` is `None` when it was stopped by hand.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Finished {
    pub reason: EndReason,
    pub actions: Option<Actions>,
}

/// What the UI shows; sent with the `timer-state` event.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct TimerState {
    pub running: bool,
    /// Seconds, rounded up.
    pub time_left: u64,
    pub total_time: u64,
    pub video_count: u32,
    /// 0 = no video limit.
    pub video_limit: u32,
    pub result: Option<EndReason>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StartParams {
    pub minutes: u32,
    pub video_limit: u32,
    pub actions: Actions,
}

#[derive(Debug, PartialEq, Eq)]
pub enum UrlOutcome {
    /// The timer is not running: nothing is counted.
    NotRunning,
    /// Already seen in this run.
    Duplicate,
    Counted,
    /// Counting this URL ended the run (or the time had already run out).
    Ended(Finished),
}

pub struct Timer {
    running: bool,
    deadline: Instant,
    /// Frozen seconds left once the run has ended.
    time_left: u64,
    total_time: u64,
    video_count: u32,
    video_limit: u32,
    seen: HashSet<String>,
    result: Option<EndReason>,
    actions: Actions,
}

impl Timer {
    pub fn new(now: Instant) -> Self {
        Timer {
            running: false,
            deadline: now,
            time_left: 0,
            total_time: 0,
            video_count: 0,
            video_limit: 0,
            seen: HashSet::new(),
            result: None,
            actions: Actions::default(),
        }
    }

    #[cfg(test)]
    pub fn is_running(&self) -> bool {
        self.running
    }

    /// Starts a run. Does nothing and returns `false` if one is already running.
    pub fn start(&mut self, params: StartParams, now: Instant) -> bool {
        if self.running {
            return false;
        }
        let minutes = params.minutes.max(1);
        self.total_time = u64::from(minutes) * 60;
        self.time_left = self.total_time;
        self.deadline = now + Duration::from_secs(self.total_time);
        self.video_count = 0;
        self.video_limit = params.video_limit;
        self.seen.clear();
        self.result = None;
        self.actions = params.actions;
        self.running = true;
        true
    }

    /// Stops a running run by hand. No actions are run.
    pub fn stop(&mut self, now: Instant) -> Option<Finished> {
        self.running.then(|| self.finish(EndReason::Stopped, now))
    }

    /// Counts a video URL. A URL counts only while running and only once per run.
    /// The `video_limit`-th video may still be watched; the next one ends the run.
    pub fn handle_url(&mut self, url: &str, now: Instant) -> UrlOutcome {
        if !self.running {
            return UrlOutcome::NotRunning;
        }
        if let Some(finished) = self.tick(now) {
            return UrlOutcome::Ended(finished);
        }
        if !self.seen.insert(url.to_owned()) {
            return UrlOutcome::Duplicate;
        }
        self.video_count += 1;
        if self.video_limit > 0 && self.video_count > self.video_limit {
            return UrlOutcome::Ended(self.finish(EndReason::Limit, now));
        }
        UrlOutcome::Counted
    }

    /// Ends the run when its time is up. Call regularly.
    pub fn tick(&mut self, now: Instant) -> Option<Finished> {
        (self.running && now >= self.deadline).then(|| self.finish(EndReason::Time, now))
    }

    pub fn state(&self, now: Instant) -> TimerState {
        TimerState {
            running: self.running,
            time_left: if self.running {
                secs_left(self.deadline, now)
            } else {
                self.time_left
            },
            total_time: self.total_time,
            video_count: self.video_count,
            video_limit: self.video_limit,
            result: self.result,
        }
    }

    fn finish(&mut self, reason: EndReason, now: Instant) -> Finished {
        self.time_left = match reason {
            EndReason::Time => 0,
            _ => secs_left(self.deadline, now),
        };
        self.running = false;
        self.result = Some(reason);
        Finished {
            reason,
            actions: (reason != EndReason::Stopped).then_some(self.actions),
        }
    }
}

fn secs_left(deadline: Instant, now: Instant) -> u64 {
    let left = deadline.saturating_duration_since(now);
    left.as_secs() + u64::from(left.subsec_nanos() > 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    const BOTH: Actions = Actions {
        close_browser: true,
        standby: true,
    };

    fn started(minutes: u32, video_limit: u32, actions: Actions) -> (Timer, Instant) {
        let t0 = Instant::now();
        let mut timer = Timer::new(t0);
        assert!(timer.start(
            StartParams {
                minutes,
                video_limit,
                actions
            },
            t0
        ));
        (timer, t0)
    }

    fn url(n: u32) -> String {
        format!("https://www.youtube.com/shorts/v{n}")
    }

    #[test]
    fn start_resets_count_and_seen_urls() {
        let (mut timer, t0) = started(15, 5, BOTH);
        timer.handle_url(&url(1), t0);
        timer.stop(t0);
        assert!(timer.start(
            StartParams {
                minutes: 15,
                video_limit: 5,
                actions: BOTH
            },
            t0
        ));
        let state = timer.state(t0);
        assert_eq!(state.video_count, 0);
        assert_eq!(state.result, None);
        assert_eq!(state.time_left, 15 * 60);
        // The URL from the last run counts again.
        assert_eq!(timer.handle_url(&url(1), t0), UrlOutcome::Counted);
    }

    #[test]
    fn start_while_running_is_ignored() {
        let (mut timer, t0) = started(15, 5, BOTH);
        timer.handle_url(&url(1), t0);
        let later = t0 + Duration::from_secs(10);
        assert!(!timer.start(
            StartParams {
                minutes: 1,
                video_limit: 1,
                actions: BOTH
            },
            later
        ));
        assert_eq!(timer.state(later).video_count, 1);
        assert_eq!(timer.state(later).total_time, 15 * 60);
    }

    #[test]
    fn urls_do_not_count_when_not_running() {
        let t0 = Instant::now();
        let mut timer = Timer::new(t0);
        assert_eq!(timer.handle_url(&url(1), t0), UrlOutcome::NotRunning);
        assert_eq!(timer.state(t0).video_count, 0);
    }

    #[test]
    fn duplicates_count_once() {
        let (mut timer, t0) = started(15, 5, BOTH);
        assert_eq!(timer.handle_url(&url(1), t0), UrlOutcome::Counted);
        assert_eq!(timer.handle_url(&url(1), t0), UrlOutcome::Duplicate);
        assert_eq!(timer.handle_url(&url(2), t0), UrlOutcome::Counted);
        // Going back to an earlier video does not count either.
        assert_eq!(timer.handle_url(&url(1), t0), UrlOutcome::Duplicate);
        assert_eq!(timer.state(t0).video_count, 2);
    }

    #[test]
    fn grace_video_then_limit() {
        let (mut timer, t0) = started(15, 3, BOTH);
        for n in 1..=3 {
            assert_eq!(timer.handle_url(&url(n), t0), UrlOutcome::Counted);
        }
        // count == limit: still running (the UI shows "last video!").
        let state = timer.state(t0);
        assert!(state.running);
        assert_eq!((state.video_count, state.video_limit), (3, 3));

        // Video limit + 1 ends the run with the configured actions.
        assert_eq!(
            timer.handle_url(&url(4), t0),
            UrlOutcome::Ended(Finished {
                reason: EndReason::Limit,
                actions: Some(BOTH)
            })
        );
        let state = timer.state(t0);
        assert!(!state.running);
        assert_eq!(state.result, Some(EndReason::Limit));
        assert_eq!(state.video_count, 4);
        // After the end nothing counts any more.
        assert_eq!(timer.handle_url(&url(5), t0), UrlOutcome::NotRunning);
    }

    #[test]
    fn video_limit_zero_means_unlimited() {
        let (mut timer, t0) = started(15, 0, BOTH);
        for n in 1..=200 {
            assert_eq!(timer.handle_url(&url(n), t0), UrlOutcome::Counted);
        }
        assert!(timer.is_running());
    }

    #[test]
    fn stopped_runs_no_actions() {
        let (mut timer, t0) = started(15, 5, BOTH);
        let at = t0 + Duration::from_millis(61_500);
        assert_eq!(
            timer.stop(at),
            Some(Finished {
                reason: EndReason::Stopped,
                actions: None
            })
        );
        let state = timer.state(at);
        assert_eq!(state.result, Some(EndReason::Stopped));
        // Remaining time is frozen (rounded up).
        assert_eq!(state.time_left, 15 * 60 - 61);
        assert_eq!(timer.state(at + Duration::from_secs(30)).time_left, 15 * 60 - 61);
        // Stopping again does nothing.
        assert_eq!(timer.stop(at), None);
    }

    #[test]
    fn time_runs_out_with_actions() {
        let actions = Actions {
            close_browser: true,
            standby: false,
        };
        let (mut timer, t0) = started(1, 5, actions);
        assert_eq!(timer.tick(t0 + Duration::from_millis(59_999)), None);
        assert_eq!(timer.state(t0 + Duration::from_millis(59_001)).time_left, 1);
        assert_eq!(
            timer.tick(t0 + Duration::from_secs(60)),
            Some(Finished {
                reason: EndReason::Time,
                actions: Some(actions)
            })
        );
        let state = timer.state(t0 + Duration::from_secs(61));
        assert_eq!(state.result, Some(EndReason::Time));
        assert_eq!(state.time_left, 0);
        assert_eq!(timer.tick(t0 + Duration::from_secs(70)), None);
    }

    #[test]
    fn url_after_deadline_ends_with_time_not_count() {
        let (mut timer, t0) = started(1, 5, BOTH);
        assert_eq!(
            timer.handle_url(&url(1), t0 + Duration::from_secs(61)),
            UrlOutcome::Ended(Finished {
                reason: EndReason::Time,
                actions: Some(BOTH)
            })
        );
        assert_eq!(timer.state(t0).video_count, 0);
    }

    #[test]
    fn actions_carry_the_settings_of_the_run() {
        let none = Actions::default();
        let (mut timer, t0) = started(15, 1, none);
        timer.handle_url(&url(1), t0);
        assert_eq!(
            timer.handle_url(&url(2), t0),
            UrlOutcome::Ended(Finished {
                reason: EndReason::Limit,
                actions: Some(none)
            })
        );
    }

    #[test]
    fn minutes_are_at_least_one() {
        let (timer, t0) = started(0, 0, BOTH);
        assert_eq!(timer.state(t0).total_time, 60);
    }
}
