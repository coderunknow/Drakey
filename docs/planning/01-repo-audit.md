# 01 — Repository audit

**Status:** Draft · **Date:** 2026-12-13 · **Method:** direct inspection of the checkout and the GitHub
API (no assumptions from training data)

## 1. What is actually in the repository

```
$ git log --oneline
45a0262 Initial commit

$ find . -path ./.git -prune -o -type f -print
./LICENSE

$ git remote -v
origin  https://github.com/coderunknow/Drakey.git

$ gh repo view --json name,description,licenseInfo,stargazerCount,createdAt,pushedAt
{"name":"Drakey","description":"A blazingly fast, lightweight Vietnamese Input Method Engine (IME) written in Rust.",
 "licenseInfo":{"key":"mit","name":"MIT License"},"stargazerCount":0,
 "createdAt":"2026-12-13T08:53:01Z","pushedAt":"2026-12-13T08:53:04Z"}
```

| Item | State | Source |
|---|---|---|
| Branches | `main`, `arena/e386448e-drakey` (this session) | `git branch -a` |
| Commits | 1 (`Initial commit`) | `git log` |
| Files | `LICENSE` only | `find` |
| Issues | none | `gh issue list` |
| PRs | none | `gh pr list` |
| Workflows | none (`.github/` absent) | `ls` |
| License | MIT, "Copyright (c) 2026 Benchs" | `LICENSE` |
| Visibility | public | `gh repo view` |
| Default branch | `main` | `gh repo view` |
| CI/CD | none | — |
| Docs | none | — |
| Code of conduct / contributing / security policy | none | — |

**Conclusion [F]:** this is a greenfield repository with a name, a one-line description and an MIT
licence. Nothing constrains the architecture except the product brief. Any plan that assumes existing
code, tests, or CI is wrong.

## 2. Licence audit of what exists

- `LICENSE` is the standard MIT text with copyright holder "Benchs" (2026). **[F]**
- MIT is compatible with the intended model (permissive, allows linking into proprietary host apps
  and distribution in package managers). It imposes only attribution + licence-text retention. **[F]**
- No `NOTICE`, `COPYING`, `THIRD-PARTY` or asset files exist yet, so there is nothing else to audit. **[F]**

**Duties created by MIT (to be honoured later):** ship the licence text and copyright notice with
every binary; state modifications if we fork third-party MIT code (we currently fork nothing). **[A]**

**Conflicts to avoid:** GPL-3.0 code (UniKey, OpenKey, ibus-bamboo, fcitx5-lotus, fcitx5-unikey) cannot
be linked, copied, or translated into this MIT codebase without relicensing the whole product under
GPL. See [06](06-rust-stack-and-licenses.md) §6.

## 3. Gaps against the product brief

The brief demands research, architecture, specs, roadmap, tests, packaging, privacy, governance. The
repository currently has **none** of these. This planning set fills the documentation gap; the rest is
sequenced in [14-roadmap.md](14-roadmap.md).

| Capability demanded | Present? | Where it is planned |
|---|---|---|
| Rust workspace, portable core | No | [05](05-architecture.md), [14](14-roadmap.md) Phase 1 |
| Windows TSF integration | No | [03](03-platforms.md) §2, [05](05-architecture.md) §7.1 |
| Linux IBus / Fcitx 5 | No | [03](03-platforms.md) §3, [05](05-architecture.md) §7.2–7.3 |
| macOS InputMethodKit | No | [03](03-platforms.md) §4, [05](05-architecture.md) §7.4 |
| Vietnamese method specs | No | [08](08-spec-methods.md) |
| Encoding separation | No | [09](09-spec-charset.md) |
| Dictionary / learning | No | [10](10-spec-dictionary.md) |
| Plugins | No | [11](11-spec-plugin-abi.md) |
| Test corpus & benchmarks | No | [15](15-test-benchmark.md) |
| Privacy/threat model | No | [16](16-privacy-security.md) |
| Packaging/signing/updates | No | [17](17-packaging-release.md) |
| CI on three OSes | No | [14](14-roadmap.md) Phase 0, [15](15-test-benchmark.md) §9 |
| Governance (ADRs, PR rules) | No | [12](12-adrs.md), [19](19-maintenance.md) |

## 4. Environment facts that shape the plan

- **GitHub authentication works** in this sandbox (`gh auth status` → logged in as `coderunknow`). **[F]**
- **Outbound network is restricted** in this sandbox to GitHub, npm, PyPI and web-fetch/search
  tooling. Package registries (crates.io) and vendor docs were read through the fetch tool. CI in the
  real repo is not affected by this restriction. **[F]**
- **No Windows, macOS, or GUI session exists here.** All native IME verification is therefore
  *manual/on-device* work; cross-compilation proves compilation, never IME behaviour. **[A]**
- **GitHub-hosted runners** include `windows-latest`, `windows-11-arm`, `macos-latest` (arm64),
  `macos-15-intel`, `ubuntu-latest`, and are free/unlimited for public repositories. **[F]**
  This is enough to build and unit-test, not enough to assert IME behaviour in a real app.

## 5. Assumptions (explicit, because they are not facts)

| ID | Assumption | If wrong |
|---|---|---|
| A1 | The owner wants a public MIT product with free distribution | Licence and governance docs change |
| A2 | Team is AI agents + one human reviewer, small budget | Roadmap must shrink to Windows-only |
| A3 | Windows-first ordering is acceptable for the first release | Reorder phases; Linux/macOS affect Windows schedule |
| A4 | No paid signing certificate exists yet | Windows SmartScreen warnings; see [17](17-packaging-release.md) |
| A5 | No dictionary corpus with a clean licence has been chosen | Prediction/completion slip past 1.0 |
| A6 | Vietnamese orthography decisions (old vs new tone placement) are a user setting, not a fixed choice | Engine defaults change |

## 6. Immediate repository hygiene (Phase 0, docs-only now)

Listed so it is not forgotten; not part of this PR:

1. `README.md` (product-facing, not planning-facing).
2. `CONTRIBUTING.md`, `SECURITY.md`, `CODE_OF_CONDUCT.md`, `GOVERNANCE.md`.
3. `THIRD-PARTY-NOTICES.md` generated by CI (`cargo-deny`/`cargo-about`) and shipped in installers.
4. `.github/workflows/ci.yml` with the matrix in [15](15-test-benchmark.md) §9.
5. `.github/ISSUE_TEMPLATE/` for bug reports that **must not** ask users to paste sensitive text
   (screenshots of test words only).
6. `docs/` split: `docs/planning/` (this), `docs/user/`, `docs/dev/`, `docs/adr/` (moved from 12).
