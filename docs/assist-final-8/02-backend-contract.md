# Immediate delivery backend contract

The executor issues a native `Request` for each `Operation`. A receipt must echo its unique serial and scope, including gate instance, input authority epoch, executor identity, source, yield epoch and observation generation. Each operation accepts only appropriate outcomes.

| Operation | Required effect |
| --- | --- |
| Quiesce | Fence ordinary work and account for in-flight delivery before reporting quiesced. |
| Readiness | Witness physical safety for the exact scope without admitting work. |
| Reopen | Recheck eligibility at the delivery boundary before opening the scope. |
| Deliver | Serialize with physical activity and terminal revocation. Evaluate the supplied stop, generation and deadline guard at delivery. Preserve per-source ownership for all primitives, including ordinary UP. |
| Reconcile | Clear only the helper owner. Return released, handed over, or never delivered after positive delivery evidence. Pending and uncertain retain cleanup custody. |
| Revoke | Permanently close this input generation and drain ordinary delivery independent of the peer or renderer. |
| Settle | Confirm terminal delivery and retained executor/mirror settlement. |

Scope matching prevents stale receipts from a native adapter. It cannot validate a backend that makes an incorrect assertion. The current Windows adapters have no implementation of this contract. Any proposed driver/filter requires documented boundary coverage, protected-desktop enforcement, scoped owner authorization and independent review.
