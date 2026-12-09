# Shared control (TeamViewer-style Assist)

Status: **Native core, host consent choice and host indicator implemented behind the off-by-default `native-shared-control` Cargo feature, verified by unit tests only.** Electron is synced to the Web v4 contract (`cbdaf7e`). **Production Assist is enabled in release builds at the owner's instruction (2026-12-08), ahead of review and physical qualification:** production packaging compiles `native-input`, `native-shared-control` and `production-assist`, the packaged app starts the native endpoint with capture, and the helper pins the production issuer `643a508cea7f1469218636fba09ee160ac1ab5f66710729f4d73823ddaf83e9e` (the `release` pin, project-palisade #47). Native resources (clipboard, files) stay off in production. Nothing here is built on Windows by this change until Windows CI runs; no release is tagged. Nothing is reviewed or physically qualified. See the [owner decision](evidence/2026-12-07-shared-control-decision.md) for what it accepts and what stays unchanged.

## Implementation status (December 7)

| Piece | State |
| --- | --- |
| `src/shared_control.rs`: host-priority rules (`admit`, `HOST_PRIORITY_MS` 300 ms) | Done, unit tested |
| `Backend::host_priority`, checked once per wire action before planning. `host-priority` does not revoke, fence or release in `Executor`, and the runtime worker and `packet_result` treat it as nonterminal | Done, tested with a fake backend |
| `ActivityMonitor::observe`: a guardian-side hook that records host input time and never stops | Done. Real hook behavior not physically tested |
| `WindowsBackend::shared`: host-held checks become host priority. Desktop, monitor and protected-target checks unchanged | Done. OS key-state paths not physically tested |
| Mode carried through `Registration` → monitor → `Bootstrap` → executor (`shared`, default terminal) | Done, serde defaults tested |
| The executor skips the terminal monitor and the startup idle check in shared mode | Done |
| Extension v4 with `sharedControl`, offered only with the feature. `sharedControl` is true only in a qualified input build | Done, tested in both feature sets |
| Host consent choice (section 2) | Done, text unit tested. After the host allows mouse or keyboard control, a second prompt asks "Let us both use the mouse and keyboard" or "Only the helper". It uses the same hardened Allow gesture as every consent prompt, and its default focus, Deny, close and timeout all keep terminal mode. Negotiating v4 now only *offers* the choice; the host's answer in each input consent sets the mode for input generations reserved after it. Dialog not physically tested |
| Host indicator (section 6) | Done in the native guardian's always-on-top Stop window, not Electron, so the renderer can't hide it: "**Name** is controlling this PC with you. Stop Assist ends it." It watches the runtime's shared and input-stop flags, so every terminal path hides it. Logic unit tested; window not physically tested |
| Electron bridge hello maximum | Done: `native-bridge.cjs` and `live-channel.cjs` take the maximum from the synced extension module (`EXT_VERSION_4`, else `EXT_VERSION_3`) instead of a hard-coded 3 |
| Electron extension sync (`src/assist/native-extension.cjs` from the Web `extension.ts`) | Done: synced from project-palisade `cbdaf7e` (`extension.ts` blob `cdd81cec`). The bridge offers and accepts v4 with `sharedControl`. Provenance, the interop manifest (37 cases, WIN-S01–S07) and the v4 fixtures (`assist-native-ext-v4-shared.json`) are pinned to that commit |
| Production release build | Enabled (owner instruction, 2026-12-08). `scripts/build-assist.cjs` selects `PRODUCTION_FEATURES`; `--build-info` reports `compiledSharedControl`, `productionAssist` and `releaseIssuer`, and `verify-assist-package.cjs` requires them. Rust gates use `qualification::native_enabled()` (qualification namespace or production Assist). Type-checked with clippy for `x86_64-pc-windows-msvc` in every feature set; not built, packaged or run on Windows |
| Web helper v4, panel and fixtures (project-palisade) | Deployed in `cbdaf7e` (2026-12-08). Production Assist control and streams were enabled that day at the owner's instruction |

