use super::*;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use zeroize::Zeroizing;

#[derive(Default)]
pub(super) struct Registry {
    modes: Mutex<BTreeMap<String, Arc<Mode>>>,
    off: Mutex<Option<Off>>,
    remote: Mutex<Option<(String, String)>>,
    cleanup_failed: AtomicBool,
}
struct Off {
    id: String,
    attempt: String,
    packet: Option<String>,
}
struct Mode {
    grant: crate::stream::StreamGrant,
    attempt: String,
    stopped: Arc<AtomicBool>,
    scope: crate::cancellation::SessionStop,
    dirty: AtomicBool,
    remote_on: AtomicBool,
    state: Mutex<State>,
}
#[derive(Default)]
struct State {
    ready: bool,
    announced: bool,
    packet: Option<Zeroizing<String>>,
    last_send: Option<(Instant, [u8; 32])>,
    received: Option<[u8; 32]>,
    worker: Option<crate::cleanup::RetainedWorker>,
}
impl Registry {
    fn get(&self, id: &str) -> Option<Arc<Mode>> {
        self.modes.lock().ok()?.get(id).cloned()
    }
    pub(super) fn disable(&self, id: &str) -> bool {
        self.get(id).is_some_and(|mode| {
            mode.stopped.store(true, Ordering::SeqCst);
            if mode.grant.capability == "clipboard_to_guest"
                && let Ok(mut off) = self.off.lock()
            {
                *off = Some(Off {
                    id: id.into(),
                    attempt: mode.attempt.clone(),
                    packet: None,
                });
            }
            true
        })
    }
    pub(super) fn has_packet(&self, value: &str) -> bool {
        self.off
            .lock()
            .is_ok_and(|off| off.as_ref().and_then(|off| off.packet.as_deref()) == Some(value))
            || self.modes.lock().is_ok_and(|modes| {
                modes.values().any(|mode| {
                    mode.state.lock().is_ok_and(|state| {
                        state
                            .packet
                            .as_ref()
                            .is_some_and(|packet| packet.as_str() == value)
                    })
                })
            })
    }
    pub(super) fn harvest(&self) {
        let mut retired = Vec::new();
        if let Ok(mut modes) = self.modes.lock() {
            modes.retain(|_, mode| {
                if mode.scope.is_stopped() {
                    mode.stopped.store(true, Ordering::SeqCst);
                    retired.push(mode.clone());
                    return false;
                }
                true
            });
        }
        for mode in retired {
            match mode.state.lock() {
                Ok(mut state) => {
                    state.packet = None;
                    if let Some(worker) = state.worker.take()
                        && worker.join().is_err()
                    {
                        self.cleanup_failed.store(true, Ordering::SeqCst);
                    }
                }
                Err(_) => self.cleanup_failed.store(true, Ordering::SeqCst),
            }
        }
    }
    pub(super) fn cleanup_failed(&self) -> bool {
        self.cleanup_failed.load(Ordering::SeqCst)
    }
    pub(super) fn stop_all(&self) {
        if let Ok(modes) = self.modes.lock() {
            for mode in modes.values() {
                mode.stopped.store(true, Ordering::SeqCst);
            }
        }
        self.harvest();
        if let Ok(mut off) = self.off.lock() {
            *off = None;
        }
        if let Ok(mut remote) = self.remote.lock() {
            *remote = None;
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Announcement {
    p: String,
    v: u8,
    kind: String,
    session: String,
    grant: String,
    #[serde(rename = "gen")]
    generation: u64,
    seq: u64,
    state: String,
}

impl StreamRuntime {
    pub(super) fn enable_clipboard_sync(
        &mut self,
        attempt: &str,
        id: &str,
        cancel: Arc<AtomicBool>,
    ) -> Result<serde_json::Value, &'static str> {
        self.sync.harvest();
        let peer = self.peer_handle()?;
        let (grant, peer_cancel) = peer
            .resource_authority(attempt, id, "clipboard_to_guest", false)
            .or_else(|_| peer.resource_authority(attempt, id, "clipboard_to_host", false))?;
        let stopped = Arc::new(AtomicBool::new(false));
        let live = self.stop.scoped(Arc::new(ResourceApproval {
            gate: self.gate.clone(),
            grant: grant.clone(),
            cancel: stopped.clone(),
            peer_cancel,
            #[cfg(test)]
            clock: None,
        }));
        let peer_on = self.sync.remote.lock().is_ok_and(|remote| {
            remote
                .as_ref()
                .is_some_and(|(peer, grant)| peer == attempt && grant == id)
        });
        let mode = Arc::new(Mode {
            grant,
            attempt: attempt.into(),
            stopped,
            scope: live,
            dirty: AtomicBool::new(false),
            remote_on: AtomicBool::new(peer_on),
            state: Mutex::new(State::default()),
        });
        {
            let mut modes = self.sync.modes.lock().map_err(|_| "endpoint-failed")?;
            if modes.len() >= 2
                || modes
                    .values()
                    .any(|entry| entry.grant.capability == mode.grant.capability)
                || modes.contains_key(id)
            {
                return Err("operation-pending");
            }
            modes.insert(id.into(), mode.clone());
        }
        let result = (|| {
            self.suspend_input();
            if self.worker.join().is_err() {
                self.cleanup_failed = true;
                self.revoker().revoke();
                return Err("input-cleanup-unproven");
            }
            if !super::super::consent::confirm_clipboard_sync(
                &mode.grant,
                cancel.clone(),
                mode.scope.clone(),
            )? {
                return Err("consent-denied");
            }
            if mode.scope.is_stopped() || cancel.load(Ordering::SeqCst) {
                return Err("revoked");
            }
            with_live_gate(&self.gate, &self.stop, |gate| {
                gate.consent(id, lease::now()?)
            })?;
            let mut state = mode.state.lock().map_err(|_| "endpoint-failed")?;
            if mode.grant.capability == "clipboard_to_guest" {
                let observed = mode.clone();
                let (ready, wait) = mpsc::sync_channel(0);
                let handle = std::thread::Builder::new()
                    .name("clipboard-observer".into())
                    .spawn(move || {
                        let result = super::super::clipboard::observe_changes_ready(
                            || {
                                if observed.scope.is_stopped() {
                                    Err("revoked")
                                } else {
                                    Ok(())
                                }
                            },
                            || ready.send(()).map_err(|_| "revoked"),
                            || {
                                observed.dirty.store(true, Ordering::SeqCst);
                                Ok(())
                            },
                        );
                        observed.stopped.store(true, Ordering::SeqCst);
                        match result {
                            Err("revoked") => Ok(()),
                            result => result,
                        }
                    })
                    .map_err(|_| "clipboard-listener-unavailable")?;
                state.worker = Some(crate::cleanup::RetainedWorker::new(handle));
                wait.recv_timeout(Duration::from_secs(2))
                    .map_err(|_| "clipboard-listener-unavailable")?;
            }
            if mode.scope.is_stopped() || cancel.load(Ordering::SeqCst) {
                return Err("revoked");
            }
            state.ready = true;
            Ok(serde_json::json!({"capability":mode.grant.capability}))
        })();
        if result.is_err() {
            mode.stopped.store(true, Ordering::SeqCst);
            self.sync.harvest();
        }
        result
    }

    pub(super) fn poll_clipboard_sync(
        &mut self,
        attempt: &str,
        id: &str,
        cancel: Arc<AtomicBool>,
    ) -> Result<serde_json::Value, &'static str> {
        let mode = self.sync.get(id).ok_or("revoked")?;
        let peer = self.peer_handle()?;
        let authorize = || {
            if mode.attempt != attempt || mode.scope.is_stopped() || cancel.load(Ordering::SeqCst) {
                return Err("revoked");
            }
            peer.resource_authority(attempt, id, "clipboard_to_guest", true)?;
            Ok(())
        };
        authorize()?;
        let mut state = mode.state.lock().map_err(|_| "endpoint-failed")?;
        if !state.ready
            || state.packet.is_some()
            || state
                .last_send
                .is_some_and(|(t, _)| t.elapsed() < Duration::from_secs(1))
        {
            return Ok(serde_json::json!({"packet":null}));
        }
        let seq = || {
            with_live_gate(&self.gate, &self.stop, |gate| {
                gate.next_text_sequence(id, lease::now()?, Instant::now())
            })
        };
        let packet = if !state.announced {
            state.announced = true;
            serde_json::json!({"p":"palisade.assist.control","v":2,"kind":"clipboard-sync","state":"on",
                "session":mode.grant.session,"grant":id,"gen":mode.grant.generation,"seq":seq()?}).to_string()
        } else {
            if !mode.dirty.swap(false, Ordering::SeqCst) {
                return Ok(serde_json::json!({"packet":null}));
            }
            let text = match super::super::clipboard::read_text(authorize) {
                Ok(text) => text,
                Err("clipboard-busy") => {
                    mode.dirty.store(true, Ordering::SeqCst);
                    return Ok(serde_json::json!({"packet":null}));
                }
                Err(
                    "invalid-clipboard-text"
                    | "clipboard-format-unavailable"
                    | "clipboard-size-invalid",
                ) => return Ok(serde_json::json!({"packet":null})),
                Err(error) => return Err(error),
            };
            let digest: [u8; 32] = Sha256::digest(text.as_bytes()).into();
            if state
                .last_send
                .is_some_and(|(_, previous)| previous == digest)
                || state.received == Some(digest)
            {
                return Ok(serde_json::json!({"packet":null}));
            }
            let packet = match crate::resource::TextMessage::outgoing(
                &mode.grant.session,
                id,
                mode.grant.generation,
                seq()?,
                text.to_string(),
            ) {
                Ok(packet) => packet,
                Err("too-large") => return Ok(serde_json::json!({"packet":null})),
                Err(error) => return Err(error),
            };
            state.last_send = Some((Instant::now(), digest));
            packet
        };
        authorize()?;
        state.packet = Some(Zeroizing::new(packet.clone()));
        Ok(serde_json::json!({"packet":packet}))
    }

    pub(super) fn verify_clipboard_sync(
        &self,
        attempt: &str,
        text: &str,
        cancel: Arc<AtomicBool>,
    ) -> Result<serde_json::Value, &'static str> {
        {
            let mut off = self.sync.off.lock().map_err(|_| "endpoint-failed")?;
            if let Some(reply) = off
                .as_ref()
                .filter(|off| off.packet.as_deref() == Some(text))
            {
                if reply.attempt != attempt || cancel.load(Ordering::SeqCst) {
                    return Err("revoked");
                }
                self.peer_handle()?.resource_authority(
                    attempt,
                    &reply.id,
                    "clipboard_to_guest",
                    true,
                )?;
                *off = None;
                return Ok(serde_json::json!({}));
            }
        }
        let modes = self.sync.modes.lock().map_err(|_| "endpoint-failed")?;
        for mode in modes.values() {
            let mut state = mode.state.lock().map_err(|_| "endpoint-failed")?;
            if state
                .packet
                .as_ref()
                .is_some_and(|packet| packet.as_str() == text)
            {
                if mode.attempt != attempt
                    || mode.scope.is_stopped()
                    || cancel.load(Ordering::SeqCst)
                {
                    return Err("revoked");
                }
                self.peer_handle()?.resource_authority(
                    attempt,
                    &mode.grant.grant_id,
                    "clipboard_to_guest",
                    true,
                )?;
                state.packet = None;
                return Ok(serde_json::json!({}));
            }
        }
        Err("binding-mismatch")
    }

