# 06 — Rust stack, dependency and licence audit

**Status:** Draft · **Date:** 2026-12-13 · **Rule:** no dependency enters the tree without a row here.

Versions are the latest stable observed on crates.io/lib.rs on **2026-12-13**. They are *candidates to
pin at Phase 1*, not committed versions. Anything marked **[?]** must be confirmed by `cargo-deny` and
a manual read before use.

---

## 1. Verified candidates

| Crate | Version (observed) | Licence | Maintenance signal | Why we need it | Risk |
|---|---|---|---|---|---|
| `windows` | 0.62.2 | MIT OR Apache-2.0 | Microsoft, ~42M downloads/month, active | TSF/COM/Win32 bindings | Large compile time; pin one version |
| `windows-core` | tracks `windows` | MIT OR Apache-2.0 | Microsoft | COM `Result`/`implement` | — |
| `objc2` | 0.6.5 | MIT | Very active, 32.7M downloads/mo | Objective-C runtime for the IMK shell | MSRV not policy-locked (`1.71` currently) |
| `objc2-foundation`, `objc2-app-kit` | track `objc2` | MIT | Same | NSString/NSRange/NSPanel if shell is Rust-assisted | Bindings generated from Xcode 16.4 SDK; newer OS APIs missing |
| `zbus` | 6.6.0 | MIT | Very active, 22M downloads/mo | IBus D-Bus engine, settings IPC | Async runtime model; keep it isolated |
| `serde` + `serde_json` | 1.0.230 | MIT OR Apache-2.0 | Ubiquitous | C ABI effect payload, settings export | Derive compile time |
| `toml` | 1.2.3 | MIT OR Apache-2.0 | Active | Human-editable config | — |
| `unicode-normalization` | 0.1.26 | (MIT OR Apache-2.0) AND Unicode-3.0 | Unicode-rs, 77M downloads/mo | NFC/NFD, canonical ordering | Unicode data licence obligation (see §5) |
| `unicode-segmentation` | 1.x **[?]** | MIT OR Apache-2.0 **[?]** | Unicode-rs | Grapheme-cluster diffing | Must verify version/licence before use |
| `smallvec` | 1.x **[?]** | MIT OR Apache-2.0 **[?]** | Stable | Zero-alloc token buffer | Must verify |
| `egui` (+ `eframe`) | 0.38.0 | MIT OR Apache-2.0 | Very active, no `unsafe` | Settings UI (ADR-0011) | Breaking changes each release; native-looking is a non-goal |
| `wasmi` | 2.0.5 | MIT OR Apache-2.0 | Active, audited twice (0.31, 0.36–0.38) | Plugin sandbox (post-1.0) | Interpreter performance; size ~2 MB |
| `criterion` | 0.5.x **[?]** | Apache-2.0/MIT **[?]** | Stable | Benchmarks | Must verify; `divan` is an alternative |
| `proptest` | 1.x **[?]** | MIT OR Apache-2.0 **[?]** | Stable | Property tests | Must verify |
| `insta` | 1.x **[?]** | Apache-2.0 **[?]** | Active | Snapshot tests for transcripts | Must verify |
| `tracing` | 0.1.x **[?]** | MIT **[?]** | Active | Text-free diagnostics | Must verify; keep out of core |
| `thiserror` | 2.x **[?]** | MIT OR Apache-2.0 **[?]** | Active | Error types | Must verify |

**Dev-dependency only (oracle, not shipped):**

| Crate | Version | Licence | Use |
|---|---|---|---|
| `bamboo-core` (Rust) | 0.7.0 | **MIT** | Differential testing: feed the same key streams to our core and to bamboo-core, diff the outputs. Never linked into shipped binaries unless ADR-0005's escape hatch is invoked. |

> `bamboo-core` (Rust, MIT) is a port of `BambooEngine/bamboo-core` (Go, MIT). Using it as an oracle
> is licence-clean (MIT + attribution in dev docs). Using it in production is a **human decision**
> (ADR-0005) because it changes the maintenance model.

---

## 2. Explicitly rejected or deferred

