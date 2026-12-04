# Companion Claude Code handoff

Start from Web `5eebf0b0b128e940234c5f76fdaadbaede487eb2`. Work in the companion only when authorized. Preserve frozen v1/v2/v3 contracts and all fixture bytes.

1. In `apps/web/src/features/assist/streamAssistController.ts`, complete the [Phase 03 late-lane reconciliation](03-companion-handoff.md). At this revision, an open peer still takes the early return before differences in the required resource lanes can cause a replacement.
2. Regress `apps/web/src/assist/control/session.ts`, `resources.ts`, and `nativePeer.ts` across existing manual text and PNG flows. Preserve current separate grants, authenticated clipboard channel, ordered image acceptance/chunks/completion, Copy/Save gesture requirements, and cancelled transfer cleanup. Distinguish local queueing from a remote completed action.
3. Keep `apps/web/src/assist/native/extension.ts` frozen. Preserve explicit sender sync and separate local auto-apply consent. Exercise denied clipboard reads and background tabs. Do not assume Firefox automatic read support.
4. Add exact-incarnation replacements to controller and peer tests for clipboard-first, file-first and replaced peers with pending image/sync state. Verify no silent restore, no input authority inheritance, rejected wrong grant/direction/peer, and intact resource-only recovery.
5. Run Web frozen contract tests and existing browser tests. After live Windows wiring and qualification approval, execute [CLIP-01–24](04-interop-evidence.md) with the pinned exact Windows SHA and synthetic data under Windows #5.

No companion source, service route, production data or deployment was changed in this assignment.