    pub(super) fn clipboard_sync_off_packet(
        &self,
        attempt: &str,
        id: &str,
    ) -> Result<serde_json::Value, &'static str> {
        let mut off = self.sync.off.lock().map_err(|_| "endpoint-failed")?;
        let reply = off
            .as_mut()
            .filter(|off| off.id == id && off.attempt == attempt && off.packet.is_none())
            .ok_or("revoked")?;
        let (grant, _) =
            self.peer_handle()?
                .resource_authority(attempt, id, "clipboard_to_guest", true)?;
        let seq = with_live_gate(&self.gate, &self.stop, |gate| {
            gate.next_text_sequence(id, lease::now()?, Instant::now())
        })?;
        let packet = serde_json::json!({"p":"palisade.assist.control","v":2,"kind":"clipboard-sync","state":"off",
            "session":grant.session,"grant":id,"gen":grant.generation,"seq":seq}).to_string();
        reply.packet = Some(packet.clone());
        Ok(serde_json::json!({"packet":packet}))
    }

    pub(super) fn clipboard_sync_peer(
        &self,
        attempt: &str,
        raw: &str,
    ) -> Result<serde_json::Value, &'static str> {
        let msg: Announcement = serde_json::from_str(raw).map_err(|_| "invalid-message")?;
        if msg.p != "palisade.assist.control"
            || msg.v != 2
            || msg.kind != "clipboard-sync"
            || !matches!(msg.state.as_str(), "on" | "off")
        {
            return Err("invalid-message");
        }
        let (grant, witness) = self.peer_handle()?.resource_authority(
            attempt,
            &msg.grant,
            "clipboard_to_host",
            false,
        )?;
        if grant.session != msg.session || grant.generation != msg.generation {
            return Err("binding-mismatch");
        }
        with_live_gate(&self.gate, &self.stop, |gate| {
            gate.receive_clipboard_sequence(
                (&msg.session, &msg.grant, msg.generation, msg.seq),
                &witness,
                (lease::now()?, Instant::now()),
            )
        })?;
        if let Ok(mut remote) = self.sync.remote.lock() {
            *remote = (msg.state == "on").then(|| (attempt.into(), msg.grant.clone()));
        }
        if let Some(mode) = self.sync.get(&msg.grant)
            && mode.attempt == attempt
            && !mode.scope.is_stopped()
        {
            mode.remote_on.store(msg.state == "on", Ordering::SeqCst);
        }
        Ok(serde_json::json!({}))
    }

    pub(super) fn apply_clipboard_sync(
        &self,
        attempt: &str,
        grant: &crate::stream::StreamGrant,
        message: &crate::resource::TextMessage,
        cancel: &AtomicBool,
    ) -> Option<Result<serde_json::Value, &'static str>> {
        let mode = self.sync.get(&grant.grant_id)?;
        if mode.attempt != attempt
            || mode.grant.canonical() != grant.canonical()
            || mode.scope.is_stopped()
            || !mode.remote_on.load(Ordering::SeqCst)
            || !mode.state.lock().ok()?.ready
        {
            return None;
        }
        Some((|| {
            let peer = self.peer_handle()?;
            let authorize = || {
                if mode.scope.is_stopped()
                    || cancel.load(Ordering::SeqCst)
                    || !mode.remote_on.load(Ordering::SeqCst)
                {
                    return Err("revoked");
                }
                peer.resource_authority(attempt, &grant.grant_id, "clipboard_to_host", true)?;
                Ok(())
            };
            let digest: [u8; 32] = Sha256::digest(message.text.as_bytes()).into();
            let modes = self.sync.modes.lock().map_err(|_| "endpoint-failed")?;
            let mut echo = false;
            for current in modes.values().filter(|current| current.attempt == attempt) {
                let mut state = current.state.lock().map_err(|_| "endpoint-failed")?;
                echo |= state.last_send.is_some_and(|(_, value)| value == digest)
                    || state.received == Some(digest);
                state.received = Some(digest);
            }
            drop(modes);
            if !echo {
                super::super::clipboard::write_text(&message.text, authorize)?;
            }
            authorize()?;
            Ok(
                serde_json::json!({"transfer":super::super::identity::peer_token()?,"bytes":message.text.len(),"packet":null}),
            )
        })())
    }
}
