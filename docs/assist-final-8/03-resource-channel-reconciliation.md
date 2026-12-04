# Resource channel reconciliation

Windows supports deliberate, native-validated replacement for a new resource lane. Existing frozen `peer.offer` supplies the newly approved grant. Trusted main asks native to retire the exact incumbent only when the requested lane is absent, the signed grant is current, and input is already terminal or absent. The replacement prepare derives channels from the current authorized roster. A same-lane new direction still needs its own grant and consent.

Resource liveness requires a currently authorized carried lane. Revoking one carried lane cannot authorize another that was never negotiated. Resource direction is checked again on every operation. A refused replacement leaves the old association intact. An accepted replacement cancels old peer-scoped operations and does not resume transfers. Active input replacement requires deliberate scoped Stop and later fresh input approval.

The unchanged Web helper still fixes its channel set at construction and therefore needs the [companion handoff](03-companion-handoff.md). Clipboard-only and file-only orderings are component tested. File payload, images, sync, resume, and real cross-client acceptance remain open.
