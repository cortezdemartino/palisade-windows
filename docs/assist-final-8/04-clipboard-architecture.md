# Phase 04 clipboard architecture

The Windows Phase 04 baseline was `edf8e6c64f6931f1596dff88fb65601774e90c0a`. The extended clipboard increment starts at `49bb671cfc7f0420844f1fa6e772a06899c4d39d`. Companion main was inspected read-only at `e8f6c655ec3b660d262e604f802ae3500b76d3ed`, following the original Web baseline `5eebf0b0b128e940234c5f76fdaadbaede487eb2`.

Text, PNG and directional text synchronization share the protected native approval UI, exact SessionGate resource authorization, private `resourceText` operations and authenticated DTLS clipboard lane. The hosted bridge carries control and status metadata. The exact Phase 03 peer attempt and resource grant remain the authority.

The isolated qualification builder accepts `--clipboard-image-and-sync` to opt in to native extended clipboard support. Supported v2/v3 negotiation advertises PNG and synchronization in that configuration. Ordinary builds retain the existing feature shape and restrictions. Production Assist remains disabled. See the acceptance matrix for qualification status.
