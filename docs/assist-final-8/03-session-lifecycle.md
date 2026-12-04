# Session lifecycle

Start the eligible Electron runtime, verify the retained native process, verify the isolated endpoint, select an owned capture source, and bind the published track. Only then attach a signed Matrix session and grant/lease roster. Native controls prompt and acknowledge locally. The isolated data peer applies native ICE policy, seals its own certificate and reports the DTLS remote certificate. Readiness comes from native check, not SDP answer or transport open.

A peer offer now receives ownership only when it reserves a new attempt. A refused concurrent offer has no cancellation rights over an incumbent. A candidate operation keeps the peer snapshot from ingress throughout its await. Final native peer status is rechecked against the exact attempt after waits. Queued gestures carry their original native cancellation witness.

Until actual native readiness, Electron drops early gestures. Source and launch stops fence admission separately, with native cleanup retained. The public description bridge remains frozen. A new UI must represent authorization, connecting, active, suspended and cleanup distinctly using authenticated native observations.
