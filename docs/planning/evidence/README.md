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
| [`phase-0/pr-2-ci.md`](phase-0/pr-2-ci.md) | PR #2 three-OS CI, CLI integration and MSRV gates | Not native IME or phase-exit evidence |
| [`phase-0/benchmark-ab.md`](phase-0/benchmark-ab.md) | Paired five-trial Telex CLI A/B against frozen and immediately previous green SHAs | Repeatable shared-runner CLI improvement after key-emission replay reuse; not reference-hardware evidence |
