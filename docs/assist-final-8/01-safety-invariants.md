# Cooperative control safety invariants

| State | Transition |
| --- | --- |
| Unavailable / awaiting authorization | Enter Ready only with a qualified backend, current native consent, verified session authority and completed prior generation cleanup. |
| Ready / helper active | Admitted input must pass the delivery-time scope and fence. Physical activity establishes host priority at the boundary and invalidates all queued work in that epoch. |
| Host active / helper yielded | Physical input continues. Cancel helper holds using source-aware delivery. Ordinary movement can yield even with no held controls. |
| Cleanup pending / safe to resume | With settled helper delivery and no physical hold, issue a fresh epoch readiness indication. Remain fenced until its matching barrier. Any new host activity invalidates that readiness. |
| Terminal / failed or uncertain | Stop, expiry, revocation, source or peer loss, invalid identity/account, protected desktop or critical integrity failure latch the input generation closed. Uncertain cleanup blocks replacement. Only a fresh authorized generation can start. |

At the delivery point, the specification is `logicalDown(control) = anyPhysicalOwner(control) || helperOwner(control)`. Remote UP may change only helper ownership. Report logical UP only on a transition to no owners. A host takeover must start accounting for the host event before dropping helper ownership for the same control. Independently retain the authority fence while cleanup settles.

| Invariant | Evidence or qualification |
| --- | --- |
| Host priority, remote fence, physical hold survives helper UP | Enumerated model orders and overlap test. Actual delivery and cursor arbitration require physical proof. |
| Scoped authority, no permission expansion | Existing SessionGate and signed grant tests. Model binds peer, source and generation, with no authority transition exposed to a barrier. |
| No stale queue or replay | Model tests epoch, monotonic sequence, exhausted counter and exact binding. Production requires delivery-time checks. |
| No old-peer or generation restoration | Model rejects stale bindings even at current epoch. Terminal is absorbing. |
| Independent Stop and cleanup before replacement | Model takes an independent terminal transition. Existing process custody tests cover replacement and cleanup receipts. Delivery settlement under real load remains open. |
| No privileged desktop access | Existing ordinary-desktop checks apply for SendInput. New backend requires independent enforcement and physical negative testing. |
| Bounded input retention | Reference boundary retains a fixed owner set and sequence watermarks. Production queues, diagnostics and cleanup records need explicit bounds and no payload logging. |
| Clipboard/files retain independent scope | Existing channels and SessionGate govern resource authority. Yield does not renew, revoke or add resource permissions. Terminal effects retain their existing scope. |
| Accurate readiness | Model checks state, current binding and epoch. Only qualified native delivery can supply the pre-barrier readiness evidence. UI waits for native acceptance. |

Offline suite is [arbitration_model.rs](../../native/assist/tests/arbitration_model.rs). It starts from an abstract authorized generation, with one modeled control at a time. Its source-aware update is the contract under test. It does not model Windows callback timing, grant cryptography, real process death or a deployed backend.
