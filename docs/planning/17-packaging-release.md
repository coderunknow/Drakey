# 17 — Packaging, release, updates and recovery

**Status:** Draft · **Date:** 2026-12-13
**Goal:** a non-technical Vietnamese user can install, use, update and remove Drakey without breaking
their input, on each OS.

---

## 1. Versioning model

| Thing | Scheme | Compatibility rule |
|---|---|---|
| Product (installer, UI) | SemVer `MAJOR.MINOR.PATCH` | MAJOR = breaking UX/config defaults |
| Engine crates | SemVer, independent | internal only |
| Config schema | integer `schema_version` | migrations forward; newer file ⇒ defaults + warning |
| Dictionary format | integer `format_version` inside `DKD1` | mismatch ⇒ ignore file, no crash |
| Plugin ABI | integer `drakey_abi_version` | host supports exactly one; refuse others |
| C ABI (`drakey-ffi`) | integer `DRAKEY_ABI_VERSION` | additive only within a version |

Release cadence: patch on demand, minor quarterly, major rarely. Every release has a changelog entry and
a checksum file.

---

## 2. Windows

### 2.1 Artefacts

| Artefact | Contents | Audience |
|---|---|---|
| `Drakey-Setup-x64.exe` / `-x86.exe` / `-arm64.exe` | TSF DLL (matching arch) + settings + tray + data + uninstaller | Normal users |
| `Drakey-Portable-x64.zip` | No-install variant where feasible; documented limitations | USB/enterprise |
| Combined `Drakey-Setup.exe` | Installs both x64 and x86 DLLs (recommended) | Most users |
| `.msi` (optional later) | Enterprise deployment (GPO) | IT admins |

### 2.2 Installation steps (machine-wide, elevated)

