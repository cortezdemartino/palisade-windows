# Phase 05 file architecture

Windows base: d64a0539920e60585febc370bf6760c607315941. Web inspected read-only at 9061283edb3f534f19cacc9dab2541ae87a00fa5, which includes the Phase 04 companion replacement fix at 7e07104338f68f091b4780e8d55bc761bd4a733f.

| Capability | Component and state | Evidence boundary |
| --- | --- | --- |
| Exact peer, grants and lease | Phase 03 peer gate and current service facts, connected to the native file dispatcher | Existing signed fixtures and native checks |
| Clipboard | Phase 04 remains on its own lane; Web late-lane reconciliation is merged | Exact-pair physical clipboard acceptance remains open |
| File storage | Existing SessionFiles and FileStore own source, staging, identity, verification and publication | Disposable NTFS unit fixtures |
| File send and receive | Native picker, per-file physical consent, indexed data and receipts wired to existing file lane | Component and synthetic transport |
| Multi-file and Drop | Native paths stay in a 32-entry queue, activated one by one | OS surface requires disposable qualification |
| Resume | Same grant and new exact peer, ten-minute maximum, local decision and held checkpoint | Component and synthetic lifecycle, real disconnect unverified |
| Public availability | File support is limited to an isolated qualification build with an explicit feature | Production remains off |

The trusted-main file lane schedules opaque transfer IDs and forwards bounded data. Native retains the final authority and the existing filesystem store. The older generic FileBroker test adapter remains available for its existing callers and fixtures; it does not get independent filesystem authority or a second connection.
