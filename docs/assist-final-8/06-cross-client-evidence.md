# Phase 06 acceptance

Use the exact pushed Windows/Web pair, synthetic sources, disposable test identities and verified test infrastructure. Record case outcome and evidence class. The frozen WIN manifest is unchanged.

| Cases | Scope | Physical or cross-client status |
| --- | --- | --- |
| CAP-01–07 | Screen/window selection, approval, wrong source, destruction, HWND reuse and encrypted publication | Not Verified |
| CAP-08–15 | Mixed DPI, negative origins, portrait, monitor changes, window movement, switching and stale geometry | Not Verified |
| CAP-16–20 | Cursor, pointer, drawing, revocation, approval and helper state | Not Verified |
| CAP-21–28 | Scoped/global Stop, active load, source switch, crashes and reconnect | Not Verified |
| CAP-29–36 | OS transitions, logout, quit/update, cleanup and parent call | Not Verified |
| CAP-37–40 | No plaintext fallback, wrong peer, diagnostic privacy and accessibility | Not Verified |

Existing source, peer, synthetic media and package checks provide engineering evidence. Windows #5 tracks device and issuer approval. Web #81 is the known native-peer browser fixture failure. A new passing run is required before closing it.

## Local engineering checks

- `npm run check` passed 323 tests and confirmed the frozen extension source and fixtures. The desktop harness exercises the selection of the isolated preload and its public-build gate.
- `npm run test:assist-native` ran format, strict Clippy and 338 tests per configuration across default, all features and resources-only. The owned Win32 fixture invalidated its witness on destruction while a successor stayed live. It sampled no pixels and did not force numeric handle reuse.
- `npm audit --omit=dev --audit-level=moderate` reported zero findings. The full install audit reported 16 findings including development dependencies. Package, native audit and packaged media results belong to the exact Windows commit's CI run.
