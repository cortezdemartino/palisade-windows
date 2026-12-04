//! Bounded, platform-independent clipboard image codec and receive staging.
//! The caller owns authentication, local approval, transport and OS access.
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::io::{self, Cursor, Write};
use zeroize::{Zeroize, Zeroizing};

pub const MAX_ENCODED: usize = 16 * 1024 * 1024;
pub const MAX_SIDE: u32 = 16_384;
pub const MAX_PIXELS: u32 = 33_554_432;
pub const MAX_CHUNK: usize = 65_536;
const SEND_CHUNK: usize = 32_768;
const DECODE_BUDGET: usize = 32 * 1024 * 1024;

pub(crate) fn dimensions(width: u32, height: u32) -> bool {
    (1..=MAX_SIDE).contains(&width)
        && (1..=MAX_SIDE).contains(&height)
        && width * height <= MAX_PIXELS
}

fn png_end(bytes: &[u8]) -> Option<usize> {
    const SIGNATURE: &[u8] = b"\x89PNG\r\n\x1a\n";
    let mut chunks = bytes.strip_prefix(SIGNATURE)?;
    while let Some((header, rest)) = chunks.split_first_chunk::<8>() {
        let [a, b, c, d, ref kind @ ..] = *header;
        let length = u32::from_be_bytes([a, b, c, d]) as usize;
        let tail = rest.get(length.checked_add(4)?..)?;
        if kind == b"IEND" {
            return (length == 0).then_some(bytes.len() - tail.len());
        }
        chunks = tail;
    }
    None
}

fn digest(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|value| format!("{value:02x}"))
        .collect()
}

/// Only the codec constructs values that may be passed to the OS adapter.
pub struct CanonicalPng {
    width: u32,
    height: u32,
    bytes: Zeroizing<Vec<u8>>,
}

impl CanonicalPng {
    pub fn dimensions(&self) -> (u32, u32) {
        (self.width, self.height)
    }

    pub fn bytes(&self) -> &[u8] {
        &self.bytes
    }
}

struct BoundedOutput(Zeroizing<Vec<u8>>);

impl Write for BoundedOutput {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        if bytes.len() > MAX_ENCODED - self.0.len() {
            return Err(io::Error::other("PNG output limit"));
        }
        let required = self.0.len() + bytes.len();
        if required > self.0.capacity() {
            let target = required.max((self.0.capacity() * 2).min(MAX_ENCODED));
            let additional = target - self.0.len();
            self.0
                .try_reserve_exact(additional)
                .map_err(io::Error::other)?;
        }
        self.0.extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

pub fn canonicalize(
    bytes: &[u8],
    expected: Option<(u32, u32)>,
) -> Result<CanonicalPng, &'static str> {
    if !(33..=MAX_ENCODED).contains(&bytes.len()) || png_end(bytes) != Some(bytes.len()) {
        return Err("invalid-png");
    }
    let mut options = png::DecodeOptions::default();
    options.set_ignore_checksums(false);
    options.set_skip_ancillary_crc_failures(false);
    options.set_ignore_text_chunk(true);
    options.set_ignore_iccp_chunk(true);
    let mut decoder = png::Decoder::new_with_options(Cursor::new(bytes), options);
    decoder.set_limits(png::Limits {
        bytes: DECODE_BUDGET,
    });
    decoder.set_transformations(png::Transformations::normalize_to_color8());
    let header = decoder.read_header_info().map_err(|_| "invalid-png")?;
    let (width, height) = (header.width, header.height);
    if !dimensions(width, height) || expected.is_some_and(|size| size != (width, height)) {
        return Err("invalid-image-dimensions");
    }
    let mut reader = decoder.read_info().map_err(|_| "invalid-png")?;
    if reader.info().animation_control.is_some() {
        return Err("unsupported-png");
    }
    let size = reader
        .output_buffer_size()
        .filter(|size| *size <= MAX_PIXELS as usize * 4)
        .ok_or("invalid-image-dimensions")?;
    let mut pixels = Zeroizing::new(Vec::new());
    pixels
        .try_reserve_exact(size)
        .map_err(|_| "clipboard-memory-unavailable")?;
    pixels.resize(size, 0);
    let frame = reader.next_frame(&mut pixels).map_err(|_| "invalid-png")?;
    reader.finish().map_err(|_| "invalid-png")?;
    drop(reader);
    encode(
        width,
        height,
        frame.color_type,
        frame.bit_depth,
        pixels.get(..frame.buffer_size()).ok_or("invalid-png")?,
    )
}

