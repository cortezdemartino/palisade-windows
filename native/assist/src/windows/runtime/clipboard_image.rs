use super::*;
use crate::resource::image::{CanonicalPng, ImageOffer, ImageReceive, ImageSend, MAX_CHUNK};
use base64::{Engine, engine::general_purpose::STANDARD};
use serde::Deserialize;
use zeroize::Zeroizing;

type Authority = Box<dyn Fn() -> Result<(), &'static str> + Send>;
pub(super) struct Incoming {
    binding: Binding,
    receive: ImageReceive<Authority>,
    fragment: Zeroizing<Vec<u8>>,
    deadline: Instant,
}
struct Binding {
    attempt: String,
    grant: crate::stream::StreamGrant,
    transfer: String,
    digest: String,
    stops: crate::cancellation::SessionStop,
}
pub(super) struct Reply {
    binding: Binding,
    pub(super) packet: String,
    deadline: Instant,
    refusal: bool,
}
enum Sending {
    Offered(CanonicalPng, ImageOffer),
    Accepted(ImageSend<Authority>),
    Complete,
}
pub(super) struct Outgoing {
    binding: Binding,
    state: Sending,
    custody: Option<(bool, Zeroizing<String>)>,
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
    chunks: Option<u32>,
    result: Option<String>,
    sha256: Option<String>,
}

impl StreamRuntime {
    pub(super) fn expire_clipboard_image(&mut self) {
        if self.image_out.as_ref().is_some_and(|image| {
            image.binding.stops.is_stopped() || Instant::now() >= image.deadline
        }) {
            self.image_out = None;
        }
        if self
            .image
            .as_ref()
            .is_some_and(|i| i.binding.stops.is_stopped() || Instant::now() >= i.deadline)
        {
            self.image = None;
        }
        if self
            .image_reply
            .as_ref()
            .is_some_and(|i| i.binding.stops.is_stopped() || Instant::now() >= i.deadline)
        {
            self.image_reply = None;
        }
    }

