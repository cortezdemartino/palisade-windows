# Image transport

The owned DTLS clipboard lane implements both directions of the frozen Profile 2 transfer. A signed, current clipboard grant and the exact peer attempt gate the canonical offer, per-image acceptance and control messages. Native verification consumes each outbound packet or frame once. Outgoing indexed chunks carry 32 KiB each. Incoming indexed frames accept up to the existing 64 KiB payload limit and cross private IPC as bounded base64 fragments.

The receiver checks length, order, SHA-256 and dimensions and performs a full PNG decode before presenting Copy Image, Save Image or Discard. Negative responses use the existing file-reject, file-cancel and file-receipt packet forms. Completion status distinguishes transfer from verification. Payload bytes stay on the owned native and DTLS paths.

One staging slot per direction holds bounded data for the current attempt. Revocation, cancellation, loss and timeouts fence the transfer and release staging. Real authenticated exchange and emergency Stop under image load require disposable device evidence.
