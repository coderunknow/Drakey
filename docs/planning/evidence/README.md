# Evidence

Everything that a phase exit relies on goes here. One file per topic, named
`<phase>/<topic>.md`, e.g. `phase-1/windows-tsf-notepad.md`.

Required contents:

- date, OS build, hardware (CPU/RAM), app name + version, Drakey build (commit hash);
- exact reproduction steps;
- raw numbers or a pass/fail table;
- screenshot/video reference for UI behaviour;
- known deviations and their issue links.

No evidence, no exit. Cross-compilation and CI logs are not evidence of IME behaviour.

## Index

| File | Covers | What it is not |
|---|---|---|
| [`phase-0/ci-green.md`](phase-0/ci-green.md) | Build, lint, test, CLI and MSRV gates green on three OSes | Not evidence of IME behaviour in any application |
| [`phase-1/engine.md`](phase-1/engine.md) | Engine behaviour: coverage map, invariants, reproducible inputs | Not an oracle match with UniKey; no platform adapter |
| [`phase-1/methods.md`](phase-1/methods.md) | Method files: the built-in methods as data, the schema checks | Method files of a newer schema are refused, not read with defaults; the `literal` kind of the plan is replaced by the escape character |
| [`phase-1/benchmark.md`](phase-1/benchmark.md) | Historical paired A/B results against the project baselines | A micro-benchmark of the engine, not end-to-end latency in an application |
| [`phase-2/bench-round-2026-12-15.md`](phase-2/bench-round-2026-12-15.md) | Frozen baseline for the fresh 2026-12-15 audit round (`377c4d3`), with five paired calibration repetitions | Not evidence of end-to-end latency or a product performance gain |
| [`phase-1/session.md`](phase-1/session.md) | The session layer: capabilities, secure fields, inline/preedit, the surrounding-text guard | No platform adapter: the host is a model, not a real text field |
| [`phase-1/unicode.md`](phase-1/unicode.md) | The Unicode output forms: NFC by default, NFD on request, the comparison of the host's text | The conversion covers the Vietnamese repertoire, not the whole of Unicode |
| [`phase-1/passthrough.md`](phase-1/passthrough.md) | M4 English passthrough, model measurement: Telex 55.30 %, VIQR 0.36 %, against ≤ 0.5 % | Not met for Telex and Simple Telex; a documented non-goal for the MVP (owner decision); a model run, not the Rust engine |
| [`phase-2/config.md`](phase-2/config.md) | The configuration file: the engine settings and the per-application rules | A profile cannot name a method id; no migration chain; no adapter that dispatches on the focused application |
| [`phase-2/privacy.md`](phase-2/privacy.md) | M24: an automated scan finds no logging, network or process call in the library crates, and no outside dependency | The command-line tool is not scanned; the scan is textual, not a proof; adapters are not yet in scope |
| [`ci-build-artifacts-2026-12-16.md`](ci-build-artifacts-2026-12-16.md) | Frozen pre-change benchmark/configuration and CI-built native CLI artifact verification | Unsigned short-lived CI outputs, not signed installers or GA release evidence |
