# Resumption and epochs

The executor binds the signed input authority snapshot, registered executor and exact source. Renewals may keep the same semantic authority. Grant, source, controller, peer or generation replacement must use existing authority and custody transitions. Local activity invalidates open or advertised readiness and advances the yield epoch. Every observation also advances the finer-grained local fence.

After quiescence and positive hold disposition, the backend must attest readiness against current physical state. A barrier requires the exact gate instance, input epoch, session, yield epoch and a native ingress time after readiness. Reopen revalidates safety. The coordinator accepts gestures only from authenticated ingress at or after barrier acceptance in the exact current epoch. SessionGate retains ingress timing in the packet permit, preserves existing sequence/age checks and verifies authority before each primitive. Direct non-packet permits cannot enter immediate delivery.

Epoch exhaustion, uncertainty and terminal authority changes close the generation. A fresh barrier or backend readiness response cannot reopen it. Frozen extension v3 retains its existing idle behavior.
