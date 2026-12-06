# Assist master completion matrix

Campaign: M4G-ASSIST-FINAL-6. Windows baseline
`ca983d074738d74bbe3388fc70578813e8421297`; latest companion inspected read-only at
`84b379f730d13490dad2417b30065442152f0035`. Updated November 15, 2026.

**Phase 07 release qualification: Blocked.** The Phase 07 ledger records current Windows and Web revisions, two canonical contract/fixture passes, 28 blocked cases, and no accepted native cases. [Qualification results](assist-final-8/07-acceptance-results.md) · [Phase 08 handoff](assist-final-8/07-to-08-handoff.md)
An implemented component, successful package or passing simulated test does not
establish a functioning accepted feature. No deployment, installation, production
activation or release is authorized by this campaign.

This is the authoritative feature inventory. Older dated checkpoint tables remain
historical evidence. Allowed classifications are Not Started, Implemented,
Integrated, Verified, Blocked, Not Verified and Approved. Verified below always
names its limited evidence class; no row is Approved for release.

## Functional inventory

| Feature | Windows/native implementation | Web/backend and UI | Automated evidence | Real-device acceptance / release | Remaining work and owner |
| --- | --- | --- | --- | --- | --- |
| Encrypted screen/window viewing | Qualification desktop connects owned picker, guarded source and isolated local video | Existing E2EE publication adapter; exact publication track and source-generation reconciliation pending | Owned-window, synthetic DTLS and capture refusal checks | Not Verified: WIN-C01/C02, CAP-01–07 | Enrolled screen/window publication, actual sender-track attribution and source replacement |
| Mouse control | Integrated: consent, signed authority, verified certificate, owned executor | Implemented | Verified: signed fixtures, fake sink, no-authority process/custody tests | Not Verified: WIN-I01/I03/I04/I05 | Windows/operator: actual mapped movement/buttons/wheel/drag and refusal tests |
| Keyboard control | Integrated: grant-scoped keys/modifiers/shortcuts | Implemented | Verified: Profile 2/ownership/negative tests | Not Verified: WIN-I02/I05 | Windows/operator: actual layouts, holds and cleanup |
| Virtual keyboard/Unicode | Integrated: native Profile 2 decoder/executor | Implemented | Verified: protocol/primitive tests | Not Verified: WIN-I02 | Windows/operator: exact text and permitted shortcuts on target apps |
| Native permission prompts | Integrated: enrolled identity, guarded consent, per-request cancellation | Implemented | Verified: no-authority cancellation/provenance tests | Not Verified: WIN-C01/I04/L02/T03 | Windows/operator: physical Allow/Deny, source and stale-dialog checks |
| Emergency Stop | Integrated: independent native event, retained custody and cleanup | Implemented | Verified: real no-authority process/event and simulated executor tests | Not Verified: WIN-L01/L03/L05/L07 | Windows/operator: actual held-input Stop under blocked/saturated work |
| Fresh control reacquisition | Integrated: same gate/deadline, new signed generation, consent and peer | Implemented: af21c9f conditional revocation and old-peer retirement inspected | Verified: signed/cancellation/cohort/cleanup tests | Not Verified: WIN-L02/L06 | Joint operator: actual replacement, old callbacks and delayed revocation acceptance |
| Seamless cooperative control | Dormant Rust coordinator implemented; Blocked on qualified Windows delivery arbitration | Blocked: frozen v3 requires 2,000 ms idle; proposed v4 requires native acceptance | Reference counterexample and signed-gate tests using simulated delivery | Blocked: WIN-Y01–Y04 plus new seamless cases | [Phase 01 decision](assist-final-8/01-feasibility-decision.md) and [Phase 02 handoff](assist-final-8/02-to-03-handoff.md) |
| Clipboard text | Integrated: qualification-only exact-direction Send, Copy/Discard, bounded ownership and one-use outbound verification | Implemented | Synthetic parser, consent/cancel/cleanup and DTLS fake-sink evidence | Not Verified: WIN-K01/CLIP-01–03 | Approved Windows device and actual Web exchange |
| Clipboard PNG images | Integrated in isolated qualification build: bounded PNG/DIB adapter, indexed transfer, protected Copy/Save/Discard | Implemented | Synthetic decode, digest, indexed staging and bidirectional orchestration tests | Not Verified: WIN-K01/CLIP-04–07 | [Approved Windows and browser acceptance](assist-final-8/04-image-transport.md) |
| Clipboard synchronization | Integrated in isolated qualification build: directional native consent, notification observer, rate/echo controls and urgent Off | Implemented | Synthetic broker, native gate and sender status/routing | Not Verified: CLIP-10–14 | [Approved Windows observation and browser acceptance](assist-final-8/04-sync-engine.md) |
| Single/multiple files | Integrated in isolated qualification: native selection, protected receive and Save, authenticated file lane and 32-entry queue | Implemented | Verified: metadata/path/broker and temporary-file tests | Not Verified: WIN-F01/F02 | [Actual Windows/Web transfer and native picker/Save](assist-final-8/05-cross-client-evidence.md) |
| File progress/cancel/retry | Integrated in isolated qualification: exact transfer status, cancel and safety lane | Implemented | Verified: component tests | Not Verified: WIN-F01/F02 | [Actual Windows/Web cancellation and load qualification](assist-final-8/05-progress-and-cancellation.md) |
| File resume | Integrated in isolated qualification: held checkpoints, current grant and explicit new-peer resume | Implemented | Verified: frozen resume fixtures and held-file revalidation tests | Not Verified: WIN-F03 | [Actual interrupted Windows/Web peers](assist-final-8/05-verified-resume.md) |
| Drag/drop | Integrated in isolated qualification: app-owned Drop, batch confirmation and guarded per-file selection | Implemented | Verified: frozen extension validation only | Not Verified: WIN-F02 | [Physical Explorer/native consent qualification](assist-final-8/05-native-drag-drop.md) |
| Pointer/annotations | Native overlay-only capability boundary | Source-generation and viewport reconciliation pending | Existing companion browser evidence at its recorded candidate | Not Verified: WIN-A01, CAP-16–20 | Joint operator: actual viewing and annotation regression on exact candidates |
| Multi-monitor | Native monitor identity and geometry fence; fresh selection after topology changes | Active source state and change-source controls pending | Geometry/source tests | Not Verified: WIN-C02/I03, CAP-08–15 | Physical negative coordinates, mixed DPI, portrait and monitor removal |
| Session/resource recovery | Integrated: independent liveness, exact peer retirement and explicit retained-file resume | Late-lane fix merged; Phase 05 Web companion aligns queue, resume bounds and cancellation | Verified: signed lease/reacquisition/orchestration tests | Not Verified: WIN-L02/L06/F02 | Real peer loss, fresh authorization and independent resource recovery on the approved pair |
| Crash/lock/sleep recovery | Integrated: terminal fencing/custody/cleanup components | Implemented | Verified: no-authority subprocess crash/parent-loss tests | Not Verified: WIN-L03–L07 | Windows/operator: real input/resource cleanup and no implicit restoration |
| Update coexistence | Integrated: shared quit/update cleanup barriers; signed in-app updater preserved | Implemented | Verified: updater, lifecycle and packaged fixtures | Not Verified: WIN-U01 installed active-session upgrade | Windows/operator: approved disposable installed upgrade with actual owned cleanup |

