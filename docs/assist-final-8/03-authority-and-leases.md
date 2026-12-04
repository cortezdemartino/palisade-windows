# Authority and leases

SessionGate remains the only input authority. Native correlates exact signed grant records with current service facts, source and peer certificate. Grants and the original session deadline stay immutable. Lease polling and native consent remain independent of the transport connected state.

Resource replacement validates a current leased grant for the missing lane against signed session facts. A channel cannot create a grant or consent. Native resource authorization additionally checks the exact admitted attempt and a carried lane before per-direction validation. A canceled attempt's queued input is discarded before parsing or sequencing, with cancellation checked again at executor dispatch.

Viewing, mouse, keyboard and resource directions keep separate scopes. Local approvals, expired leases, output receipts and enrollment authority continue to use existing validators and custody.
