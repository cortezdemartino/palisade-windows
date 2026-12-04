# Phase 01 architecture audit

Windows source audited at `4d780443c399eebd1ed816f7d2af46240fb62ee2`. Read-only inspection of companion main returned the same five contract blobs as the supplied Web baseline `5706b8edf26cbf4a60cc0dcfcb225756718208cc`. The Windows fixture mirror supplies the executable compatibility evidence.

| Companion contract at the pinned revision | Git blob |
| --- | --- |
| `apps/web/src/assist/control/cooperative.ts` | `caaadb956475a91c2b7e1776651d7c7a8a88f873` |
| `apps/web/src/assist/control/protocol.ts` | `29bfd8d51d8cf423932379add25b83ae06334d8c` |
| `apps/web/src/assist/native/extension.ts` | `005ac6ce6ca4b7c4fc27bcc32aa6d9d5f7ad03e1` |
| `docs/53-ASSIST-CONTRACT-FREEZE.md` | `2497291434e60b010c3e96eb476f3dae9532ae5c` |
| `docs/assist-interop/manifest.json` | `097b48339909fefb496cade0936f6f3bd9d1f552` |

| Boundary | Evidence and authority | Race or loss |
| --- | --- | --- |
| Physical keyboard/mouse → Windows | The device stack delivers input reports. Each physical device can independently own a hold. | Delivery may proceed without the Assist observer. Hotplug and power transitions can invalidate device tracking. |
| Windows → Raw Input | `WM_INPUT` provides device-specific observations. Registration and message handling belong to the observation window. | A report can already affect desktop delivery before the observing thread handles it. Registration loss or restart leaves a gap. |
| Windows → low-level hooks | Callbacks see event details and injected flags before posting. The Assist tag correlates its own traffic. | Tags are metadata. A timeout can silently remove the hook. An earlier callback or canary establishes no guarantee for the next UP. |
| Hook/raw queues → native observer | `windows/physical_activity.rs` and `observation.rs` correlate contributors and track observation quality. This path is dormant. The active fallback uses `windows/activity.rs`. | Missed transitions, restart, backlog or unmatched events can invalidate neutrality. No observer can atomically reserve the delivery decision. |
| Peer → native admission | Electron `native-runtime.cjs`, `native-bridge.cjs`, `native-extension.cjs`, `remote-input-policy.cjs` and `remote-input-peer.cjs` broker lifecycle, capability and authenticated transport. Native `SessionGate` in `stream.rs` owns grant, peer, lease, source and generation checks. | A packet can outlive an authority or epoch check. Execution needs final scope validation and cancellation. The renderer supplies no delivery authority. |
| Admission → executor | `cooperative.rs` models fencing and a dormant scheduler. `executor.rs` and `input.rs` validate actions and track helper intent. `windows/process_input.rs` retains the child and mirror custody. | Intent can predate insertion or survive uncertain completion. A valid helper ledger can coexist with a physical hold. |
| Executor → SendInput → target | `windows/input.rs` validates desktop, target and source, then inserts single events. UIPI constrains injection. Target delivery follows Windows routing and target-specific state. | Focus and physical state can change around insertion. Success is an insertion count. There is no conditional release bound to a device owner. |
| Stop → cleanup | `windows/lifecycle.rs` and `process_stop.rs` deliver a direct Stop witness. `cleanup.rs`, `input_owner.rs` and process custody retain ownership until positive scoped cleanup and exit evidence. Electron shutdown uses the lifecycle barrier. | Stop can fence future work while an already accepted event remains unresolved. Mirror release after child exit prevents two writers but still uses the same shared delivery mechanism. |

`executor.rs` already exposes an explicit delivery-time cleanup disposition. Keep that contract, the Guardian, SessionGate and custody model as the integration points. This phase changes no live code. [Microsoft Raw Input](https://learn.microsoft.com/en-us/windows/win32/inputdev/about-raw-input) · [Microsoft SendInput](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-sendinput)
