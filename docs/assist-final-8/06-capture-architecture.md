# Phase 06 capture architecture

Windows started at 5b36a9ef2929160a4df157c7c71d6994642001d0. Web main was inspected read-only at 9061283edb3f534f19cacc9dab2541ae87a00fa5. The Rust reference was 5a04078cf717c821722b7ca7dbad8c1dcbd4ade3. Phase 05 resources are integrated in qualification builds. Web late-lane replacement is already merged. Real pair acceptance remains open.

The qualified desktop uses its app-owned picker, Rust confirmation and source witness, and the existing isolated Electron provider and encrypted local DTLS hop. The actual desktop now loads the combined hosted preload only when native capture is enabled in the verified qualification profile. Default public builds keep the ordinary preload. The hosted page receives the approved video track through the owned video element and retains responsibility for the existing MatrixRTC/LiveKit publication.
