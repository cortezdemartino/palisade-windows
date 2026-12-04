# Clipboard synchronization

The existing ClipboardBroker starts off. It supports a trusted observation subscription, retires old callbacks by epoch, and tracks only the last sent and received digests. Automatic sends are limited to one per second on a monotonic clock. Directional revocation clears the affected state without authorizing the other direction. A sync epoch carries a cancellation signal into outbound work, and stale Copy authorization cannot write an item after it is discarded or replaced.

The native notification adapter uses a message-only window and clipboard update notifications. Its short wait timeout exists for desktop and authority checks. It never reads contents, holds a clipboard handle or stores history. Tests use synthetic observation callbacks. A live native per-direction consent owner, binding to the private resource runtime, and frozen `resource.sync`, `clipboard-sync` and `sync.status` routing remain open. The notification adapter is dormant.
