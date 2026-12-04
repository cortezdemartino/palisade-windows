# Adversarial evidence

The [Phase 01 model](../../native/assist/tests/arbitration_model.rs) remains the independent executable counterexample. The [Phase 02 integration tests](../../native/assist/tests/release_authority/immediate.rs) use a real signed SessionGate, executor registration, fixture packet parsing and a simulated delivery backend.

The suite exercises unqualified refusal, drag overlap, immediate resumption with a fresh barrier, stale input and barriers, observation gaps and terminal observer loss, pending cleanup, receipt replay, expiry and revocation while yielded, and Stop at primitive delivery. Existing tests continue to cover per-device overlap, grant/certificate/peer rosters, custody and frozen protocol compatibility.

The tests distinguish delivered state from write-ahead intent. Neither passing fake-backend tests nor no-input process evidence qualifies a Windows input backend.
