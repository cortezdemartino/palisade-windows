# Security tests

Use [native runtime fixtures](../../tests/assist-native-runtime.test.cjs) for native refusal, missing lane replacement, shared live input protection, scoped resource lifecycle, readiness and stale callback checks. The [private peer contract](../../tests/assist-private-peer.test.cjs) verifies exact request/reply shapes, bounded timestamps and refusal of arbitrary actions. Rust SessionGate tests cover exact lease/grant/peer, operation direction, revocation and current carried-lane liveness. Frozen protocol tests preserve all original acceptance cases.

The [dormant successor fixtures](../../tests/assist-immediate-protocol.test.cjs) cover unknown versions/fields, downgrade, duplicate fields, mismatched grants, forged readiness, replay, stale epoch and Stop overtaking a barrier. Their authority and transport witnesses are synthetic. Platform physical safety and independent review are open.
