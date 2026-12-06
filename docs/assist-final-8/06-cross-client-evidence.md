# Phase 06 acceptance

Use the exact pushed Windows/Web pair, synthetic sources, disposable test identities and verified test infrastructure. Record case outcome and evidence class. The frozen WIN manifest is unchanged.

| Case | Requirement | Physical or cross-client status |
| --- | --- | --- |
| CAP-01 | Select and share one monitor | Not Verified |
| CAP-02 | Select and share one window | Not Verified |
| CAP-03 | Native source consent required | Not Verified |
| CAP-04 | Wrong source refused | Not Verified |
| CAP-05 | Source destruction stops capture | Not Verified |
| CAP-06 | HWND reuse cannot inherit authorization | Not Verified |
| CAP-07 | Encrypted publication binds intended source | Not Verified |
| CAP-08 | Two monitors with different DPI | Not Verified |
| CAP-09 | Negative desktop origins | Not Verified |
| CAP-10 | Portrait monitor | Not Verified |
| CAP-11 | Monitor unplug/reconfiguration | Not Verified |
| CAP-12 | Window resize and movement | Not Verified |
| CAP-13 | Source switching | Not Verified |
| CAP-14 | Old source callback cannot stop successor | Not Verified |
| CAP-15 | Source switch invalidates stale input geometry | Not Verified |
| CAP-16 | Pointer overlay aligns with selected source | Not Verified |
| CAP-17 | Laser and drawing annotations | Not Verified |
| CAP-18 | Annotation revocation | Not Verified |
| CAP-19 | Host approval/denial | Not Verified |
| CAP-20 | Helper UI accurately reports authority | Not Verified |
| CAP-21 | Input-only Stop preserves permitted resources | Not Verified |
| CAP-22 | Global Stop terminates dependent operations | Not Verified |
| CAP-23 | Emergency Stop during file transfer | Not Verified |
| CAP-24 | Emergency Stop during source switch | Not Verified |
| CAP-25 | Renderer crash | Not Verified |
| CAP-26 | Capture-provider crash | Not Verified |
| CAP-27 | Native coordinator crash | Not Verified |
| CAP-28 | Network loss and reconnection | Not Verified |
| CAP-29 | Lock/unlock | Not Verified |
| CAP-30 | Sleep/wake | Not Verified |
| CAP-31 | Protected-desktop refusal | Not Verified |
| CAP-32 | Account logout/session termination | Not Verified |
| CAP-33 | Quit during active Assist | Not Verified |
| CAP-34 | Update during active Assist | Not Verified |
| CAP-35 | Cleanup failure blocks unsafe progression | Not Verified |
| CAP-36 | Parent voice/video survives input-only Stop | Not Verified |
| CAP-37 | No plaintext media downgrade | Not Verified |
| CAP-38 | Wrong endpoint/peer rejected | Not Verified |
| CAP-39 | Testing Center records no sensitive data | Not Verified |
| CAP-40 | Assist UI accessibility and DPI acceptance | Not Verified |

Existing source, peer, synthetic media and package checks provide engineering evidence. Windows #5 tracks device and issuer approval. Web #81 is the known native-peer browser fixture failure. A new passing run is required before closing it.

## Local engineering checks

- `npm run check` passed 323 tests and confirmed the frozen extension source and fixtures. The desktop harness exercises the selection of the isolated preload and its public-build gate.
- `npm run test:assist-native` ran format, strict Clippy and 338 tests per configuration across default, all features and resources-only. The owned Win32 fixture invalidated its witness on destruction while a successor stayed live. It sampled no pixels and did not force numeric handle reuse.
- `npm audit --omit=dev --audit-level=moderate` reported zero findings. The full install audit reported 16 findings including development dependencies. Package, native audit and packaged media results belong to the exact Windows commit's CI run.
