use palisade_assist_guardian::{
    executor::*,
    grant::decode,
    input::{Action, Ledger, parse},
    stream::*,
};
use serde_json::{Value, json};
#[test]
fn profile2_sender_age_baseline_uses_ingress_not_worker_dequeue_time() {
    use palisade_assist_guardian::input::InputProfile;
    let (mut gate, grant, now, _) = fixture();
    let t = Instant::now();
    let packet = |seq, stamp| {
        json!({"p":"palisade.assist.control","v":2,"session":grant.grant.session,"grant":grant.grant.grant_id,"gen":grant.grant.generation,"seq":seq,"kind":"input-key","code":"KeyA","down":true,"repeat":false,"t":stamp}).to_string()
    };
    // The first packet waits 80ms in the native queue. That delay must not be
    // credited to later packets as extra sender/network lifetime.
    gate.permit_packet(
        &packet(1, 0),
        InputProfile::Profile2,
        1,
        now,
        (t, t + Duration::from_millis(80)),
    )
    .unwrap();
    assert!(matches!(
        gate.permit_packet(
            &packet(2, 1),
            InputProfile::Profile2,
            1,
            now,
            (
                t + Duration::from_millis(350),
                t + Duration::from_millis(350)
            )
        ),
        Err("stale-input")
    ));
    // A stale packet still consumes its sequence; retry cannot reset its age.
    assert!(matches!(
        gate.permit_packet(
            &packet(2, 350),
            InputProfile::Profile2,
            1,
            now,
            (
                t + Duration::from_millis(351),
                t + Duration::from_millis(351)
            )
        ),
        Err("replay")
    ));
}
#[test]
fn fresh_input_requires_positive_old_cleanup_new_consent_and_new_certificate_admission() {
    use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
    use ed25519_dalek::{Signer, SigningKey};
    let key = SigningKey::from_bytes(&[42; 32]);
    let (mut gate, old, now, t) = fixture();
    let deadline = gate.deadline();
    let resource = add_resource(&mut gate, &old, now, t);
    let old_peer = gate.prepare_peer(&old.grant.grant_id, now, t);
    assert!(old_peer.is_err()); // An already observed peer cannot prepare twice.
    let registration = gate.reserve_executor().unwrap();
    let trace = Rc::new(RefCell::new(Trace::default()));
    let mut executor = Executor::registered(
        Fake(trace.clone()),
        Arc::new(AtomicBool::new(false)),
        true,
        registration,
    );
    let action = message(&old, "key", json!({"code":"ShiftLeft","down":true}));
    let permit = gate.permit(&action, 1, now, t).unwrap();
    executor
        .dispatch(permit, &mut gate, &source(), &action.action, || {
            Ok((now, t))
        })
        .unwrap();
    let mut fresh = old.clone();
    fresh.grant.grant_id = "fresh_input_grant_01".into();
    fresh.grant.nonce = "fresh_input_nonce_01".into();
    fresh.grant.generation = resource.grant.generation + 1;
    fresh.signature = URL_SAFE_NO_PAD.encode(key.sign(&fresh.grant.canonical()).to_bytes());
    gate.suspend_input();
    gate.observe_grant(&fresh, now).unwrap(); // Service observation stages, never restores authority.
    assert!(gate.pending_grant(&fresh.grant.grant_id, now).is_err());
    gate.authorize(&resource.grant.grant_id, "clipboard_to_host", now, t)
        .unwrap();
    assert!(gate.reacquire_input(&fresh, now).is_err());
    let requirement = gate.require_input_cleanup().unwrap();
    assert!(gate.reacquire_input(&fresh, now).is_err());
    let receipt = executor.release_for(&requirement, &source()).unwrap();
    gate.accept_input_cleanup(receipt).unwrap();
    assert!(!executor.held());
    gate.reacquire_input(&fresh, now).unwrap();
    assert_eq!(gate.deadline(), deadline);
    assert!(gate.consent(&old.grant.grant_id, now).is_err());
    assert!(
        gate.authorize(&fresh.grant.grant_id, "control_keyboard", now, t)
            .is_err()
    );
    gate.consent(&fresh.grant.grant_id, now).unwrap();
    assert!(
        gate.authorize(&fresh.grant.grant_id, "control_keyboard", now, t)
            .is_err()
    );
    let fixtures: Value = serde_json::from_str(include_str!(
        "../../../tests/fixtures/assist-control-v2.json"
    ))
    .unwrap();
    let mut lease: SignedStreamLease =
        serde_json::from_value(fixtures["leases"]["valid"][0]["signed"].clone()).unwrap();
    lease.lease.issued_at += 2;
    lease.lease.expires_at += 2;
    lease.lease.generation = fresh.grant.generation;
    lease.lease.grants = vec![
        resource.grant.grant_id.clone(),
        fresh.grant.grant_id.clone(),
    ];
    lease.lease.grants.sort();
    lease.signature = URL_SAFE_NO_PAD.encode(
        key.sign(&serde_json::to_vec(&lease.lease).unwrap())
            .to_bytes(),
    );
    gate.refresh(&lease, now, t, t).unwrap();
    assert!(
        gate.authorize(&fresh.grant.grant_id, "control_keyboard", now, t)
            .is_err()
    );
    let peer = gate.prepare_peer(&fresh.grant.grant_id, now, t).unwrap();
    gate.admit_peer(&peer, &old.grant.helper_transport, now, t)
        .unwrap();
    gate.authorize(&fresh.grant.grant_id, "control_keyboard", now, t)
        .unwrap();
    gate.authorize(&resource.grant.grant_id, "clipboard_to_host", now, t)
        .unwrap();
}
#[test]
fn fresh_input_cannot_reuse_old_identity_generation_deadline_or_approval() {
    use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
    use ed25519_dalek::{Signer, SigningKey};
    let key = SigningKey::from_bytes(&[42; 32]);
    for negative in [
        "old-id",
        "old-nonce",
        "old-generation",
        "changed-device",
        "changed-deadline",
        "changed-approval",
        "bad-signature",
        "expired",
    ] {
        let (mut gate, old, now, _) = fixture();
        gate.suspend_input();
        let mut fresh = old.clone();
        fresh.grant.grant_id = "fresh_input_grant_01".into();
        fresh.grant.nonce = "fresh_input_nonce_01".into();
        fresh.grant.generation += 1;
        match negative {
            "old-id" => fresh.grant.grant_id = old.grant.grant_id,
            "old-nonce" => fresh.grant.nonce = old.grant.nonce,
            "old-generation" => fresh.grant.generation -= 1,
            "changed-device" => fresh.grant.helper_device = "OTHER_DEVICE".into(),
            "changed-deadline" => {
                fresh.grant.session_deadline += 1000;
                fresh.grant.expires_at += 1000;
            }
            "changed-approval" => fresh.grant.approved_at += 1,
            "expired" => fresh.grant.expires_at = now,
            _ => (),
        }
        fresh.signature = URL_SAFE_NO_PAD.encode(key.sign(&fresh.grant.canonical()).to_bytes());
        if negative == "bad-signature" {
            fresh.signature = "A".repeat(86);
        }
        assert!(gate.reacquire_input(&fresh, now).is_err(), "{negative}");
    }
}
#[test]
fn runtime_ingress_bounds_queue_without_losing_delayed_releases_or_legacy() {
    use palisade_assist_guardian::input::InputProfile;
    let (mut gate, grant, now, _) = fixture();
    let t = Instant::now();
    let packet = |seq, stamp, down| {
        json!({"p":"palisade.assist.control","v":2,"session":grant.grant.session,"grant":grant.grant.grant_id,"gen":grant.grant.generation,"seq":seq,"kind":"input-key","code":"KeyA","down":down,"repeat":false,"t":stamp}).to_string()
    };
    assert!(
        gate.permit_packet(&packet(1, 0, true), InputProfile::Legacy, 1, now, (t, t))
            .is_err()
    );
    assert!(
        gate.permit_packet(&packet(1, 0, true), InputProfile::Profile2, 1, now, (t, t))
            .is_ok()
    );
    let delayed = t + Duration::from_millis(101);
    assert!(matches!(
        gate.permit_packet(
            &packet(2, 101, true),
            InputProfile::Profile2,
            1,
            now,
            (t, delayed)
        ),
        Err("stale-input")
    ));
    assert!(matches!(
        gate.permit_packet(
            &packet(2, 101, true),
            InputProfile::Profile2,
            1,
            now,
            (delayed, delayed)
        ),
        Err("replay")
    ));
    assert!(
        gate.permit_packet(
            &packet(3, 102, false),
            InputProfile::Profile2,
            1,
            now,
            (t, delayed)
        )
        .is_ok()
    );
    let legacy=json!({"p":"palisade.assist.control","v":2,"session":grant.grant.session,"grant":grant.grant.grant_id,"gen":grant.grant.generation,"seq":4,"kind":"key","code":"KeyB","down":true}).to_string();
    assert!(
        gate.permit_packet(&legacy, InputProfile::Profile2, 1, now, (delayed, delayed))
            .is_ok()
    );
    let internal = palisade_assist_guardian::input::Message {
        session: grant.grant.session,
        grant: grant.grant.grant_id,
        generation: grant.grant.generation,
        sequence: 5,
        action: Action::Unicode {
            unit: 65,
            down: true,
        },
    };
    assert!(matches!(
        gate.permit(&internal, 1, now, delayed),
        Err("invalid-message")
    ));
}
#[test]
fn unicode_partial_failure_and_stop_keep_write_ahead_fenced_cleanup() {
    for stop in [false, true] {
        let (mut gate, grant, now, t) = fixture();
        let flag = Arc::new(AtomicBool::new(false));
        let trace = Rc::new(RefCell::new(Trace::default()));
        if stop {
            trace.borrow_mut().stop_after_apply = Some((1, flag.clone()));
        } else {
            trace.borrow_mut().fail_at = Some(1);
        }
        let mut executor = Executor::new(Fake(trace.clone()), flag, true);
        let m = palisade_assist_guardian::input::Message {
            session: grant.grant.session.clone(),
            grant: grant.grant.grant_id.clone(),
            generation: grant.grant.generation,
            sequence: 1,
            action: Action::Text("\u{1f642}".into()),
        };
        let permit = gate.permit(&m, 1, now, t).unwrap();
        assert!(
            executor
                .dispatch(permit, &mut gate, &source(), &m.action, || Ok((now, t)))
                .is_err()
        );
        assert!(!executor.held());
        let log = &trace.borrow().events;
        let down = log
            .iter()
            .position(|s| s.contains("unit: 55357, down: true"))
            .unwrap();
        let fence = log.iter().position(|s| s == "fence").unwrap();
        let up = log
            .iter()
            .position(|s| s.contains("unit: 55357, down: false"))
            .unwrap();
        assert!(log[..down].iter().any(|s| s == "intent:1"));
        assert!(down < fence && fence < up);
        assert!(!log.iter().any(|s| s.contains("unit: 56898, down: true")));
    }
}
#[test]
fn shared_control_host_priority_drops_presses_without_revoking_and_always_delivers_releases() {
    let (mut gate, grant, now, t) = fixture();
    let trace = Rc::new(RefCell::new(Trace::default()));
    let stop = Arc::new(AtomicBool::new(false));
    let mut executor = Executor::new(Fake(trace.clone()), stop.clone(), true);
    let mut sequence = 0;
    let mut key = |down| {
        let mut m = message(&grant, "key", json!({"code":"KeyA","down":down}));
        m.sequence = sequence;
        sequence += 1;
        m
    };
    let mut send = |gate: &mut SessionGate, m: &palisade_assist_guardian::input::Message| {
        let permit = gate.permit(m, 1, now, t)?;
        executor.dispatch(permit, gate, &source(), &m.action, || Ok((now, t)))?;
        Ok::<bool, &'static str>(executor.held())
    };
    // The host is typing: the helper's press is dropped, nothing is planned,
    // mirrored or applied, and neither the gate nor the executor is revoked.
    // The dropped packet still consumes its sequence number, like stale input.
    trace.borrow_mut().host_busy = true;
    assert_eq!(send(&mut gate, &key(true)), Err("host-priority"));
    assert!(!stop.load(Ordering::SeqCst));
    assert_eq!(trace.borrow().applied, 0);
    assert!(
        !trace
            .borrow()
            .events
            .iter()
            .any(|e| e.starts_with("intent") || e == "fence")
    );
    // The host pauses: the same grant keeps working without new consent.
    trace.borrow_mut().host_busy = false;
    assert_eq!(send(&mut gate, &key(true)), Ok(true));
    // The host is busy again, but the helper's release is never dropped.
    trace.borrow_mut().host_busy = true;
    assert_eq!(send(&mut gate, &key(false)), Ok(false));
    assert_eq!(trace.borrow().applied, 2);
    assert!(!stop.load(Ordering::SeqCst));
    // Any other refusal keeps its terminal behavior.
    trace.borrow_mut().host_busy = false;
    trace.borrow_mut().fail_at = Some(3);
    assert_eq!(send(&mut gate, &key(true)), Err("partial-write"));
    assert!(stop.load(Ordering::SeqCst));
}
#[test]
fn authorized_peer_age_drops_stale_down_but_delivers_owned_stale_up() {
    use palisade_assist_guardian::input::parse_profile2;
    let (mut gate, grant, now, _) = fixture();
    let t = Instant::now();
    let trace = Rc::new(RefCell::new(Trace::default()));
    let mut executor = Executor::new(Fake(trace.clone()), Arc::new(AtomicBool::new(false)), true);
    let packet = |seq, stamp, down| {
        parse_profile2(&json!({"p":"palisade.assist.control","v":2,"session":grant.grant.session,"grant":grant.grant.grant_id,"gen":grant.grant.generation,"seq":seq,"kind":"input-key","code":"KeyA","down":down,"repeat":false,"t":stamp}).to_string()).unwrap()
    };
    let first = packet(1, 1000, true);
    let mut forged = packet(0, 9_007_199_254_740_991u64, true);
    forged.message.session = "wrong_session_01".into();
    assert!(gate.permit_profile2(&forged, 1, now, t).is_err());
    let permit = gate.permit_profile2(&first, 1, now, t).unwrap();
    executor
        .dispatch(permit, &mut gate, &source(), &first.message.action, || {
            Ok((now, t))
        })
        .unwrap();
    let delayed = t + Duration::from_millis(401);
    assert!(matches!(
        gate.permit_profile2(&packet(2, 1001, true), 1, now, delayed),
        Err("stale-input")
    ));
    assert!(executor.held());
    let fingerprint = gate.binding().helper_transport.clone();
    gate.verify_peer(&fingerprint).unwrap();
    assert!(matches!(
        gate.permit_profile2(&packet(3, 1002, true), 1, now, delayed),
        Err("stale-input")
    ));
    let release = packet(4, 1003, false);
    let permit = gate.permit_profile2(&release, 1, now, delayed).unwrap();
    executor
        .dispatch(
            permit,
            &mut gate,
            &source(),
            &release.message.action,
            || Ok((now, delayed)),
        )
        .unwrap();
    assert!(!executor.held());
    assert!(matches!(
        gate.permit_profile2(&release, 1, now, delayed),
        Err("replay")
    ));
    assert_eq!(trace.borrow().applied, 2);
}
use std::{
    cell::RefCell,
    rc::Rc,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};
