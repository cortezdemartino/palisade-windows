# File transfer acceptance

The following acceptance cases require synthetic files and an approved disposable Windows setup with the isolated issuer. Record actual pair SHAs, direction, result, and evidence class.

| IDs | Case group | Engineering evidence | Exact-pair acceptance |
| --- | --- | --- | --- |
| FILE-01–09 | Send/receive, consent and framing, verified and saved receipts | Synthetic lane and native store tests | Not Verified |
| FILE-10–14 | Queue, per-file decisions, progress and cancellation | Synthetic scheduling and bound-store tests | Not Verified |
| FILE-15–19 | Disconnection resume, stale authority, expiry and old peer | Retained-handle and synthetic lifecycle checks | Not Verified |
| FILE-20–21 | Native Drop consent and path privacy | Native wiring and bridge data review | Not Verified |
| FILE-22–27 | NTFS reparse/collision, quotas, disk-full and crash cleanup | Disposable temp NTFS fixtures cover reparse, collision, quota and process-exit; real full-disk and active cross-client crash cases remain open | Not Verified |
| FILE-28–32 | Scoped/global Stop, load, invalid data, telemetry privacy | Existing urgent process probes and parser/synthetic tests | Not Verified |
| FILE-33–35 | Late file channel, normal network, certificate/issuer refusals | Merged Web reconciliation and existing authority tests | Not Verified |

Frozen WIN-F01/F02/F03 remain unchanged. No release, independent review or production acceptance is claimed.

## Local candidate checks

- Locked npm install and npm run check completed. 322 JavaScript tests passed, including the four file-lane orchestration cases.
- npm run test:assist-native completed. Formatting, strict Clippy, and 336 tests per feature configuration passed. The 41 focused file tests include disposable NTFS fixtures.
- Frozen extension implementations and fixture bytes are unchanged. Exact-commit packaging and process evidence belongs to the corresponding Windows workflow run.
