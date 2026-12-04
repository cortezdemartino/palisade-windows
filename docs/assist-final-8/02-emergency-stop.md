# Emergency Stop

The existing launch/native Stop and optional SessionStop witnesses are checked independently of renderer and network state. The immediate backend receives a delivery guard that checks cancellation, the local generation and dispatch deadline. The guard must be checked at the same mechanism that serializes delivery. A backend cannot return success on queue insertion.

On a terminal transition, the coordinator ends its fence, SessionGate suspends the matching input generation, and the executor requests backend revocation and reconciles the retained ledger. A terminal settlement acknowledgement is required separately. A stale coordinator cannot revoke a different gate generation. The running Windows implementation continues to use its existing process Stop and custody path.

The fake backend stops at the delivery boundary with an outstanding write-ahead intent. The test verifies zero delivered actions, terminal state, and safe settlement of the undelivered intent. Physical Stop-to-fence, protected desktop transitions and overlapping hold behavior under load still require Prompt 07 evidence.
