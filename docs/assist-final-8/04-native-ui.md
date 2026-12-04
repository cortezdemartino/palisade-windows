# Native clipboard controls

Manual text uses the existing protected native dialog with helper identity, device, expiry and one-time operation wording. Incoming actions are Copy to clipboard and Discard. An outgoing action is Send clipboard text with Cancel. The Win32 approval gesture guard remains in place.

Host status distinguishes discard, failure and secure channel queueing. The Testing Center receives only the fixed infrastructure failure code `ASSIST_CLIPBOARD_TRANSPORT_FAILED` through the existing diagnostics path. No new telemetry payload contains private data, hashes or identities. Diagnostic failure does not control cleanup. Live image actions and directional sync status remain unavailable.
