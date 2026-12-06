use super::*;
use crate::windows::files::{FileRequest, FileSelection, Metadata};
use base64::{Engine, engine::general_purpose::STANDARD};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    collections::VecDeque,
    path::{Path, PathBuf},
};
use zeroize::Zeroizing;

const FRAME_PAYLOAD: usize = 32 * 1024;
const BROWSER_LIMIT: u64 = 256 * 1024 * 1024;
const TO_HOST: &str = "file_to_host";
const TO_GUEST: &str = "file_to_guest";

#[derive(Default)]
pub(super) struct Files {
    incoming: Option<Transfer>,
    outgoing: Option<Transfer>,
    control: [Option<Permit>; 2],
    queued: VecDeque<(Binding, PathBuf)>,
    interrupted_incoming: Option<Transfer>,
    interrupted_outgoing: Option<Transfer>,
}
struct Binding {
    grant: crate::stream::StreamGrant,
    attempt: String,
    id: String,
    peer: Arc<AtomicBool>,
}
struct Transfer {
    binding: Binding,
    request: FileRequest,
    file: FileSelection,
    bytes: u64,
    chunks: u32,
    stage: Stage,
    fragment: Zeroizing<Vec<u8>>,
    frame: Option<Zeroizing<String>>,
}
#[derive(PartialEq, Eq)]
enum Stage {
    Offered,
    Moving,
    ResumeOffered,
    Verified,
    Complete,
}
struct Permit {
    binding: Binding,
    value: String,
    deadline: Instant,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Fragment {
    index: u32,
    offset: usize,
    last: bool,
    data: String,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Control {
    p: String,
    v: u8,
    session: String,
    grant: String,
    #[serde(rename = "gen")]
    generation: u64,
    seq: u64,
    kind: String,
    transfer: String,
    name: Option<String>,
    size: Option<u64>,
    sha256: Option<String>,
    chunks: Option<u32>,
    result: Option<String>,
    previous: Option<String>,
    from: Option<u32>,
}

impl Control {
    fn parse(raw: &str) -> Result<Self, &'static str> {
        let packet: Self = serde_json::from_str(raw).map_err(|_| "invalid-message")?;
        let object: Value = serde_json::from_str(raw).map_err(|_| "invalid-message")?;
        let fields = match packet.kind.as_str() {
            "file-offer" => &["name", "size", "sha256"][..],
            "file-resume-offer" => &["name", "size", "sha256", "previous"],
            "file-resume-accept" => &["from"],
            "file-complete" => &["chunks"],
            "file-receipt" => &["sha256", "result"],
            "file-accept" | "file-reject" | "file-cancel" => &[],
            _ => return Err("invalid-message"),
        };
        let object = object.as_object().ok_or("invalid-message")?;
        if packet.p != "palisade.assist.control"
            || packet.v != 2
            || !crate::grant::token(&packet.transfer, 16, 128)
            || packet
                .previous
                .as_ref()
                .is_some_and(|id| id == &packet.transfer || !crate::grant::token(id, 16, 128))
            || packet.seq > 9_007_199_254_740_991
            || object.len() != 8 + fields.len()
            || fields
                .iter()
                .any(|key| object.get(*key).is_none_or(Value::is_null))
        {
            return Err("invalid-message");
        }
        Ok(packet)
    }
}

impl Binding {
    fn verify(&self, peer: &PeerRuntime, attempt: &str) -> Result<(), &'static str> {
        if self.attempt != attempt || self.peer.load(Ordering::SeqCst) {
            return Err("binding-mismatch");
        }
        let (current, witness) =
            peer.resource_authority(attempt, &self.grant.grant_id, &self.grant.capability, false)?;
        if !Arc::ptr_eq(&witness, &self.peer) || current.canonical() != self.grant.canonical() {
            return Err("binding-mismatch");
        }
        Ok(())
    }

    fn matches(&self, packet: &Control) -> bool {
        self.id == packet.transfer
            && self.grant.grant_id == packet.grant
            && self.grant.session == packet.session
            && self.grant.generation == packet.generation
    }
}
impl Transfer {
    fn new(binding: Binding, request: FileRequest, file: FileSelection, stage: Stage) -> Self {
        Self {
            binding,
            request,
            file,
            bytes: 0,
            chunks: 0,
            stage,
            fragment: Zeroizing::new(Vec::new()),
            frame: None,
        }
    }
}

