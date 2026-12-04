# Process custody

Immediate binding requires the exact existing SessionGate executor reservation, fresh state and an active signed input grant. Legacy dispatch and legacy yield cannot be used on a bound executor. Closing, dropping or obtaining a cleanup receipt for the executor uses source-aware revocation and settlement. Ordinary backend apply is unavailable as a fallback for that cleanup.

Existing process monitor, native Stop, executor registration, cleanup nonce and receipt verification remain the real custody mechanism. The test backend models a lost disposition, then a scoped positive receipt. A successor remains excluded while the old cleanup requirement is pending. No Windows process transport is wired to the immediate backend contract.

A future backend must prove quiescence of any retained child and mirror at its delivery boundary. Child exit alone cannot settle held input. Native process fixtures verify the established dormant/legacy custody path.
