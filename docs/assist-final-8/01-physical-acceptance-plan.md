# Physical acceptance plan

Use the existing [qualification setup](../ASSIST-QUALIFICATION-SETUP.md) and [Windows intervention](https://github.com/cortezdemartino/palisade-windows/issues/5). Require disposable Windows 10/11 devices, exact candidate hashes, isolated accounts, approved signed installation where applicable, applicable security modes enabled, mixed DPI and multiple physical keyboards and mice. Record OS build, device class, transport, layout, privilege, driver signing and memory integrity state. Use instrumented targets for Raw Input and ordinary key/button messages, plus representative applications that consume shared logical state. Capture monotonic timestamps for synthetic test identifiers and outcomes without logging typed content.

| Measurement | Start and end |
| --- | --- |
| Physical detection | Device transition reference to native detection |
| Remote fence | Physical activity at authoritative boundary to rejection/purge of the old epoch |
| Host priority | Physical transition to effective target host action, including cursor ownership |
| Resume | Last relevant host hold/activity settles to native ready, barrier accepted and fresh action delivered; record each interval |
| Stop to fence | Independent native Stop edge to permanent rejection of that generation |
| Stop to release / held cleanup | Stop or cleanup cause to target confirmation that helper-only holds cleared and overlapping physical holds stayed effective |
| Failure recovery | Injected fault edge to fenced state, physical path continuity, then positive cleanup or explicitly retained uncertainty |

Run each case under idle, ordinary desktop load, CPU pressure, network traffic, concurrent file transfer, mixed DPI and multiple devices. Repeat across USB/Bluetooth and supported legacy stacks where applicable. Align clock domains with bounded error and report sample count, median, p95, worst and failures per condition. Treat incomplete traces and unexplained target state as failures to qualify. No observed latency or numeric acceptance threshold is asserted in this phase.

Force both overlap orders for modifiers, ordinary keys and buttons, and race remote UP with physical DOWN. Cross two physical owners, overlap drag and cursor movement, exercise report backpressure, hook loss, observer restart, hotplug, lock, fast user switching, UAC, elevated targets, sleep/wake, child and parent failure, Stop while renderer/network are stalled, and expiry/revoke/source change with backlog. Verify there is no physical release, stuck helper hold, remote delivery after fence, protected-target input or stale restoration. Positive cleanup may admit a fresh generation. Uncertainty must fence the current one and block replacement. Repeat with the exact release configuration before any capability promotion.
