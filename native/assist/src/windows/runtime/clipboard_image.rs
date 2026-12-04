use super::*;
use crate::resource::image::{ImageOffer, ImageReceive, MAX_CHUNK};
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
}

impl StreamRuntime {
    pub(super) fn expire_clipboard_image(&mut self) {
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

    fn image_response(
        &mut self,
        binding: Binding,
        kind: &str,
        result: Option<&str>,
    ) -> Result<serde_json::Value, &'static str> {
        let seq = with_live_gate(&self.gate, &self.stop, |gate| {
            gate.next_clipboard_sequence(
                &binding.grant.grant_id,
                "clipboard_to_host",
                lease::now()?,
                Instant::now(),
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
            "clipboard_to_host",
            true,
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
            false,
            cancel,
            binding.stops.clone(),
        )? {
            return Err("consent-denied");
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
        {
            return Err("binding-mismatch");
        }
        let (_, witness) = self.peer_handle()?.resource_authority(
            &binding.attempt,
            &packet.grant,
            "clipboard_to_host",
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
        let decoded = incoming
            .receive
            .complete(&b.transfer, packet.chunks.ok_or("invalid-message")?)?;
        let (w, h) = decoded.dimensions();
        if !super::super::consent::confirm_incoming_image(
            &b.grant,
            &format!("Verified PNG: {w} × {h} pixels. Copy it to this computer's clipboard?"),
            true,
            cancel.clone(),
            b.stops.clone(),
        )? {
            return self.image_response(b, "file-receipt", Some("rejected"));
        }
        let peer = self.peer_handle()?;
        let written = super::super::clipboard::write_png(&decoded, || {
            if b.stops.is_stopped() || cancel.load(Ordering::SeqCst) {
                return Err("revoked");
            }
            peer.resource_authority(attempt, &b.grant.grant_id, "clipboard_to_host", true)?;
            Ok(())
        });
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
}
