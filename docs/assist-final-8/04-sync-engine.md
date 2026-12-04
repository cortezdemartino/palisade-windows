# Clipboard synchronization

Sync defaults to Off. Each direction requires a current signed grant and fresh native consent bound to the current peer attempt. Sender consent starts a Windows clipboard update listener. The private runtime polls a coalesced notification at one-second intervals. It only reads on a change, tracks recent digests, and allows one automatic send per second. The manual mode still requires local Copy. Automatic receiving requires separate local approval and the peer's verified sync announcement. Both directions require independent activation.

The Electron runtime uses existing resource.sync and sync.status. The clipboard lane uses the canonical clipboard-sync announcement. Sync Off uses the urgent native path, cancels local polling and fences queued writes and sends independently of delivery of the peer notice. Revocation and peer replacement end the native witnesses and retire the observer. The observer owns a message-only window, never holds a clipboard handle and keeps no history. Fresh consent is required after peer replacement.

Browser reads retain their focus, visibility and browser permission requirements. Physical Windows notifications, lock/sleep, Stop timing, and authenticated browser echo suppression remain acceptance cases.
