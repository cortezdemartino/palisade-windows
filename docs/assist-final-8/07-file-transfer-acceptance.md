# File transfer acceptance

The Web file companion is now merged at `0558d1678167b734bcc484765dee9c678670caa9`. It advances a queue after cancel or timeout, bounds resume to emitted chunks and keeps intentional replacement terminal. Native tests cover temporary NTFS staging, framing, digest, quota, cancellation and cleanup. Browser-owned `verified` receipts and native `saved` receipts stay distinct. On an authorized pair, check which file features enrollment makes visible to the browser, as well as the extension operation and the native Drop surface.

| Case | Requirement | Real Windows/Web |
| --- | --- | --- |
| FILE-01 | Windows sends one file to Web | Not Verified |
| FILE-02 | Web sends one file to Windows | Not Verified |
| FILE-03 | Sender requires correct direction | Not Verified |
| FILE-04 | Recipient explicitly accepts | Not Verified |
| FILE-05 | Recipient rejection prevents transfer | Not Verified |
| FILE-06 | Encrypted chunk framing works | Not Verified |
| FILE-07 | Exact size and SHA-256 verified | Not Verified |
| FILE-08 | Verified receipt is correct | Not Verified |
| FILE-09 | Saved receipt only after final commit | Not Verified |
| FILE-10 | Multiple files queued | Not Verified |
| FILE-11 | Every file independently approved | Not Verified |
| FILE-12 | Per-file progress is accurate | Not Verified |
| FILE-13 | Per-file cancellation works | Not Verified |
| FILE-14 | One file failure preserves unrelated transfers | Not Verified |
| FILE-15 | Resuming after connection loss works | Not Verified |
| FILE-16 | Resume requires fresh active authority | Not Verified |
| FILE-17 | Resume after revocation is refused | Not Verified |
| FILE-18 | Resume after 10-minute expiry is refused | Not Verified |
| FILE-19 | Old peer cannot resume on new peer without approval | Not Verified |
| FILE-20 | Native drag/drop requires explicit local confirmation | Not Verified |
| FILE-21 | Remote page never receives native paths | Not Verified |
| FILE-22 | Reparse/junction and race attacks are refused | Not Verified |
| FILE-23 | Destination collisions are safe | Not Verified |
| FILE-24 | Quotas are enforced | Not Verified |
| FILE-25 | Disk-full failure cleans up safely | Not Verified |
| FILE-26 | Renderer crash retains correct cleanup ownership | Not Verified |
| FILE-27 | Native helper crash leaves no exposed partial file | Not Verified |
| FILE-28 | Input-only Stop preserves independently authorized files | Not Verified |
| FILE-29 | Entire Assist termination stops all transfers | Not Verified |
| FILE-30 | Large transfers cannot starve emergency Stop | Not Verified |
| FILE-31 | Invalid packets and malicious metadata are rejected | Not Verified |
| FILE-32 | No sensitive file data enters telemetry | Not Verified |
| FILE-33 | Late file grant reconciles the resource channel | Not Verified |
| FILE-34 | Actual Windows/Web transfer survives normal network conditions | Not Verified |
| FILE-35 | Wrong peer/certificate/issuer cannot obtain file data | Not Verified |

[Phase 05 evidence](05-cross-client-evidence.md)
