# Prompt 07 Windows qualification

Follow the [Phase 01 physical plan](01-physical-acceptance-plan.md) and existing Windows #5 intervention. Require a reviewed exact backend and signed candidate plus approved disposable Windows 10/11 devices and accounts.

## Candidate boundary coverage

The Microsoft keyboard and mouse filter samples cover particular device paths. Their PS/2-specific hooks provide no coverage guarantee for USB, Bluetooth, or software input. HID transports can feed the keyboard and mouse class stacks, but support for filtering by class does not establish one serialized boundary shared by ordinary desktop delivery and software injection. VHF submits through a virtual device. The referenced contracts provide no guarantee that a virtual release or removal preserves application-level ownership of a corresponding physical hold. [Keyboard filter](https://learn.microsoft.com/en-us/samples/microsoft/windows-driver-samples/keyboard-input-wdf-filter-driver-kbfiltr/) · [Mouse filter](https://learn.microsoft.com/en-us/samples/microsoft/windows-driver-samples/mouse-input-wdf-filter-driver-moufiltr/) · [HID class stack](https://learn.microsoft.com/en-us/windows-hardware/drivers/hid/keyboard-and-mouse-hid-client-drivers) · [Virtual HID Framework](https://learn.microsoft.com/en-us/windows-hardware/drivers/hid/virtual-hid-framework--vhf-)

A design must account for each supported device stack, remote report origin, foreign software input, device attach/removal, and session/desktop transitions. The fail-closed decision stands until an exact design establishes coverage and how host input continues across adapter failure. Phase 02 selects no privileged design for implementation.

## Physical acceptance

Use two keyboards and mice, USB/Bluetooth and supported legacy paths. Exercise same-key/AltGr/modifier holds, focus changes, same-button overlaps, local click during remote drag, mixed DPI/negative monitor geometry, international layouts, hotplug, hook loss, lock/UAC, user switching, sleep/wake, and protected targets. Repeat with parent/child failure, source changes, delayed transport and concurrent files. Capture target delivery state and independent native Stop under queue saturation. Measure median, p95 and worst for fence, settlement and safe resume intervals.

Record actual backend/Windows build, exact package and driver identity, protected-desktop rejection, target-side hold continuity, cleanup/exit evidence and any failures. No physical test, installation or latency measurement was performed in this phase.