| Option | Why not |
|---|---|
| **Tauri / webview settings** | Adds a browser engine (WebView2/WebKit/WebKitGTK) to an app that types text; attack surface and RAM for a settings dialog. Rejected (ADR-0011). |
| **Slint / other GPL-or-commercial UI** | Licence risk for an MIT product unless a commercial licence is bought. Rejected unless licence is re-verified as permissive. |
| **GTK/Qt settings UI** | Heavy C dependencies and per-distro packaging pain for one dialog. Deferred. |
| **`rusqlite`/SQLite** | Adds C + a database engine for what is an append-only journal; also complicates WASM/plugin later. Rejected for MVP. |
| **`sled`/`redb`** | Same reason; and on-disk format stability/upkeep risk. Revisit only if the journal outgrows a flat file. |
| **`fst`** | Excellent for lookup, but our MVP has no dictionary; re-evaluate at Phase 4 with the real data shape. |
| **`wasmtime`** | JIT requires executable memory; on macOS hardened runtime that means `allow-jit`, weakening our security posture. Use `wasmi`. |
| **`tokio`** | Only needed for zbus; use zbus's default runtime, do not expose async in the engine. |
| **`rdev`/`enigo`/hook crates** | Global hooks are explicitly out of scope (ADR-0002). |
| **`windows-sys` only** | Too raw for COM interface implementation; `windows` gives safe wrappers. Use `windows-sys` only where a feature is missing. |
| **`libc`/`nix`** | Not needed; `zbus` and std cover Linux. |

---

## 3. Dependency rules (enforced in CI)

1. **Core purity.** `drakey-core` may depend only on `unicode-normalization` (and `smallvec` if it
   stays allocation-free in the hot path). A CI script fails the build if `cargo tree -p drakey-core`
   shows OS crates.
2. **No duplicate major versions** of `windows`, `zbus`, `objc2`, `serde` in `Cargo.lock` (license and
   binary-size hygiene).
3. **Default features off** for every dependency; opt in explicitly (compile time + attack surface).
4. **No build scripts in the dependency graph that download anything.** Vendored/registry-only.
5. **`unsafe` allowlist** per crate, reviewed. `egui`, `serde`, `toml`, `unicode-*` are `unsafe`-free
   or well-audited; `windows`/`objc2`/`zbus` contain `unsafe` internally and are accepted.
6. **MSRV policy:** one stable Rust, pinned in `rust-toolchain.toml`; raise deliberately, never
   implicitly through a dependency bump. `objc2` currently documents MSRV 1.71 and says it may change
   in a patch release — pin exact versions in `Cargo.lock`.
7. **Security advisories:** `cargo-audit` on every PR and weekly; a RustSec advisory blocks release
   unless a documented exception exists.
8. **Licence gate:** `cargo-deny` with the allowlist in §4; no exceptions without an ADR. State
   (2026-12-14): `deny.toml` is committed and the `deny` workflow runs `cargo deny check` by category
  (licences, bans, sources, advisories) on every push and pull request. The portable root workspace has
  no registry crates; the separate settings workspace uses `eframe` and its transitive GUI dependencies.
  Its audit found `clipboard-win` 5.5.0 (BSL-1.0) and `epaint_default_fonts` 0.38.1 (OFL-1.1 and
  Ubuntu-font-1.0). Exact crate/version-scoped exceptions are proposed in ADR-0013 and ADR-0014; the new
  font exception still needs CI verification, while maintainer/license approval and release-notice verification
  remain pending.
9. **Size gate:** release binary size diff reported on PRs (informational until 1.0).

---

## 4. Licence policy

**Allowed (no review):** MIT, Apache-2.0, BSD-2-Clause, BSD-3-Clause, ISC, Zlib, Unicode-3.0,
CC0-1.0 (data), Unlicense.

**Allowed with review:** MPL-2.0 (file-level copyleft; must keep those files MPL), LGPL-2.1/3.0 **only
for dynamically linked system frameworks** (fcitx5, IBus headers) and never statically linked into our
binaries, Apache-2.0 with LLVM exception, and BSL-1.0 only for the exact `clipboard-win` 5.5.0
transitive dependency used by the settings app's clipboard feature. `OFL-1.1` and `Ubuntu-font-1.0` are
proposed only for the exact `epaint_default_fonts` 0.38.1 settings dependency. Both are crate-and-version
exceptions in `deny.toml`, not global allows; they remain subject to maintainer/license review and required
third-party notice verification before distribution. Any dependency version or license change must be reviewed.

**Forbidden:** GPL-2.0/3.0, AGPL, SSPL, BUSL, CC-BY-NC/ND, "free for non-commercial", unknown/custom
licences without legal review.

`deny.toml` sketch:

```toml
[licenses]
allow = ["MIT", "Apache-2.0", "Apache-2.0 WITH LLVM-exception", "BSD-2-Clause",
         "BSD-3-Clause", "ISC", "Zlib", "Unicode-3.0", "CC0-1.0", "Unlicense",
         "MPL-2.0"]
exceptions = [
  # fcitx5/IBus headers are LGPL-2.1+ but we only build against them dynamically.
  { crate = "fcitx5-sys", allow = ["LGPL-2.1-or-later"] },
]
[bans]
multiple-versions = "warn"
[advisories]
vulnerability = "deny"
unsound = "deny"
yanked = "deny"
```

---

