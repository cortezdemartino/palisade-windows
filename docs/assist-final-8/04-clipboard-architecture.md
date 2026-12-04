# Phase 04 clipboard architecture

Windows baseline `edf8e6c64f6931f1596dff88fb65601774e90c0a`. Companion main inspected read-only at `5eebf0b0b128e940234c5f76fdaadbaede487eb2`.

The qualified manual text path uses the existing native runtime, protected approval UI, exact SessionGate resource authorization, private `resourceText` operations and the isolated DTLS clipboard lane. The public bridge carries transfer metadata only. The Phase 03 exact peer replacement remains authoritative.

Manual text uses the qualification path. PNG has a bounded codec, registered-format primitives and indexed image staging. The inbound dispatcher is available only to an explicit trusted-main test opt-in. Outbound PNG and synchronization still lack live dispatchers. No build advertises those capabilities.
