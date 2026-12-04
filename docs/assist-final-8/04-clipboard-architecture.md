# Phase 04 clipboard architecture

Windows baseline `edf8e6c64f6931f1596dff88fb65601774e90c0a`. Companion main inspected read-only at `5eebf0b0b128e940234c5f76fdaadbaede487eb2`.

The qualified manual text path uses the existing native runtime, protected approval UI, exact SessionGate resource authorization, private `resourceText` operations and the isolated DTLS clipboard lane. The public bridge carries transfer metadata only. The Phase 03 exact peer replacement remains authoritative.

This increment improves manual text controls, ownership, diagnostics and cancellation. It adds native registered-PNG read/write primitives, a bounded PNG codec, indexed image staging, and foundations for notification-based synchronization. PNG and sync component APIs have no live dispatcher. No build advertises the unsupported capabilities.