**Known gap.** `sharedControl: true` in the hello answer means the endpoint *offers* shared control. The host may still choose "Only the helper", and the helper is not told. Until there is a signal for the host's choice, the Web label can say "shared" while the session is in terminal mode, and the session then ends on host input as it does today.

Do not ship a build with `native-shared-control` until the consent choice, Electron, Web, review and WIN-S01–S07 are complete.

## Goal

The helper sees the host's desktop in a Palisade window and controls it like TeamViewer: live mouse movement, clicks, drags, held keys and shortcuts. The host keeps using their own mouse and keyboard the whole time. Touching them never ends the helper's control. The session ends only through Stop, revocation, lost connection, lease or peer loss, expiry or a protected desktop.

## How it works today

1. `native/assist/src/windows/activity.rs` installs `WH_KEYBOARD_LL` and `WH_MOUSE_LL` hooks in the executor. Every event that does not carry the executor's injection tag sets the executor's stop flag. The file header says so: "Any non-endpoint input terminates control."
2. `process_input.rs` also refuses to start if any key or button is down (`local-input-held`).
3. `WindowsBackend::validate` in `input.rs` returns `local-input-held` or `local-modifier-held` when the host is holding a mouse button or modifier.
4. The runtime worker (`runtime.rs`) treats every dispatch error except `input-not-ready` and `stale-input` as terminal. It sets `input_stop`, calls `SessionGate::suspend_input()`, releases the helper's holds through `release_registered_input`, and ends the input generation. `suspend_input` revokes every input grant, so the helper must ask again and the host must consent again.

Screen viewing, clipboard and files survive, but control does not.

## Changes

### 1. Negotiation: extension v4 with `sharedControl`

- **Hello:** the Web helper offers `versions: [4, 3, 2, 1]`. Version 4 is version 3 plus the feature `sharedControl` and a display-only event, `input.host`.
- **Endpoint:** in `native/assist/src/windows/endpoint.rs`, `ext.hello` answers version 4 with `sharedControl: true` only when all of these hold:
  - the build has the new Cargo feature `native-shared-control` (default off);
  - the existing `qualified_input()` passes;
  - the host chose shared control in the native consent prompt.
- **Older peers:** a peer that negotiates 3 or lower keeps terminal behavior unchanged. `localYield` stays `false`.
- **Grants:** no issuer or grant-format change. The mode only relaxes how the host's machine reacts to the host's own input, and the helper's authority is the same signed input grant. The host chooses the mode locally.

### 2. Host consent

`consent.rs` gets a third choice next to the existing input consent: **"Let us both use the mouse and keyboard"**. The prompt explains that the helper's control continues while the host works, and that Stop (button and hotkey) ends it. The choice is bound to the current consent, so a new grant needs a new choice.

### 3. Activity monitor: observe, don't stop

`ActivityMonitor::start` takes a mode.

- **Terminal mode:** exactly as today.
- **Shared mode:** the hooks never touch the stop flag. For non-injected events they update a `HostActivity` record:
  - `last_input_ms`, an `AtomicU64` monotonic timestamp;
  - `pointer_held` and `keys_held` counters, kept from non-injected down and up events.

  Nothing is stored about which keys were pressed, beyond what counting needs. There's no typing history. This is the same numeric-only rule as today.

The hook callback still only copies numbers and calls `CallNextHookEx`. If Windows removes a hook after a timeout, host priority stops working and the session continues. The decision accepts this.

### 4. Host priority in `WindowsBackend::validate`

In shared mode, before applying a helper action:

| Helper action | Rule |
| --- | --- |
| Pointer move, wheel | Dropped while the host moved or clicked within the last `HOST_PRIORITY_MS` (default 300 ms), or the host holds a mouse button |
| Button down, key down, Unicode text | Dropped under the same condition, or while the host holds a modifier |
| Button up, key up for a helper-held control | **Always delivered.** Releases are never dropped, so the helper can't leave a stuck key |

