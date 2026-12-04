# Phase 04 clipboard handoff

Build on the existing trusted-main `channel.resourceText(session, attempt, operation, document, signal)` and native resource authorization path. The private operations are `send`, `receive` and `verify-send`. `send` checks the exact current to-guest grant and native approval. `verify-send` consumes the exact one-use outbound payload before the isolated data peer can transmit. `receive` checks the separate to-host grant, sequence, consent and current peer before local clipboard access. The page receives transfer metadata only. Resource scope means canceled clipboard requests cannot revoke input.

Use the exact admitted attempt and carried clipboard lane. New native clipboard payload work must hold the request and peer cancellation witnesses across all waits. Do not auto-restore after a replacement. The Windows resource channel path handles transport only. Complete clipboard text/PNG/sync and qualification under Phase 04 as authorized, preserving payload limits, protected desktop refusal and current compatibility.

Review [resource reconciliation](03-resource-channel-reconciliation.md), [companion handoff](03-companion-handoff.md) and [integration evidence](03-integration-evidence.md) before joint verification. No unsupported physical cooperative capability may be advertised.
