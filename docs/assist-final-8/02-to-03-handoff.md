# Phase 03 handoff

Use the [successor proposal](01-protocol-successor-design.md) and this [native coordinator contract](02-native-coordinator.md). `immediateLocalYield` under proposed extension v4 stays unavailable on shipping Windows. Bind the native coordinator only after explicit negotiation and review of a qualified native delivery mechanism. Keep all frozen v1–v3 source and fixture bytes intact.

| Interface | Required behavior |
| --- | --- |
| Negotiation | Intersect native enrollment features, authenticated endpoint, selected extension version and per-peer opt-in. Legacy sessions retain terminal input fallback and frozen v3 retains its timer. |
| Binding | Existing Matrix session, room, controller/publisher account and device, endpoint, certificate, signed grants, current covering lease and native consent. Native checks the exact peer, source, executor and input-authority generation. |
| Yield/readiness | Native-only status from current scope. Report yielded, awaiting a fresh barrier, ready, active, cleanup pending, terminal or unavailable accurately. Never accept browser assertions about physical safety or cleanup. |
| Barrier/input | Authenticate and parse successor messages separately. Keep original native ingress timestamp and exact epoch with each action. On fresh readiness, clear browser-held state and send the matching barrier on the ordered lane. Wait for native acceptance before new gestures. Never restore holds or replay a backlog. |
| Terminal behavior | Native Stop, expiry, revocation or source/peer loss close input through the established gate, independent of network and renderer. View and independently authorized resources retain their own lifecycle where policy allows. |
| Error results | Preserve unavailable, yielded, stale epoch, invalid/binding mismatch, replay, revoked and cleanup pending/uncertain outcomes. Agree on explicit versioned wire errors before route activation. |

Add deterministic fixtures for v4 opt-in, yield and barrier acceptance, fresh gesture, ordinary resource coexistence and legacy compatibility. Negative cases include unsupported backend, forced downgrade, forged readiness/consent, wrong certificate/peer/source/executor, stale or reordered epochs, replay, late dispatch, lost cleanup evidence, and Stop racing reopen. Keep `project-palisade` changes for the authorized Phase 03 campaign.

Use Windows #1/#4/#5 and Web #33 to track the existing campaign, protocol, disposable qualification and prior foundation decision. An exact privileged design still requires scoped approval and independent review before implementation or installation. [Windows #1](https://github.com/cortezdemartino/palisade-windows/issues/1) · [Windows #4](https://github.com/cortezdemartino/palisade-windows/issues/4) · [Windows #5](https://github.com/cortezdemartino/palisade-windows/issues/5) · [Web #33](https://github.com/cortezdemartino/project-palisade/issues/33)
