# Manual clipboard text

To-guest `send` asks locally before reading. The Windows adapter bounds and decodes CF_UNICODETEXT, validates Unicode, rejects empty or oversized input, and closes the handle before network work. Native checks the exact grant and peer again, allocates a sequence and records the exact one-use outbound verification. `verify-send` consumes it before the peer queues the encrypted frame. Local status reports queueing. Frozen text messages have no acknowledgement that the helper applied the text.

To-host `receive` parses and checks sequence, grant, source, current peer and covering lease. It presents the untrusted text natively, with Copy to clipboard and Discard. A genuine local action and a current authorization check precede the write. Discard performs no write. Preview and OS buffer contents are kept out of page replies and diagnostics.

The wire ceiling remains 16,384 serialized UTF-16 units and 65,536 UTF-8 bytes. No truncation is used to make text fit. Contention is retried at most twice, with fresh authority checks and no clipboard handle while waiting. Delayed rendering may block the Win32 call. Stale data is rejected when it returns, and the independent Stop path remains responsible for authority invalidation. Clipboard work already admitted to an OS call cannot be rolled back.
