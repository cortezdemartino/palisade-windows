# Input delivery races

The executable counterexample admits the history **helper DOWN → observed physical neutral → physical DOWN → helper UP → successful insertion**. In a device-independent boundary that delivers an unconditional UP, the application observes release while the host holds the control. Windows documents no ownership predicate that rules out this history for SendInput. The model applies independently to a modifier and a mouse button. It establishes the missing guarantee through a countermodel, with physical behavior reserved for qualification.

| Proposed safeguard | Counterexample |
| --- | --- |
| Raw Input device identity | Host DOWN is already effective while its device report remains queued. The cleanup thread inserts UP. |
| Low-level hooks | The hook times out or is removed between its last healthy callback and host DOWN. Both the physical DOWN and cleanup UP progress. |
| Polling or idle timer | Host DOWN arrives between the last successful query or idle threshold and the UP. An already-held helper key also masks the source of a DOWN state. |
| Tagging and receipts | UP has the correct helper tag and returns one inserted event. The target can still process a logical UP during the physical hold. |
| Single SendInput batch | A host DOWN already precedes the batch. Serial insertion within that batch cannot change prior ownership or scope the UP. |
| Ledger / independent cleanup | The previous writer exits and the mirror correctly owns cleanup. A host press overlaps the mirror's UP before the target processes it. |
| Hold UP indefinitely | With the host absent or the observer failed, the helper modifier can remain stuck. A later guessed release reopens the original race. |
| Separate virtual device | A target consumes device-independent events. Separate device identity at the report layer supplies no documented guarantee that the target retains a physical hold on virtual UP or removal. |

[SendInput](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-sendinput) · [GetAsyncKeyState](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-getasynckeystate) · [Keyboard hook](https://learn.microsoft.com/en-us/windows/win32/winmsg/lowlevelkeyboardproc) · [Mouse hook](https://learn.microsoft.com/en-us/windows/win32/winmsg/lowlevelmouseproc)
