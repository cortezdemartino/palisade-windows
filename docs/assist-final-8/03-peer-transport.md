# Peer transport

The trusted-main isolated Chromium peer and native private channel are reused. SDP binds the expected fingerprint. Native accepts only the actual DTLS fingerprint observed in the owned peer and the exact sealed attempt. Native policy supplies ICE configuration. Relay-only failure never initiates a direct fallback.

Scope changes are confined to the private `resource-replace` RPC and attempt tracking. Its request carries session, old attempt and current resource grant ID. Its empty success response witnesses native retirement of that exact association. It adds no hosted-page operation. New resource or input connections still complete full peer preparation, certificate observation and readiness verification.

Component and fake-sink transport tests do not establish actual TURN, Firefox or real-service Windows acceptance. Those remain under Web #48/#49 and Windows #5.
