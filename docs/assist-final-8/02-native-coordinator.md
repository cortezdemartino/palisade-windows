# Native coordinator

Starting Windows revision `dc71d73476e503212a2dee3a809bef2f54c78fe2`. Phase 01 outcome B applies to the research path: source-aware delivery is promising and lacks independent approval and physical proof. The coordinator is dormant. The Windows backend inherits refusal.

| Lifecycle | Native owner |
| --- | --- |
| Unavailable, waiting for authority or consent | Existing build policy, SessionGate, native consent, peer verification and lease. Binding must succeed before a cooperative coordinator exists. |
| Yielded, awaiting barrier, ready, remote active | `cooperative/immediate.rs` owns the scope, input fence, epochs and readiness. |
| Local priority, cleanup pending | Stamped observer input invalidates ordinary admissions. The existing executor quiesces the backend and settles its ledger. |
| Terminal stopped, failed uncertain | Existing cancellation witnesses and SessionGate close current authority. The existing executor and custody own settlement. |

`executor/immediate.rs` connects this state to signed authority, executor registration, the delivery contract and exact cleanup receipts. The Windows guardian and Electron bridge have no new route to bind this mode. Native states are available internally for a future qualified adapter. Public status remains unavailable for cooperative control.

The fallback continues to use the existing ordinary-activity terminal path. The separately modeled v3 scheduler retains its frozen 2,000 ms semantics.
