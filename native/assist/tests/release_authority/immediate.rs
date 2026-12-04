use super::*;
use palisade_assist_guardian::cooperative::immediate::{Coordinator, State};
use std::sync::atomic::Ordering;

const MOUSE: &str = "sgrant_release_mouse_0001";

struct Harness {
    gate: SessionGate,
    now: u64,
    trace: Rc<RefCell<Trace>>,
    executor: Executor<Fake>,
    coordinator: Coordinator,
    stop: Arc<AtomicBool>,
}

impl Harness {
    fn new() -> Self {
        let (mut gate, now) = setup(&["control_mouse", "clipboard_to_host"]);
        let trace = Rc::new(RefCell::new(Trace {
            immediate: Some(ImmediateTrace::default()),
            ..Trace::default()
        }));
        let stop = Arc::new(AtomicBool::new(false));
        let reservation = gate.reserve_executor().unwrap();
        let mut executor =
            Executor::registered(Fake(trace.clone()), stop.clone(), true, reservation);
        let coordinator = executor
            .bind_immediate(&mut gate, &source(), now, Instant::now())
            .unwrap();
        Self {
            gate,
            now,
            trace,
            executor,
            coordinator,
            stop,
        }
    }

    fn poll(&mut self) -> Result<(), &'static str> {
        self.executor.poll_immediate(
            &mut self.coordinator,
            &mut self.gate,
            self.now,
            Instant::now(),
        )
    }

    fn barrier(&mut self, seq: u32, epoch: u32, ingress: Instant) -> Result<(), &'static str> {
        let t = Instant::now();
        let b = self.gate.verify_barrier(
            &barrier_packet(MOUSE, seq, epoch, 1010),
            self.now,
            (ingress, t),
        )?;
        self.executor
            .barrier_immediate(&mut self.coordinator, &mut self.gate, b, self.now, t)
    }

    fn open(&mut self) {
        self.poll().unwrap();
        self.barrier(0, 0, Instant::now()).unwrap();
    }

    fn send(&mut self, seq: u32, epoch: u32, ingress: Instant) -> Result<(), &'static str> {
        let mut message = fixtures()["scenarios"][0]["steps"][0]["message"].clone();
        message["seq"] = json!(seq);
        let (permit, input, _) = self.gate.permit_packet(
            &message.to_string(),
            InputProfile::Profile2,
            1,
            self.now,
            (ingress, Instant::now()),
        )?;
        self.executor.dispatch_immediate(
            &mut self.coordinator,
            &mut self.gate,
            permit,
            &input.action,
            epoch,
            || Ok((self.now, Instant::now())),
        )
    }

    fn observe(&mut self, event: LocalEvent) -> Result<(), &'static str> {
        let event = self.coordinator.input_fence().observation(event)?;
        self.executor.observe_immediate(
            &mut self.coordinator,
            &mut self.gate,
            event,
            self.now,
            Instant::now(),
        )
    }

    fn physical(&mut self, down: bool) -> Result<(), &'static str> {
        self.trace.borrow_mut().immediate.as_mut().unwrap().physical = down;
        self.observe(LocalEvent::Button {
            button: "left".into(),
            down,
        })
    }
}

#[test]
fn unqualified_backend_refuses_even_with_current_authority() {
    let (mut gate, now) = setup(&["control_mouse"]);
    let trace = Rc::new(RefCell::new(Trace::default()));
    let mut executor = managed(&mut gate, trace.clone());
    assert!(matches!(
        executor.bind_immediate(&mut gate, &source(), now, Instant::now()),
        Err("cooperative-unavailable")
    ));
    assert!(trace.borrow().applied.is_empty());
}

#[test]
fn drag_takeover_reconciles_only_helper_and_resumes_without_idle_wait() {
    let mut h = Harness::new();
    h.open();
    h.send(1, 0, Instant::now()).unwrap();
    h.physical(true).unwrap();
    assert_eq!(h.coordinator.state(), State::Yielded);
    {
        let trace = h.trace.borrow();
        let boundary = trace.immediate.as_ref().unwrap();
        assert!(boundary.physical);
        assert!(!boundary.helper);
        assert!(trace.applied.is_empty(), "never uses legacy apply");
    }
    let old = Instant::now();
    h.physical(false).unwrap();
    assert_eq!(h.coordinator.state(), State::AwaitingBarrier);
    assert_eq!(h.barrier(2, 1, old), Err("stale-epoch"));
    h.barrier(3, 1, Instant::now()).unwrap();
    assert_eq!(h.send(4, 0, Instant::now()), Err("stale-epoch"));
    assert_eq!(h.send(5, 1, old), Err("stale-epoch"));
    h.send(6, 1, Instant::now()).unwrap();
    assert_eq!(h.trace.borrow().immediate.as_ref().unwrap().deliveries, 2);
    assert!(
        h.gate
            .authorize(
                "sgrant_release_clipboard1",
                "clipboard_to_host",
                h.now,
                Instant::now()
            )
            .is_ok()
    );
}

#[test]
fn pending_reconciliation_keeps_hold_and_blocks_readiness() {
    let mut h = Harness::new();
    h.open();
    h.send(1, 0, Instant::now()).unwrap();
    h.trace.borrow_mut().immediate.as_mut().unwrap().pending = true;
    assert_eq!(h.physical(true), Err("cleanup-pending"));
    assert_eq!(h.coordinator.state(), State::CleanupPending);
    assert!(h.executor.held());
    assert_eq!(h.barrier(2, 1, Instant::now()), Err("stale-epoch"));
    h.trace.borrow_mut().immediate.as_mut().unwrap().pending = false;
    h.poll().unwrap();
    assert!(!h.executor.held());
    assert_eq!(h.coordinator.state(), State::Yielded);
}