#[cfg(windows)]
pub(crate) fn encode_opaque_bitmap(
    width: u32,
    height: u32,
    bgra: &mut [u8],
) -> Result<CanonicalPng, &'static str> {
    if !dimensions(width, height) || bgra.len() != (width * height * 4) as usize {
        return Err("invalid-image-dimensions");
    }
    for pixel in bgra.chunks_exact_mut(4) {
        pixel.swap(0, 2);
        pixel[3] = 255;
    }
    encode(
        width,
        height,
        png::ColorType::Rgba,
        png::BitDepth::Eight,
        bgra,
    )
}

fn encode(
    width: u32,
    height: u32,
    color: png::ColorType,
    depth: png::BitDepth,
    pixels: &[u8],
) -> Result<CanonicalPng, &'static str> {
    let mut output = BoundedOutput(Zeroizing::new(Vec::new()));
    let mut encoder = png::Encoder::new(&mut output, width, height);
    encoder.set_color(color);
    encoder.set_depth(depth);
    let mut writer = encoder.write_header().map_err(|_| "png-encode-failed")?;
    let mut stream = writer
        .stream_writer_with_size(MAX_CHUNK)
        .map_err(|_| "png-encode-failed")?;
    stream.write_all(pixels).map_err(|_| "png-encode-failed")?;
    stream.finish().map_err(|_| "png-encode-failed")?;
    writer.finish().map_err(|_| "png-encode-failed")?;
    Ok(CanonicalPng {
        width,
        height,
        bytes: output.0,
    })
}

/// Win32 global storage can include zero padding after the PNG. This tolerance
/// is confined to local clipboard reads. The inbound wire stays strict.
#[cfg(windows)]
pub(crate) fn canonicalize_clipboard_storage(bytes: &[u8]) -> Result<CanonicalPng, &'static str> {
    let end = png_end(bytes).ok_or("invalid-png")?;
    if bytes[end..].iter().any(|&byte| byte != 0) {
        return Err("invalid-png");
    }
    canonicalize(&bytes[..end], None)
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ImageOffer {
    p: String,
    v: u8,
    kind: String,
    format: String,
    session: String,
    grant: String,
    #[serde(rename = "gen")]
    generation: u64,
    seq: u64,
    transfer: String,
    width: u32,
    height: u32,
    size: usize,
    sha256: String,
}

