# Phase 02 entry conditions

1. Review this architecture packet against the Phase 01 Windows commit and its exact-SHA Windows workflow evidence. Retain the blocked cooperation status.
2. Use [Windows #1](https://github.com/cortezdemartino/palisade-windows/issues/1) for campaign tracking, [Windows #4](https://github.com/cortezdemartino/palisade-windows/issues/4) for the eventual protocol coordination, [Windows #5](https://github.com/cortezdemartino/palisade-windows/issues/5) for disposable qualification and [Web #33](https://github.com/cortezdemartino/project-palisade/issues/33) for existing native review history. The dormant guardian approval remains recorded.
3. Produce a read-only coverage analysis for the proposed Windows arbitration point. Name supported device paths, bypass paths, Windows versions, desktop/security transitions and failure semantics. If coverage or a safe cleanup point cannot be justified, preserve the architecture blocker.
4. If an exact privileged concept survives coverage analysis, prepare a scoped owner intervention for that design, including driver/package privileges, remote admission boundary, protected-target enforcement, failure recovery, uninstall and isolated test scope. Independent design review and explicit authorization precede privileged implementation or installation.
5. Reserve [the successor design](01-protocol-successor-design.md) for Prompt 03 after native architecture acceptance. Maintain frozen protocol fixtures and all production feature gates.

The offline harness intentionally demonstrates the counterexample and checks a conditional reference boundary. Physical delivery, latency, driver suitability, independent backend review and product readiness are open.

## Local verification

- Rust 1.98.1 on Windows, standalone arbitration harness: 9 tests passed. The shared-stream test passes when the expected safety violation is present.
- Node 22.23.5 with locked dependencies, `npm run check`: 306 tests passed, plus extension synchronization and syntax checks.
- The local host lacks the MSVC linker and GNU DLL import tooling needed to link the complete native suite. Use the exact-commit Windows workflow for full native, process and packaging evidence.
