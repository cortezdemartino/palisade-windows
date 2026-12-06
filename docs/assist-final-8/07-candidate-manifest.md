# Phase 07 candidate manifest

| Item | Provenance |
| --- | --- |
| Starting Windows source | `00cfb2fb7201b552ad542ce9dade8c05112423e7` |
| Web main inspected | `1a5abe73be2c071c316c5cd8701edc394facf61a` |
| Web file interoperability source | `0558d1678167b734bcc484765dee9c678670caa9`; latest Web changes above this commit only change documentation |
| Version | Windows 0.3.6, native crate 0.1.0, Electron 44.7.2 |
| Frozen manifest | `f9ac9d835333e341907ae63f2d2a497ef4944607ea60fc344e81ad64115606b0` |
| Final Windows provenance | The matching Windows build produces `assist-candidate-sha256.json` with checkout SHA, OS, architecture and installer, archive, helper and manifest SHA-256 values |
| Web bundle / running service / test issuer | Exact Web source inspected. Deployed bundle revision, disposable service revision and issuer fingerprint unavailable |
| Device and browsers | No approved disposable device or real browser endpoint record |

The starting commit's successful run is engineering evidence for that commit only. The installer artifact is an ordinary disabled build. A qualified package needs an approved public profile with a separate HTTPS origin, dedicated issuer pin and namespace. [Starting Windows workflow](https://github.com/cortezdemartino/palisade-windows/actions/runs/47619423622) · [Final workflow history](https://github.com/cortezdemartino/palisade-windows/actions/workflows/windows-build.yml)
