# Canonical readiness evaluation

Run the Web repository's existing `scripts/assist-readiness.mjs evaluate` with `--candidate 1a5abe73be2c071c316c5cd8701edc394facf61a --windows <Windows SHA> --evidence docs/evidence/assist-readiness --out <temporary directory>`. The parser/evaluator and evidence paths are byte-identical on the inspected checkout and the pinned Web source. The candidate contract is read directly from Git. Preserve original records and generated output.

| Gate | Result |
| --- | --- |
| Web/backend interoperability | Failed · committed verification and security records belong to `5fd1958358e2a56d965a4952c35eb6281d461b3e`; no exact-Web mock report |
| Native integration | Blocked · no real native run for this pair |
| Disposable-device acceptance | Blocked · zero canonical native cases accepted |
| Independent review | Blocked · no candidate-specific integrated review |
| Owner approval | Blocked · release gates and explicit approval remain open |

Production ready: **no**. The evaluator freeze metadata describes the historic manifest snapshot. This phase's source audit identifies later implementation separately without changing frozen semantics.
