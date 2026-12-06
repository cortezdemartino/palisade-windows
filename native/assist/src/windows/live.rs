//! Non-authorizing live-channel foundation. Reader/watchdog never wait for
//! ordinary dispatch, stdout, UI or HTTPS. No StreamRuntime can be started here.
use super::parent::Parent;
use crate::{
    framing::{read_bounded, write_bounded},
    guard::Watchdog,
    live::{
        Command, Ingress, MAX_FRAME, ORDINARY_CAPACITY, OUTPUT_CAPACITY, PROTOCOL, Reply, Response,
        Signals,
    },
};
use std::{
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    thread,
    time::{Duration, Instant},
};
struct Output {
    response: Response,
    delivered: Option<mpsc::SyncSender<Result<(), &'static str>>>,
}
/// Fixed no-authority process fixture also used against the actual release
/// executable. cargo test alone does not prove its panic strategy.
pub fn cleanup_probe(parent_pid: u32) -> Result<(), &'static str> {
    let _parent = Parent::validate(parent_pid, true)?;
    struct Payload;
    impl Drop for Payload {
        fn drop(&mut self) {
            panic!("intentional cleanup probe payload");
        }
    }
    let failed = crate::cleanup::RetainedWorker::new(thread::spawn(|| {
        std::panic::panic_any(Payload);
    }));
    if failed.join() != Err("cleanup-worker-panicked")
        || failed.join() != Err("cleanup-worker-panicked")
    {
        return Err("cleanup-probe-failed");
    }
    let later = crate::cleanup::RetainedWorker::new(thread::spawn(|| Ok(())));
    later.join()?;
    let bytes = serde_json::to_vec(&serde_json::json!({"protocol":"palisade.assist.cleanup-probe","version":1,
        "authority":"none","synthetic":true,"panic":"retained-failure","retry":"retained-failure","later":"joined"})).map_err(|_| "invalid-response")?;
    crate::framing::write_frame(&mut std::io::stdout().lock(), &bytes)
        .map_err(|_| "live-pipe-failed")
}
fn emit(
    output: &mpsc::SyncSender<Output>,
    sequence: u32,
    result: Reply,
    signals: &Signals,
) -> Result<(), &'static str> {
    output
        .try_send(Output {
            response: Response { sequence, result },
            delivered: None,
        })
        .map_err(|_| {
            signals.fail();
            "live-output-full"
        })
}
pub fn run(parent_pid: u32, probe: bool) -> Result<(), &'static str> {
    run_inner(parent_pid, probe, None, false, None)
}
pub(crate) fn run_owned(
    parent_pid: u32,
    probe: bool,
    tree: super::process_tree::InheritedTree,
) -> Result<(), &'static str> {
    run_inner(parent_pid, probe, Some(tree), false, None)
}
pub(crate) fn run_endpoint(
    parent_pid: u32,
    probe: bool,
    tree: super::process_tree::InheritedTree,
    custody: Arc<super::process_input::custody::Client>,
) -> Result<(), &'static str> {
    run_inner(parent_pid, probe, Some(tree), true, Some(custody))
}
fn run_inner(
    parent_pid: u32,
    probe: bool,
    tree: Option<super::process_tree::InheritedTree>,
    endpoint: bool,
    custody: Option<Arc<super::process_input::custody::Client>>,
) -> Result<(), &'static str> {
    let owned = tree.is_some();
    let stop_reader = tree.as_ref().map(|tree| tree.stop_reader()).transpose()?;
    let parent = if owned {
        Parent::validate_executor(parent_pid, probe)?
    } else {
        Parent::validate(parent_pid, probe)?
    };
    let signals = Arc::new(Signals::default());
    let live_stop = match &tree {
        Some(tree) => crate::cancellation::SessionStop::monitored(
            signals.cancellation(),
            Arc::new(super::process_stop::ProcessStop::retain(&parent, tree)?),
        ),
        None => signals.cancellation().into(),
    };
    let mut native_endpoint = endpoint.then(|| {
        super::endpoint::Endpoint::with_custody(probe, signals.cancellation(), custody)
            .monitored(live_stop.clone())
    });
    let safety = native_endpoint.as_ref().map(|endpoint| endpoint.safety());
    let finished = Arc::new(AtomicBool::new(false));
    let guard = Arc::new(Mutex::new(Watchdog::new(
        Arc::new(AtomicBool::new(false)),
        super::lease::now()?,
        Instant::now(),
    )));
    let (output, outgoing) = mpsc::sync_channel::<Output>(if endpoint {
        crate::live::ENDPOINT_OUTPUT_CAPACITY
    } else {
        OUTPUT_CAPACITY
    });
    let writer_signals = signals.clone();
    thread::spawn(move || {
        let mut pipe = std::io::stdout().lock();
        for item in outgoing {
            let outcome = serde_json::to_vec(&item.response)
                .map_err(|_| "invalid-response")
                .and_then(|bytes| {
                    write_bounded(&mut pipe, &bytes, MAX_FRAME).map_err(|_| "live-pipe-failed")
                });
            if outcome.is_err() {
                writer_signals.fail();
            }
            if let Some(delivered) = item.delivered {
                let _ = delivered.send(outcome);
            }
            if outcome.is_err() {
                break;
            }
        }
    });
    let watch_signals = signals.clone();
    let watch_guard = guard.clone();
    let watch_finished = finished.clone();
    let watch_stop = live_stop.clone();
    let watcher = thread::spawn(move || {
        while !watch_finished.load(Ordering::SeqCst) {
            thread::sleep(Duration::from_millis(25));
            if watch_stop.is_stopped() {
                watch_signals.revoke();
            }
            if super::lease::now()
                .and_then(|wall| {
                    watch_guard
                        .lock()
                        .map_err(|_| "watchdog")
                        .map(|mut g| g.check(wall, Instant::now(), parent.alive()))
                })
                .unwrap_or(true)
            {
                watch_signals.fail();
            }
        }
    });
    let (ordinary, receive) = mpsc::sync_channel(ORDINARY_CAPACITY);
    let (peer_send, peer_receive) = mpsc::sync_channel::<crate::live::Request>(ORDINARY_CAPACITY);
    let peer_safety = safety.clone();
    let peer_signals = signals.clone();
    let peer_output = output.clone();
    let peer_worker =
        crate::cleanup::RetainedWorker::new(thread::spawn(move || -> Result<(), &'static str> {
            while !peer_signals.revoked() {
                let request = match peer_receive.recv_timeout(Duration::from_millis(10)) {
                    Ok(request) => request,
                    Err(mpsc::RecvTimeoutError::Timeout) => continue,
                    Err(_) => break,
                };
                if peer_signals.revoked() {
                    break;
                }
                let Command::Peer {
                    document,
                    operation,
                } = request.command
                else {
                    return Err("invalid-peer-dispatch");
                };
                let answer = peer_safety
                    .as_ref()
                    .ok_or("endpoint-unavailable")?
                    .peer(document, operation);
                emit(
                    &peer_output,
                    request.sequence,
                    Reply::Peer { document, answer },
                    &peer_signals,
                )?;
            }
            Ok(())
        }));
    let shutdown = Arc::new(Mutex::new(None));
    let read_shutdown = shutdown.clone();
    let read_signals = signals.clone();
    let read_output = output.clone();
    let read_stop = live_stop.clone();
    thread::spawn(move || {
        let mut input = std::io::stdin().lock();
        let mut ingress = if endpoint {
            Ingress::endpoint(probe)
        } else if owned {
            Ingress::owned(probe)
        } else {
            Ingress::new(probe)
        };
        let outcome = (|| {
            loop {
                let bytes = read_bounded(&mut input, MAX_FRAME)
                    .map_err(|_| "live-frame")?
                    .ok_or("live-eof")?;
                let request = ingress.accept(&bytes, &read_signals)?;
                if read_stop.is_stopped() && !matches!(request.command, Command::Shutdown {}) {
                    // The monitor signals Stop before forwarding Shutdown.
                    // Validate sequence/grammar, discard earlier queued work,
                    // and retain urgent terminal ingress for its cleanup metadata.
                    continue;
                }
                match &request.command {
                    Command::CancelNative { target } => {
                        let cancelled = safety
                            .as_ref()
                            .ok_or("endpoint-unavailable")?
                            .cancel_request(*target)?;
                        emit(
                            &read_output,
                            request.sequence,
                            Reply::CancelNative { cancelled },
                            &read_signals,
                        )?;
                    }
                    Command::Peer {
                        document,
                        operation: crate::peer::Operation::Close { session, attempt },
                    } => {
                        let answer = safety
                            .as_ref()
                            .ok_or("endpoint-unavailable")?
                            .close_peer(*document, session, attempt);
                        emit(
                            &read_output,
                            request.sequence,
                            Reply::Peer {
                                document: *document,
                                answer,
                            },
                            &read_signals,
                        )?;
                    }
                    Command::Extension {
                        document,
                        version,
                        operation,
                    } if operation.safety() => {
                        let answer = safety
                            .as_ref()
                            .ok_or("endpoint-unavailable")?
                            .extension_safety(*document, *version, operation);
                        emit(
                            &read_output,
                            request.sequence,
                            Reply::Extension {
                                document: *document,
                                answer,
                            },
                            &read_signals,
                        )?;
                    }
                    Command::Peer { .. } => {
                        peer_send.try_send(request).map_err(|_| "peer-queue-full")?
                    }
                    Command::Hello { challenge, .. } => {
                        guard
                            .lock()
                            .map_err(|_| "watchdog")?
                            .handshake(Instant::now())?;
                        emit(
                            &read_output,
                            request.sequence,
                            Reply::Hello {
                                protocol: PROTOCOL,
                                version: if endpoint {
                                    3
                                } else if owned {
                                    2
                                } else {
                                    1
                                },
                                challenge: challenge.clone(),
                                mode: if endpoint {
                                    "endpoint-coordinator"
                                } else if owned {
                                    "tree-coordinator"
                                } else if probe {
                                    "live-probe"
                                } else {
                                    "live"
                                },
                                native_input: false,
                                cleanup_scope: if endpoint {
                                    "endpoint-only"
                                } else {
                                    "channel-only"
                                },
                            },
                            &read_signals,
                        )?;
                    }
                    Command::Pulse {} => {
                        guard.lock().map_err(|_| "watchdog")?.touch(Instant::now());
                        emit(&read_output, request.sequence, Reply::Pulse, &read_signals)?;
                    }
                    Command::CaptureHealth {
                        document,
                        operation,
                    } if endpoint => {
                        let live = !read_signals.revoked()
                            && safety
                                .as_ref()
                                .is_some_and(|safety| safety.capture_live(*document, operation));
                        emit(
                            &read_output,
                            request.sequence,
                            Reply::CaptureHealth { live },
                            &read_signals,
                        )?;
                    }
                    Command::InspectLocalIce { .. } if endpoint => {
                        // Validated and answered by the independently scheduled
                        // root inspector. Consume its sequence, no ordinary work.
                    }
                    Command::Shutdown {} => {
                        // Ingress has already revoked, before either lock or dispatch.
                        *read_shutdown.lock().map_err(|_| "live-state")? = Some((
                            request.sequence,
                            ingress.challenge().ok_or("handshake-required")?.to_owned(),
                        ));
                        read_signals.shutdown();
                        return Ok::<(), &'static str>(());
                    }
                    Command::Native {
                        document,
                        operation:
                            crate::endpoint::Operation::CaptureStop { .. }
                            | crate::endpoint::Operation::CaptureCancel { .. },
                    } => {
                        // The root has already signaled the exact source event.
                        // A blocked ordinary worker cannot delay cancellation.
                        emit(
                            &read_output,
                            request.sequence,
                            Reply::Native {
                                document: *document,
                                answer: crate::endpoint::Answer::ok(serde_json::json!({})),
                            },
                            &read_signals,
                        )?;
                    }
                    Command::Native {
                        document,
                        operation: crate::endpoint::Operation::PeerClose { session },
                    } => {
                        safety
                            .as_ref()
                            .ok_or("endpoint-unavailable")?
                            .close_input(*document, session)?;
                        emit(
                            &read_output,
                            request.sequence,
                            Reply::Native {
                                document: *document,
                                answer: crate::endpoint::Answer::ok(serde_json::json!({})),
                            },
                            &read_signals,
                        )?;
                    }
                    _ => {
                        let scope = match &request.command {
                            Command::ResourceText {
                                document, session, ..
                            }
                            | Command::PeerIce {
                                document, session, ..
                            }
                            | Command::ResourceSession {
                                document, session, ..
                            } => Some(
                                safety
                                    .as_ref()
                                    .ok_or("endpoint-unavailable")?
                                    .register_request(request.sequence, *document, session)?,
                            ),
                            Command::Native {
                                document,
                                operation: crate::endpoint::Operation::GrantOffer { session, .. },
                            } => Some(
                                safety
                                    .as_ref()
                                    .ok_or("endpoint-unavailable")?
                                    .register_request(request.sequence, *document, session)?,
                            ),
                            _ => None,
                        };
                        ordinary
                            .try_send((request, scope))
                            .map_err(|_| "live-queue-full")?;
                    }
                }
            }
        })();
        if outcome.is_err() {
            read_signals.fail();
        }
    });
    let outcome = (|| {
        while !signals.closing() {
            if let Some(endpoint) = &mut native_endpoint {
                endpoint.poll();
            }
            let (request, scope) = match receive.recv_timeout(Duration::from_millis(10)) {
                Ok(request) => request,
                Err(mpsc::RecvTimeoutError::Timeout) => continue,
                Err(_) => {
                    if !signals.closing() {
                        signals.fail();
                    }
                    break;
                }
            };
            if live_stop.is_stopped() {
                // Shutdown revokes before publishing its terminal metadata.
                // Discard queued ordinary work while the urgent reader finishes;
                // revocation is not itself a channel-cleanup failure.
                continue;
            }
            match request.command {
                Command::ResourceText {
                    document,
                    session,
                    attempt,
                    operation,
                } => {
                    let answer = native_endpoint
                        .as_mut()
                        .ok_or("endpoint-unavailable")?
                        .resource_text(
                            document,
                            &session,
                            &attempt,
                            operation,
                            scope.as_ref().ok_or("request-scope-required")?,
                        );
                    emit(
                        &output,
                        request.sequence,
                        Reply::ResourceText { document, answer },
                        &signals,
                    )?;
                }
                Command::PeerIce {
                    document,
                    session,
                    attempt,
                } => {
                    let answer = native_endpoint
                        .as_mut()
                        .ok_or("endpoint-unavailable")?
                        .peer_ice(
                            document,
                            &session,
                            &attempt,
                            scope.as_ref().ok_or("request-scope-required")?,
                        );
                    emit(
                        &output,
                        request.sequence,
                        Reply::PeerIce { document, answer },
                        &signals,
                    )?;
                }

                Command::ResourceSession {
                    document,
                    session,
                    grant_id,
                } => {
                    let answer = native_endpoint
                        .as_mut()
                        .ok_or("endpoint-unavailable")?
                        .resource_session(
                            document,
                            &session,
                            &grant_id,
                            scope.as_ref().ok_or("request-scope-required")?,
                        );
                    emit(
                        &output,
                        request.sequence,
                        Reply::ResourceSession { document, answer },
                        &signals,
                    )?;
                }
                Command::Extension {
                    document,
                    version,
                    operation,
                } => {
                    let answer = native_endpoint
                        .as_mut()
                        .ok_or("endpoint-unavailable")?
                        .extension(document, version, operation);
                    emit(
                        &output,
                        request.sequence,
                        Reply::Extension { document, answer },
                        &signals,
                    )?;
                }
                Command::CaptureSetup { enabled } => {
                    let enabled = native_endpoint
                        .as_mut()
                        .ok_or("endpoint-unavailable")?
                        .configure_capture(enabled);
                    emit(
                        &output,
                        request.sequence,
                        Reply::CaptureSetup { enabled },
                        &signals,
                    )?;
                }
                Command::CaptureSource {
                    document,
                    selection,
                } => {
                    let accepted = native_endpoint
                        .as_mut()
                        .ok_or("endpoint-unavailable")?
                        .select_capture(document, selection);
                    emit(
                        &output,
                        request.sequence,
                        Reply::CaptureSource { accepted },
                        &signals,
                    )?;
                }
                Command::Native {
                    document,
                    operation,
                } => {
                    let answer = native_endpoint
                        .as_mut()
                        .ok_or("endpoint-unavailable")?
                        .dispatch_request(document, operation, scope.as_ref());
                    emit(
                        &output,
                        request.sequence,
                        Reply::Native { document, answer },
                        &signals,
                    )?;
                }
                Command::Status {} => emit(
                    &output,
                    request.sequence,
                    Reply::Status {
                        state: if signals.revoked() {
                            "revoked"
                        } else {
                            "inactive"
                        },
                        authority: "none",
                    },
                    &signals,
                )?,
                Command::ProbeWait { milliseconds } => {
                    let started = Instant::now();
                    while started.elapsed() < Duration::from_millis(u64::from(milliseconds))
                        && !signals.revoked()
                    {
                        thread::sleep(Duration::from_millis(5));
                    }
                    if !signals.revoked() {
                        emit(&output, request.sequence, Reply::ProbeWait, &signals)?;
                    }
                }
                Command::ProbeExecutor { release } if probe && endpoint => {
                    let pid = native_endpoint
                        .as_mut()
                        .ok_or("endpoint-required")?
                        .probe_executor(release)?;
                    emit(
                        &output,
                        request.sequence,
                        Reply::ProbeExecutor {
                            pid,
                            coordinator: std::process::id(),
                            released: release,
                        },
                        &signals,
                    )?;
                }
                Command::ProbeExecutorCancel {} if probe && endpoint => {
                    let pid = native_endpoint
                        .as_mut()
                        .ok_or("endpoint-required")?
                        .probe_cancel_executor()?;
                    emit(
                        &output,
                        request.sequence,
                        Reply::ProbeExecutorCancel {
                            pid,
                            coordinator: std::process::id(),
                        },
                        &signals,
                    )?;
                }
                Command::ProbeDescendant { milliseconds } if probe && owned => {
                    let mut child = std::process::Command::new(
                        std::env::current_exe().map_err(|_| "helper-image")?,
                    )
                    .args([
                        "--tree-release-probe",
                        &std::process::id().to_string(),
                        &milliseconds.to_string(),
                    ])
                    .stdin(std::process::Stdio::piped())
                    .stdout(std::process::Stdio::piped())
                    .stderr(std::process::Stdio::null())
                    .spawn()
                    .map_err(|_| "tree-probe-launch")?;
                    let ready =
                        crate::framing::read_frame(child.stdout.as_mut().ok_or("tree-probe-pipe")?)
                            .map_err(|_| "tree-probe-pipe")?
                            .ok_or("tree-probe-pipe")?;
                    if ready != b"tree-release-probe-ready" {
                        return Err("tree-probe-pipe");
                    }
                    thread::spawn(move || child.wait());
                    emit(&output, request.sequence, Reply::ProbeDescendant, &signals)?;
                }
                Command::ProbeStopHolder {} if probe && owned => {
                    let event = stop_reader
                        .as_ref()
                        .ok_or("tree-stop-reader")?
                        .try_clone()
                        .map_err(|_| "tree-stop-reader")?;
                    let mut child = std::process::Command::new(
                        std::env::current_exe().map_err(|_| "helper-image")?,
                    )
                    .args(["--tree-stop-probe", &std::process::id().to_string()])
                    .stdin(std::process::Stdio::piped())
                    .stdout(std::process::Stdio::piped())
                    .stderr(std::process::Stdio::from(std::fs::File::from(event)))
                    .spawn()
                    .map_err(|_| "tree-probe-launch")?;
                    let ready =
                        crate::framing::read_frame(child.stdout.as_mut().ok_or("tree-probe-pipe")?)
                            .map_err(|_| "tree-probe-pipe")?
                            .ok_or("tree-probe-pipe")?;
                    if ready != b"tree-stop-probe-ready" {
                        return Err("tree-probe-pipe");
                    }
                    let pid = child.id();
                    thread::spawn(move || child.wait());
                    emit(
                        &output,
                        request.sequence,
                        Reply::ProbeStopHolder {
                            pid,
                            coordinator: std::process::id(),
                        },
                        &signals,
                    )?;
                }
                _ => return Err("invalid-dispatch"),
            }
        }
        // No sessions/children are admitted in this revision. Active-resource
        // cleanup and crash-surviving ownership must precede a broader proof.
        signals.revoke();
        // Attempt every retained owner even if another join failed/panicked.
        // Either failure is sticky and forbids a terminal success response.
        let peer_joined = crate::cleanup::attempt(|| peer_worker.join());
        let endpoint_cleaned = crate::cleanup::attempt(|| match &mut native_endpoint {
            Some(endpoint) => endpoint.cleanup(),
            None => Ok(()),
        });
        peer_joined.and(endpoint_cleaned)?;
        if signals.failed() {
            return Err("live-failed");
        }
        let (sequence, challenge) = shutdown
            .lock()
            .map_err(|_| "live-state")?
            .take()
            .ok_or("live-failed")?;
        let (delivered, confirmation) = mpsc::sync_channel(1);
        output
            .try_send(Output {
                response: Response {
                    sequence,
                    result: Reply::CleanupComplete {
                        challenge,
                        scope: if endpoint {
                            "endpoint-only"
                        } else {
                            "channel-only"
                        },
                    },
                },
                delivered: Some(delivered),
            })
            .map_err(|_| "live-output-full")?;
        // Backpressure cannot cause an unproven success. There is no force-exit
        // timeout; the parent drains stdout while its lifecycle holder waits.
        confirmation.recv().map_err(|_| "live-output-failed")??;
        if signals.failed() {
            return Err("live-failed");
        }
        Ok(())
    })();
    signals.revoke();
    let peer_joined = crate::cleanup::attempt(|| peer_worker.join());
    let endpoint_cleaned = crate::cleanup::attempt(|| match &mut native_endpoint {
        Some(endpoint) => endpoint.cleanup(),
        None => Ok(()),
    });
    finished.store(true, Ordering::SeqCst);
    watcher.join().map_err(|_| "live-watchdog-failed")?;
    outcome.and(peer_joined).and(endpoint_cleaned)
}