impl StreamRuntime {
    fn file_binding(
        &self,
        attempt: &str,
        id: &str,
        direction: &str,
        transfer: String,
    ) -> Result<Binding, &'static str> {
        let (grant, peer) = self
            .peer_handle()?
            .resource_authority(attempt, id, direction, false)?;
        Ok(Binding {
            grant,
            peer,
            id: transfer,
            attempt: attempt.into(),
        })
    }

    fn file_sequence(&self, binding: &Binding, input: Option<u64>) -> Result<u64, &'static str> {
        binding.verify(&self.peer_handle()?, &binding.attempt)?;
        with_live_gate(&self.gate, &self.stop, |gate| {
            gate.file_control_sequence(
                &binding.grant,
                &binding.peer,
                input,
                lease::now()?,
                Instant::now(),
            )
        })
    }

    fn file_reply(
        &mut self,
        binding: &Binding,
        kind: &str,
        body: Value,
    ) -> Result<String, &'static str> {
        let slot = usize::from(binding.grant.capability == TO_HOST);
        if self.file_wire.control[slot].is_some() {
            return Err("operation-pending");
        }
        let sequence = self.file_sequence(binding, None)?;
        let mut packet = json!({"p":"palisade.assist.control","v":2,
            "session":binding.grant.session,"grant":binding.grant.grant_id,
            "gen":binding.grant.generation,"seq":sequence,"transfer":binding.id,"kind":kind});
        if let Value::Object(mut body) = body {
            packet.as_object_mut().ok_or("internal")?.append(&mut body);
        }
        let value = packet.to_string();
        self.file_wire.control[slot] = Some(Permit {
            binding: self.file_binding(
                &binding.attempt,
                &binding.grant.grant_id,
                &binding.grant.capability,
                binding.id.clone(),
            )?,
            value: value.clone(),
            deadline: Instant::now() + Duration::from_secs(5),
        });
        Ok(value)
    }

    fn file_select(
        &mut self,
        binding: &Binding,
        metadata: Option<Metadata>,
        selected: Option<&Path>,
        cancel: Arc<AtomicBool>,
    ) -> Result<(FileRequest, FileSelection), &'static str> {
        let files = self.files()?;
        let peer = self.peer_handle()?;
        let attempt = binding.attempt.clone();
        let id = binding.grant.grant_id.clone();
        let direction = binding.grant.capability.clone();
        let grant_id = id.clone();
        let request = files.request_peer_file(
            &grant_id,
            &binding.id,
            metadata,
            Box::new(move || {
                if cancel.load(Ordering::SeqCst) {
                    return Err("transfer-cancelled");
                }
                peer.resource_authority(&attempt, &id, &direction, false)
                    .map(|(grant, _)| grant)
            }),
        )?;
        self.suspend_input();
        if self.worker.join().is_err() {
            self.cleanup_failed = true;
            self.revoker().revoke();
            return Err("input-cleanup-unproven");
        }
        let file = files.select_chosen(&request, selected)?;
        Ok((request, file))
    }

    pub(super) fn file_send(
        &mut self,
        attempt: &str,
        grant: &str,
        cancel: Arc<AtomicBool>,
    ) -> Result<Value, &'static str> {
        self.expire_files();
        if self.file_wire.outgoing.is_some()
            || self.file_wire.interrupted_outgoing.is_some()
            || !self.file_wire.queued.is_empty()
        {
            return Err("transfer-busy");
        }
        let transfer = super::super::identity::peer_token()?;
        let binding = self.file_binding(attempt, grant, TO_GUEST, transfer.clone())?;
        self.file_send_selected(binding, None, cancel)
    }

    fn file_send_selected(
        &mut self,
        binding: Binding,
        path: Option<&Path>,
        cancel: Arc<AtomicBool>,
    ) -> Result<Value, &'static str> {
        let transfer = binding.id.clone();
        let (request, file) = self.file_select(&binding, None, path, cancel)?;
        if file.metadata.size > BROWSER_LIMIT {
            return Err("too-large");
        }
        let packet = self.file_reply(&binding, "file-offer", json!(file.metadata))?;
        self.file_wire.outgoing = Some(Transfer::new(binding, request, file, Stage::Offered));
        Ok(json!({"packet":packet,"transfer":transfer}))
    }

    pub(super) fn file_queue(
        &mut self,
        attempt: &str,
        grant: &str,
        cancel: Arc<AtomicBool>,
        drop_surface: bool,
    ) -> Result<Value, &'static str> {
        self.expire_files();
        if self.file_wire.outgoing.is_some()
            || self.file_wire.interrupted_outgoing.is_some()
            || !self.file_wire.queued.is_empty()
        {
            return Err("transfer-busy");
        }
        let binding = self.file_binding(
            attempt,
            grant,
            TO_GUEST,
            super::super::identity::peer_token()?,
        )?;
        let approval = ResourceApproval {
            gate: self.gate.clone(),
            grant: binding.grant.clone(),
            cancel: cancel.clone(),
            peer_cancel: binding.peer.clone(),
            #[cfg(test)]
            clock: None,
        };
        self.suspend_input();
        if self.worker.join().is_err() {
            self.cleanup_failed = true;
            self.revoker().revoke();
            return Err("input-cleanup-unproven");
        }
        let scope = self.stop.scoped(Arc::new(approval));
        let paths = if drop_surface {
            let paths = super::super::files::pick_drop_queue(scope.clone(), cancel.clone())?;
            let peer = self.peer_handle()?;
            let summary = super::super::files::summarize_drop_queue(&paths, || {
                binding.verify(&peer, attempt)
            })?;
            if !super::super::consent::confirm_dropped_files(&summary, cancel, scope)? {
                return Err("file-selection-denied");
            }
            paths
        } else {
            super::super::files::pick_file_queue(scope, cancel)?
        };
        binding.verify(&self.peer_handle()?, attempt)?;
        if paths.is_empty() {
            return Err("transfer-cancelled");
        }
        let mut queued = VecDeque::new();
        let mut transfers = Vec::with_capacity(paths.len());
        for path in paths {
            let id = super::super::identity::peer_token()?;
            let binding = self.file_binding(attempt, grant, TO_GUEST, id.clone())?;
            queued.push_back((binding, path));
            transfers.push(id);
        }
        self.file_wire.queued = queued;
        Ok(json!({"transfers":transfers}))
    }

    pub(super) fn file_dequeue(
        &mut self,
        attempt: &str,
        id: &str,
        cancel: Arc<AtomicBool>,
    ) -> Result<Value, &'static str> {
        self.expire_files();
        if self.file_wire.outgoing.is_some() {
            return Err("transfer-busy");
        }
        let (binding, _) = self.file_wire.queued.front().ok_or("transfer-not-found")?;
        if binding.id != id {
            return Err("binding-mismatch");
        }
        binding.verify(&self.peer_handle()?, attempt)?;
        let (binding, path) = self
            .file_wire
            .queued
            .pop_front()
            .ok_or("transfer-not-found")?;
        self.file_send_selected(binding, Some(&path), cancel)
    }

    pub(super) fn file_peer(
        &mut self,
        attempt: &str,
        raw: &str,
        cancel: Arc<AtomicBool>,
    ) -> Result<Value, &'static str> {
        self.expire_files();
        let packet = Control::parse(raw)?;
        if packet.kind == "file-resume-offer" {
            return self.file_resume_peer(attempt, packet, cancel);
        }
        if packet.kind == "file-offer" {
            let binding =
                self.file_binding(attempt, &packet.grant, TO_HOST, packet.transfer.clone())?;
            if !binding.matches(&packet) {
                return Err("binding-mismatch");
            }
            let metadata = Metadata {
                name: packet.name.ok_or("invalid-file")?,
                size: packet.size.ok_or("invalid-file")?,
                sha256: packet.sha256.ok_or("invalid-file")?,
            };
            metadata.validate()?;
            self.file_sequence(&binding, Some(packet.seq))?;
            if self.file_wire.incoming.is_none()
                && self.file_wire.interrupted_incoming.is_none()
                && metadata.size <= BROWSER_LIMIT
            {
                match self.file_select(&binding, Some(metadata), None, cancel) {
                    Ok((request, file)) => {
                        let reply = self.file_reply(&binding, "file-accept", Value::Null)?;
                        self.file_wire.incoming =
                            Some(Transfer::new(binding, request, file, Stage::Moving));
                        return Ok(json!({"packet":reply,"state":"receiving"}));
                    }
                    Err("input-cleanup-unproven" | "resource-failed" | "endpoint-failed") => {
                        return Err("endpoint-failed");
                    }
                    Err(_) => {}
                }
            }
            let reply = self.file_reply(&binding, "file-reject", Value::Null)?;
            return Ok(json!({"packet":reply,"state":"rejected"}));
        }

        let outgoing = self
            .file_wire
            .outgoing
            .as_ref()
            .is_some_and(|file| file.binding.matches(&packet));
        let file = if outgoing {
            &self.file_wire.outgoing
        } else {
            &self.file_wire.incoming
        };
        let file = file
            .as_ref()
            .filter(|file| file.binding.matches(&packet))
            .ok_or("binding-mismatch")?;
        file.binding.verify(&self.peer_handle()?, attempt)?;
        let valid = match packet.kind.as_str() {
            "file-accept" => outgoing && file.stage == Stage::Offered,
            "file-reject" => {
                outgoing && matches!(file.stage, Stage::Offered | Stage::ResumeOffered)
            }
            "file-resume-accept" => {
                outgoing
                    && file.stage == Stage::ResumeOffered
                    && packet.from.is_some_and(|from| from <= file.chunks)
            }
            "file-cancel" => true,
            "file-complete" => !outgoing && file.stage == Stage::Moving && packet.chunks.is_some(),
            "file-receipt" => {
                outgoing
                    && file.stage == Stage::Complete
                    && packet.sha256.as_ref() == Some(&file.file.metadata.sha256)
                    && matches!(
                        packet.result.as_deref(),
                        Some("verified" | "saved" | "integrity-failure" | "rejected" | "cancelled")
                    )
            }
            _ => false,
        };
        if !valid {
            return Err("invalid-message");
        }
        self.file_sequence(&file.binding, Some(packet.seq))?;
        let slot = if outgoing {
            &mut self.file_wire.outgoing
        } else {
            &mut self.file_wire.incoming
        };
        let mut file = slot.take().ok_or("transfer-not-found")?;
        match packet.kind.as_str() {
            "file-accept" | "file-resume-accept" => {
                if let Some(from) = packet.from {
                    file.bytes =
                        (u64::from(from) * FRAME_PAYLOAD as u64).min(file.file.metadata.size);
                    file.chunks = from;
                    self.files()?
                        .seek_send(&file.request, &file.file.handle, file.bytes)?;
                }
                file.stage = Stage::Moving;
                let bytes = file.bytes;
                self.file_wire.outgoing = Some(file);
                Ok(json!({"packet":null,"state":"sending","offset":bytes}))
            }
            "file-complete" => {
                let files = self.files()?;
                let valid = packet.chunks == Some(file.chunks)
                    && file.bytes == file.file.metadata.size
                    && file.fragment.is_empty();
                let state = if valid {
                    file.request.interrupt_with(cancel);
                    match files.verify_receive(&file.request, &file.file.handle) {
                        Ok(_) => "verified",
                        Err("transfer-cancelled" | "revoked") => "cancelled",
                        Err(_) => "integrity-failure",
                    }
                } else {
                    "integrity-failure"
                };
                let reply = self.file_reply(
                    &file.binding,
                    "file-receipt",
                    json!({"sha256":file.file.metadata.sha256,"result":state}),
                )?;
                if state == "verified" {
                    file.stage = Stage::Verified;
                    self.file_wire.incoming = Some(file);
                }
                Ok(json!({"packet":reply,"state":state}))
            }
            "file-receipt" => {
                let state = packet.result.ok_or("invalid-message")?;
                Ok(json!({"packet":null,"state":state}))
            }
            "file-reject" => Ok(json!({"packet":null,"state":"rejected"})),
            _ => Ok(json!({"packet":null,"state":"cancelled"})),
        }
    }

    pub(super) fn file_interrupt(
        &mut self,
        attempt: &str,
        cancel: Arc<AtomicBool>,
    ) -> Result<Value, &'static str> {
        if cancel.load(Ordering::SeqCst) {
            return Err("transfer-cancelled");
        }
        self.expire_files();
        let files = self.files()?;
        let peer = self.peer_handle()?;
        let mut transfers = Vec::with_capacity(2);
        for (active, retained) in [
            (
                &mut self.file_wire.incoming,
                &mut self.file_wire.interrupted_incoming,
            ),
            (
                &mut self.file_wire.outgoing,
                &mut self.file_wire.interrupted_outgoing,
            ),
        ] {
            let Some(file) = active.take() else { continue };
            if retained.is_some()
                || !matches!(file.stage, Stage::Moving | Stage::Complete)
                || file.chunks == 0
                || !file.fragment.is_empty()
                || file.frame.is_some()
                || file.binding.verify(&peer, attempt).is_err()
            {
                continue;
            }
            let grant = file.binding.grant.clone();
            let retention = peer.clone();
            if files
                .renew_request(
                    &file.request,
                    &file.binding.id,
                    Box::new(move || retention.file_retention_authority(&grant)),
                    Duration::from_secs(600),
                )
                .is_ok()
            {
                transfers.push(file.binding.id.clone());
                *retained = Some(file);
            }
        }
        self.file_wire.control = [None, None];
        self.file_wire.queued.clear();
        if cancel.load(Ordering::SeqCst) {
            self.file_wire.interrupted_incoming = None;
            self.file_wire.interrupted_outgoing = None;
            return Err("transfer-cancelled");
        }
        Ok(json!({"transfers":transfers}))
    }

    fn resume_file_binding(
        &mut self,
        mut file: Transfer,
        binding: Binding,
        cancel: Arc<AtomicBool>,
    ) -> Result<Transfer, &'static str> {
        if file.binding.attempt == binding.attempt
            || file.binding.grant.canonical() != binding.grant.canonical()
        {
            return Err("binding-mismatch");
        }
        let files = self.files()?;
        files.check_request(&file.request)?;
        let peer = self.peer_handle()?;
        binding.verify(&peer, &binding.attempt)?;
        self.suspend_input();
        if self.worker.join().is_err() {
            self.cleanup_failed = true;
            self.revoker().revoke();
            return Err("input-cleanup-unproven");
        }
        let approval = ResourceApproval {
            gate: self.gate.clone(),
            grant: binding.grant.clone(),
            cancel: cancel.clone(),
            peer_cancel: binding.peer.clone(),
            #[cfg(test)]
            clock: None,
        };
        if !super::super::consent::confirm_file_resume(
            &binding.grant,
            &file.file.metadata,
            file.bytes,
            cancel.clone(),
            self.stop.scoped(Arc::new(approval)),
        )? {
            return Err("file-selection-denied");
        }
        if cancel.load(Ordering::SeqCst) {
            return Err("transfer-cancelled");
        }
        let attempt = binding.attempt.clone();
        let id = binding.grant.grant_id.clone();
        let direction = binding.grant.capability.clone();
        files.renew_request(
            &file.request,
            &binding.id,
            Box::new(move || {
                if cancel.load(Ordering::SeqCst) {
                    return Err("transfer-cancelled");
                }
                peer.resource_authority(&attempt, &id, &direction, false)
                    .map(|(grant, _)| grant)
            }),
            Duration::from_secs(30),
        )?;
        file.binding = binding;
        Ok(file)
    }

    pub(super) fn file_resume(
        &mut self,
        attempt: &str,
        previous: &str,
        cancel: Arc<AtomicBool>,
    ) -> Result<Value, &'static str> {
        self.expire_files();
        if self.file_wire.outgoing.is_some() {
            return Err("transfer-busy");
        }
        let file = self
            .file_wire
            .interrupted_outgoing
            .as_ref()
            .filter(|file| file.binding.id == previous)
            .ok_or("transfer-not-found")?;
        if file.binding.attempt == attempt {
            return Err("binding-mismatch");
        }
        let transfer = super::super::identity::peer_token()?;
        let binding = self.file_binding(
            attempt,
            &file.binding.grant.grant_id,
            TO_GUEST,
            transfer.clone(),
        )?;
        let file = self
            .file_wire
            .interrupted_outgoing
            .take()
            .ok_or("transfer-not-found")?;
        let mut file = self.resume_file_binding(file, binding, cancel)?;
        let packet = self.file_reply(&file.binding, "file-resume-offer", json!({"previous":previous,
            "name":file.file.metadata.name,"size":file.file.metadata.size,"sha256":file.file.metadata.sha256}))?;
        file.stage = Stage::ResumeOffered;
        self.file_wire.outgoing = Some(file);
        Ok(json!({"transfer":transfer,"packet":packet}))
    }

    fn file_resume_peer(
        &mut self,
        attempt: &str,
        packet: Control,
        cancel: Arc<AtomicBool>,
    ) -> Result<Value, &'static str> {
        let binding =
            self.file_binding(attempt, &packet.grant, TO_HOST, packet.transfer.clone())?;
        if !binding.matches(&packet) {
            return Err("binding-mismatch");
        }
        let identity = Metadata {
            name: packet.name.ok_or("invalid-file")?,
            size: packet.size.ok_or("invalid-file")?,
            sha256: packet.sha256.ok_or("invalid-file")?,
        };
        identity.validate()?;
        self.file_sequence(&binding, Some(packet.seq))?;
        let matches = self.file_wire.incoming.is_none()
            && self
                .file_wire
                .interrupted_incoming
                .as_ref()
                .is_some_and(|file| {
                    packet.previous.as_deref() == Some(&file.binding.id)
                        && file.file.metadata == identity
                        && file.binding.grant.canonical() == binding.grant.canonical()
                        && file.binding.attempt != attempt
                });
        if matches {
            let file = self
                .file_wire
                .interrupted_incoming
                .take()
                .ok_or("transfer-not-found")?;
            // Keep the exact new binding for a safe negative reply if local approval fails.
            let next =
                self.file_binding(attempt, &packet.grant, TO_HOST, packet.transfer.clone())?;
            match self.resume_file_binding(file, next, cancel) {
                Ok(mut file) => {
                    file.stage = Stage::Moving;
                    let reply = self.file_reply(
                        &file.binding,
                        "file-resume-accept",
                        json!({"from":file.chunks}),
                    )?;
                    let offset = file.bytes;
                    self.file_wire.incoming = Some(file);
                    return Ok(json!({"packet":reply,"state":"receiving","offset":offset}));
                }
                Err("input-cleanup-unproven" | "resource-failed" | "endpoint-failed") => {
                    return Err("endpoint-failed");
                }
                Err(_) => {}
            }
        }
        let reply = self.file_reply(&binding, "file-reject", Value::Null)?;
        Ok(json!({"packet":reply,"state":"rejected"}))
    }

    pub(super) fn file_save(
        &mut self,
        attempt: &str,
        transfer: &str,
        cancel: Arc<AtomicBool>,
    ) -> Result<Value, &'static str> {
        let current = self
            .file_wire
            .incoming
            .as_ref()
            .ok_or("transfer-not-found")?;
        if current.binding.id != transfer || current.stage != Stage::Verified {
            return Err("binding-mismatch");
        }
        current.binding.verify(&self.peer_handle()?, attempt)?;
        self.suspend_input();
        if self.worker.join().is_err() {
            self.cleanup_failed = true;
            self.revoker().revoke();
            return Err("input-cleanup-unproven");
        }
        let file = self.file_wire.incoming.take().ok_or("transfer-not-found")?;
        file.request.interrupt_with(cancel);
        let state = match self.files()?.commit(&file.request, &file.file.handle) {
            Ok(_) => "saved",
            Err("transfer-cancelled" | "file-selection-denied") => "cancelled",
            Err(_) => "rejected",
        };
        let reply = self.file_reply(
            &file.binding,
            "file-receipt",
            json!({"sha256":file.file.metadata.sha256,"result":state}),
        )?;
        Ok(json!({"packet":reply,"state":state}))
    }

    pub(super) fn file_chunk(&mut self, attempt: &str, raw: &str) -> Result<Value, &'static str> {
        let peer = self.peer_handle()?;
        let files = self.files()?;
        let current = self
            .file_wire
            .incoming
            .as_ref()
            .ok_or("transfer-not-found")?;
        current.binding.verify(&peer, attempt)?;
        let mut file = self.file_wire.incoming.take().ok_or("transfer-not-found")?;
        let result = (|| {
            let fragment: Fragment = serde_json::from_str(raw).map_err(|_| "invalid-chunk")?;
            let bytes = Zeroizing::new(
                STANDARD
                    .decode(fragment.data)
                    .map_err(|_| "invalid-chunk")?,
            );
            let length = file.fragment.len() + bytes.len();
            if file.stage != Stage::Moving
                || fragment.index != file.chunks
                || fragment.offset != file.fragment.len()
                || bytes.is_empty()
                || bytes.len() > FRAME_PAYLOAD
                || length > 65536
                || (!fragment.last && length != FRAME_PAYLOAD)
                || file.bytes + length as u64 > file.file.metadata.size
            {
                return Err("invalid-chunk");
            }
            file.fragment.extend_from_slice(&bytes);
            if fragment.last {
                file.bytes =
                    files.write(&file.request, &file.file.handle, file.bytes, &file.fragment)?;
                file.chunks += 1;
                file.fragment = Zeroizing::new(Vec::new());
            }
            Ok(())
        })();
        if result.is_ok() {
            self.file_wire.incoming = Some(file);
            return Ok(json!({"packet":null}));
        }
        // Abort only the exact damaged file. The control permit is separately
        // checked so expired/replaced authority cannot notify a different peer.
        let packet = self.file_reply(&file.binding, "file-cancel", Value::Null)?;
        Ok(json!({"packet":packet}))
    }

    pub(super) fn file_next(
        &mut self,
        attempt: &str,
        transfer: &str,
    ) -> Result<Value, &'static str> {
        self.expire_files();
        let current = self
            .file_wire
            .outgoing
            .as_ref()
            .ok_or("transfer-not-found")?;
        current.binding.verify(&self.peer_handle()?, attempt)?;
        if transfer != current.binding.id
            || current.stage != Stage::Moving
            || current.frame.is_some()
        {
            return Err("binding-mismatch");
        }
        let mut file = self.file_wire.outgoing.take().ok_or("transfer-not-found")?;
        let result = if file.bytes == file.file.metadata.size {
            let packet = self.file_reply(
                &file.binding,
                "file-complete",
                json!({"chunks":file.chunks}),
            )?;
            file.stage = Stage::Complete;
            json!({"packet":packet,"frame":null})
        } else {
            let bytes = Zeroizing::new(self.files()?.read_bounded(
                &file.request,
                &file.file.handle,
                file.bytes,
                FRAME_PAYLOAD,
            )?);
            if bytes.is_empty() {
                return Err("source-changed");
            }
            let mut frame = Zeroizing::new(Vec::with_capacity(4 + bytes.len()));
            frame.extend_from_slice(&file.chunks.to_be_bytes());
            frame.extend_from_slice(&bytes);
            let encoded = STANDARD.encode(&*frame);
            file.frame = Some(Zeroizing::new(encoded.clone()));
            file.bytes += bytes.len() as u64;
            file.chunks += 1;
            json!({"packet":null,"frame":encoded})
        };
        self.file_wire.outgoing = Some(file);
        Ok(result)
    }

    pub(super) fn file_verify(
        &mut self,
        attempt: &str,
        raw: &str,
        binary: bool,
    ) -> Result<Value, &'static str> {
        let peer = self.peer_handle()?;
        if binary {
            let file = self
                .file_wire
                .outgoing
                .as_mut()
                .filter(|file| {
                    file.frame
                        .as_ref()
                        .is_some_and(|frame| frame.as_str() == raw)
                })
                .ok_or("binding-mismatch")?;
            file.binding.verify(&peer, attempt)?;
            self.files
                .as_ref()
                .ok_or("revoked")?
                .check_request(&file.request)?;
            file.frame = None;
        } else {
            let slot = self
                .file_wire
                .control
                .iter_mut()
                .find(|slot| slot.as_ref().is_some_and(|permit| permit.value == raw))
                .ok_or("binding-mismatch")?;
            let permit = slot.as_ref().ok_or("binding-mismatch")?;
            if Instant::now() >= permit.deadline {
                return Err("revoked");
            }
            permit.binding.verify(&peer, attempt)?;
            *slot = None;
        }
        Ok(json!({}))
    }

    pub(super) fn file_cancel(&mut self, attempt: &str, id: &str) -> Result<Value, &'static str> {
        for slot in [
            &mut self.file_wire.interrupted_incoming,
            &mut self.file_wire.interrupted_outgoing,
        ] {
            if slot.as_ref().is_some_and(|file| file.binding.id == id) {
                *slot = None;
                return Ok(json!({"packet":null}));
            }
        }
        if let Some(index) = self
            .file_wire
            .queued
            .iter()
            .position(|(binding, _)| binding.id == id && binding.attempt == attempt)
        {
            self.file_wire.queued.remove(index);
            return Ok(json!({"packet":null}));
        }
        let slot = if self
            .file_wire
            .outgoing
            .as_ref()
            .is_some_and(|f| f.binding.id == id)
        {
            &mut self.file_wire.outgoing
        } else {
            &mut self.file_wire.incoming
        };
        let current = slot
            .as_ref()
            .filter(|f| f.binding.id == id && f.binding.attempt == attempt)
            .ok_or("transfer-not-found")?;
        let direction = usize::from(current.binding.grant.capability == TO_HOST);
        let file = slot.take().ok_or("transfer-not-found")?;
        file.request.cancel();
        self.file_wire.control[direction] = None;
        let reply = self.file_reply(&file.binding, "file-cancel", Value::Null)?;
        Ok(json!({"packet":reply}))
    }

    pub(super) fn expire_files(&mut self) {
        if self.file_wire.queued.front().is_some_and(|(binding, _)| {
            self.peer_handle()
                .and_then(|peer| binding.verify(&peer, &binding.attempt))
                .is_err()
        }) {
            self.file_wire.queued.clear();
        }
        if let Some(files) = &self.files {
            for slot in [
                &mut self.file_wire.incoming,
                &mut self.file_wire.outgoing,
                &mut self.file_wire.interrupted_incoming,
                &mut self.file_wire.interrupted_outgoing,
            ] {
                if slot
                    .as_ref()
                    .is_some_and(|file| files.check_request(&file.request).is_err())
                {
                    *slot = None;
                }
            }
        }
        for permit in &mut self.file_wire.control {
            if permit.as_ref().is_some_and(|p| {
                p.binding.peer.load(Ordering::SeqCst) || Instant::now() >= p.deadline
            }) {
                *permit = None;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn offer() -> Value {
        json!({"p":"palisade.assist.control","v":2,"kind":"file-offer",
            "session":"session_fixture_01","grant":"grant_fixture_01","gen":8,
            "seq":1,"transfer":"transfer_fixture_01","name":"sample.txt",
            "size":0,"sha256":"a".repeat(64)})
    }

    #[test]
    fn control_requires_exact_frozen_fields_and_canonical_identifier_bounds() {
        let valid = offer();
        assert!(Control::parse(&valid.to_string()).is_ok());
        for (key, invalid) in [
            ("transfer", json!("short")),
            ("sha256", Value::Null),
            ("seq", json!(9_007_199_254_740_992u64)),
            ("kind", json!("clipboard-image")),
            ("path", json!("C:\\sample.txt")),
        ] {
            let mut packet = valid.clone();
            packet[key] = invalid;
            assert!(Control::parse(&packet.to_string()).is_err(), "{key}");
        }
        let duplicate = format!("{{\"seq\":1,{}", &valid.to_string()[1..]);
        assert!(Control::parse(&duplicate).is_err());
    }
}
