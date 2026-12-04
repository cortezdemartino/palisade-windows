# Windows Assist threat model

The [Phase 01 cooperative-input security review packet](assist-final-8/01-security-review-packet.md)
extends this model with delivery-boundary threats and candidate acceptance tests.

The new physical observer is dormant and never supplies consent or injects input.
It combines low-level provisional holds with raw per-device holds and unresolved
transition journals; either source alone cannot clear ownership. Stale/lost stamps,
queue overflow, unsupported/ambiguous raw data, injected input and device-generation
loss retain uncertainty. The baseline remains unqualified. Windows hook timeout
can silently remove an interception hook, so hook heartbeats or prior canaries do
not establish delivery-time protection for the next synthetic UP. Observer source
review/fake-source tests do not resolve this enforcement blocker or qualify physical
overlap. [Scope and evidence](evidence/2026-11-10-physical-observation.md).

Monitor custody now has a bounded, launch/generation-bound evidence model and
dedicated no-input Windows qualification. Armed is recorded before ARM I/O; every
created child remains retained even when bootstrap/binding fails. Invalid ready or
release frames are sticky failures, and ordinary stdout cannot stand in for the
dedicated receipt. Probe and native completion modes are distinct. The tested
adapter cannot execute native input, and its synthetic mirror settlement cannot
prove normal owned-key cleanup. Actual native child/mirror wiring, protected UI,
physical overlap and integrated review remain open.
[Custody evidence](evidence/2026-11-09-monitor-custody.md).

Normal executor fencing now signals a retained per-generation native stop event
before closing stdin. The child observes the exact creator/event directly, with
wait-only rights, including before each primitive. This refuses buffered work even
while its old timestamp remains valid. Creator handle identity is checked across
the narrow DUP_HANDLE reopen. A signal racing an already-entered SendInput call
is not physical-delivery linearization; actual exit, positive cleanup and future
cooperative arbitration remain separate requirements.

The direct process monitor now atomically assigns its coordinator to a private non-killing/no-breakaway job and restricts inheritance to private pipes plus reduced-rights job/stop handles. A pre-launch scope guard and immediate coordinator-death stop precede descendant waits. Exact job zero is combined with a launch-bound channel proof and normal coordinator exit; a crash never becomes success solely because the job is empty. Both negotiated scopes remain non-authorizing. Positive executor/mirror release receipts are still required for input authority. A real stop-event-only descendant crash fixture catches the former stop-after-job-wait deadlock. [Evidence and limitations](evidence/2026-11-08-process-monitor.md).

Open integration requirement: native-sensitive dialogs and file drops must be protected from active remote input. The native coordinator must fence/reap/release old input before enabling approvals and hold a guard across the entire UI lifetime, including source selection/settings; replacement controllers/signing/warmup are refused. Trusted browser events and remotely produced drops are not host consent. Use an app-owned drop surface so the hosted page receives no file objects/contents before independent local per-file confirmation. Held Enter/Space/buttons, queued input, overlapping dialogs and cleanup-only UP events require real adversarial acceptance. This guard is Planned, not supplied by the application-wide quit barrier or existing fake consent tests.

The inactive owned remote input peer now checks the actual helper certificate before native peer acceptance and forwards only a single bounded control channel. Deterministic tests refuse expired peer proof at admission, queued dispatch and late native acceptance even if the watchdog has not run. Pre-admission traffic is bounded and discarded. Real Electron negatives exercise certificate substitution, channel misuse, malformed traffic, native stalls, cancellation and renderer loss with a fake sink. The live coordinator must derive the helper binding from verified native grants, sign only its own transport statement, revoke native flags synchronously on close and retain cleanup through child exit. These are integration requirements, not permission supplied by the transport.

Status: **Experimental, inactive**, October 26, 2026. This is an implementation assessment with independent component review, not a product security audit. Production main/preload do not expose the native/capture components. Fully compromised local hosts with sufficient privileges are outside the claimed boundary.

