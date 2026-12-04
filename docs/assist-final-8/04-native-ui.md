# Native clipboard controls

Protected native dialogs identify the peer, operation and expiry. Text Send requires local approval and incoming manual text offers Copy or Discard. PNG Send uses a separate one-time prompt. The receiver accepts or declines the metadata before any image staging, then chooses Copy Image, Save Image or Discard after actual decode. Save uses a local destination picker and a second protected confirmation, only accepts a PNG destination, uses verified private quarantine and refuses overwrite.

Synchronization consent specifies direction and how to turn it off. Each direction has its own status. Image status carries direction, transfer progress and outcome. The hosted bridge receives metadata only. Testing Center retains the fixed operational code ASSIST_CLIPBOARD_TRANSPORT_FAILED. No clipboard payloads, content hashes or peer identities are included in this diagnostic.
