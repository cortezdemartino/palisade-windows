# Palisade deferred real-device master register

## Exact candidate inventory

| Track | Windows SHA | Web SHA | Physical status |
| --- | --- | --- | --- |
| Current candidate (December 7) | b66da866246b502c84cb45ec2538757ef66407e2 (serde_json security update D7-01; CI artifact sha256:e59f86bd…6a38). Earlier the same day: 2a59112 | f3b355c (deployed 2026-12-07 00:58Z; `main` is 8c09eaba1ff4a9191a41a07fc621d675bffad4f1, a release-record commit with no app change) | Blocked — Environment |
| Previous candidate (December 6) | 5d2daf8b86f643997f8c99768b04ccabd96d37b1 | 8004d999964bf01375bf794098b54ef1cb7f8679 (served as 530f66f) | Superseded, never physically run |
| A · Phase 05 FILE | 5b36a9ef2929160a4df157c7c71d6994642001d0 | 0558d1678167b734bcc484765dee9c678670caa9 | Not Verified |
| B · Phase 04 CLIP | d64a0539920e60585febc370bf6760c607315941 | 7e07104338f68f091b4780e8d55bc761bd4a733f | Not Verified |

Current Windows CI: [Windows build run 47654558544](https://github.com/cortezdemartino/palisade-windows/actions/runs/47654558544) passed on 2a59112, including native guardian, native update trust, the Rust dependency audit, the tests and packaged-control verification. Artifact `palisade-windows-2a5911229d4cb5fb0aa0b2a2187a8b5d83c55070` has digest sha256:bbf2cfabec249916f1cff0eb3d93c459488e041ff757e3bf19d13435cb487519. That is the archive digest, not an approved installer digest.

Web deployment qualification as recorded in project-palisade `docs/RELEASE-NOTES.md` and `docs/16-RELEASE-CHECKLIST.md`: 8004d99 finished its r11 full High-tier run, with every non-#81 failure rerun in isolation. It was deployed on 2026-12-06 14:08Z as 530f66f, whose difference is a test-only change. f3b355c passed r12 with no accepted known failures and was deployed on 2026-12-07 00:58Z. Both records list signed-in production smoke and physical devices as Not Verified. These are managed-host pipeline results, not real-device acceptance. The served bundle digest is not recorded in either entry.

The December 6 source revisions resolved on December 6, 2026. Historical runs require original verified artifacts and matching configuration. The [Phase 07 package record](../assist-final-8/07-candidate-manifest.md) documents different build origins. The [ordinary Windows CI artifact](https://github.com/cortezdemartino/palisade-windows/actions/runs/47622111343/artifacts/15976109070) reports archive SHA-256 a238a564c0a3b0b69d9ae645f5ee4083cab5654740cf53dbf9a79da318a8ea10. Obtain the exact approved installer, helper, archive and served Web digests before testing.

## Windows and cross-client results

All rows use both repositories and the current pair. FILE and CLIP additionally have historical tracks A and B respectively. Owner @cortezdemartino tracks them in [Windows #5](https://github.com/cortezdemartino/palisade-windows/issues/5). Last physical run, physical verification revision and passing artifact are unrecorded for every row.

Use an approved disposable Windows 11 x64 machine, Windows 10 x64 for supported legacy coverage, Chromium helper on a second endpoint, two isolated accounts and the exact package, issuer and services in the [qualification setup](../ASSIST-QUALIFICATION-SETUP.md). Apply the hardware matrix below. Read each WIN ID's prerequisites, steps, pass and rejection criteria and evidence fields in the [frozen manifest](../../tests/fixtures/assist-interop-manifest.json). Windows input requires named-device approval and positive independent Stop. The cooperative cases also require independent delivery-time safety review.

Use the case-specific criterion and phase procedures in [CLIP](../assist-final-8/07-clipboard-acceptance.md), [FILE](../assist-final-8/07-file-transfer-acceptance.md) and [CAP](../assist-final-8/06-cross-client-evidence.md). Use synthetic content and fresh sessions with the minimum grants. Observe both peers and verify negative outcomes leave the denied operation unapplied and adjacent resources unaffected.

| ID | Feature and acceptance criterion | Current status / blocker | Related coverage |
| --- | --- | --- | --- |
| WIN-P01 | Pinned fixtures and web sources match the manifest | Blocked — Environment | — |
| WIN-P02 | Extension negotiation and fallback | Blocked — Environment | — |
| WIN-C01 | Real OS consent before screen or window capture | Blocked — Environment | CAP |
| WIN-C02 | Source replacement and encrypted viewing | Blocked — Environment | CAP |
| WIN-I01 | Mouse: move, buttons, double click, drag, wheel | Blocked — Authorization | CAP or enrollment where applicable |
| WIN-I02 | Keyboard: physical keys, modifiers, repeat, AltGr, dead keys, text | Blocked — Authorization | CAP or enrollment where applicable |
| WIN-I05 | Mouse-only release on focus loss (release authority) | Blocked — Authorization | CAP or enrollment where applicable |
| WIN-Y01 | Cooperative local input: the host uses their own mouse and keyboard during a session | Blocked — Safety | — |
| WIN-Y02 | Overlapping and held local input, ownership uncertainty | Blocked — Safety | — |
| WIN-Y03 | Terminal transitions during a yield stay terminal | Blocked — Safety | — |
| WIN-Y04 | Cooperative input negotiation and legacy peers | Blocked — Safety | — |
| WIN-I03 | Multi-monitor, scaling and negative origins | Blocked — Authorization | CAP or enrollment where applicable |
| WIN-I04 | Protected desktop isolation: UAC, lock, sleep and consent UI | Blocked — Authorization | CAP or enrollment where applicable |
| WIN-K01 | Clipboard text and PNG in each direction | Blocked — Environment | CLIP |
| WIN-K02 | Temporary clipboard synchronization and loop prevention | Blocked — Environment | CLIP |
| WIN-F01 | Multiple files, per-file acceptance, progress, cancel, SHA-256 | Blocked — Environment | FILE |
| WIN-F02 | Resume after connection loss | Blocked — Environment | FILE |
| WIN-F03 | Storage isolation and quota | Blocked — Environment | FILE |
| WIN-A01 | Pointer, laser, drawings, clear and revocation | Blocked — Environment | CAP |
| WIN-L01 | Emergency stop | Blocked — Environment | CAP or enrollment where applicable |
| WIN-L02 | Stop → request again → approve → fresh native consent → new grant → new peer → input | Blocked — Environment | CAP or enrollment where applicable |
| WIN-L03 | Expiry, revocation and cleanup states | Blocked — Environment | CAP or enrollment where applicable |
| WIN-L04 | One controller at a time | Blocked — Environment | CAP or enrollment where applicable |
| WIN-L05 | Process and descendant cleanup | Blocked — Environment | CAP or enrollment where applicable |
| WIN-L06 | Native peer loss, Reconnect and fresh authorization | Blocked — Environment | CAP or enrollment where applicable |
| WIN-L07 | Endpoint crash during an active session | Blocked — Environment | CAP or enrollment where applicable |
| WIN-U01 | Installer or update with an active Assist session | Blocked — Environment | — |
| WIN-T01 | Certificate binding and wrong peer | Blocked — Environment | CAP or enrollment where applicable |
| WIN-T02 | Relay-only policy and TURN | Blocked — Environment | CAP or enrollment where applicable |
| WIN-T03 | Endpoint issuer trust | Blocked — Environment | CAP or enrollment where applicable |
| CLIP-01 | Windows manually sends text to Web | Blocked — Environment | WIN-K01/K02 |
| CLIP-02 | Web manually sends text to Windows | Blocked — Environment | WIN-K01/K02 |
| CLIP-03 | Windows requires local Copy | Blocked — Environment | WIN-K01/K02 |
| CLIP-04 | Windows sends PNG to Web | Blocked — Environment | WIN-K01/K02 |
| CLIP-05 | Web sends PNG to Windows | Blocked — Environment | WIN-K01/K02 |
| CLIP-06 | PNG decode, dimensions and digest match | Blocked — Environment | WIN-K01/K02 |
| CLIP-07 | Invalid image rejected | Blocked — Environment | WIN-K01/K02 |
| CLIP-08 | Independent directional grants | Blocked — Environment | WIN-K01/K02 |
| CLIP-09 | Revocation during transfer | Blocked — Environment | WIN-K01/K02 |
| CLIP-10 | Explicit sender sync activation | Blocked — Environment | WIN-K01/K02 |
| CLIP-11 | Explicit receiver auto-apply | Blocked — Environment | WIN-K01/K02 |
| CLIP-12 | Echo loop prevention | Blocked — Environment | WIN-K01/K02 |
| CLIP-13 | Sync Off stops observation | Blocked — Environment | WIN-K01/K02 |
| CLIP-14 | Termination stops sync | Blocked — Environment | WIN-K01/K02 |
| CLIP-15 | Resources continue during ordinary input yield | Blocked — Environment | WIN-K01/K02 |
| CLIP-16 | Input-only Stop preserves authorized clipboard | Blocked — Environment | WIN-K01/K02 |
| CLIP-17 | Global Stop terminates clipboard | Blocked — Environment | WIN-K01/K02 |
| CLIP-18 | Peer replacement cancels stale operations | Blocked — Environment | WIN-K01/K02 |
| CLIP-19 | Late clipboard lane opens after file-only session | Blocked — Environment | WIN-K01/K02 |
| CLIP-20 | Image traffic cannot starve Stop | Blocked — Environment | WIN-K01/K02 |
| CLIP-21 | Diagnostics exclude clipboard contents and hashes | Blocked — Environment | WIN-K01/K02 |
| CLIP-22 | Protected desktop refuses operations | Blocked — Environment | WIN-K01/K02 |
| CLIP-23 | Actual Windows clipboard ownership and cleanup | Blocked — Environment | WIN-K01/K02 |
| CLIP-24 | Browser clipboard permission denial | Blocked — Environment | WIN-K01/K02 |
| FILE-01 | Windows sends one file to Web | Blocked — Environment | WIN-F01/F02/F03 |
| FILE-02 | Web sends one file to Windows | Blocked — Environment | WIN-F01/F02/F03 |
| FILE-03 | Sender requires correct direction | Blocked — Environment | WIN-F01/F02/F03 |
| FILE-04 | Recipient explicitly accepts | Blocked — Environment | WIN-F01/F02/F03 |
| FILE-05 | Recipient rejection prevents transfer | Blocked — Environment | WIN-F01/F02/F03 |
| FILE-06 | Encrypted chunk framing works | Blocked — Environment | WIN-F01/F02/F03 |
| FILE-07 | Exact size and SHA-256 verified | Blocked — Environment | WIN-F01/F02/F03 |
| FILE-08 | Verified receipt is correct | Blocked — Environment | WIN-F01/F02/F03 |
| FILE-09 | Saved receipt only after final commit | Blocked — Environment | WIN-F01/F02/F03 |
| FILE-10 | Multiple files queued | Blocked — Environment | WIN-F01/F02/F03 |
| FILE-11 | Every file independently approved | Blocked — Environment | WIN-F01/F02/F03 |
| FILE-12 | Per-file progress is accurate | Blocked — Environment | WIN-F01/F02/F03 |
| FILE-13 | Per-file cancellation works | Blocked — Environment | WIN-F01/F02/F03 |
| FILE-14 | One file failure preserves unrelated transfers | Blocked — Environment | WIN-F01/F02/F03 |
| FILE-15 | Resuming after connection loss works | Blocked — Environment | WIN-F01/F02/F03 |
| FILE-16 | Resume requires fresh active authority | Blocked — Environment | WIN-F01/F02/F03 |
| FILE-17 | Resume after revocation is refused | Blocked — Environment | WIN-F01/F02/F03 |
| FILE-18 | Resume after 10-minute expiry is refused | Blocked — Environment | WIN-F01/F02/F03 |
| FILE-19 | Old peer cannot resume on new peer without approval | Blocked — Environment | WIN-F01/F02/F03 |
| FILE-20 | Native drag/drop requires explicit local confirmation | Blocked — Environment | WIN-F01/F02/F03 |
| FILE-21 | Remote page never receives native paths | Blocked — Environment | WIN-F01/F02/F03 |
| FILE-22 | Reparse/junction and race attacks are refused | Blocked — Environment | WIN-F01/F02/F03 |
| FILE-23 | Destination collisions are safe | Blocked — Environment | WIN-F01/F02/F03 |
| FILE-24 | Quotas are enforced | Blocked — Environment | WIN-F01/F02/F03 |
| FILE-25 | Disk-full failure cleans up safely | Blocked — Environment | WIN-F01/F02/F03 |
| FILE-26 | Renderer crash retains correct cleanup ownership | Blocked — Environment | WIN-F01/F02/F03 |
| FILE-27 | Native helper crash leaves no exposed partial file | Blocked — Environment | WIN-F01/F02/F03 |
| FILE-28 | Input-only Stop preserves independently authorized files | Blocked — Environment | WIN-F01/F02/F03 |
| FILE-29 | Entire Assist termination stops all transfers | Blocked — Environment | WIN-F01/F02/F03 |
| FILE-30 | Large transfers cannot starve emergency Stop | Blocked — Environment | WIN-F01/F02/F03 |
| FILE-31 | Invalid packets and malicious metadata are rejected | Blocked — Environment | WIN-F01/F02/F03 |
| FILE-32 | No sensitive file data enters telemetry | Blocked — Environment | WIN-F01/F02/F03 |
| FILE-33 | Late file grant reconciles the resource channel | Blocked — Environment | WIN-F01/F02/F03 |
| FILE-34 | Actual Windows/Web transfer survives normal network conditions | Blocked — Environment | WIN-F01/F02/F03 |
| FILE-35 | Wrong peer/certificate/issuer cannot obtain file data | Blocked — Environment | WIN-F01/F02/F03 |
| CAP-01 | Select and share one monitor | Blocked — Environment | WIN-C01/C02, WIN-A01, WIN-L01–L07 |
| CAP-02 | Select and share one window | Blocked — Environment | WIN-C01/C02, WIN-A01, WIN-L01–L07 |
| CAP-03 | Native source consent required | Blocked — Environment | WIN-C01/C02, WIN-A01, WIN-L01–L07 |
| CAP-04 | Wrong source refused | Blocked — Environment | WIN-C01/C02, WIN-A01, WIN-L01–L07 |
| CAP-05 | Source destruction stops capture | Blocked — Environment | WIN-C01/C02, WIN-A01, WIN-L01–L07 |
| CAP-06 | HWND reuse cannot inherit authorization | Blocked — Environment | WIN-C01/C02, WIN-A01, WIN-L01–L07 |
| CAP-07 | Encrypted publication binds intended source | Blocked — Environment | WIN-C01/C02, WIN-A01, WIN-L01–L07 |
| CAP-08 | Two monitors with different DPI | Blocked — Environment | WIN-C01/C02, WIN-A01, WIN-L01–L07 |
| CAP-09 | Negative desktop origins | Blocked — Environment | WIN-C01/C02, WIN-A01, WIN-L01–L07 |
| CAP-10 | Portrait monitor | Blocked — Environment | WIN-C01/C02, WIN-A01, WIN-L01–L07 |
| CAP-11 | Monitor unplug/reconfiguration | Blocked — Environment | WIN-C01/C02, WIN-A01, WIN-L01–L07 |
| CAP-12 | Window resize and movement | Blocked — Environment | WIN-C01/C02, WIN-A01, WIN-L01–L07 |
| CAP-13 | Source switching | Blocked — Environment | WIN-C01/C02, WIN-A01, WIN-L01–L07 |
| CAP-14 | Old source callback cannot stop successor | Blocked — Environment | WIN-C01/C02, WIN-A01, WIN-L01–L07 |
| CAP-15 | Source switch invalidates stale input geometry | Blocked — Environment | WIN-C01/C02, WIN-A01, WIN-L01–L07 |
| CAP-16 | Pointer overlay aligns with selected source | Blocked — Environment | WIN-C01/C02, WIN-A01, WIN-L01–L07 |
| CAP-17 | Laser and drawing annotations | Blocked — Environment | WIN-C01/C02, WIN-A01, WIN-L01–L07 |
| CAP-18 | Annotation revocation | Blocked — Environment | WIN-C01/C02, WIN-A01, WIN-L01–L07 |
| CAP-19 | Host approval/denial | Blocked — Environment | WIN-C01/C02, WIN-A01, WIN-L01–L07 |
| CAP-20 | Helper UI accurately reports authority | Blocked — Environment | WIN-C01/C02, WIN-A01, WIN-L01–L07 |
| CAP-21 | Input-only Stop preserves permitted resources | Blocked — Environment | WIN-C01/C02, WIN-A01, WIN-L01–L07 |
| CAP-22 | Global Stop terminates dependent operations | Blocked — Environment | WIN-C01/C02, WIN-A01, WIN-L01–L07 |
| CAP-23 | Emergency Stop during file transfer | Blocked — Environment | WIN-C01/C02, WIN-A01, WIN-L01–L07 |
| CAP-24 | Emergency Stop during source switch | Blocked — Environment | WIN-C01/C02, WIN-A01, WIN-L01–L07 |
| CAP-25 | Renderer crash | Blocked — Environment | WIN-C01/C02, WIN-A01, WIN-L01–L07 |
| CAP-26 | Capture-provider crash | Blocked — Environment | WIN-C01/C02, WIN-A01, WIN-L01–L07 |
| CAP-27 | Native coordinator crash | Blocked — Environment | WIN-C01/C02, WIN-A01, WIN-L01–L07 |
| CAP-28 | Network loss and reconnection | Blocked — Environment | WIN-C01/C02, WIN-A01, WIN-L01–L07 |
| CAP-29 | Lock/unlock | Blocked — Environment | WIN-C01/C02, WIN-A01, WIN-L01–L07 |
| CAP-30 | Sleep/wake | Blocked — Environment | WIN-C01/C02, WIN-A01, WIN-L01–L07 |
| CAP-31 | Protected-desktop refusal | Blocked — Environment | WIN-C01/C02, WIN-A01, WIN-L01–L07 |
| CAP-32 | Account logout/session termination | Blocked — Environment | WIN-C01/C02, WIN-A01, WIN-L01–L07 |
| CAP-33 | Quit during active Assist | Blocked — Environment | WIN-C01/C02, WIN-A01, WIN-L01–L07 |
| CAP-34 | Update during active Assist | Blocked — Environment | WIN-C01/C02, WIN-A01, WIN-L01–L07 |
| CAP-35 | Cleanup failure blocks unsafe progression | Blocked — Environment | WIN-C01/C02, WIN-A01, WIN-L01–L07 |
| CAP-36 | Parent voice/video survives input-only Stop | Blocked — Environment | WIN-C01/C02, WIN-A01, WIN-L01–L07 |
| CAP-37 | No plaintext media downgrade | Blocked — Environment | WIN-C01/C02, WIN-A01, WIN-L01–L07 |
| CAP-38 | Wrong endpoint/peer rejected | Blocked — Environment | WIN-C01/C02, WIN-A01, WIN-L01–L07 |
| CAP-39 | Testing Center records no sensitive data | Blocked — Environment | WIN-C01/C02, WIN-A01, WIN-L01–L07 |
| CAP-40 | Assist UI accessibility and DPI acceptance | Blocked — Environment | WIN-C01/C02, WIN-A01, WIN-L01–L07 |

## Web and enrollment procedures

Every Web row uses the current Web SHA, with the current Windows SHA when paired. Owner @cortezdemartino. Physical run date, verification revision, passing package and observed result remain unrecorded. Use isolated test accounts and exact served bytes, except for the specifically approved production smoke account. Use current versions of the browser families and record the exact tested version. The headings identify the hardware. Record each scenario's actual result against its expected behavior. For permission denial, failure and recovery paths record the absent side effect and final recovery state. Where a scenario involves sound, leave its listening or playback acceptance for the owner.

### ASSIST-ENROLL · Native enrollment and DTLS

Blocked — Environment. Both repositories and current candidate. [Windows #5](https://github.com/cortezdemartino/palisade-windows/issues/5) owns the disposable Windows host, independent Chromium peer and separate issuer. Related WIN-T01–T03 and WIN-C01/C02. Use the [native enrollment procedure](../assist-final-8/07-native-enrollment.md). Verify dedicated identity, independently pinned test issuer, Matrix device, authorized session, local consent, authenticated DTLS media/data and revocation. Record only sanitized checks. Verify refusal of mismatched issuer/device/session/source/certificate, expired authority, stale peer and unauthorized reconnection. Review interrupted handshake and disconnected-state cleanup.

### WEB-10 · GPU VISUAL THEMES

**Status** Ready for Physical Test, needing a signed-in isolated test account. **Issue** [Web #121](https://github.com/cortezdemartino/project-palisade/issues/121). **Related** WEB-12 (touch), WEB-14 (voice call), WEB-22 (desktop resources).

**Named checks from #121 (docs/75 §7, §13).** Use a test account on a build that contains docs/75 (f3b355c does).
1. In Appearance → Themes, apply Cyberpunk, Glacier, Synthwave and Holographic in turn. Check the frosted panels, the glow on the selected channel and Server, and the animated background.
2. In Appearance → Animation, try Balanced and then Enhanced. Scroll a busy channel and drag a floating window. Record any stutter, with the frame-time measurement.
3. In Appearance → Backgrounds, choose an animated scene and join a voice call. The background must stop moving during the call, because "Pause decorative animation" is on by default.
4. Repeat steps 2 and 3 on a phone or tablet where one is available.

Without a GPU, Palisade detects software rendering and shows still backgrounds on Balanced. Results from the VPS cannot close this.

**Equipment available December 7.** The owner's Windows 11 PC has an NVIDIA RTX 5060. The display mode read 2560×1440 and later 1920×1080 on December 7, so record the mode and scaling at run time. It is fit for the high-end GPU row, and for the high-DPI row once that is confirmed at run time. Low-end and midrange GPU comparisons need other hardware.




Required hardware:

A real PC with hardware GPU acceleration.

Test:

- Expressive gradient themes.
- Neon/glow effects.
- Animated scenes.
- Video backgrounds.
- Image backgrounds.
- Glass/transparency effects.
- Blur.
- Theme switching.
- Font selections.
- Background scaling.
- UI readability.
- GPU utilization.
- Memory utilization.
- Animation smoothness.
- Reduced-motion behavior.
- Background video lifecycle.
- Window resizing.
- Fullscreen transitions.

Compare:

- Hardware acceleration enabled.
- Hardware acceleration disabled, where supported.
- Low-end GPU.
- Midrange GPU.
- High-DPI display.

Record actual measurements.

Check for:

- Excessive CPU/GPU usage.
- Dropped frames.
- Animation stutter.
- Memory leaks.
- Incorrect blending.
- Visual artifacts.
- Inaccessible contrast.
- Frozen video backgrounds.
- Background activity after leaving the page.

Do not mark this complete from screenshots captured only in a headless VPS browser.


### WEB-11 · APPEARANCE SYNC

**Status** Blocked — Environment. **Issue** [Web #117](https://github.com/cortezdemartino/project-palisade/issues/117). **Related** WEB-21 uses separate notification rules.




Required:

Two authenticated browsers or devices.

Test:

1. Sign into the same account on two devices.
2. Change theme on device A.
3. Verify device B receives the change.
4. Change font settings.
5. Change interface scale.
6. Change background.
7. Change applicable layout preferences.
8. Refresh one device.
9. Sign out and sign back in.
10. Change settings on both devices concurrently.

Verify:

- Correct final state.
- Defined conflict resolution.
- No stale preference overwrite.
- No oscillating updates.
- No lost updates.
- No unintended cross-account leakage.
- Correct persistence.

Use actual independent browser sessions.


### WEB-12 · TOUCH DRAGGING AND FLOATING WINDOWS

**Status** Blocked — Environment. **Issue** [Web #108](https://github.com/cortezdemartino/project-palisade/issues/108). **Related** —.




Required:

Physical touch-capable device.

Test:

- Channel dragging.
- Server dragging.
- Floating-window movement.
- Floating-window resize.
- Touch scrolling.
- Long press.
- Touch cancellation.
- Multi-touch interactions.
- Drag/drop between valid targets.
- Accidental movement prevention.
- Viewport boundaries.
- Orientation changes.
- Touch keyboard visibility.

Use genuine touch input.

Synthetic mouse events do not qualify touch acceptance.

Ensure touch and pointer behavior do not break existing mouse/keyboard interactions.


### WEB-13 · ACCESSIBILITY

**Status** Blocked — Environment. **Issue** [Web #27](https://github.com/cortezdemartino/project-palisade/issues/27), Windows part. **Related** CAP-40 (Assist UI accessibility and DPI).

**Windows part from #27.** Use Windows High Contrast, plus NVDA or JAWS, with real browser zoom (not device emulation) at 100%, 200% and 400%. Cover the M4K inspector, the channel-creation summary, recovery, and the announcement/read-only composer listed in #27, as well as the areas below. Narrator is present on the owner's PC; NVDA and JAWS are not installed. Automated axe and viewport passes do not close this.




Required:

A PC with appropriate assistive technology.

Test with:

- A real screen reader.
- Keyboard-only navigation.
- Browser zoom.
- Windows High Contrast.
- Reduced motion.
- Large text.
- High-DPI scaling.
- Focus visibility.
- Modal/dialog focus.
- Drag/drop accessibility alternatives.
- Native browser controls.

Cover:

- Home.
- Servers.
- Channels.
- Messages.
- Settings.
- Appearance.
- Notifications.
- Voice/video.
- Assist.
- Member controls.
- Administration.

Record accessibility failures with exact component and reproduction.

Do not assume that automated accessibility checks replace actual assistive-technology use.


### WEB-14 · REAL VOICE, VIDEO & SCREEN SHARE

**Status** Blocked — Environment. **Issue** [Web #17](https://github.com/cortezdemartino/project-palisade/issues/17). **Related** WEB-16/17/19; physical sound reserved.

**GPU part of #17.** Use a real camera and microphone, and screen sharing with hardware video encode/decode on a GPU-equipped PC. Record whether hardware acceleration was actually used, from the browser's media internals or WebRTC stats `encoderImplementation`/`decoderImplementation`, alongside CPU use. The owner's PC has no camera, so camera video needs another device.




Required:

Multiple physical devices on different networks, actual microphones, cameras, speakers and screen-share sources.

Test:

- Two-person audio.
- Two-person video.
- Screen sharing.
- Real microphone selection.
- Real camera selection.
- Real speaker/output selection.
- Mute.
- Deafen.
- Device unplug/replug.
- Device replacement.
- Permission denial.
- Reconnection.
- TURN relay.
- WAN connectivity.
- Restricted networks.
- Packet loss.
- High latency.
- Jitter.
- Browser backgrounding.
- 5–10 concurrent participants.

#### Quality evaluation

Measure:

- Join success.
- Audio continuity.
- Video continuity.
- Screen-share quality.
- Latency.
- Packet loss.
- Connection recovery.
- Device-switching behavior.
- CPU and memory use.

Verify that media encryption remains active.

Use approved synthetic visual content for sensitive screen-share checks.

Do not treat an existing VPS loopback voice test as a real multi-network call.


### WEB-15 · LUMEN SOUND PACKS

**Status** Not Started · reserved for owner listening. **Issue** [Web #122](https://github.com/cortezdemartino/project-palisade/issues/122). **Related** —.




Required:

Real speakers or headphones.

Test actual listening quality for the current 40-cue Lumen pack.

Cover:

- Every available cue.
- Normal volume.
- Quiet volume.
- Loud volume.
- Speaker playback.
- Headphone playback.
- Cue clarity.
- Audible clipping.
- Unexpected distortion.
- Excessively loud or quiet cues.
- Consistent perceived loudness.
- Notification overlap.
- Repeated rapid notifications.
- Sound disabling.
- Sound-pack switching.
- Classic versus Lumen preferences.

Do not mark sound quality accepted merely because audio files are valid or playback events fire.

A human listening review is required.


### WEB-16 · SAFARI / WEBKIT

**Status** Blocked — Environment. **Issue** [Web #122](https://github.com/cortezdemartino/project-palisade/issues/122). **Related** WEB-14/17/19.


Required:

An actual Mac or iPhone with Safari/WebKit.

Test:

- Login.
- Account navigation.
- Messages.
- Channels.
- Themes.
- Floating windows where supported.
- Media playback.
- Voice calls.
- Video calls.
- Device permissions.
- Clipboard limitations.
- File selection.
- Notifications.
- Screen sharing where supported.
- Layout and scrolling.
- Session persistence.

Differentiate genuine Safari behavior from a desktop Chromium browser pretending to use a Safari user agent.

Document unsupported platform features instead of inventing support.


### WEB-17 · REAL MOBILE DEVICES

**Status** Blocked — Environment. **Issue** [Web #122](https://github.com/cortezdemartino/project-palisade/issues/122). **Related** WEB-14/16/18.


Required:

Physical phone.

Prefer at least one Android and one iPhone if available.

Test:

- Portrait layout.
- Landscape layout.
- Dynamic viewport.
- On-screen keyboard.
- Safe-area insets.
- Notches and display cutouts.
- Touch targets.
- Floating panels.
- Responsive message composer.
- Server switching.
- Channel navigation.
- Media calls.
- Microphone permissions.
- Camera permissions.
- Call interruption.
- Backgrounding.
- App/browser resume.
- Notifications.
- Reconnection.

Measure actual UI behavior.

Do not mark phone acceptance passed from desktop responsive-mode emulation alone.


### WEB-18 · REAL OPERATING-SYSTEM NOTIFICATIONS

**Status** Blocked — Environment. **Issue** [Web #122](https://github.com/cortezdemartino/project-palisade/issues/122). **Related** WEB-15/17/21.


Required:

PC or phone with real OS notification support.

Test:

- Notification permission.
- Notification banners.
- Notification center.
- Lock-screen behavior.
- Focus/Do Not Disturb.
- Muted channels.
- Mention notifications.
- Direct messages.
- Sound selection.
- Foreground versus background.
- Browser closed/reopened where supported.
- Multiple signed-in devices.
- Permission revocation.
- Duplicate prevention.

Verify the actual OS-visible notification.

A JavaScript Notification API mock does not qualify the case.


### WEB-19 · REAL SCREEN-SHARE PICKER

**Status** Blocked — Environment. **Issue** [Web #122](https://github.com/cortezdemartino/project-palisade/issues/122). **Related** WEB-14/16; Windows CAP cases use a separate native picker.


Required:

A physical PC.

Test:

1. Start a screen share.
2. Verify genuine browser/OS picker.
3. Choose a monitor.
4. Choose an application window.
5. Cancel the picker.
6. Deny capture.
7. Switch sources where supported.
8. Close the selected source.
9. Stop sharing.
10. Check privacy boundaries and cleanup.

Verify that the selected content reaches the intended participant through the existing media system.

No automatic silent capture.

No picker bypass.

No capture of unrelated sources.


### WEB-20 · APPROVED PRODUCTION SMOKE TEST

**Status** Blocked — Authorization. **Issue** [Web #122](https://github.com/cortezdemartino/project-palisade/issues/122). **Related** —.


Required:

Explicitly approved production test account.

This is different from the normal disposable VPS test suite.

#### Preconditions

- Deployment qualification has finished.
- Exact deployed version is known.
- Production test account is authorized.
- Test scope is explicitly approved.
- No destructive operations.
- No privileged Assist activation.
- No sensitive test data.

#### Suggested checks

- Sign in.
- Load Home.
- Open test Server.
- Open test Channel.
- Send and delete designated test message.
- Check current theme.
- Check media availability.
- Check notification preferences.
- Verify logout.
- Verify expected account persistence.

Do not touch actual user content.

Do not modify production infrastructure or feature flags.

Do not infer signed-in acceptance from a deploy pipeline result.

#### Current deployment tracking

The user's most recent reported Web deployment qualification for `8004d99` was still running.

Check its current actual status before recording a result.

Do not declare it successful without evidence.

Do not start a duplicate deployment merely to complete this test.


### WEB-21 · TWO-DEVICE NOTIFICATION RULE SYNC

**Status** Blocked — Environment. **Issue** [Web #122](https://github.com/cortezdemartino/project-palisade/issues/122). **Related** WEB-11 and WEB-18.


Required:

Two real authenticated devices.

Test concurrent updates within one synchronization window.

#### Scenarios

1. Device A changes a notification rule.
2. Device B receives it.
3. Device B changes a different rule.
4. Device A receives it.
5. Both update the same rule nearly simultaneously.
6. Refresh both.
7. Disconnect one device.
8. Reconnect it.
9. Verify final state.
10. Restart both sessions.

Verify:

- Defined conflict resolution.
- No lost updates.
- No stale overwrite.
- Correct final persisted rule.
- No duplicate notifications.
- No cross-account changes.

Keep this separate from appearance synchronization because its data and behavioral consequences differ.

### WEB-22 · DESKTOP WEB ON REAL HARDWARE: RESOURCES UNDER NORMAL USE

**Status** Ready for Physical Test, needing a signed-in isolated test account. **Issue** [Web #122](https://github.com/cortezdemartino/project-palisade/issues/122), desktop part. **Related** WEB-10 (GPU), WEB-18 (Windows notifications and permission changes), WEB-19 (picker with a second person).

**Hardware:** a physical Windows PC with a current Chromium and Firefox. The browser screen picker needs a second person on a second device (WEB-19). Real Windows notifications and permission grant/revoke go under WEB-18.

**Procedure:** sign in to the isolated test deployment and use the client normally for 30 minutes: read and send in two channels, switch Servers, open settings, and run a 10-minute voice call. Sample each browser's task manager every 5 minutes for CPU, memory and process count. Record peak and steady-state values, idle versus active, and whether memory returns after you leave a call.

**Expected:** no unbounded memory growth across the 30 minutes, idle CPU near zero with decorative animation paused, and no background activity after the tab is closed.

**Evidence:** browser version, GPU and driver, served SHA and bundle digest, the sampled table, and a sanitized note of any outlier.

## Windows desktop native items added December 7

### WIN-TC · Testing Center crash detection and desktop telemetry (TC-02/TC-03)

**Issue** [Web #92](https://github.com/cortezdemartino/project-palisade/issues/92). **Repository** palisade-windows (`src/diagnostics`, [DIAGNOSTICS.md](../DIAGNOSTICS.md)); the Rust client part is palisade-rust. **Related** CAP-39 (Testing Center records no sensitive data), WIN-L05/L07.

**Procedure** (from #92): use a throwaway profile, and only a development or staging Testing Center, never production.
1. Start from `main`.
2. Close normally and restart. Expect `app.lifecycle` launch, ready and quit events and a `performance.measure` cold-start event, with no names, paths or message text.
3. End the app with Task Manager and restart. Expect an inferred `unclean-exit` summary in `diagnostics\pending` with `correlationId` set, the "Palisade closed unexpectedly" prompt, and a `recover` event.
4. Run it for more than 10 minutes. Expect memory, CPU and process-count samples.
5. Optional: repeat steps 2 and 3 with the palisade-rust Windows CI build under `%LOCALAPPDATA%\PalisadeRustDev\diagnostics\queue`.

**Status** Partial: steps 1–4 Passed on a physical Windows runtime with the unpackaged development build at 2a59112, on December 7, 2026 at 10:16–10:34 UTC ([evidence](evidence/2026-12-07-win-tc-92.md)). Step 5 is Not Verified. The installed signed package, real renderer/GPU/OOM and native-helper crashes, and consented submission to a development or staging Testing Center are Not Verified and need owner review. The evidence type is "physical runtime, development build", which does not close the case.

### WIN-GPUI · Continue Anywhere and synced drafts in the native Rust/GPUI client

**Status** Blocked — Implementation. **Issue** [Web #79](https://github.com/cortezdemartino/project-palisade/issues/79). **Repository** palisade-rust, which is outside the two campaign repositories. **Related** Web #72 and #75.

This is not only a test. #79 lists three pieces of engineering work that come first:
- repairing the native CI documentation step, whose p6 evidence hashes were recorded from uncommitted harness files;
- account-actor continuity in `palisade-matrix/src/worker.rs`;
- the GPUI surface.

All of it needs a Windows machine with the native MSVC toolchain. Since December 7 the owner's PC has VS 2022 Build Tools with the MSVC toolchain, but the GPUI client and `webrtc-sys` have not been built there. Once the work is implemented, the physical check is: sign in with the same test account on the native client and on Web, start a draft on one, and confirm it continues on the other. Cover conflict heads, tombstones and recovery-key replacement (#79, web `611506d`/`b2d5d1b`).

### WIN-SC · Shared control (TeamViewer-style), WIN-S01–S07

**Status** Blocked — Implementation. **Decision** [owner decision, December 7](../evidence/2026-12-07-shared-control-decision.md). **Design** [ASSIST-SHARED-CONTROL.md](../ASSIST-SHARED-CONTROL.md). **Related** WIN-Y01–Y04, which stay Blocked — Safety for the separate `localYield` contract, and WIN-GATE.

In this mode the host and the helper both use the host's mouse and keyboard, and host input does not end control. The same-key early release is accepted by the owner. The physical cases are WIN-S01–S07 in the design, on two approved disposable Windows 11 PCs only. Prerequisites: the native, Web and Electron implementation, independent review, and the WIN-GATE approval for named devices.

### WIN-GATE · Windows native Assist endpoint privileged integration

**Status** Blocked — Authorization. **Issue** [Web #33](https://github.com/cortezdemartino/project-palisade/issues/33), with [Windows #5](https://github.com/cortezdemartino/palisade-windows/issues/5) for the equipment. **Related** WIN-I01–I05, WIN-Y01–Y04, WIN-C01/C02, ASSIST-ENROLL.

This is a gate, not a test case. Owner architecture approval and the dormant-component review are recorded in #33; do not request them again. Installation, real input, real capture, production activation and release are not approved. The WIN input and capture rows above stay blocked until #33 records approval for named disposable devices and the Windows #5 equipment exists. Do not count it as an additional failure in aggregate reports.


## Hardware and environment matrix

| Equipment or access | Coverage and sharing |
| --- | --- |
| Approved Windows 11 x64 host | Reuse for WIN, native resource and lifecycle cases, GPU, picker and OS notifications as appropriate. Use Windows 10 x64 separately for supported legacy coverage. |
| Mixed-DPI desktop, portrait/negative origin, multiple physical input devices | WIN-I03, CAP geometry and device loss. Cooperative same-key/button actuation stays gated. |
| GPU-enabled PC with high DPI | WEB-10. Use a second GPU class for low/midrange comparison or swap hardware on the same test system. |
| Touchscreen, desktop screen reader and contrast mode | WEB-12/13. A touch-capable Windows host may cover both tracks. |
| Two authenticated devices | WEB-11/21. Reuse two accounts/endpoints for Assist where isolation permits. |
| Independent networks, camera, microphones and approved testers | WEB-14 and relay checks. Use distinct WAN paths and add participants for load coverage. Lumen speakers/headphones and listening are owner-run. |
| Physical Android and iPhone or Mac | WEB-16/17/18. An iPhone can cover Safari and mobile. |
| Approved isolated service, issuer, TURN, host and helper identities | All native enrollment and cross-client Assist work. Use a separate scoped identity for WEB-20 production smoke. |

## Evidence and result promotion

Run the [read-only local preflight](../../scripts/Get-DeviceQualificationPreflight.ps1) first. Attach sanitized outcome records keyed by case and candidate. Record UTC run time, operator/reviewer, SHA values and artifact SHA-256, device class, OS/browser, account class, environment, expected and actual results, status, evidence type and evidence reference. Preserve rejected results alongside retests. Keep account data, clipboard contents, sensitive screen captures, keys, tokens and private identifiers out of artifacts. Use the frozen Web acceptance evidence/readiness evaluator for WIN results and preserve its native evidence requirements.

The register has 146 case/family rows: 129 frozen and phase IDs, 13 Web families (WEB-10 to WEB-22), one enrollment family, two Windows desktop items (WIN-TC and WIN-GPUI) and the shared control family WIN-SC (added December 7). WIN-GATE is a gate, not a case, and is not counted. Related rows share coverage and retain separate outcomes. This is a row count. An atomic scenario or feature count across overlapping suites has not been established.

## December 6 campaign disposition

Local preflight saw Windows 11 Home build 26300, an RTX 5060, two active monitor records and no touchscreen reported. Browser acceleration, physical display geometry, screen reader and approved test services still require verification.

- Zero physical passes. WIN-Y01–Y04 remain Blocked — Safety. WIN-I01–I05 and production smoke require explicit scoped authorization. Lumen and listening checks are reserved for the owner.
- [Windows CI build 112](https://github.com/cortezdemartino/palisade-windows/actions/runs/47622111343) passed for 5d2daf8. Initial local Node 24 run recorded 308 passes, three dependency-loading failures and one nested reporter assertion failure. Local Assist and updater Rust compilation stopped because MSVC link.exe was unavailable.
- Web dispatch and push workflow searches returned no runs for 8004d99. The repo documents managed-host verification while Actions is disabled. Current managed-host deployment qualification remains unverified.
- The [previous defect ledger](../assist-final-8/07-defect-register.md) remains open where indicated. Installing locked Electron dependencies and setting the nested test reporter explicitly to TAP resolved the four local JS failures. The focused Manager run passed all 3 tests and the full retest passed all 323. The missing linker remains an environment finding.
- Release blocked. Complete exact-package verification, approved isolated endpoint testing, native Stop and protected-desktop checks, Web device testing and independent safety review. Any limited preview requires separate approval.

## December 7 campaign disposition

Candidates: Windows 2a59112 and Web f3b355c (deployed). The [preflight](evidence/2026-12-07-preflight.json) shows the owner's Windows 11 PC with:
- one active monitor, whose mode changed between 2560×1440 and 1920×1080 during the session;
- no touchscreen and no camera;
- Narrator only, with no NVDA or JAWS;
- Edge and Firefox;
- no MSVC linker at preflight time. The owner later installed VS 2022 Build Tools 17.14; see the Rust result below.

This PC is the owner's personal desktop. It is not a disposable Assist endpoint, so no native input, capture, clipboard, file or Assist actuation was run on it.

- **Physical results this campaign:** WIN-TC steps 1–4 passed (development build; see WIN-TC). All other rows are unchanged. The WIN, CLIP, FILE, CAP and Web physical pass counts remain zero. WIN-Y01–Y04 remain Blocked — Safety.
- **Windows JavaScript on real Windows:** `node --test tests/*.test.cjs` passed 323/323 at 2a59112 with Node 24.23.0, after `npm ci`.
- **Windows Rust on real Windows:** Pass (unit level) at 26a69ac, whose native sources match the b66da86 candidate.
  - *Earlier, unattended:* blocked. The gnu-host Rust install could not link its build scripts, and installing the MSVC Build Tools needs administrator approval.
  - *Setup:* the owner approved the install later the same day. VS 2022 Build Tools 17.14 with the VC tools workload, and Rust `1.98.1-x86_64-pc-windows-msvc`.
  - *Commands:* the `test:update-native` and `test:assist-native` sequences from `package.json` (fmt check, clippy `-D warnings`, and every `cargo test --locked` feature variant). All exited 0.
  - *Counts:* native/update passed 26 tests in each of 2 variants. native/assist passed 338 in each of 3 variants (lib 257, plus integration suites of 9, 18, 4, 5, 31 and 14).
  - *Node on PATH:* two update tests start `node` to compare signing formats. They fail with "program not found" when Node 24 is not on PATH. That is a setup requirement, not a defect.
  - *Not run:* `test:assist-process`, which launches the real guardian process. These unit builds refuse real clipboard, capture and input access under `cfg(test)`, so no user data or physical input was touched.
- **Web deployment qualification:** the 8004d99 run (r11) is complete. It was deployed as 530f66f, then superseded by f3b355c (r12, deployed 2026-12-07 00:58Z). Signed-in production smoke is Blocked — Authorization: there is no approved production test account, and none was used.
- **Web physical families:** WEB-10 (GPU) and WEB-22 (desktop resources) are now Ready for Physical Test on the owner's PC. Both still need an isolated test deployment with a disposable account (#122). No signed-in Web test was run.
- **New entries:** WEB-22, WIN-TC (#92), WIN-GPUI (#79) and WIN-GATE (#33). The theme, NVDA/JAWS and hardware-video specifics from #121, #27 and #17 were folded into WEB-10, WEB-13 and WEB-14.
- **Defect D7-01 (security, dependency), fixed:**
  - *Found:* after the docs-only push 97d16af, the Windows build's native dependency audit failed ([run 47801681818](https://github.com/cortezdemartino/palisade-windows/actions/runs/47801681818)). Both native crates pinned `serde_json =1.0.154`, which is affected by RUSTSEC-2026-0649 (RawValue from a Map skips JSON validation) and RUSTSEC-2026-0650 (stack overflow parsing untrusted input). Both advisories were published on 2026-12-06, after 2a59112 had passed.
  - *Fixed:* b66da86 pins `=1.0.157` in native/assist and native/update and changes only the lockfile entries.
  - *Verified:* the full Windows build passed on the fix branch before `main` moved ([run 47804799068](https://github.com/cortezdemartino/palisade-windows/actions/runs/47804799068)): audit, native guardian and update tests, JS tests, installer and packaged controls. Artifact digest sha256:e59f86bd2bc18fed421f2d82973064aeec09e0483f5c06fd2f7442e4ea066a38.
  - *Impact on qualification:* the current Windows candidate becomes b66da86 or later. Physical case results are unaffected because none exist.
- **Other defects:** none reproduced. The preflight script now reports logical display geometry with physical modes, device-node counts, cameras, screen readers, browsers, the native toolchain and drift from `origin/main`. It is still read-only.
