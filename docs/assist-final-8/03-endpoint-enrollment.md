# Endpoint enrollment

The native monitor retains the independent Assist endpoint key and confirms its origin and issuer fingerprint through the established verification path. Enrollment proof covers the endpoint, Matrix account/device and current request. Native consent, replay checks and navigation cancellation preserve the trust boundary. No Matrix private key, updater key or renderer assertion becomes Assist signing authority.

The Phase 03 path reuses existing enrollment rather than adding a second signer. Existing automated enrollment, issuer, isolation and lifecycle negatives are component evidence. A real enrollment with a disposable Matrix device, isolated issuer and service remains unexecuted. Production issuer/pin work stays under Web #47.
