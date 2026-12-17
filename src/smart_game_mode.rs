//! Launcher-only resource policy. The existing session monitor remains authoritative.
//! No process termination, priority changes to ports, or modifications to engine files.
use std::time::{Duration, Instant};

const RELEASE_AFTER: Duration = Duration::from_secs(5);
const UNUSED_CARDS_AFTER: Duration = Duration::from_secs(5);

// A hidden native surface may receive unsolicited redraws (including when
// swap/present is no longer paced by the compositor). Scheduled repaints alone
// do not cap those callbacks. Only pace consecutive fully hidden frames, never
// a visible window or a docking animation. Ordinary idle wakeups do not sleep.
#[derive(Debug, Default)]
pub(super) struct HiddenFramePacer {
    last: Option<Instant>,
}
impl HiddenFramePacer {
    pub(super) fn pause(&mut self, now: Instant, tray_or_minimized: bool) -> Duration {
        let interval = Duration::from_millis(if tray_or_minimized { 100 } else { 40 });
        let pause = self.last.map_or(Duration::ZERO, |last| {
            interval.saturating_sub(now.saturating_duration_since(last))
        });
        self.last = Some(now + pause);
        pause
    }
    pub(super) fn reset(&mut self) { self.last = None; }
}


#[derive(Debug, Default)]
pub(super) struct ResourcePolicy {
    hidden_since: Option<Instant>,
    released: bool,
    cards_unused_since: Option<Instant>,
    pub(super) background_image_released: bool,
}

#[derive(Debug, PartialEq, Eq)]
pub(super) enum Action { None, Release, Restore }

impl ResourcePolicy {
    /// A precise wake-up avoids waiting for the ordinary long idle repaint interval.
    pub(super) fn next_release_in(&self, now: Instant) -> Option<Duration> {
        if self.released { return None; }
        self.hidden_since.map(|since| RELEASE_AFTER.saturating_sub(now.saturating_duration_since(since)))
    }

    /// Cards are only used by Home. Keep a short grace period to avoid churn
    /// while switching tabs. This never drops the currently displayed artwork.
    pub(super) fn unused_cards_due(&mut self, now: Instant, active: bool, home_visible: bool) -> bool {
        if !active || home_visible {
            self.cards_unused_since = None;
            return false;
        }
        let since = *self.cards_unused_since.get_or_insert(now);
        now.saturating_duration_since(since) >= UNUSED_CARDS_AFTER
    }

    pub(super) fn next_unused_cards_in(&self, now: Instant) -> Option<Duration> {
        self.cards_unused_since.map(|since| UNUSED_CARDS_AFTER.saturating_sub(now.saturating_duration_since(since)))
    }

    /// Only evict after continuous invisibility during a running session. A short
    /// docking transition must not cause expensive texture decoding on every reveal.
    pub(super) fn tick(&mut self, now: Instant, enabled: bool, running: bool, hidden: bool) -> Action {
        if !hidden {
            self.hidden_since = None;
            return if std::mem::take(&mut self.released) { Action::Restore } else { Action::None };
        }
        if !enabled || !running {
            self.hidden_since = None;
            // Keep resources cold until the window actually returns.
            return Action::None;
        }
        let since = *self.hidden_since.get_or_insert(now);
        if !self.released && now.saturating_duration_since(since) >= RELEASE_AFTER {
            self.released = true;
            Action::Release
        } else { Action::None }
    }
}

pub(super) fn quiet_visuals(enabled: bool, running: bool, focused: bool) -> bool {
    enabled && running && !focused
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn hidden_frame_pacing_only_delays_excess_callbacks_and_resets() {
        let mut p = HiddenFramePacer::default(); let t = Instant::now();
        assert_eq!(p.pause(t, true), Duration::ZERO);
        assert_eq!(p.pause(t + Duration::from_millis(2), true), Duration::from_millis(98));
        assert_eq!(p.pause(t + Duration::from_secs(2), true), Duration::ZERO);
        p.reset();
        assert_eq!(p.pause(t + Duration::from_secs(3), false), Duration::ZERO);
        assert_eq!(p.pause(t + Duration::from_secs(3) + Duration::from_millis(10), false), Duration::from_millis(30));
        p.reset();
        assert_eq!(p.pause(t + Duration::from_secs(4), false), Duration::ZERO);
    }
    #[test]
    fn short_hide_does_not_evict_and_release_is_once_per_hidden_interval() {
        let mut p = ResourcePolicy::default(); let t = Instant::now();
        assert_eq!(p.tick(t, true, true, true), Action::None);
        assert_eq!(p.tick(t + (RELEASE_AFTER - Duration::from_millis(1)), true, true, true), Action::None);
        assert_eq!(p.tick(t + RELEASE_AFTER, true, true, true), Action::Release);
        assert_eq!(p.tick(t + Duration::from_secs(30), true, true, true), Action::None);
        assert_eq!(p.tick(t + Duration::from_secs(31), true, true, false), Action::Restore);
        assert_eq!(p.tick(t + Duration::from_secs(32), true, true, false), Action::None);
        assert_eq!(p.tick(t + Duration::from_secs(33), true, true, true), Action::None);
    }
    #[test]
    fn disabled_idle_and_brief_docking_do_not_evict() {
        let mut p = ResourcePolicy::default(); let t = Instant::now();
        assert_eq!(p.tick(t, false, true, true), Action::None);
        assert_eq!(p.tick(t + RELEASE_AFTER, false, true, true), Action::None);
        assert_eq!(p.tick(t + RELEASE_AFTER, true, false, true), Action::None);
        assert_eq!(p.tick(t + RELEASE_AFTER, true, true, true), Action::None);
        assert_eq!(p.tick(t + RELEASE_AFTER + Duration::from_secs(1), true, true, false), Action::None);
    }
    #[test]
    fn game_exit_while_hidden_defers_restore_until_visible() {
        let mut p = ResourcePolicy::default(); let t = Instant::now();
        p.tick(t, true, true, true);
        assert_eq!(p.tick(t + RELEASE_AFTER, true, true, true), Action::Release);
        assert_eq!(p.tick(t + RELEASE_AFTER, false, false, true), Action::None);
        assert_eq!(p.tick(t + RELEASE_AFTER, false, false, false), Action::Restore);
    }
    #[test]
    fn deadlines_and_unused_cards_do_not_evict_visible_home() {
        let mut p = ResourcePolicy::default(); let t = Instant::now();
        assert_eq!(p.next_release_in(t), None);
        assert_eq!(p.tick(t, true, true, true), Action::None);
        assert_eq!(p.next_release_in(t), Some(RELEASE_AFTER));
        assert_eq!(p.tick(t + RELEASE_AFTER, true, true, true), Action::Release);
        assert_eq!(p.next_release_in(t + RELEASE_AFTER), None);
        assert!(!p.unused_cards_due(t, true, false));
        assert_eq!(p.next_unused_cards_in(t), Some(UNUSED_CARDS_AFTER));
        assert!(p.unused_cards_due(t + UNUSED_CARDS_AFTER, true, false));
        assert!(!p.unused_cards_due(t + UNUSED_CARDS_AFTER, true, true));
        assert_eq!(p.next_unused_cards_in(t), None);
        assert!(!p.unused_cards_due(t, false, false));
    }
    #[test]
    fn effects_preserved_when_focused_disabled_or_idle() {
        assert!(quiet_visuals(true, true, false));
        assert!(!quiet_visuals(true, true, true));
        assert!(!quiet_visuals(false, true, false));
        assert!(!quiet_visuals(true, false, false));
    }
}
