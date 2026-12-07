//! Shared control (TeamViewer-style) host priority. No OS effects here.
//!
//! In shared mode, host input never ends the helper's control. Instead, a
//! helper action that would compete with current host activity is dropped with
//! the nonterminal result [`HOST_PRIORITY`]. Releases are never dropped, so the
//! helper cannot leave a key or button held. The same-key early release that
//! `SendInput` cannot prevent is accepted by the owner decision in
//! `docs/evidence/2026-12-07-shared-control-decision.md`.
use crate::input::Action;

/// Nonterminal refusal: the action was not applied and authority is unchanged.
pub const HOST_PRIORITY: &str = "host-priority";
/// Helper movement and presses wait this long after the host's last input.
pub const HOST_PRIORITY_MS: u64 = 300;

/// The host's state at admission time, from the native observer and key state.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct HostState {
    /// Host keyboard or mouse input within [`HOST_PRIORITY_MS`].
    pub recent: bool,
    /// The host holds a mouse button the helper does not own.
    pub button_held: bool,
    /// The host holds a modifier the helper does not own.
    pub modifier_held: bool,
    /// The host holds the exact key or button this action would press.
    pub same_control_held: bool,
}

impl HostState {
    /// True when [`HOST_PRIORITY_MS`] has not passed since `last` (both in ms).
    /// A `last` of zero means no host input was observed.
    pub fn recent_since(last: u64, now: u64) -> bool {
        last != 0 && now.saturating_sub(last) < HOST_PRIORITY_MS
    }
}

/// True for a release, which must always reach the OS.
pub fn is_release(action: &Action) -> bool {
    matches!(
        action,
        Action::Key { down: false, .. }
            | Action::Button { down: false, .. }
            | Action::Unicode { down: false, .. }
            | Action::ReleaseAll
    )
}

/// Decide whether a helper action may run now. `Err(HOST_PRIORITY)` drops it.
pub fn admit(action: &Action, host: HostState) -> Result<(), &'static str> {
    if is_release(action) {
        return Ok(());
    }
    let busy = match action {
        // The pointer follows whoever moved last; the host wins.
        Action::Move { .. } | Action::Wheel { .. } => host.recent || host.button_held,
        // A press or composite action waits for the host to be idle and neutral.
        _ => host.recent || host.button_held || host.modifier_held || host.same_control_held,
    };
    if busy { Err(HOST_PRIORITY) } else { Ok(()) }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn press() -> Action {
        Action::Key {
            code: "KeyA".into(),
            down: true,
        }
    }
    fn moves() -> Action {
        Action::Move {
            x: 0.5,
            y: 0.5,
            source_gen: 1,
        }
    }
    fn releases() -> Vec<Action> {
        vec![
            Action::Key {
                code: "KeyA".into(),
                down: false,
            },
            Action::Button {
                button: "left".into(),
                down: false,
                source_gen: 1,
            },
            Action::Unicode {
                unit: 65,
                down: false,
            },
            Action::ReleaseAll,
        ]
    }
    fn every_busy_state() -> Vec<HostState> {
        vec![
            HostState {
                recent: true,
                ..HostState::default()
            },
            HostState {
                button_held: true,
                ..HostState::default()
            },
            HostState {
                modifier_held: true,
                ..HostState::default()
            },
            HostState {
                same_control_held: true,
                ..HostState::default()
            },
        ]
    }

    #[test]
    fn an_idle_host_admits_every_action() {
        for action in [press(), moves(), Action::Shortcut("copy".into())] {
            assert_eq!(admit(&action, HostState::default()), Ok(()));
        }
    }

    #[test]
    fn releases_are_never_dropped_whatever_the_host_is_doing() {
        for host in every_busy_state() {
            for action in releases() {
                assert_eq!(admit(&action, host), Ok(()), "{action:?} {host:?}");
            }
        }
    }

    #[test]
    fn presses_and_composite_actions_yield_to_any_host_activity() {
        for host in every_busy_state() {
            for action in [
                press(),
                Action::Button {
                    button: "left".into(),
                    down: true,
                    source_gen: 1,
                },
                Action::Unicode {
                    unit: 65,
                    down: true,
                },
                Action::Shortcut("copy".into()),
                Action::Text("hello".into()),
                Action::RepeatKey("KeyA".into()),
            ] {
                assert_eq!(
                    admit(&action, host),
                    Err(HOST_PRIORITY),
                    "{action:?} {host:?}"
                );
            }
        }
    }

    #[test]
    fn the_pointer_yields_to_host_motion_and_drags_but_not_to_held_keys() {
        let wheel = Action::Wheel {
            dx: 0,
            dy: 120,
            source_gen: 1,
        };
        for action in [moves(), wheel] {
            for host in [
                HostState {
                    recent: true,
                    ..HostState::default()
                },
                HostState {
                    button_held: true,
                    ..HostState::default()
                },
            ] {
                assert_eq!(admit(&action, host), Err(HOST_PRIORITY));
            }
            // A host holding Shift alone does not freeze the helper's pointer.
            for host in [
                HostState {
                    modifier_held: true,
                    ..HostState::default()
                },
                HostState {
                    same_control_held: true,
                    ..HostState::default()
                },
            ] {
                assert_eq!(admit(&action, host), Ok(()));
            }
        }
    }

    #[test]
    fn recency_uses_the_priority_window_and_ignores_no_observation() {
        assert!(!HostState::recent_since(0, 10_000));
        assert!(HostState::recent_since(10_000, 10_000));
        assert!(HostState::recent_since(
            10_000,
            10_000 + HOST_PRIORITY_MS - 1
        ));
        assert!(!HostState::recent_since(10_000, 10_000 + HOST_PRIORITY_MS));
        // A clock that appears to go backwards is treated as recent, not idle.
        assert!(HostState::recent_since(10_000, 9_000));
    }
}
