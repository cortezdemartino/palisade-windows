# Clipboard acceptance

Native codec, indexed frames, directional grants, explicit Copy/Discard, sync generation/deduplication and cancel paths have unit or process evidence. The fixture tests use synthetic buffers. Live OS observation, actual clipboard ownership and Web permissions remain unverified on the exact pair.

| Case | Requirement | Real Windows/Web |
| --- | --- | --- |
| CLIP-01 | Windows manually sends text to Web | Not Verified |
| CLIP-02 | Web manually sends text to Windows | Not Verified |
| CLIP-03 | Windows requires local Copy | Not Verified |
| CLIP-04 | Windows sends PNG to Web | Not Verified |
| CLIP-05 | Web sends PNG to Windows | Not Verified |
| CLIP-06 | PNG decode, dimensions and digest match | Not Verified |
| CLIP-07 | Invalid image rejected | Not Verified |
| CLIP-08 | Independent directional grants | Not Verified |
| CLIP-09 | Revocation during transfer | Not Verified |
| CLIP-10 | Explicit sender sync activation | Not Verified |
| CLIP-11 | Explicit receiver auto-apply | Not Verified |
| CLIP-12 | Echo loop prevention | Not Verified |
| CLIP-13 | Sync Off stops observation | Not Verified |
| CLIP-14 | Termination stops sync | Not Verified |
| CLIP-15 | Resources continue during ordinary input yield | Blocked · physical cooperative delivery |
| CLIP-16 | Input-only Stop preserves authorized clipboard | Not Verified |
| CLIP-17 | Global Stop terminates clipboard | Not Verified |
| CLIP-18 | Peer replacement cancels stale operations | Not Verified |
| CLIP-19 | Late clipboard lane opens after file-only session | Not Verified |
| CLIP-20 | Image traffic cannot starve Stop | Not Verified |
| CLIP-21 | Diagnostics exclude clipboard contents and hashes | Not Verified |
| CLIP-22 | Protected desktop refuses operations | Not Verified |
| CLIP-23 | Actual Windows clipboard ownership and cleanup | Not Verified |
| CLIP-24 | Browser clipboard permission denial | Not Verified |

[Phase 04 evidence](04-interop-evidence.md)