A dropped action returns the new nonterminal result `host-priority`. In `runtime.rs` it joins `input-not-ready` and `stale-input` as results that do not set `input_stop`. The Web helper receives it as a packet result and can show "The host is using the mouse". The existing `local-input-held` and `local-modifier-held` checks become `host-priority` in shared mode and stay terminal in terminal mode.

The `process_input.rs` startup check (`local-input-held`) waits for neutral input in shared mode instead of failing. The runtime already waits for 250 ms of quiet before starting the executor.

### 5. Still terminal in shared mode

The following are unchanged and still end input:
- Stop;
- grant revocation and the input epoch;
- lease, peer or source loss;
- session replacement, expiry and stream end;
- `ordinary_desktop()` failure (lock screen, UAC, secure desktop);
- protected targets (elevated, cross-user, Palisade windows);
- heartbeat failure;
- any other dispatch error.

All of them still release every helper-held key and button through the existing ledger cleanup.

### 6. Electron host experience

While shared control is active, the host sees a persistent "**Name** is controlling this PC" indicator with **Stop**, next to the existing Assist status. The global Stop hotkey works the same in both modes.

### 7. Web helper experience (project-palisade)

- **Protocol:** `apps/web/src/assist/native/extension.ts` adds `EXT_VERSION_4` and `EXT_V4_FEATURES`. `control/nativePeer.ts` and `control/streamSession.ts` keep control after `input.host` and `host-priority` instead of ending it.
- **Panel:** `features/assist/StreamAssistPanel.tsx`:
  - continuous pointer movement, drags and held keys;
  - a "host is active" hint;
  - in fullscreen, the Keyboard Lock API, so Alt+Tab, Win and Escape go to the host where the browser allows it. Ctrl+Alt+Del is never sent.
- **Fixtures:** new `docs/assist-control/v4-shared` fixtures and interop manifest cases. Pin them in palisade-windows `tests/fixtures` as for v3.

## Tests

### Unit tests (fake backend, no real input)

- Host input in shared mode never sets `input_stop` and never calls `suspend_input`. Terminal mode is unchanged.
- Host priority drops moves and presses inside the window and delivers them after it.
- Releases of helper-held controls are always delivered, including during host activity.
- Stop, revocation, lease loss and protected desktop still end input and release every helper hold.
- Negotiation:
  - v4 is offered only with the feature on and the host's choice;
  - a v3 peer stays terminal;
  - `localYield` stays false.
- `host-priority` is nonterminal. Every other error stays terminal.

### Physical cases (disposable PCs only)

Add these to the [register](qualification/DEFERRED-REAL-DEVICE-MASTER.md) as WIN-SC:

| Case | Check |
| --- | --- |
| WIN-S01 | Host and helper alternate typing and clicking, and the session survives |
| WIN-S02 | The helper drags a window while the host moves the mouse, and host priority wins without a stuck button |
| WIN-S03 | The same key is held on both ends. The documented early release happens, and no key stays stuck |
| WIN-S04 | Stop, including the hotkey, under both people's input releases everything |
| WIN-S05 | The lock screen and a UAC prompt end input. The helper sees the session pause, and the host's own use works |
| WIN-S06 | Peer and network loss mid-drag releases the helper's button |
| WIN-S07 | A v3 Web peer against a v4 endpoint keeps terminal behavior |

Run them on two approved disposable Windows 11 PCs, never on a personal machine.

## Delivery order

1. **Rust:** the activity mode, host priority, nonterminal `host-priority` result and v4 negotiation behind `native-shared-control`, with unit tests. Windows repo.
2. **Web:** v4 extension, helper panel and fixtures. project-palisade.
3. **Electron:** the host indicator and consent choice.
4. Independent review of the diff against the decision.
5. Physical cases WIN-S01–S07.
6. Owner release decision. Production stays off until then.