1. Copy files to `%ProgramFiles%\Drakey\` (x64) and `%ProgramFiles(x86)%\Drakey\` (x86) — read-only
   dictionary must live under Program Files for AppContainer readability. **[F]**
3. Register COM in-proc server per architecture (`InprocServer32`, `ThreadingModel=Apartment`). **[F]**
4. Register TIP + language profile via `ITfInputProcessorProfiles`/`ITfInputProcessorProfileMgr`
   (never hand-write `CTF\TIP`). **[F]**
5. Register categories: `GUID_TFCAT_TIP_KEYBOARD`, `GUID_TFCAT_TIPCAP_IMMERSIVESUPPORT` (UWP/immersive),
   `GUID_TFCAT_TIPCAP_UIELEMENTENABLED` if candidates. **[F]**
6. `InstallLayoutOrTip` so the user can type immediately. **[F]**
7. Create `%APPDATA%\Drakey` (config) and `%LOCALAPPDATA%\Drakey` (journal/logs) with user ACLs.
8. Start the tray/settings app once; show a short "how to switch" note.

**Per-user install (no admin)** is a P2 goal; it requires per-user COM registration and may not work for
all hosts. Document honestly.

### 2.3 Upgrade

- In-place replace of DLLs (hosts reload on restart), keep previous DLL for rollback.
- Config migrated; backup `config.toml.bak` retained.
- Running apps keep the old DLL until restarted — installer warns.
- Never unregister the profile during upgrade (avoids losing the input source).

### 2.4 Uninstall

- Unregister profile + COM for both architectures, remove files, optionally keep user data (ask).
- Verify with a script: no `CTF\TIP` entry, no language profile, no scheduled tasks, no leftover files.

### 2.5 Signing

- Authenticode signing of every EXE/DLL (SHA-256, timestamped).
- EV certificate preferred for SmartScreen reputation; OV acceptable with a warning phase.
- Publish SHA-256 of artefacts in the release notes.
- **Budget:** certificate + validation cost is a human decision (D6). **[?]** exact price.

---

## 3. macOS

### 3.1 Artefacts

| Artefact | Notes |
|---|---|
| `Drakey.pkg` | Installs `Drakey.app` to `/Library/Input Methods`; **non-relocatable** component plist (otherwise Installer relocates the bundle and the input source breaks) **[F-2]** |
| `Drakey.zip` (notarised, stapled) | For manual install / Homebrew cask |
| Universal binary | arm64 + x86_64 |

### 3.2 Steps

1. Build `Drakey.app` (IMK shell + Rust staticlib), `LSUIElement=1`, `LSBackgroundOnly=1`,
   `ComponentInputModeDict` with one entry per method. **[F]**
2. Sign with Developer ID Application; hardened runtime; secure timestamp; no `get-task-allow`. **[F]**
3. `notarytool submit --wait`, then `stapler staple`, then `stapler validate`. **[F]**
4. Install to `/Library/Input Methods`; register with `TISRegisterInputSource` (do not force-enable).
5. Tell the user to log out/in if the source does not appear (known macOS behaviour). **[F-2]**
6. Uninstall: remove bundle + `~/Library/Application Support/Drakey` on request.

**No App Sandbox** for the IME bundle: sandboxing breaks the IMK connection. Document as a deliberate
decision.

### 3.3 Updates

- v1: user-initiated check + download of a notarised pkg, manual install.
- Later: in-app update using a signed appcast and Sparkle-style flow (licence to be verified) or a small
  native updater. **No silent auto-update before 1.0.**

---

## 4. Linux

### 4.1 Artefacts

| Format | Status | Notes |
|---|---|---|
| `.deb` (amd64/arm64) | P1 | Depends on `fcitx5` or `ibus`; installs addon + input method `.conf` + AppStream data |
| `.rpm` (x86_64/aarch64) | P1 | Fedora/RHEL/openSUSE |
| Arch `PKGBUILD` (AUR) | P1 | Community-maintained; we provide the recipe |
| Source tarball | P1 | Reproducible build |
| Flatpak / Snap / AppImage | **Not supported** | IMEs need host integration; confinement breaks it. State this in docs. |

### 4.2 Install paths

| File | Path |
|---|---|
| Fcitx 5 addon library | `/usr/lib/<arch>/fcitx5/libdrakey.so` (via `FCITX_INSTALL_LIBDIR`) |
| Fcitx 5 addon config | `/usr/share/fcitx5/addon/drakey.conf` |
| Fcitx 5 input method entry | `/usr/share/fcitx5/inputmethod/drakey.conf` |
| IBus engine binary | `/usr/libexec/drakey-ibus` (or `/usr/lib/drakey/`) |
| IBus component XML | `/usr/share/ibus/component/drakey.xml` |
| Dictionary | `/usr/share/drakey/vi.dict` |
| AppStream | `/usr/share/metainfo/org.drakey.Drakey.metainfo.xml` |

Post-install: refresh icon/desktop caches; tell the user to restart the IME daemon
(`fcitx5 -rd`, or log out/in).

### 4.3 Dependencies

- Fcitx 5: `libFcitx5Core` (LGPL-2.1+, dynamically linked — allowed, see [06 §4](06-rust-stack-and-licenses.md)).
- IBus: none at link time (D-Bus only).
- glibc baseline: whatever the target distro ships; build on the oldest supported (Ubuntu 22.04).

### 4.4 Updates

Distribution package manager only. No self-updater (it would fight the package manager and require root).

---

## 5. Update policy (all platforms)

| Rule | Reason |
|---|---|
| User-initiated checks in v1 | Trust; no background network |
| Signed manifests + SHA-256 | Integrity |
| Version monotonicity / anti-rollback | Prevent downgrade attacks |
| Keep previous version for rollback | Recovery |
| Changelog shown before install | Consent |
| No telemetry on update checks (no unique IDs) | Privacy |
| Update check may send: current version, OS, arch | Minimum necessary; documented |

Manifest sketch:

```json
{
  "version": "1.2.0",
  "min_supported": "1.0.0",
  "artifacts": [
    {"os":"windows","arch":"x86_64","url":"https://…/Drakey-Setup-1.2.0-x64.exe",
     "sha256":"…","sig":"…"}
  ],
  "notes_url": "https://…/changelog#1.2.0"
}
```

---

## 6. Rollback and recovery

| Failure | Recovery |
|---|---|
| New version breaks typing | Keep previous installer + "Rollback" entry in settings; config backup restored |
| Config corrupt | Load defaults, keep `.broken` copy, offer reset |
| Dictionary corrupt | Ignore file, run dictionary-less, warn |
| TSF registration broken | "Repair" action re-registers profiles; safe-mode starts without registration changes |
| macOS input source missing | Re-register with `TISRegisterInputSource`, log out/in guidance |
| fcitx5 addon fails to load | Addon declares dependency; `fcitx5-diagnose` instructions; package downgrade |
| Crash loop | Engine auto-disables after 3 panics; settings shows "recovery mode" |

---

## 7. Reproducible builds

- Pinned toolchain (`rust-toolchain.toml`), `Cargo.lock`, `--locked`.
- `SOURCE_DATE_EPOCH` set from the commit timestamp; deterministic archives (`tar --sort=name`,
  `zip -X`, fixed mtimes).
- Windows: fixed PE timestamp via linker flag; macOS: `ZERO_AR_DATE=1` for static libs.
- Publish build recipe + hashes; document any non-reproducible step (signing, notarisation).
- Verification: rebuild twice in CI and compare hashes (except signed artefacts).

---

## 8. Licence notices and SBOM

- `THIRD-PARTY-NOTICES.md` generated by CI from `cargo metadata` + data file headers.
- Ship it in: Windows installer (Start-menu link), macOS app bundle `Resources/`, Linux
  `/usr/share/doc/drakey/copyright`.
- SBOM (SPDX or CycloneDX) attached to every GitHub release.
- Include: MIT (project), Unicode-3.0 (data), all crate licences, any CC0 data.

---

## 9. Release checklist

- [ ] CI green on all targets; reproducible-build check green.
- [ ] Version bumped in all manifests; changelog written (vi + en).
- [ ] Config/dictionary/ABI migrations tested with fixtures from the previous release.
- [ ] Install → use → upgrade → rollback → uninstall tested on real VMs/devices per OS.
- [ ] Signatures valid; notarisation stapled (macOS); hashes published.
- [ ] SBOM + notices attached.
- [ ] Privacy statement unchanged or updated to match behaviour.
- [ ] Rollback artefacts retained for the previous version.

---

## 10. Budget and infrastructure (human decisions)

| Item | Needed for | Cost |
|---|---|---|
| Apple Developer Program | Signing + notarisation | ~US$99/year **[?]** verify current price |
| Windows code-signing certificate (OV/EV) | SmartScreen trust | quote required **[?]** |
| Domain + static hosting for manifests | Update checks | ~US$20–50/year |
| CI | Builds/tests | **free** for public repos on standard runners **[F]** |
| Test hardware | Windows x64/x86 + ARM device, Apple Silicon + Intel Mac, Linux laptop/VM | existing or ~US$1–3k |
| Code hosting | GitHub public repo | free |

No paid SaaS is required. Total recurring cash cost is dominated by code-signing certificates.