#[derive(Default)]
struct Trace {
    events: Vec<String>,
    fail_at: Option<usize>,
    applied: usize,
    intent_delay: bool,
    clock_delay: u64,
    stop_on_intent: Option<Arc<AtomicBool>>,
    stop_after_apply: Option<(usize, Arc<AtomicBool>)>,
    /// Shared control: the host is using the mouse or keyboard right now.
    host_busy: bool,
}
struct Fake(Rc<RefCell<Trace>>);
impl Backend for Fake {
    fn prepare(&mut self) -> Result<(), &'static str> {
        self.0.borrow_mut().events.push("prepare".into());
        Ok(())
    }
    fn host_priority(
        &mut self,
        _: &Source,
        action: &Action,
        _: &Ledger,
    ) -> Result<(), &'static str> {
        use palisade_assist_guardian::shared_control::{HostState, admit};
        let host = HostState {
            recent: self.0.borrow().host_busy,
            ..HostState::default()
        };
        admit(action, host)
    }
    fn validate(&mut self, _: &Source, _: &Action, _: &Ledger) -> Result<(), &'static str> {
        Ok(())
    }
    fn intent(&mut self, ledger: &Ledger) -> Result<(), &'static str> {
        let mut t = self.0.borrow_mut();
        t.events.push(format!("intent:{}", ledger.snapshot().len()));
        if t.intent_delay {
            t.clock_delay = 200;
        }
        if let Some(stop) = &t.stop_on_intent {
            stop.store(true, Ordering::SeqCst);
        }
        Ok(())
    }
    fn apply(&mut self, _: &Source, action: &Action) -> Result<(), &'static str> {
        let mut t = self.0.borrow_mut();
        t.applied += 1;
        t.events.push(format!("{action:?}"));
        if let Some((count, stop)) = &t.stop_after_apply {
            if t.applied == *count {
                stop.store(true, Ordering::SeqCst);
            }
        }
        if t.fail_at == Some(t.applied) {
            return Err("partial-write");
        };
        Ok(())
    }
    fn fence(&mut self) -> Result<(), &'static str> {
        self.0.borrow_mut().events.push("fence".into());
        Ok(())
    }
    fn cleanup_allowed(&mut self) -> Result<(), &'static str> {
        self.0.borrow_mut().events.push("cleanup".into());
        Ok(())
    }
    fn finish(&mut self) {
        self.0.borrow_mut().events.push("finish".into());
    }
}
fn fixture() -> (SessionGate, SignedStreamGrant, u64, Instant) {
    fixture_with_expiry(false)
}
fn fixture_with_expiry(short: bool) -> (SessionGate, SignedStreamGrant, u64, Instant) {
    let f: Value = serde_json::from_str(include_str!(
        "../../../tests/fixtures/assist-control-v2.json"
    ))
    .unwrap();
    let e = &f["expect"];
    let now = f["now"].as_u64().unwrap();
    let t = Instant::now();
    let binding = Binding {
        session: e["session"].as_str().unwrap().into(),
        room: e["room"].as_str().unwrap().into(),
        stream: e["stream"].as_str().unwrap().into(),
        publisher_account: e["publisherAccount"].as_str().unwrap().into(),
        publisher_device: e["publisherDevice"].as_str().unwrap().into(),
        helper_account: e["helperAccount"].as_str().unwrap().into(),
        helper_device: e["helperDevice"].as_str().unwrap().into(),
        helper_transport: e["helperTransport"].as_str().unwrap().into(),
        endpoint: "endpoint_fixture_01".into(),
    };
    // Re-sign a keyboard grant with a test-only key. No production pin is accepted.
    use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
    use ed25519_dalek::{Signer, SigningKey};
    let key = SigningKey::from_bytes(&[42; 32]);
    let mut grant: SignedStreamGrant =
        serde_json::from_value(f["grants"]["valid"][1]["signed"].clone()).unwrap();
    grant.grant.capability = "control_keyboard".into();
    if short {
        grant.grant.expires_at = now + 25;
    }
    grant.signature = URL_SAFE_NO_PAD.encode(key.sign(&grant.grant.canonical()).to_bytes());
    let mut lease: SignedStreamLease =
        serde_json::from_value(f["leases"]["valid"][0]["signed"].clone()).unwrap();
    lease.signature = URL_SAFE_NO_PAD.encode(
        key.sign(&serde_json::to_vec(&lease.lease).unwrap())
            .to_bytes(),
    );
    let mut gate = SessionGate::new(key.verifying_key().to_bytes(), binding.clone(), now, 0, t);
    gate.admit(&grant, now).unwrap();
    gate.consent(&grant.grant.grant_id, now).unwrap();
    gate.verify_peer(&binding.helper_transport).unwrap();
    gate.refresh(&lease, now, t, t).unwrap();
    let _ = decode::<32>(f["issuerPublicKey"].as_str().unwrap()).unwrap();
    (gate, grant, now, t)
}
fn source() -> Source {
    Source {
        x: 0,
        y: 0,
        width: 800,
        height: 600,
        generation: 1,
    }
}
fn add_resource(
    gate: &mut SessionGate,
    input: &SignedStreamGrant,
    now: u64,
    t: Instant,
) -> SignedStreamGrant {
    use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
    use ed25519_dalek::{Signer, SigningKey};
    let key = SigningKey::from_bytes(&[42; 32]);
    let mut resource = input.clone();
    resource.grant.capability = "clipboard_to_host".into();
    resource.grant.endpoint = None;
    resource.grant.generation += 1;
    resource.grant.grant_id = "clipboard_fixture_01".into();
    resource.grant.nonce = "clipboard_fixture_nonce_01".into();
    resource.signature = URL_SAFE_NO_PAD.encode(key.sign(&resource.grant.canonical()).to_bytes());
    gate.admit(&resource, now).unwrap();
    gate.consent(&resource.grant.grant_id, now).unwrap();
    let fixtures: Value = serde_json::from_str(include_str!(
        "../../../tests/fixtures/assist-control-v2.json"
    ))
    .unwrap();
    let mut lease: SignedStreamLease =
        serde_json::from_value(fixtures["leases"]["valid"][0]["signed"].clone()).unwrap();
    lease.lease.issued_at += 1;
    lease.lease.expires_at += 1;
    lease.lease.generation = resource.grant.generation;
    lease.lease.grants.push(resource.grant.grant_id.clone());
    lease.lease.grants.sort();
    lease.signature = URL_SAFE_NO_PAD.encode(
        key.sign(&serde_json::to_vec(&lease.lease).unwrap())
            .to_bytes(),
    );
    gate.refresh(&lease, now, t, t).unwrap();
    resource
}
fn message(
    g: &SignedStreamGrant,
    kind: &str,
    fields: Value,
) -> palisade_assist_guardian::input::Message {
    let mut m = json!({"p":"palisade.assist.control","v":2,"session":g.grant.session,"grant":g.grant.grant_id,"gen":g.grant.generation,"seq":0,"kind":kind});
    for (k, v) in fields.as_object().unwrap() {
        m[k] = v.clone()
    }
    parse(&m.to_string()).unwrap()
}
#[test]
fn intent_is_acknowledged_before_down_and_failure_fences_before_release() {
    let (mut gate, g, now, t) = fixture();
    let m = message(&g, "shortcut", json!({"name":"copy"}));
    let permit = gate.permit(&m, 1, now, t).unwrap();
    let state = Rc::new(RefCell::new(Trace {
        fail_at: Some(2),
        ..Trace::default()
    }));
    let mut executor = Executor::new(Fake(state.clone()), Arc::new(AtomicBool::new(false)), true);
    assert!(
        executor
            .dispatch(permit, &mut gate, &source(), &m.action, || Ok((now, t)))
            .is_err()
    );
    assert!(!gate.ended());
    assert!(
        gate.authorize(&g.grant.grant_id, "control_keyboard", now, t)
            .is_err()
    );
    assert!(!executor.held());
    let trace = &state.borrow().events;
    let down = trace.iter().position(|s| s.contains("down: true")).unwrap();
    assert!(trace[..down].iter().any(|s| s == "intent:1"));
    let fence = trace.iter().position(|s| s == "fence").unwrap();
    let up = trace
        .iter()
        .position(|s| s.contains("down: false"))
        .unwrap();
    assert!(fence < up);
    assert_eq!(trace.last().unwrap(), "finish");
}
#[test]
fn idle_keyboard_expiry_fences_and_releases_held_keys_without_another_packet() {
    let (mut gate, g, now, t) = fixture_with_expiry(true);
    let m = message(&g, "key", json!({"code":"ControlLeft","down":true}));
    let permit = gate.permit(&m, 1, now, t).unwrap();
    let trace = Rc::new(RefCell::new(Trace::default()));
    let mut executor = Executor::new(Fake(trace.clone()), Arc::new(AtomicBool::new(false)), true);
    executor
        .dispatch(permit, &mut gate, &source(), &m.action, || Ok((now, t)))
        .unwrap();
    assert!(executor.held());
    assert!(
        executor
            .heartbeat(
                &mut gate,
                &source(),
                now + 25,
                t + Duration::from_millis(25)
            )
            .is_err()
    );
    assert!(!executor.held());
    let events = &trace.borrow().events;
    let fence = events.iter().position(|e| e == "fence").unwrap();
    let up = events
        .iter()
        .position(|e| e.contains("down: false"))
        .unwrap();
    assert!(fence < up);
}
#[test]
fn dropping_an_active_executor_fences_before_releasing_its_mirrored_input() {
    let (mut gate, g, now, t) = fixture();
    let m = message(&g, "key", json!({"code":"ControlLeft","down":true}));
    let permit = gate.permit(&m, 1, now, t).unwrap();
    let trace = Rc::new(RefCell::new(Trace::default()));
    let mut executor = Executor::new(Fake(trace.clone()), Arc::new(AtomicBool::new(false)), true);
    executor
        .dispatch(permit, &mut gate, &source(), &m.action, || Ok((now, t)))
        .unwrap();
    drop(executor);
    let events = &trace.borrow().events;
    let fence = events.iter().position(|e| e == "fence").unwrap();
    let up = events
        .iter()
        .position(|e| e.contains("down: false"))
        .unwrap();
    assert!(fence < up);
}
#[test]
fn blocking_intent_cannot_outlive_the_one_shot_permit() {
    let (mut gate, g, now, t) = fixture();
    let m = message(&g, "key", json!({"code":"ControlLeft","down":true}));
    let permit = gate.permit(&m, 1, now, t).unwrap();
    let state = Rc::new(RefCell::new(Trace {
        intent_delay: true,
        ..Trace::default()
    }));
    let mut executor = Executor::new(Fake(state.clone()), Arc::new(AtomicBool::new(false)), true);
    assert!(
        executor
            .dispatch(permit, &mut gate, &source(), &m.action, || {
                let delta = state.borrow().clock_delay;
                Ok((now + delta, t + Duration::from_millis(delta)))
            })
            .is_err()
    );
    assert!(
        !state
            .borrow()
            .events
            .iter()
            .any(|s| s.contains("down: true"))
    );
    assert!(!gate.ended());
    assert!(
        gate.authorize(&g.grant.grant_id, "control_keyboard", now, t)
            .is_err()
    );
}
#[test]
fn session_stop_during_intent_refuses_down_and_fences_before_owned_release() {
    let (mut gate, g, now, t) = fixture();
    let m = message(&g, "key", json!({"code":"ControlLeft","down":true}));
    let permit = gate.permit(&m, 1, now, t).unwrap();
    let stop = Arc::new(AtomicBool::new(false));
    let state = Rc::new(RefCell::new(Trace {
        stop_on_intent: Some(stop.clone()),
        ..Trace::default()
    }));
    let mut executor = Executor::new(Fake(state.clone()), Arc::new(AtomicBool::new(false)), true)
        .with_session_stop(stop);
    assert!(
        executor
            .dispatch(permit, &mut gate, &source(), &m.action, || Ok((now, t)))
            .is_err()
    );
    assert!(!executor.held());
    let events = &state.borrow().events;
    assert!(!events.iter().any(|s| s.contains("down: true")));
    let fence = events.iter().position(|s| s == "fence").unwrap();
    let up = events
        .iter()
        .position(|s| s.contains("down: false"))
        .unwrap();
    assert!(fence < up);
}
#[test]
fn session_stop_between_shortcut_steps_allows_only_fenced_releases() {
    let (mut gate, g, now, t) = fixture();
    let m = message(&g, "shortcut", json!({"name":"copy"}));
    let permit = gate.permit(&m, 1, now, t).unwrap();
    let stop = Arc::new(AtomicBool::new(false));
    let state = Rc::new(RefCell::new(Trace {
        stop_after_apply: Some((1, stop.clone())),
        ..Trace::default()
    }));
    let mut executor = Executor::new(Fake(state.clone()), Arc::new(AtomicBool::new(false)), true)
        .with_session_stop(stop);
    assert!(
        executor
            .dispatch(permit, &mut gate, &source(), &m.action, || Ok((now, t)))
            .is_err()
    );
    assert!(!executor.held());
    let events = &state.borrow().events;
    assert_eq!(
        events.iter().filter(|s| s.contains("down: true")).count(),
        1
    );
    let fence = events.iter().position(|s| s == "fence").unwrap();
    assert!(events[fence..].iter().all(|s| !s.contains("down: true")));
}
#[test]
fn session_stop_during_single_down_cleans_before_dispatch_returns() {
    let (mut gate, g, now, t) = fixture();
    let m = message(&g, "key", json!({"code":"ControlLeft","down":true}));
    let permit = gate.permit(&m, 1, now, t).unwrap();
    let stop = Arc::new(AtomicBool::new(false));
    let state = Rc::new(RefCell::new(Trace {
        stop_after_apply: Some((1, stop.clone())),
        ..Trace::default()
    }));
    let mut executor = Executor::new(Fake(state.clone()), Arc::new(AtomicBool::new(false)), true)
        .with_session_stop(stop);
    assert!(
        executor
            .dispatch(permit, &mut gate, &source(), &m.action, || Ok((now, t)))
            .is_err()
    );
    assert!(!executor.held());
    let events = &state.borrow().events;
    let fence = events.iter().position(|s| s == "fence").unwrap();
    let up = events
        .iter()
        .position(|s| s.contains("down: false"))
        .unwrap();
    assert!(fence < up);
}
#[test]
fn an_unowned_up_cannot_release_host_input() {
    let (mut gate, g, now, t) = fixture();
    let m = message(&g, "key", json!({"code":"ControlLeft","down":false}));
    let permit = gate.permit(&m, 1, now, t).unwrap();
    let state = Rc::new(RefCell::new(Trace::default()));
    let mut executor = Executor::new(Fake(state.clone()), Arc::new(AtomicBool::new(false)), true);
    executor
        .dispatch(permit, &mut gate, &source(), &m.action, || Ok((now, t)))
        .unwrap();
    assert_eq!(state.borrow().applied, 0);
}
#[test]
fn default_disabled_executor_never_calls_the_sink() {
    let (mut gate, g, now, t) = fixture();
    let m = message(&g, "key", json!({"code":"KeyA","down":true}));
    let permit = gate.permit(&m, 1, now, t).unwrap();
    let state = Rc::new(RefCell::new(Trace::default()));
    let mut executor = Executor::new(Fake(state.clone()), Arc::new(AtomicBool::new(false)), false);
    assert!(
        executor
            .dispatch(permit, &mut gate, &source(), &m.action, || Ok((now, t)))
            .is_err()
    );
    assert_eq!(state.borrow().applied, 0);
}
#[test]
fn permits_are_bound_to_the_original_gate_and_action() {
    let (mut first, g, now, t) = fixture();
    let m = message(&g, "key", json!({"code":"KeyA","down":true}));
    let permit = first.permit(&m, 1, now, t).unwrap();
    let (mut second, _, _, _) = fixture();
    assert!(second.validate_permit(&permit, 1, now, t).is_err());
    assert!(!permit.matches(&Action::Key {
        code: "KeyB".into(),
        down: true
    }));
}
#[test]
fn input_failure_releases_owned_keys_without_revoking_independent_resources() {
    let (mut gate, g, now, t) = fixture();
    let resource = add_resource(&mut gate, &g, now, t);
    let m = message(&g, "shortcut", json!({"name":"copy"}));
    let permit = gate.permit(&m, 1, now, t).unwrap();
    let trace = Rc::new(RefCell::new(Trace {
        fail_at: Some(2),
        ..Trace::default()
    }));
    let mut executor = Executor::new(Fake(trace), Arc::new(AtomicBool::new(false)), true);
    assert!(
        executor
            .dispatch(permit, &mut gate, &source(), &m.action, || Ok((now, t)))
            .is_err()
    );
    assert!(!gate.ended());
    assert!(!executor.held());
    gate.authorize(&resource.grant.grant_id, "clipboard_to_host", now, t)
        .unwrap();
    assert!(gate.consent(&g.grant.grant_id, now).is_err());
    assert!(gate.admit(&g, now).is_err());
    assert!(gate.permit(&m, 1, now, t).is_err());
}
#[test]
fn resource_revocation_does_not_invalidate_an_authorized_input_permit() {
    let (mut gate, g, now, t) = fixture();
    let resource = add_resource(&mut gate, &g, now, t);
    let m = message(&g, "key", json!({"code":"ControlLeft","down":true}));
    let permit = gate.permit(&m, 1, now, t).unwrap();
    gate.revoke(&resource.grant.grant_id);
    assert!(
        gate.authorize(&resource.grant.grant_id, "clipboard_to_host", now, t)
            .is_err()
    );
    gate.validate_permit(&permit, 1, now, t).unwrap();
    let trace = Rc::new(RefCell::new(Trace::default()));
    let mut executor = Executor::new(Fake(trace), Arc::new(AtomicBool::new(false)), true);
    executor
        .dispatch(permit, &mut gate, &source(), &m.action, || Ok((now, t)))
        .unwrap();
    executor.heartbeat(&mut gate, &source(), now, t).unwrap();
    assert!(executor.held());
    gate.suspend_input();
    assert!(executor.heartbeat(&mut gate, &source(), now, t).is_err());
    assert!(!executor.held());
    assert!(!gate.ended());
}