| Threat and precondition | Boundary and required authorization | Enforcement | Negative evidence | Remaining risk |
| --- | --- | --- | --- | --- |
| Malicious remote guest | Device/session/capability, native local consent and fresh lease | Strict canonical grants, immutable deadline, default deny, bounded one-use input permits | Wrong identity/capability, consent, expiry, generation and replay tests | Live gateway and peer qualification pending |
| Compromised host renderer / forged approval | Hosted page cannot approve native consent | Description v1 only; app-owned Win32 consent; no generic native route | Sender/frame/navigation and preload tests; native approval revalidation | XSS retains hosted account surface |
| Compromised guest renderer | Guest cannot broaden source, identity or directions | Exact helper transport/device/stream binding, separate grant checks | Wrong peer/device/source and unauthorized direction tests | Compromised authorized device can misuse its valid grant |
| Stolen token / forged grant | Issuer plus enrolled endpoint/device and local consent | Canonical Ed25519, independent endpoint identity, no Matrix token extraction | Real signature/tamper/untrusted-key fixtures | Production issuer enrollment is not yet independently authenticated; TOFU is insufficient qualification |
| Replayed grant / stale connection | Exact instance, epoch, nonce/generation, sequence and original deadline | One-use action permit, 100ms maximum, 20s monotonic lease | Replay, old gate/source/action, delayed permit and clock rollback tests | Live reconnect behavior pending |
| Permission revoked during blocked work | Current capability at each sensitive step | Terminal input suspension, directional resource cancellation, write-ahead ledger | Stalled cancellation, expiry and full-poll-after-suspension tests | Real transport/OS timing needs acceptance |
| Malicious IPC sender / subframe | Exact owner, main frame, document and bounded schema | Private creator-bound native pipes; exact local Electron sender/frame/protocol | Invalid frames, wrong PID/frame/origin, flood and process probes | Live native operations not exposed yet |
| Unauthorized local process | Same interactive user/session, verified creator/helper image | Parent creation time, SID/elevation/image/pipes; no inbound listener | Wrong parent, elevated normal mode and closed/foreign UDP tests | Same-user malware can deny service or compromise the user |
| Cross-user / protected desktop | Current interactive user and Default desktop | Per-step session/SID/UIPI/desktop checks; no service or elevation | Implemented refusal paths; real transitions Not Verified | No UAC/lock/security-prompt bypass claimed |
| Capture without consent / legacy bypass | Native picker and exact source operation | Hosted display denial; separate sandboxed provider; no automatic source | Modern/legacy hosted denial and owned picker/video/stop fixtures | Entire-monitor/privacy and canonical lifecycle integration pending |
| Hostile DOM / provider substitution | App-owned peers and actual observed certificates | No page signaling API; owned node reference; strict SDP/route checks | Wrong certificate, foreign sockets, hostile DOM and clone teardown | Socket checks are not a firewall/no-egress guarantee |
| Frozen capture peer / stale cancellation | Independent main/provider liveness | Monotonic fresh challenges; one outstanding per role; provider destruction | Frozen peers, delayed inspection, wall-clock rollback, cancel A/start B | OS/driver stalls and real hardware still require qualification |
| Source title/preview injection | Trusted local picker only | Text content, fixed CSP and bounded metadata | Existing picker fixture; owned selection tests | Previews contain sensitive local content; physical privacy review pending |
| Malicious received file | Independent receive grant and local save decision | Opaque selected handles, bounded chunks/quotas, integrity and MOTW; no execution | Tamper, truncation, quota, cancellation and collision tests | Malware scanning/SmartScreen interaction and live peer transfer pending |
| Arbitrary path / reparse / overwrite | Sender-selected source and recipient-selected destination | Fixed NTFS, held ancestors, volume handles, exclusive delete-on-close staging, atomic no-replace rename | Traversal/ADS/reserved names, parent rename, collision and process-exit cleanup tests | Local privileged filesystem compromise remains out of scope |
| Unauthorized clipboard / spoofing | Independent directional grant and local action | Off by default, bounded Unicode text, staged receive, per-operation checks, no logs/history | Off/revoked/race/size/format tests, fake clipboard only | Live OS adapter and peer encryption pending; no perfect secret detection |
| Input flood / resource exhaustion | Bound input and transfer quotas | 120/s burst 240, held-key bounds, one file/direction, 2MiB queue | Flood, malformed frames, payload/chunk bounds and stalled-cancel tests | Real network/performance load Not Verified |
| Guardian/child crash / concurrent controller | Slot retained until both dispatch is fenced and cleanup complete | Shared named-event lifetime in guardian and child; kernel identity checks; owned ledger release | Real parent/holder crash exclusion; fake-sink fence-before-UP/Drop tests | Physical stuck-key recovery and simultaneous process/OS failure Not Verified |
| Compromised backend | Native local consent and independently bound peer | Backend alone cannot supply native consent or observed certificate | Forged signature/binding/consent refusals | Service fail-open/race bugs and production trust policy still block activation |
| Compromised SFU / relay | Authenticated end-to-end media/data | Existing web E2EE preserved; no new live data transport | Local DTLS only; cross-client E2EE Not Verified | Separate content encryption and identity must be qualified |
| Malicious update / native binary tampering | Existing release key chain and packaged binary provenance | Signed updater/hash checks, ASAR manifest, locked native image and fuses; no runtime download | Signature/key rotation/hash/package regression checks | Signing-key/privileged-host compromise remains material |