impl ImageOffer {
    /// Construct the offer from the bytes that will actually be sent.
    pub fn outgoing(
        session: &str,
        grant: &str,
        generation: u64,
        seq: u64,
        transfer: &str,
        image: &CanonicalPng,
    ) -> Result<Self, &'static str> {
        let offer = Self {
            p: "palisade.assist.control".into(),
            v: 2,
            kind: "clipboard-image".into(),
            format: "image/png".into(),
            session: session.into(),
            grant: grant.into(),
            generation,
            seq,
            transfer: transfer.into(),
            width: image.width,
            height: image.height,
            size: image.bytes.len(),
            sha256: digest(&image.bytes),
        };
        offer.validate()?;
        Ok(offer)
    }

    pub fn parse(raw: &str) -> Result<Self, &'static str> {
        if raw.len() > 2048 {
            return Err("invalid-image-offer");
        }
        let offer: Self = serde_json::from_str(raw).map_err(|_| "invalid-image-offer")?;
        offer.validate()?;
        Ok(offer)
    }

    fn validate(&self) -> Result<(), &'static str> {
        let offer = self;
        if offer.p != "palisade.assist.control"
            || offer.v != 2
            || offer.kind != "clipboard-image"
            || offer.format != "image/png"
            || !dimensions(offer.width, offer.height)
            || !(33..=MAX_ENCODED).contains(&offer.size)
            || !(1..=1_000_000).contains(&offer.generation)
            || offer.seq > 9_007_199_254_740_991
            || ![&offer.session, &offer.grant, &offer.transfer]
                .into_iter()
                .all(|id| crate::grant::token(id, 8, 128))
            || offer.sha256.len() != 64
            || !offer
                .sha256
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
        {
            return Err("invalid-image-offer");
        }
        Ok(())
    }

    pub fn binding(&self) -> (&str, &str, u64, u64, &str) {
        (
            &self.session,
            &self.grant,
            self.generation,
            self.seq,
            &self.transfer,
        )
    }

    pub fn metadata(&self) -> (u32, u32, usize, &str) {
        (self.width, self.height, self.size, &self.sha256)
    }
}

/// Create only after validating the receiver's acceptance on the exact peer.
/// Dropping staging erases the canonical bytes owned by this sender.
pub struct ImageSend<A> {
    image: CanonicalPng,
    authorize: A,
    next: u32,
    revoked: bool,
}

impl<A: Fn() -> Result<(), &'static str>> ImageSend<A> {
    pub fn accepted(
        image: CanonicalPng,
        offer: &ImageOffer,
        accepted_transfer: &str,
        authorize: A,
    ) -> Result<Self, &'static str> {
        authorize()?;
        if accepted_transfer != offer.transfer
            || image.dimensions() != (offer.width, offer.height)
            || image.bytes.len() != offer.size
            || digest(&image.bytes) != offer.sha256
        {
            return Err("image-integrity-failed");
        }
        Ok(Self {
            image,
            authorize,
            next: 0,
            revoked: false,
        })
    }

    /// Authorization is checked for each frame. The transport still must
    /// revalidate immediately before queueing the returned bytes.
    pub fn next_frame(&mut self) -> Result<Option<Zeroizing<Vec<u8>>>, &'static str> {
        if self.revoked {
            return Err("revoked");
        }
        if let Err(error) = (self.authorize)() {
            self.revoked = true;
            self.image.bytes.zeroize();
            return Err(error);
        }
        let offset = self.next as usize * SEND_CHUNK;
        if offset >= self.image.bytes.len() {
            return Ok(None);
        }
        let payload = &self.image.bytes[offset..(offset + SEND_CHUNK).min(self.image.bytes.len())];
        let mut frame = Zeroizing::new(Vec::new());
        frame
            .try_reserve_exact(4 + payload.len())
            .map_err(|_| "clipboard-memory-unavailable")?;
        frame.extend_from_slice(&self.next.to_be_bytes());
        frame.extend_from_slice(payload);
        self.next += 1;
        Ok(Some(frame))
    }

    pub fn complete(self) -> Result<u32, &'static str> {
        if self.revoked {
            return Err("revoked");
        }
        (self.authorize)()?;
        if self.next as usize != self.image.bytes.len().div_ceil(SEND_CHUNK) {
            return Err("image-incomplete");
        }
        Ok(self.next)
    }
}

/// One ordered, accepted transfer per clipboard lane. The authorization
/// closure must retain exact peer, grant and cancellation across calls.
pub struct ImageReceive<A> {
    offer: ImageOffer,
    authorize: A,
    bytes: Zeroizing<Vec<u8>>,
    next: u32,
}