## 5. Data and asset licences (the part people forget)

| Asset | Status | Duty |
|---|---|---|
| Unicode character data (via `unicode-normalization`) | Verified: Unicode-3.0 | Include Unicode licence notice; do not claim endorsement |
| Vietnamese syllable inventory (our generated corpus) | Ours, MIT | None |
| Tone-placement rules and orthography tables | Written by us from public linguistic descriptions | Cite sources in docs; rules are not copyrightable as facts, but do not copy tables verbatim |
| Method definitions (Telex/VNI/VIQR) | Public domain knowledge | Cite UniKey release notes for Simple Telex semantics |
| **Word list / dictionary** | **Unresolved** | **Blocker for completion/prediction**; see [21](21-open-decisions.md) D5 |
| Emoji data (later) | Unicode/CLDR licences | Add notices |
| Fonts/icons | Original assets only | Do not ship third-party icon sets without licence |
| Legacy encoding tables (TCVN3, VISCII, VPS…) | Public specifications; mapping tables can be re-derived | Build from specification, not from GPL sources |

**Hard rule:** no table, file, or data structure may be copied from UniKey, OpenKey, ibus-bamboo,
fcitx5-lotus, or fcitx5-unikey. If a mapping is needed, derive it from the published standard or from
our own tests.

---

## 6. Unsafe code policy

- `#![forbid(unsafe_code)]` in `drakey-core`, `drakey-methods`, `drakey-charset`, `drakey-config`,
  `drakey-session`, `drakey-suggest`.
- `unsafe` allowed only in `drakey-ffi`, `drakey-dict` (mmap), and adapters.
- Every `unsafe` block has a `// SAFETY:` comment stating the invariant and who maintains it.
- `cargo miri test` for `drakey-ffi` string/buffer handling on the host.
- FFI boundary checklist (reviewed per PR): null checks, length checks, UTF-8 validation,
  `catch_unwind`, no unwinding, no aliasing, lifetime of returned pointers documented.

---

## 7. Supply chain and build integrity

| Control | Implementation |
|---|---|
| Lockfile | `Cargo.lock` committed; CI uses `--locked` |
| Toolchain | `rust-toolchain.toml` pinned; `rustup component add clippy rustfmt` |
| Registry | crates.io only; no git dependencies in release builds |
| Auditing | `cargo-audit`, `cargo-deny`, `cargo-vet` (optional), Dependabot/Renovate |
| Provenance | GitHub Actions build logs + `cargo metadata` artefact per release |
| Reproducibility | `SOURCE_DATE_EPOCH`, deterministic archives, documented toolchain |
| Signing | Windows Authenticode + macOS Developer ID/notarisation ([17](17-packaging-release.md)) |
| No network in engine | CI grep: engine crates must not reference `std::net`, `reqwest`, `ureq`, `hyper` |

---

## 8. Compile-time and binary-size expectations (provisional)

| Artefact | Target | Notes |
|---|---|---|
| `drakey-core` + methods + charset (release, LTO) | ≤ 900 KB | no dictionary, no ICU |
| Windows TSF DLL (x64) | ≤ 1.5 MB | statically linked CRT (`+crt-static`) |
| macOS staticlib (arm64) | ≤ 1.5 MB | shell adds ~1 MB |
| Linux fcitx5 `.so` | ≤ 1.5 MB | plus fcitx5 runtime deps |
| IBus engine binary | ≤ 2.5 MB | includes zbus |
| Settings app | ≤ 8 MB | egui/eframe + fonts |
| Full Windows installer | ≤ 6 MB | portable ZIP ≤ 4 MB |

These are **[A]** budgets to be revised after the first measured build; they exist to catch accidental
dependency creep (e.g. someone pulling in ICU or a webview).

---

## 9. What we will *not* depend on (and why it matters)

- **ICU4X/ICU**: correct but large; Vietnamese needs a small, fixed part of Unicode. Own tables.
- **Hunspell/libhunspell**: GPL/LGPL/MPL mix, C, and unnecessary for syllable validation.
- **Cloud NLP/AI SDKs**: violates privacy by construction.
- **Electron/Tauri**: webview in an IME is a liability.
- **A database engine**: flat files are enough until proven otherwise.

---

## 10. Open dependency questions

1. `unicode-segmentation` version/licence confirmation (§1 `[?]`).
2. Whether `smallvec` is needed or fixed arrays suffice (benchmark both).
3. `criterion` vs `divan` (compile time vs features).
4. Whether `zbus`'s async model leaks into the IBus engine's design or is confined to the adapter.
5. Whether `objc2` is used at all, or the macOS shell stays pure Swift/ObjC (fewer dependencies).
6. Dictionary data licence (D5) — blocks `drakey-dict` becoming user-visible.
