# Clipboard security evidence

Tests use synthesized PNG and text, fake clipboard adapters and no-authority native process probes. They cover chunk ordering and integrity, malformed/truncated and dimension-mismatched PNG, cancellation before decode, canonical frame round trips, directional authority, rate limits, old observer callbacks, echo suppression and stale copy refusal.

The native clipboard adapter refuses OS access in unit tests before opening or registering. Real format ownership, owner shutdown, contention and protected-desktop behavior require disposable qualification. The image codec is bounded Rust code in the native process. It has no separate sandbox. Do not classify decoder tests as proof of OS or cross-client acceptance.
