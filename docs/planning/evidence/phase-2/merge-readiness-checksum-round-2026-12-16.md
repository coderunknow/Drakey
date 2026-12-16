# Merge-readiness implementation round: CI binary integrity

**Frozen pre-change benchmark:** `83970b0965c8da1a36650d3041c0f1cbc96ef1aa`, recorded in
`bench/merge-readiness-round-baseline-2026-12-16.sha`. Benchmark configuration and verified starting values
are in `merge-readiness-round-2026-12-16.md`. This implementation round does not change product runtime code.

## Acceptance and evidence

| Requirement | Status | Implementation / test / evidence |
|---|---|---|
| Freeze exact benchmark baseline before implementation | **PASS** | Exact SHA and five-pair candidate metrics are documented in the linked baseline record. |
| Preserve correctness and benchmark comparability | **PASS** | No runtime source changes. Existing paired benchmark workflows retain their independent references and workload validation. |
| Protect downloadable CI binaries from unnoticed corruption | **PASS (local), CI pending** | `tools/artifact_checksums.py` creates a deterministic SHA-256 manifest for the two explicitly named executables. Native artifact build and download-verification jobs generate and validate it before execution. The verifier rejects altered binaries, missing/extra entries, unsafe filenames, and symlinked binaries. |
| Unit-test checksum behavior | **PASS (local), CI pending** | `python3 -m unittest tools/test_artifact_checksums.py -v`: 5 tests passed, including stable ordering, tampering, path traversal, manifest entries, and symlinks. CI runs the same suite. |
| Validate workflow on all supported platforms and run full Rust CI | **BLOCKED pending workflow run** | `cargo`/`rustc` are not installed in the local environment. CI must validate native Python availability and the updated artifact stages on Ubuntu, Windows x64, macOS, and Windows ARM64. |
| Establish post-change performance comparison | **N/A** | No runtime code changed; performance improvement is neither expected nor claimed. The frozen reference remains untouched. |
| Automated code-review findings | **BLOCKED / optional** | CodeRabbit review is optional for this task and automated review quota/availability has been unreliable; no new review of this implementation is recorded. Existing historical review comments refer to earlier commits, not these changes. |
| Production GA | **BLOCKED** | Native input-method adapters, signed distribution, real-host/human validation, and product-owner decisions remain external gates. CI binaries are not release packages. |

## Scope and limits

The checksum manifest covers the executable bytes, not signing, provenance attestations, or reproducible builds.
The build metadata manifest remains separate. Unix executable permissions are restored after artifact download,
then functional smoke tests run. This integrity check detects accidental or uncoordinated byte changes; it is
not a substitute for cryptographic signing or a trusted release pipeline.
