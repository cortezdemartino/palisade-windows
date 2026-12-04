# Phase 03 integration architecture

Windows started at `2e2ff9f5dfea1b7a78d5cb5581838fa71339447f`. Web main inspected read-only at `1701cbf27cbd3f8efb06e78fd0d2c7f67d56eb94`. Rust reference main was `5a04078cf717c821722b7ca7dbad8c1dcbd4ade3`. Phase 01 rejected SendInput for cooperative delivery. Phase 02 delivered the dormant coordinator and no qualifying physical backend.

The qualification build owns one private runtime per Electron lifecycle. Trusted main uses the persistent live channel and native monitor. The monitor owns session registry, source binding, consent, lease, custody and stop. The isolated Electron data peer exchanges SDP, then reports the actual DTLS certificate to native. Native admission and execution remain under SessionGate. Web signaling and LiveKit publication keep their established roles.

Phase 03 fixes exact-attempt peer admission and replacement in that path. It adds an unwired immediate-handoff protocol model. Native enrollment, consent, identity, grants and resource direction remain independently enforced by existing code. Public capability declarations and activation policy are unchanged.
