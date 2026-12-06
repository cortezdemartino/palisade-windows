# Phase 07 defect register

| ID | Class and severity | Evidence | Disposition |
| --- | --- | --- | --- |
| WIN-Q07-01 | Windows qualification provenance · medium | Windows CRLF checkout digest was `c1430aa72d701bba20c19783259a72f7a9ba2858bd298d93ab06f11900499253`; canonical Git blob and Web digest matched | Preserve LF at checkout and assert raw byte digest. The frozen blob is unchanged |
| WIN-Q07-02 | Candidate artifact traceability · medium | Previous Windows workflow uploaded an installer and UI evidence without an installer/archive/helper digest record | Generate artifact digest JSON after package and policy checks on the same checkout |
| WEB-81 | Cross-client fixture blocker · severity pending root cause | Browser mock fixture never shows “Connected to their computer” on baseline and candidate. Phase 05 confirms the same assertion failure | Open. Compare authorized old/current and clean fixtures at the same deadline. The handoff lists trace points |
| WEB-CAP | Integration gap · release blocker | Page-reported SID and local video evidence leave independent cross-client source attribution and source-generation UX unqualified | Open. Companion Phase 06/07 handoffs |
| DEVICE-05 | External qualification gate | No exact-pair authorized device and isolated issuer supplied | Open. Windows #5 |