## Cross-cutting gates

| Gate | Classification | Evidence or exact dependency | Owner |
| --- | --- | --- | --- |
| Frozen compatibility | Verified: source/fixture comparison | Six sources, nine fixture families and all 30 cases match inspected companion; manifest SHA-256 `f9ac9d835333e341907ae63f2d2a497ef4944607ea60fc344e81ad64115606b0` | Windows/companion |
| Resource-only authority bootstrap | Integrated | Same registry, gate, original deadline and endpoint-wide lease lane; grants no OS consent or input readiness | Windows |
| Independent resource/input transport liveness | Integrated: transport only | Both sides have late-lane reconciliation. Exact-pair acceptance still requires clipboard-first and file-first cases. Live input requires explicit input Stop before replacement. [Phase 07 companion handoff](assist-final-8/07-companion-handoff.md) | Windows/companion |
| Companion stale peer loss / Stop Control | Implemented: source inspected | af21c9f includes exact conditional mutation, intentional retirement and scoped input Stop; joint real Windows acceptance remains Not Verified | Companion/operator |
| Approved qualification environment | Blocked | Existing Windows #5 requires disposable device/accounts, approved installation and isolated service/issuer pin; none supplied | Owner/operator |
| Production issuer trust | Blocked | Dedicated issuer and independently verified release pin, project-palisade#47; test issuer is sufficient for isolated tests | Owner/operator |
| Relay-only connectivity | Integrated: native configuration; actual relay Not Verified | Purpose-signed endpoint-ice, private ordinary lane and native-only gateway config preserve relay-only policy; actual isolated TURN credentials/relay evidence still required, project-palisade#48 | Windows/operator |
| Firefox qualification | Not Verified | Existing host limitations and project-palisade#49; no weakened browser security | Companion/operator |
| Integrated independent review | Not Verified | Focused component reviews do not satisfy candidate-specific full-chain review, project-palisade#33 | Independent reviewer |
| Candidate CI/package | Verified: ordinary disabled package at Phase 06 baseline | `00cfb2f` [Windows CI](https://github.com/cortezdemartino/palisade-windows/actions/runs/47619423622). [Phase 07 candidate manifest](assist-final-8/07-candidate-manifest.md) | Windows |
| Owner exact-candidate release approval | Not Verified | No full-feature approval and no release authorized by this brief | Owner |

## Next executable work

1. Resource-only/shared DTLS now connects to the retained native gate with separate
   readiness and cancellation. Finish permission-scoped payload dispatch and outbound
   framing before claiming working resource transport or enabling an OS action.
2. Complete protected resource consent, text/PNG adapters, transfer staging/chunks,
   extension progress/cancel/sync and owned drop UI using the existing brokers.
3. Native authenticated ICE is integrated; actual relay testing requires the
   [isolated setup prerequisites](ASSIST-QUALIFICATION-SETUP.md). Verify exact-candidate tests, packaging and CI; update this matrix with narrow
   evidence classifications after each integrated slice.
4. Run docs/54 against a real approved endpoint when Windows #5 prerequisites exist.
   Preserve every unexecuted case as Not Verified. The full product remains Blocked
   while seamless cooperative input lacks a proven safe mechanism.

No fixed-delay change to frozen v3, synthetic input record, mock endpoint or passing
unit suite satisfies the new seamless handoff requirement. A driver is a candidate
architecture only; this campaign does not authorize installing privileged code.