    pub(super) fn offer_outgoing_image(
        &mut self,
        attempt: &str,
        id: &str,
        cancel: Arc<AtomicBool>,
    ) -> Result<serde_json::Value, &'static str> {
        self.expire_clipboard_image();
        if self.image_out.is_some() {
            return Err("operation-pending");
        }
        let peer = self.peer_handle()?;
        let (grant, peer_cancel) =
            peer.resource_authority(attempt, id, "clipboard_to_guest", false)?;
        let stops = self.stop.scoped(Arc::new(ResourceApproval {
            gate: self.gate.clone(),
            grant: grant.clone(),
            cancel: cancel.clone(),
            peer_cancel,
            #[cfg(test)]
            clock: None,
        }));
        self.suspend_input();
        if self.worker.join().is_err() {
            self.cleanup_failed = true;
            self.revoker().revoke();
            return Err("input-cleanup-unproven");
        }
        if !super::super::consent::confirm_send_image(&grant, cancel, stops.clone())? {
            return Err("consent-denied");
        }
        if stops.is_stopped() {
            return Err("revoked");
        }
        with_live_gate(&self.gate, &self.stop, |gate| {
            gate.consent(id, lease::now()?)
        })?;
        let image = super::super::clipboard::read_png(|| {
            if stops.is_stopped() {
                return Err("revoked");
            }
            peer.resource_authority(attempt, id, "clipboard_to_guest", true)?;
            Ok(())
        })?;
        let seq = with_live_gate(&self.gate, &self.stop, |gate| {
            gate.next_text_sequence(id, lease::now()?, Instant::now())
        })?;
        let transfer = super::super::identity::peer_token()?;
        let offer =
            ImageOffer::outgoing(&grant.session, id, grant.generation, seq, &transfer, &image)?;
        let digest = offer.metadata().3.to_owned();
        let packet = serde_json::to_string(&offer).map_err(|_| "invalid-message")?;
        self.image_out = Some(Outgoing {
            binding: Binding {
                attempt: attempt.into(),
                grant,
                transfer: transfer.clone(),
                digest,
                stops,
            },
            state: Sending::Offered(image, offer),
            custody: Some((false, Zeroizing::new(packet.clone()))),
            deadline: Instant::now() + Duration::from_secs(60),
        });
        Ok(serde_json::json!({"packet":packet,"transfer":transfer}))
    }

    pub(super) fn is_outgoing_image_packet(&self, text: &str) -> bool {
        self.image_out
            .as_ref()
            .and_then(|image| image.custody.as_ref())
            .is_some_and(|(binary, expected)| !binary && expected.as_str() == text)
    }

    pub(super) fn verify_outgoing_image(
        &mut self,
        attempt: &str,
        text: &str,
        binary: bool,
        cancel: Arc<AtomicBool>,
    ) -> Result<serde_json::Value, &'static str> {
        self.expire_clipboard_image();
        let image = self.image_out.as_ref().ok_or("revoked")?;
        if image.binding.attempt != attempt
            || cancel.load(Ordering::SeqCst)
            || !image
                .custody
                .as_ref()
                .is_some_and(|(kind, expected)| *kind == binary && expected.as_str() == text)
        {
            return Err("binding-mismatch");
        }
        self.peer_handle()?.resource_authority(
            attempt,
            &image.binding.grant.grant_id,
            "clipboard_to_guest",
            true,
        )?;
        self.image_out.as_mut().ok_or("revoked")?.custody = None;
        Ok(serde_json::json!({}))
    }

    pub(super) fn outgoing_image_peer(
        &mut self,
        attempt: &str,
        raw: &str,
    ) -> Result<serde_json::Value, &'static str> {
        self.expire_clipboard_image();
        let packet: Control = serde_json::from_str(raw).map_err(|_| "invalid-message")?;
        let image = self.image_out.as_ref().ok_or("revoked")?;
        let b = &image.binding;
        if b.attempt != attempt
            || image.custody.is_some()
            || packet.p != "palisade.assist.control"
            || packet.v != 2
            || packet.session != b.grant.session
            || packet.grant != b.grant.grant_id
            || packet.generation != b.grant.generation
            || packet.transfer != b.transfer
            || packet.chunks.is_some()
        {
            return Err("binding-mismatch");
        }
        match packet.kind.as_str() {
            "file-accept" | "file-reject"
                if matches!(image.state, Sending::Offered(..))
                    && packet.result.is_none()
                    && packet.sha256.is_none() => {}
            "file-cancel" if packet.result.is_none() && packet.sha256.is_none() => (),
            "file-receipt"
                if matches!(image.state, Sending::Complete)
                    && packet.sha256.as_deref() == Some(&b.digest)
                    && matches!(
                        packet.result.as_deref(),
                        Some("verified" | "saved" | "integrity-failure" | "rejected" | "cancelled")
                    ) => {}
            _ => return Err("invalid-message"),
        }
        let peer = self.peer_handle()?;
        let (_, witness) =
            peer.resource_authority(attempt, &packet.grant, "clipboard_to_guest", true)?;
        with_live_gate(&self.gate, &self.stop, |gate| {
            gate.receive_clipboard_reply(
                (
                    &packet.session,
                    &packet.grant,
                    packet.generation,
                    packet.seq,
                ),
                &witness,
                (lease::now()?, Instant::now()),
            )
        })?;
        let mut image = self.image_out.take().ok_or("revoked")?;
        if packet.kind != "file-accept" {
            return Ok(serde_json::json!({"accepted":false,"receipt":packet.result}));
        }
        let Sending::Offered(png, offer) = image.state else {
            return Err("invalid-message");
        };
        let stops = image.binding.stops.clone();
        let attempt = attempt.to_owned();
        let grant = packet.grant;
        let authorize: Authority = Box::new(move || {
            if stops.is_stopped() {
                return Err("revoked");
            }
            peer.resource_authority(&attempt, &grant, "clipboard_to_guest", true)?;
            Ok(())
        });
        image.state = Sending::Accepted(ImageSend::accepted(
            png,
            &offer,
            &packet.transfer,
            authorize,
        )?);
        self.image_out = Some(image);
        Ok(serde_json::json!({"accepted":true,"receipt":null}))
    }

    pub(super) fn next_outgoing_image(
        &mut self,
        attempt: &str,
        transfer: &str,
    ) -> Result<serde_json::Value, &'static str> {
        self.expire_clipboard_image();
        let image = self.image_out.as_ref().ok_or("revoked")?;
        if image.binding.attempt != attempt
            || image.binding.transfer != transfer
            || image.custody.is_some()
            || !matches!(image.state, Sending::Accepted(_))
        {
            return Err("binding-mismatch");
        }
        let mut image = self.image_out.take().ok_or("revoked")?;
        let Sending::Accepted(mut sender) = image.state else {
            return Err("invalid-message");
        };
        let result = if let Some(frame) = sender.next_frame()? {
            let frame = STANDARD.encode(&*frame);
            image.state = Sending::Accepted(sender);
            image.custody = Some((true, Zeroizing::new(frame.clone())));
            serde_json::json!({"packet":null,"frame":frame})
        } else {
            let chunks = sender.complete()?;
            let b = &image.binding;
            let seq = with_live_gate(&self.gate, &self.stop, |gate| {
                gate.next_text_sequence(&b.grant.grant_id, lease::now()?, Instant::now())
            })?;
            let packet = serde_json::json!({"p":"palisade.assist.control","v":2,"session":b.grant.session,
                "grant":b.grant.grant_id,"gen":b.grant.generation,"seq":seq,"kind":"file-complete","transfer":b.transfer,"chunks":chunks}).to_string();
            image.state = Sending::Complete;
            image.custody = Some((false, Zeroizing::new(packet.clone())));
            serde_json::json!({"packet":packet,"frame":null})
        };
        self.image_out = Some(image);
        Ok(result)
    }

    fn image_response(
        &mut self,
        binding: Binding,
        kind: &str,
        result: Option<&str>,
    ) -> Result<serde_json::Value, &'static str> {
        let refusal = kind == "file-reject";
        let seq = with_live_gate(&self.gate, &self.stop, |gate| {
            let now = lease::now()?;
            let instant = Instant::now();
            if refusal {
                return gate.next_clipboard_refusal_sequence(&binding.grant.grant_id, now, instant);
            }
            gate.next_clipboard_sequence(
                &binding.grant.grant_id,
                &binding.grant.capability,
                now,
                instant,
            )
        })?;
        let mut value = serde_json::json!({"p":"palisade.assist.control","v":2,"session":binding.grant.session,
            "grant":binding.grant.grant_id,"gen":binding.grant.generation,"seq":seq,"kind":kind,"transfer":binding.transfer});
        if let Some(result) = result {
            value["result"] = result.into();
            value["sha256"] = binding.digest.clone().into();
        }
        let packet = value.to_string();
        self.image_reply = Some(Reply {
            binding,
            packet: packet.clone(),
            deadline: Instant::now() + Duration::from_secs(10),
            refusal,
        });
        Ok(serde_json::json!({"packet":packet}))
    }

    pub(super) fn verify_image_reply(
        &mut self,
        attempt: &str,
    ) -> Result<serde_json::Value, &'static str> {
        let reply = self.image_reply.take().ok_or("revoked")?;
        if reply.binding.attempt != attempt
            || reply.binding.stops.is_stopped()
            || Instant::now() >= reply.deadline
        {
            return Err("revoked");
        }
        self.peer_handle()?.resource_authority(
            attempt,
            &reply.binding.grant.grant_id,
            &reply.binding.grant.capability,
            !reply.refusal,
        )?;
        Ok(serde_json::json!({}))
    }

    pub(super) fn offer_clipboard_image(
        &mut self,
        attempt: &str,
        text: &str,
        cancel: Arc<AtomicBool>,
    ) -> Result<serde_json::Value, &'static str> {
        self.expire_clipboard_image();
        if self.image.is_some() || self.image_reply.is_some() {
            return Err("operation-pending");
        }
        let offer = ImageOffer::parse(text)?;
        let peer = self.peer_handle()?;
        let (session, id, generation, seq, transfer) = offer.binding();
        let (grant, peer_cancel) =
            peer.resource_authority(attempt, id, "clipboard_to_host", false)?;
        if session != grant.session || generation != grant.generation {
            return Err("binding-mismatch");
        }
        with_live_gate(&self.gate, &self.stop, |gate| {
            gate.receive_clipboard_sequence(
                (session, id, generation, seq),
                &peer_cancel,
                (lease::now()?, Instant::now()),
            )
        })?;
        let (width, height, size, digest) = offer.metadata();
        let approval = ResourceApproval {
            gate: self.gate.clone(),
            grant: grant.clone(),
            cancel: cancel.clone(),
            peer_cancel,
            #[cfg(test)]
            clock: None,
        };
        let binding = Binding {
            grant,
            attempt: attempt.into(),
            transfer: transfer.into(),
            digest: digest.into(),
            stops: self.stop.scoped(Arc::new(approval)),
        };
        self.suspend_input();
        if self.worker.join().is_err() {
            self.cleanup_failed = true;
            self.revoker().revoke();
            return Err("input-cleanup-unproven");
        }
        let detail = format!(
            "Receive this PNG image?\r\n{width} × {height} pixels\r\n{size} bytes\r\nNothing will be copied without a second local action."
        );
        if !super::super::consent::confirm_incoming_image(
            &binding.grant,
            &detail,
            super::super::consent::ImageChoice::Receive,
            cancel,
            binding.stops.clone(),
        )? {
            if binding.stops.is_stopped() {
                return Err("revoked");
            }
            return self.image_response(binding, "file-reject", None);
        }
        let stops = binding.stops.clone();
        let id = id.to_owned();
        let attempt = attempt.to_owned();
        with_live_gate(&self.gate, &self.stop, |gate| {
            gate.consent(&id, lease::now()?)
        })?;
        let deadline = Instant::now() + Duration::from_secs(60);
        let authorize: Authority = Box::new(move || {
            if stops.is_stopped() || Instant::now() >= deadline {
                return Err("revoked");
            }
            peer.resource_authority(&attempt, &id, "clipboard_to_host", true)?;
            Ok(())
        });
        let response_binding = Binding {
            attempt: binding.attempt.clone(),
            grant: binding.grant.clone(),
            transfer: binding.transfer.clone(),
            digest: binding.digest.clone(),
            stops: binding.stops.clone(),
        };
        let incoming = Incoming {
            binding,
            receive: ImageReceive::accepted(offer, authorize)?,
            fragment: Zeroizing::new(Vec::new()),
            deadline,
        };
        let response = self.image_response(response_binding, "file-accept", None)?;
        self.image = Some(incoming);
        Ok(response)
    }

    pub(super) fn chunk_clipboard_image(
        &mut self,
        attempt: &str,
        text: &str,
    ) -> Result<serde_json::Value, &'static str> {
        let mut image = self.take_image(attempt)?;
        let fragment: Fragment = serde_json::from_str(text).map_err(|_| "invalid-message")?;
        let data = Zeroizing::new(
            STANDARD
                .decode(&fragment.data)
                .map_err(|_| "invalid-message")?,
        );
        if data.is_empty()
            || data.len() > 32_768
            || fragment.index != image.receive.next_index()
            || fragment.offset != image.fragment.len()
            || data.len() > MAX_CHUNK - image.fragment.len()
        {
            return Err("invalid-message");
        }
        image.fragment.extend_from_slice(&data);
        if fragment.last {
            image.receive = image
                .receive
                .append_payload(fragment.index, &image.fragment)?;
            image.fragment = Zeroizing::new(Vec::new());
        }
        self.image = Some(image);
        Ok(serde_json::json!({}))
    }

    fn take_image(&mut self, attempt: &str) -> Result<Incoming, &'static str> {
        self.expire_clipboard_image();
        if self
            .image
            .as_ref()
            .is_none_or(|image| image.binding.attempt != attempt)
        {
            return Err("binding-mismatch");
        }
        self.image.take().ok_or("revoked")
    }

    fn check_image_control(
        &mut self,
        binding: &Binding,
        raw: &str,
        kind: &str,
    ) -> Result<Control, &'static str> {
        let packet: Control = serde_json::from_str(raw).map_err(|_| "invalid-message")?;
        if packet.p != "palisade.assist.control"
            || packet.v != 2
            || packet.kind != kind
            || packet.transfer != binding.transfer
            || packet.session != binding.grant.session
            || packet.grant != binding.grant.grant_id
            || packet.generation != binding.grant.generation
            || packet.chunks.is_some() != (kind == "file-complete")
            || packet.result.is_some()
            || packet.sha256.is_some()
        {
            return Err("binding-mismatch");
        }
        let (_, witness) = self.peer_handle()?.resource_authority(
            &binding.attempt,
            &packet.grant,
            &binding.grant.capability,
            true,
        )?;
        with_live_gate(&self.gate, &self.stop, |gate| {
            gate.receive_clipboard_sequence(
                (
                    &packet.session,
                    &packet.grant,
                    packet.generation,
                    packet.seq,
                ),
                &witness,
                (lease::now()?, Instant::now()),
            )
        })?;
        Ok(packet)
    }

    pub(super) fn finish_clipboard_image(
        &mut self,
        attempt: &str,
        raw: &str,
        cancel: Arc<AtomicBool>,
    ) -> Result<serde_json::Value, &'static str> {
        let incoming = self.take_image(attempt)?;
        let b = incoming.binding;
        if cancel.load(Ordering::SeqCst) {
            return Err("revoked");
        }
        let packet = self.check_image_control(&b, raw, "file-complete")?;
        if !incoming.fragment.is_empty() {
            return Err("image-incomplete");
        }
        let decoded = match incoming
            .receive
            .complete(&b.transfer, packet.chunks.ok_or("invalid-message")?)
        {
            Ok(decoded) => decoded,
            Err(
                "image-integrity-failed"
                | "invalid-png"
                | "invalid-image-dimensions"
                | "unsupported-png",
            ) => return self.image_response(b, "file-receipt", Some("integrity-failure")),
            Err(error) => return Err(error),
        };
        let (w, h) = decoded.dimensions();
        let copy = super::super::consent::confirm_incoming_image(
            &b.grant,
            &format!("Verified PNG: {w} × {h} pixels. Copy it to this computer's clipboard?"),
            super::super::consent::ImageChoice::Copy,
            cancel.clone(),
            b.stops.clone(),
        )?;
        let peer = self.peer_handle()?;
        let authorize = || {
            if b.stops.is_stopped() || cancel.load(Ordering::SeqCst) {
                return Err("revoked");
            }
            peer.resource_authority(attempt, &b.grant.grant_id, "clipboard_to_host", true)?;
            Ok(())
        };
        if !copy {
            let save = super::super::consent::confirm_incoming_image(
                &b.grant,
                "Save the verified PNG, or discard it without changing the clipboard?",
                super::super::consent::ImageChoice::Save,
                cancel.clone(),
                b.stops.clone(),
            )?;
            let saved = save
                && super::super::files::save_clipboard_png(
                    &decoded,
                    cancel.clone(),
                    b.stops.clone(),
                    authorize,
                )?;
            return self.image_response(
                b,
                "file-receipt",
                Some(if saved { "saved" } else { "rejected" }),
            );
        }
        let written = super::super::clipboard::write_png(&decoded, authorize);
        if matches!(
            written,
            Err("clipboard-unlock-failed"
                | "clipboard-close-failed"
                | "clipboard-owner-cleanup-failed"
                | "clipboard-memory-cleanup-failed")
        ) {
            self.cleanup_failed = true;
            self.revoker().revoke();
        }
        written?;
        self.image_response(b, "file-receipt", Some("verified"))
    }

    pub(super) fn cancel_clipboard_image(
        &mut self,
        attempt: &str,
        raw: &str,
    ) -> Result<serde_json::Value, &'static str> {
        let incoming = self.take_image(attempt)?;
        self.check_image_control(&incoming.binding, raw, "file-cancel")?;
        Ok(serde_json::json!({}))
    }

    pub(super) fn local_cancel_clipboard_image(
        &mut self,
        attempt: &str,
        transfer: &str,
    ) -> Result<serde_json::Value, &'static str> {
        let matches =
            |binding: &Binding| binding.attempt == attempt && binding.transfer == transfer;
        let binding = if self
            .image
            .as_ref()
            .is_some_and(|image| matches(&image.binding))
        {
            self.image.take().ok_or("revoked")?.binding
        } else if self
            .image_out
            .as_ref()
            .is_some_and(|image| matches(&image.binding))
        {
            self.image_out.take().ok_or("revoked")?.binding
        } else {
            return Err("binding-mismatch");
        };
        self.image_response(binding, "file-cancel", None)
    }
}