#[test]
fn terminal_stop_during_delivery_refuses_and_settles_never_delivered_intent() {
    let mut h = Harness::new();
    h.open();
    h.trace
        .borrow_mut()
        .immediate
        .as_mut()
        .unwrap()
        .stop_on_delivery = Some(h.stop.clone());
    assert!(h.send(1, 0, Instant::now()).is_err());
    assert!(h.stop.load(Ordering::SeqCst));
    assert_eq!(h.coordinator.state(), State::TerminalStopped);
    assert_eq!(h.poll(), Err("revoked"));
    assert!(!h.executor.held());
    assert_eq!(h.trace.borrow().immediate.as_ref().unwrap().deliveries, 0);
}

#[test]
fn missing_observer_and_out_of_order_observations_end_generation() {
    for missing in [false, true] {
        let mut h = Harness::new();
        h.open();
        let fence = h.coordinator.input_fence();
        if missing {
            fence.end();
            assert_eq!(h.poll(), Err("revoked"));
        } else {
            let _lost = fence.observation(LocalEvent::Activity).unwrap();
            assert_eq!(h.observe(LocalEvent::Activity), Err("observation-invalid"));
        }
        assert!(matches!(
            h.coordinator.state(),
            State::TerminalStopped | State::FailedUncertain
        ));
        assert!(
            h.gate
                .input_authority(&source(), h.now, Instant::now())
                .is_err()
        );
    }
}

#[test]
fn uncertain_terminal_cleanup_blocks_replacement_until_exact_receipt() {
    let mut h = Harness::new();
    h.open();
    h.send(1, 0, Instant::now()).unwrap();
    h.trace.borrow_mut().immediate.as_mut().unwrap().uncertain = true;
    assert_eq!(
        h.executor.stop_immediate(&mut h.coordinator, &mut h.gate),
        Err("cleanup-uncertain")
    );
    let requirement = h.gate.require_input_cleanup().unwrap();
    assert!(h.executor.held());
    assert!(h.executor.release_for(&requirement, &source()).is_err());
    assert!(matches!(h.gate.reserve_executor(), Err("cleanup-pending")));
    h.trace.borrow_mut().immediate.as_mut().unwrap().uncertain = false;
    let receipt = h.executor.release_for(&requirement, &source()).unwrap();
    h.gate.accept_input_cleanup(receipt).unwrap();
    assert_eq!(h.coordinator.state(), State::FailedUncertain);
    assert_eq!(h.poll(), Err("revoked"));
}

#[test]
fn replayed_delivery_receipt_never_opens_the_executor() {
    let mut h = Harness::new();
    h.trace.borrow_mut().immediate.as_mut().unwrap().replay = true;
    assert_eq!(h.poll(), Err("arbitration-binding-mismatch"));
    assert_eq!(h.coordinator.state(), State::FailedUncertain);
    assert_eq!(h.poll(), Err("revoked"));
}

#[test]
fn expiry_or_grant_revocation_during_yield_never_resumes() {
    for expire in [false, true] {
        let mut h = Harness::new();
        h.open();
        h.physical(true).unwrap();
        if expire {
            h.now = h.gate.deadline().unwrap() + 1;
        } else {
            h.gate.revoke(MOUSE);
        }
        assert_eq!(h.poll(), Err("revoked"));
        assert_eq!(h.coordinator.state(), State::TerminalStopped);
    }
}

#[test]
fn stop_racing_reopen_stays_terminal() {
    let mut h = Harness::new();
    h.open();
    h.physical(true).unwrap();
    h.physical(false).unwrap();
    h.trace
        .borrow_mut()
        .immediate
        .as_mut()
        .unwrap()
        .stop_on_reopen = Some(h.stop.clone());
    assert_eq!(h.barrier(1, 1, Instant::now()), Err("revoked"));
    assert_eq!(h.poll(), Err("revoked"));
    assert_eq!(h.trace.borrow().immediate.as_ref().unwrap().deliveries, 0);
}

#[test]
fn stamped_activity_fences_dispatch_before_scheduler_consumes_it() {
    let mut h = Harness::new();
    h.open();
    let pending = h
        .coordinator
        .input_fence()
        .observation(LocalEvent::Activity)
        .unwrap();
    assert_eq!(h.send(1, 0, Instant::now()), Err("yielded"));
    h.executor
        .observe_immediate(
            &mut h.coordinator,
            &mut h.gate,
            pending,
            h.now,
            Instant::now(),
        )
        .unwrap();
    assert_eq!(h.coordinator.epoch(), 1);
    assert_eq!(h.coordinator.state(), State::AwaitingBarrier);
    assert_eq!(h.trace.borrow().immediate.as_ref().unwrap().deliveries, 0);
}

#[test]
fn a_distinct_reservation_and_gate_cannot_adopt_the_bound_coordinator() {
    let mut h = Harness::new();
    h.open();
    let (mut replacement, now) = setup(&["control_mouse"]);
    let mut other = managed(&mut replacement, h.trace.clone());
    assert_eq!(
        other.poll_immediate(&mut h.coordinator, &mut replacement, now, Instant::now()),
        Err("executor-binding-mismatch"),
    );
    assert_eq!(
        h.executor
            .poll_immediate(&mut h.coordinator, &mut replacement, now, Instant::now()),
        Err("executor-binding-mismatch"),
    );
    assert_eq!(h.coordinator.state(), State::Ready);
    assert!(
        replacement
            .input_authority(&source(), now, Instant::now())
            .is_ok()
    );
}