impl<A: Fn() -> Result<(), &'static str>> ImageReceive<A> {
    pub fn next_index(&self) -> u32 {
        self.next
    }
    pub fn accepted(offer: ImageOffer, authorize: A) -> Result<Self, &'static str> {
        authorize()?;
        let mut bytes = Zeroizing::new(Vec::new());
        bytes
            .try_reserve_exact(offer.size)
            .map_err(|_| "clipboard-memory-unavailable")?;
        Ok(Self {
            offer,
            authorize,
            bytes,
            next: 0,
        })
    }

    /// An error consumes staging. The caller must retire the transfer.
    pub fn append(mut self, frame: &[u8]) -> Result<Self, &'static str> {
        (self.authorize)()?;
        let (index, payload) = frame
            .split_first_chunk::<4>()
            .ok_or("invalid-image-chunk")?;
        if u32::from_be_bytes(*index) != self.next
            || !(1..=MAX_CHUNK).contains(&payload.len())
            || payload.len() > self.offer.size - self.bytes.len()
        {
            return Err("invalid-image-chunk");
        }
        self.bytes.extend_from_slice(payload);
        self.next += 1;
        Ok(self)
    }

    pub fn append_payload(mut self, index: u32, payload: &[u8]) -> Result<Self, &'static str> {
        (self.authorize)()?;
        if index != self.next
            || !(1..=MAX_CHUNK).contains(&payload.len())
            || payload.len() > self.offer.size - self.bytes.len()
        {
            return Err("invalid-image-chunk");
        }
        self.bytes.extend_from_slice(payload);
        self.next += 1;
        Ok(self)
    }

    pub fn complete(self, transfer: &str, chunks: u32) -> Result<CanonicalPng, &'static str> {
        (self.authorize)()?;
        if transfer != self.offer.transfer
            || chunks != self.next
            || self.bytes.len() != self.offer.size
            || digest(&self.bytes) != self.offer.sha256
        {
            return Err("image-integrity-failed");
        }
        let image = canonicalize(&self.bytes, Some((self.offer.width, self.offer.height)))?;
        (self.authorize)()?;
        Ok(image)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};
    use std::cell::Cell;

    fn png_fixture(width: u32, height: u32) -> Vec<u8> {
        let mut data = Vec::new();
        let mut encoder = png::Encoder::new(&mut data, width, height);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().unwrap();
        writer
            .write_image_data(&vec![0x80; (width * height * 4) as usize])
            .unwrap();
        writer.finish().unwrap();
        data
    }

    fn metadata(data: &[u8]) -> Value {
        json!({"p":"palisade.assist.control","v":2,"kind":"clipboard-image","format":"image/png",
          "session":"session_fixture_001","grant":"grant_fixture_001","gen":1,"seq":0,
          "transfer":"transfer_fixture_01","width":2,"height":2,"size":data.len(),"sha256":digest(data)})
    }

    fn frame(index: u32, payload: &[u8]) -> Vec<u8> {
        [index.to_be_bytes().as_slice(), payload].concat()
    }

    #[test]
    fn actual_decode_reencodes_valid_pixels_and_refuses_corruption_or_trailing_content() {
        let source = png_fixture(2, 2);
        let encoded = canonicalize(&source, Some((2, 2))).unwrap();
        assert_eq!(encoded.dimensions(), (2, 2));
        assert!(canonicalize(encoded.bytes(), Some((2, 2))).is_ok());
        assert_eq!(
            canonicalize(&source, Some((1, 2))).err(),
            Some("invalid-image-dimensions")
        );
        for end in 0..source.len() {
            assert!(canonicalize(&source[..end], None).is_err(), "{end}");
        }
        let mut trailing = source.clone();
        trailing.extend_from_slice(&source[source.len() - 12..]);
        assert!(canonicalize(&trailing, None).is_err());
        let mut corrupt = source;
        let idat = corrupt
            .windows(4)
            .position(|bytes| bytes == b"IDAT")
            .unwrap();
        corrupt[idat + 5] ^= 0xff;
        assert!(canonicalize(&corrupt, None).is_err());
    }

    #[test]
    fn offer_limits_and_format_are_independent_from_delivery() {
        let data = png_fixture(2, 2);
        let raw = metadata(&data);
        assert!(ImageOffer::parse(&raw.to_string()).is_ok());
        for (field, value) in [
            ("format", json!("image/jpeg")),
            ("width", json!(MAX_SIDE + 1)),
            ("size", json!(MAX_ENCODED + 1)),
            ("grant", json!("../foreign")),
            ("gen", json!(0)),
            ("sha256", json!("fake")),
            ("consented", json!(true)),
        ] {
            let mut candidate = raw.clone();
            candidate[field] = value;
            assert!(
                ImageOffer::parse(&candidate.to_string()).is_err(),
                "{field}"
            );
        }
        let bomb_header = png_fixture(16_385, 1);
        assert_eq!(
            canonicalize(&bomb_header, None).err(),
            Some("invalid-image-dimensions")
        );
    }

    #[test]
    fn indexed_receiver_rejects_duplicates_missing_chunks_and_digest_mismatch() {
        let data = png_fixture(2, 2);
        let offer = metadata(&data);
        let stage = || {
            ImageReceive::accepted(ImageOffer::parse(&offer.to_string()).unwrap(), || Ok(()))
                .unwrap()
        };
        let endpoints = stage().append(&frame(0, &data[..16])).unwrap();
        assert!(endpoints.append(&frame(0, &data[16..])).is_err());
        assert!(stage().append(&frame(1, &data)).is_err());
        assert!(stage().append(&frame(0, &vec![0; MAX_CHUNK + 1])).is_err());
        let incomplete = stage().append(&frame(0, &data[..16])).unwrap();
        assert!(incomplete.complete("transfer_fixture_01", 1).is_err());
        let mut altered = data.clone();
        altered[20] ^= 1;
        assert!(
            stage()
                .append(&frame(0, &altered))
                .unwrap()
                .complete("transfer_fixture_01", 1)
                .is_err()
        );
        let decoded = stage()
            .append(&frame(0, &data[..16]))
            .unwrap()
            .append(&frame(1, &data[16..]))
            .unwrap()
            .complete("transfer_fixture_01", 2)
            .unwrap();
        assert_eq!(decoded.dimensions(), (2, 2));
    }

    #[test]
    fn cancelled_peer_cannot_complete_buffered_image() {
        let live = Cell::new(true);
        let data = png_fixture(2, 2);
        let authorize = || if live.get() { Ok(()) } else { Err("revoked") };
        let staging = ImageReceive::accepted(
            ImageOffer::parse(&metadata(&data).to_string()).unwrap(),
            authorize,
        )
        .unwrap();
        let staging = staging.append(&frame(0, &data)).unwrap();
        live.set(false);
        assert_eq!(
            staging.complete("transfer_fixture_01", 1).err(),
            Some("revoked")
        );
    }

    #[test]
    fn send_and_receive_share_the_canonical_offer_and_indexed_bytes() {
        let source = canonicalize(&png_fixture(2, 2), None).unwrap();
        let transfer = "transfer_fixture_01";
        let offer = ImageOffer::outgoing(
            "session_fixture_01",
            "grant_fixture_01",
            9,
            1,
            transfer,
            &source,
        )
        .unwrap();
        let copied_offer = ImageOffer::parse(&serde_json::to_string(&offer).unwrap()).unwrap();
        let mut send = ImageSend::accepted(source, &offer, transfer, || Ok(())).unwrap();
        let mut recv = ImageReceive::accepted(copied_offer, || Ok(())).unwrap();
        while let Some(frame) = send.next_frame().unwrap() {
            recv = recv.append(&frame).unwrap();
        }
        let image = recv.complete(transfer, send.complete().unwrap()).unwrap();
        assert_eq!(image.dimensions(), (2, 2));
    }
}