A signature is not current authorization; encryption is not consent or peer identity. A checksum supplies integrity, not confidentiality. DPAPI protects storage for the current user, not against that user's compromised account. The named ownership object supplies exclusion, never permission; another local process may hold it to deny service.

Diagnostic guardian v1 remains diagnostic only; its immediate-exit watchdog is never a live cleanup fallback. The separate private channel now has bounded typed framing, atomic shutdown before ordinary dispatch, independent pulses, lifecycle-before-spawn registration and exact launch-nonce/channel-only proof plus real exit. Crashes/invalid output retain failed ownership. It starts no runtime or sensitive child, so it cannot attest their cleanup. Future active wiring must independently retain authenticated descendant ownership, keep urgent revocation free of locks/joins and treat cleanup panics as failure. Issuer qualification rejects first-use trust. Real consent, stop shortcut, input, lock/sleep, mixed DPI, transport encryption and cross-client acceptance remain required before activation.

Native bridge v1 adds exact schema/provenance checks, a live preload challenge, per-document event envelopes, cancellation outside the ordinary queue and one-shot source/peer terminal events. Tests cover stale signatures, reload, spoofed frames, full queues, late replacement events and exhausted lifecycle capacity. All four endpoint statement vectors are purpose-separated; a proof cannot substitute for a grant acknowledgement. Live enrollment tuple and actual observed remote certificate checks are still integration requirements. These component tests do not qualify the product against a compromised renderer.

The native enrollment tuple is private, non-deserializable and bound to the locally confirmed installation/account/device/endpoint and qualified issuer. Native session admission cannot derive the publisher from an offered grant. Revocation/Drop invalidates registered sessions, and dispatch observes global stop through blocking intent and final shortcut steps. Tests use synthetic native approval and actual temporary DPAPI identity keys; real dialogs/input and the owned remote gateway remain unqualified. Companion 82ac7de documents the corrected page safety budget and native resource/relay handoff in docs/50. Windows integration, omitted full-feature extensions and real joint qualification remain tracked in Windows#4.


## Cooperative scheduler checkpoint

The inactive [cooperative scheduler](ASSIST-COOPERATIVE-INPUT.md) adds these boundaries.
Its backend gate is false for the real OS adapters pending native arbitration and qualification.

| Threat | Enforcement and negative evidence | Remaining obligation |
| --- | --- | --- |
| Early helper barrier queued until after readiness | Original native ingress is compared to the readiness boundary; early barriers remain stale | Carry that original native boundary through the connected transport |
| Authority changes between periodic ticks | Opaque signed-gate semantic snapshot is checked on every admission and barrier | Bind actual peer/source/consent lifecycle in the live registry |
| Helper work continues inside an expanded shortcut after local activity | Independent atomic execution generation is checked at primitive boundaries; native-fence interruption retains cleanup ownership | Delivery-time OS arbitration must close the check/injection race |
| Handover is followed by an unacknowledged mirror update | Cleanup stays pending; terminal cleanup and Drop retry final mirror acknowledgement even with no local hold | Positive native receipts must cover both child and guardian mirror |
| Wrong or missing local-observation provenance | Exact native fence identity and original observation generation; foreign/replayed observations end admission, gaps remain uncertain | Physical/raw-input observation, device overlap, bounded callbacks and loss detection |

A low-level hook can be removed after a timeout, and SendInput reports insertion rather
than proof of downstream delivery. Callback progress or a bitmap cannot prove perfect
overlap protection. See Microsoft's [keyboard hook contract](https://learn.microsoft.com/en-us/windows/win32/winmsg/lowlevelkeyboardproc),
[mouse hook contract](https://learn.microsoft.com/en-us/windows/win32/winmsg/lowlevelmouseproc)
and [SendInput contract](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-sendinput).
Real-device timeout/removal, multiple-device and handover tests remain mandatory before advertisement.


## Operational endpoint key lifetime

Reusing a DPAPI endpoint signer could let a new native process confirm an old endpoint
tuple and authenticate an old still-valid lease after fresh local consent. The native
API now requires a separate memory-only EndpointIdentity for every implemented endpoint
signature. It is created from fresh Windows RNG material while preserving the validated
installation identity separately. An old service endpoint public key refuses the new
signer's lease authentication. [Evidence and remaining launch enforcement](evidence/2026-11-09-operational-endpoint-key.md).

The coordinator must own one signer per authority launch, never accept cached/page
leases, retain in-launch tombstones and use the same signer for future ICE/transport
statements. Key-type separation alone is not live restart or complete runtime acceptance.
