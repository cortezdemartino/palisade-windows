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

## Local engineering build record

Windows `ac91c47334e9208abb6afceead128a2ae317fb12` built and verified on Windows 10.0.26300.0 x64. The ordinary installer SHA-256 is `581c9e947f2306734d093c548957b55261a3ec536f62e5ac76879b68131649e4` and its packaged helper SHA-256 is `f16965dde77c4dcb1c7796c25d4ff55d1f8233fa130c6aeb85ae9b990bb86cd7`. A separate unsigned qualification directory used an unroutable `.invalid` profile and synthetic fingerprint. Its helper SHA-256 is `8cc6208c1bd26b78653e187f674dc7f5c16f76eb7e29a1b2de15b65021e9b4d6` and its archive SHA-256 is `8413977ff68168a62f4bad578732b7fe523ef32b3e0b6b578a9cfa0bf754f936`. The build verified compiled input, resources, clipboard extensions and files, with `nativeInput` and `localYield` false in metadata mode. No endpoint started. Use the final CI digest record for the final ordinary package.
