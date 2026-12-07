# Shared control decision

Date: December 7, 2026. Owner: @cortezdemartino. Status: **Direction accepted by the owner. Not implemented, not reviewed, not qualified.**

## Decision

Palisade Assist will add a **shared control** mode that works like TeamViewer, AnyDesk, Chrome Remote Desktop and Quick Assist. The host and the helper can both use the host's mouse and keyboard at the same time. Host input no longer ends the helper's control.

The mode uses the existing user-mode `SendInput` path. It needs no driver, input filter or privileged service.

## What it replaces

The repository currently requires that helper input can never undo host input. The [seamless control decision](2026-11-15-seamless-control-decision.md) and the [Phase 01 decision](../assist-final-8/01-feasibility-decision.md) show that `SendInput` cannot guarantee this. They correctly keep `localYield` unadvertised. As a result, the only shipped behavior is terminal: any physical host input revokes every input grant (`ActivityMonitor` → executor stop → `SessionGate::suspend_input`).

For shared control only, the owner replaces that invariant with this one:

> Helper input is never applied while authority is invalid. The host can always stop it. When a host press and a helper press of **the same key or button** overlap, one release can end both. This early-release glitch is an accepted, documented limitation, as in other screen-sharing remote control products.

The terminal mode, the frozen extension v3 `localYield` contract and its fixtures stay unchanged. A peer that does not negotiate shared control keeps today's terminal behavior.

## Accepted risk

| Situation | Effect | Accepted? |
| --- | --- | --- |
| The host and the helper hold the same key or button, and one releases it | Windows releases the key for both, so the other person must press it again | Yes |
| The host holds a modifier such as Shift while a helper key event arrives | The helper's key is typed with that modifier | Yes. Host priority (see design) reduces it |
| Both people move the mouse | The pointer follows whoever moved last | Yes. Host priority reduces it |
| The input hook is silently removed by Windows | Host priority stops working and both inputs mix. Nothing is held indefinitely, because Stop and lease loss still release the helper's holds | Yes |

## Unchanged

- Signed grants, local consent, lease, peer and source binding, and the input epoch check on every action.
- **Stop:** the host Stop control and hotkey, revocation, lease or peer loss, session replacement, expiry and stream end remain terminal and release every helper-held key and button.
- **Protected surfaces:** the lock screen, UAC and other secure desktops remain terminal for input (`ordinary_desktop`). Elevated, cross-user and Palisade's own windows remain refused targets. UAC and Windows security are not weakened.
- **Independent resources:** clipboard, files and viewing keep their own authority.
- **Production:** shared control ships disabled. It needs implementation, independent review and physical qualification on disposable devices before it can be advertised. WIN-GATE (#33) still applies.

## Not chosen

- **Filter or virtual HID driver:** this was the only route to the original invariant, but it is out of scope for this direction.
- **A version of `localYield` with a shorter idle:** it keeps the same race and breaks the frozen contract.

[Design](../ASSIST-SHARED-CONTROL.md)
