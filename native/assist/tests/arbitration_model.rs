//! Offline specification and counterexamples. No Windows API or real input.
//! The source-aware delivery boundary below is hypothetical.

#[derive(Clone, Copy)]
enum Device {
    KeyboardA = 1,
    KeyboardB = 2,
    Mouse = 4,
}

#[derive(Default)]
struct SharedStream {
    physical: u8,
    helper: bool,
    logical: bool,
    observed: u8,
}

impl SharedStream {
    fn physical_down(&mut self, device: Device) {
        self.physical |= device as u8;
        self.logical = true;
    }

    fn observe(&mut self) {
        self.observed = self.physical;
    }

    fn helper_down(&mut self) {
        self.helper = true;
        self.logical = true;
    }

    fn cleanup(&mut self) -> bool {
        assert!(self.helper);
        self.helper = false;
        // One legal model of a device-independent, unconditional UP.
        self.logical = false;
        true // insertion acknowledgement
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum State {
    Open,
    Yielded,
    BarrierPending,
    Terminal,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Binding {
    generation: u64,
    source: u64,
    peer: u64,
}

#[derive(Clone, Copy)]
struct Command {
    binding: Binding,
    epoch: u64,
    sequence: u64,
    down: bool,
}

// One abstract key or button per execution. A fixed-size owner set bounds state.
struct Boundary {
    binding: Binding,
    epoch: u64,
    sequence: u64,
    physical: u8,
    helper: bool,
    state: State,
    cleanup_pending: bool,
}

impl Boundary {
    fn new() -> Self {
        Self {
            binding: Binding {
                generation: 1,
                source: 1,
                peer: 1,
            },
            epoch: 0,
            sequence: 0,
            physical: 0,
            helper: false,
            state: State::Open,
            cleanup_pending: false,
        }
    }

    fn logical(&self) -> bool {
        self.physical != 0 || self.helper
    }

    fn yield_input(&mut self) {
        if self.state == State::Terminal {
            return;
        }
        self.helper = false;
        self.state = State::Yielded;
        if let Some(epoch) = self.epoch.checked_add(1) {
            self.epoch = epoch;
        } else {
            self.stop();
        }
    }

    fn physical(&mut self, device: Device, down: bool) {
        if down {
            self.physical |= device as u8;
            self.yield_input();
        } else {
            self.physical &= !(device as u8);
        }
    }

    fn ready(&mut self) {
        if self.state == State::Yielded
            && self.physical == 0
            && !self.helper
            && !self.cleanup_pending
        {
            self.state = State::BarrierPending;
        }
    }

    fn acknowledge(&mut self, binding: Binding, epoch: u64) -> bool {
        if self.state != State::BarrierPending || binding != self.binding || epoch != self.epoch {
            return false;
        }
        self.state = State::Open;
        true
    }

    fn execute(&mut self, command: Command) -> bool {
        if self.state != State::Open
            || command.binding != self.binding
            || command.epoch != self.epoch
            || command.sequence <= self.sequence
            || self.physical != 0
        {
            return false;
        }
        self.sequence = command.sequence;
        self.helper = command.down;
        true
    }

    fn stop(&mut self) {
        self.state = State::Terminal;
        if !self.cleanup_pending {
            self.helper = false;
        }
    }

    fn lose_executor(&mut self) {
        // Fence synchronously. Retain uncertainty about delivery until the
        // cleanup owner returns positive evidence for this exact generation.
        self.cleanup_pending |= self.helper;
        self.state = State::Terminal;
    }

    fn settle_cleanup(&mut self, binding: Binding) {
        if self.state == State::Terminal && binding == self.binding {
            self.helper = false;
            self.cleanup_pending = false;
        }
    }

    fn can_replace(&self) -> bool {
        self.state == State::Terminal && !self.cleanup_pending && !self.helper
    }

    fn command(&self, sequence: u64, down: bool) -> Command {
        Command {
            binding: self.binding,
            epoch: self.epoch,
            sequence,
            down,
        }
    }
}

#[test]
fn shared_stream_admits_same_key_and_button_counterexample() {
    for device in [Device::KeyboardA, Device::Mouse] {
        let mut stream = SharedStream::default();
        stream.helper_down();
        stream.observe();
        assert_eq!(stream.observed, 0);
        stream.physical_down(device);
        // Observation can lag, be dropped, or stop on hook removal.
        assert_eq!(stream.observed, 0);
        assert!(stream.cleanup());
        assert_ne!(stream.physical, 0);
        assert!(!stream.logical, "the modeled invariant must fail");
    }
}

#[test]
fn delivery_orderings_preserve_a_physical_hold() {
    for device in [Device::KeyboardA, Device::Mouse] {
        // Enumerate every ordering of host DOWN, helper DOWN and helper UP.
        for ordering in [
            [0, 1, 2],
            [0, 2, 1],
            [1, 0, 2],
            [1, 2, 0],
            [2, 0, 1],
            [2, 1, 0],
        ] {
            let mut boundary = Boundary::new();
            let down = boundary.command(1, true);
            let up = boundary.command(2, false);
            for event in ordering {
                match event {
                    0 => boundary.physical(device, true),
                    1 => {
                        boundary.execute(down);
                    }
                    2 => {
                        boundary.execute(up);
                    }
                    _ => unreachable!(),
                }
                assert!(boundary.physical == 0 || boundary.logical());
                assert!(boundary.physical == 0 || !boundary.helper);
            }
        }
    }
}

#[test]
fn two_keyboard_owners_and_stale_neutral_observation() {
    let mut boundary = Boundary::new();
    boundary.physical(Device::KeyboardA, true);
    boundary.physical(Device::KeyboardB, true);
    boundary.physical(Device::KeyboardA, false);
    boundary.ready();
    assert!(boundary.logical());
    assert!(!boundary.acknowledge(boundary.binding, boundary.epoch));
    boundary.physical(Device::KeyboardB, false);
    boundary.ready();
    assert!(boundary.acknowledge(boundary.binding, boundary.epoch));
}

#[test]
fn mouse_movement_yields_drag_and_rejects_backlog_after_barrier() {
    let mut boundary = Boundary::new();
    assert!(boundary.execute(boundary.command(1, true)));
    let delayed_release = boundary.command(2, false);
    let queued_down = boundary.command(3, true);
    boundary.yield_input(); // delivered physical mouse movement
    assert!(!boundary.logical());
    assert!(!boundary.execute(queued_down));
    boundary.ready();
    assert!(!boundary.execute(queued_down));
    assert!(boundary.acknowledge(boundary.binding, boundary.epoch));
    assert!(!boundary.execute(delayed_release));
    assert!(!boundary.execute(queued_down));
    let fresh = boundary.command(4, true);
    assert!(boundary.execute(fresh));
    assert!(!boundary.execute(fresh));
}

#[test]
fn new_activity_invalidates_previous_readiness() {
    let mut boundary = Boundary::new();
    boundary.yield_input();
    boundary.ready();
    let prior_epoch = boundary.epoch;
    boundary.physical(Device::Mouse, true);
    boundary.physical(Device::Mouse, false);
    boundary.ready();
    assert!(!boundary.acknowledge(boundary.binding, prior_epoch));
    assert!(boundary.acknowledge(boundary.binding, boundary.epoch));
}

#[test]
fn terminal_fence_preempts_backlog_for_every_loss_reason() {
    for reason in [
        "Stop",
        "expiry",
        "revocation",
        "source switch",
        "observer restart",
        "critical integrity",
        "unauthorized device",
        "account invalidation",
        "protected desktop",
    ] {
        let mut boundary = Boundary::new();
        assert!(boundary.execute(boundary.command(1, true)));
        let backlog: Vec<_> = (2..128).map(|seq| boundary.command(seq, true)).collect();
        boundary.stop(); // models a direct terminal witness independent of input work
        boundary.ready();
        boundary.yield_input();
        assert!(
            !boundary.acknowledge(boundary.binding, boundary.epoch),
            "{reason}"
        );
        for command in backlog {
            assert!(!boundary.execute(command), "{reason}");
        }
        assert!(!boundary.logical(), "{reason}");
    }
}

#[test]
fn owner_loss_retains_cleanup_until_an_exact_positive_receipt() {
    for reason in ["application crash", "guardian child failure"] {
        let mut boundary = Boundary::new();
        assert!(boundary.execute(boundary.command(1, true)));
        let queued_release = boundary.command(2, false);
        boundary.lose_executor();
        assert!(!boundary.execute(queued_release), "{reason}");
        assert!(!boundary.can_replace(), "{reason}");
        boundary.stop();
        assert!(!boundary.can_replace(), "{reason}");
        boundary.settle_cleanup(Binding {
            generation: 0,
            ..boundary.binding
        });
        assert!(!boundary.can_replace(), "{reason}");
        boundary.settle_cleanup(boundary.binding);
        assert!(boundary.can_replace(), "{reason}");
        assert!(!boundary.logical(), "{reason}");
        boundary.ready();
        assert!(
            !boundary.acknowledge(boundary.binding, boundary.epoch),
            "{reason}"
        );
    }
}

#[test]
fn stale_generation_source_and_peer_are_rejected_even_with_current_epoch() {
    let mut boundary = Boundary::new();
    for binding in [
        Binding {
            generation: 0,
            ..boundary.binding
        },
        Binding {
            source: 0,
            ..boundary.binding
        },
        Binding {
            peer: 0,
            ..boundary.binding
        },
    ] {
        assert!(!boundary.execute(Command {
            binding,
            ..boundary.command(1, true)
        }));
        boundary.yield_input();
        boundary.ready();
        assert!(!boundary.acknowledge(binding, boundary.epoch));
    }
    assert!(boundary.acknowledge(boundary.binding, boundary.epoch));
    assert!(boundary.execute(boundary.command(1, true)));
}

#[test]
fn epoch_exhaustion_is_terminal() {
    let mut boundary = Boundary::new();
    boundary.epoch = u64::MAX;
    boundary.yield_input();
    boundary.ready();
    assert_eq!(boundary.state, State::Terminal);
    assert!(!boundary.execute(boundary.command(1, true)));
}
