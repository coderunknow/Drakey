# 16 — Privacy and security

**Status:** Draft · **Date:** 2026-12-13 · **Owner:** project owner + reviewer of every FFI PR
**Rule:** privacy is a constraint, not a feature. Any design that needs to send input data is rejected,
not mitigated.

---

## 1. What we are protecting

| Asset | Sensitivity | Where it lives |
|---|---|---|
| Keystrokes / typed text | **Maximum** (passwords, messages, documents) | Host app memory; transiently in our process |
| Surrounding text (for safety checks) | Maximum | Transient, never stored |
| Personal dictionary / learned words | High | Local files, user-only |
| Clipboard content (only if the user uses a converter/history feature) | High | Local, explicit action only |
| Configuration (methods, per-app rules) | Low–medium (reveals habits) | Local file |
| Diagnostics counters | Low (must be text-free) | Local file |
| Binaries and updates | Integrity-critical | Signed artefacts |

Out of scope for collection: anything else. There is no account, no server, no analytics.

---

## 2. Threat model

### 2.1 Adversaries

| Adversary | Capability | Relevant risk |
|---|---|---|
| Malicious local app | Can read files the user can read; can interact with the IME through TSF | Reads config/learning if permissions are wrong |
| Malicious user-level process (malware) | Keylogger-class access | Our IME is not the defence; we must not add attack surface |
| Network attacker | Intercepts updates | Malicious update / downgrade |
| Malicious plugin author | Supplies code the user installs | Sandbox escape, data theft |
| Compromised dependency | Build-time code execution | Backdoor in shipped binary |
| Curious colleague / shoulder surfer | Physical access | Candidate window showing sensitive text |
| The project itself (future feature creep) | Adds telemetry/cloud | Trust destruction |

### 2.2 Trust boundaries

```
[untrusted] host app ──► TSF/IMK/D-Bus ──► [trusted] adapter ──► [trusted] engine
[untrusted] config/data files ──► validated parser ──► engine
[untrusted] plugin WASM ──► sandbox ──► validated effect ──► engine
[untrusted] network ──► signed manifest check ──► [trusted] update
```

Every arrow crossing into "trusted" validates: lengths, encodings, versions, CRCs, bounds.

### 2.3 STRIDE summary (abridged)

| Threat | Example | Control |
|---|---|---|
| Spoofing | Fake Drakey installer/update | Code signing, notarisation, signed manifests, published checksums |
| Tampering | Modified dictionary file | CRC + format validation; read-only install dir |
| Repudiation | — | Local, text-free logs with versions only |
| Information disclosure | Candidate window shows password; logs contain text | Secure-field suppression; no text logging; capability checks |
| Denial of service | Malformed config/file crashes IME | Fail-open, defaults, bounded parsing |
| Elevation of privilege | Plugin escapes sandbox; malicious update | WASM sandbox + no I/O; signed updates + rollback protection |

---

## 3. Data flows (complete list)

| Flow | Data | Direction | Storage | Network |
|---|---|---|---|---|
| Key handling | key chars, modifiers | OS → adapter → engine | memory only | none |
| Text commit | composed text | engine → adapter → app | app's document | none |
| Surrounding text check | a bounded window of nearby text | app → adapter → engine | transient, dropped | none |
| Config read | method, tone style, per-app rules | file → adapter | file | none |
| Learning | hashed ids / opt-in words | engine → journal | local file | none |
| Diagnostics | counters, timings, versions | engine → log | local file | none |
| Update check (opt-in, later) | current version, OS/arch | app → update server | — | **yes, no text** |
| Crash report (opt-in, later) | stack, versions, no text | app → server | — | **yes, manual** |
| Plugin | current token only | engine ↔ WASM | memory | none |

**There is no other flow.** Any PR adding a network call must update this table and the threat model,
and is blocked by default.

---

## 4. Secure fields and sensitive contexts

| Platform | Signal | Behaviour |
|---|---|---|
| Windows | `InputScope = IS_PASSWORD`; `GUID_COMPARTMENT_KEYBOARD_DISABLED`; `TF_TMF_...` flags | No composition, no learning, no candidates; keys pass through |
| macOS | `NSSecureTextField` (Roman-only sources), `IsSecureEventInputEnabled()` | No composition; no panel; document limitation |
| Linux/IBus | `set_content_type` purpose = password | No composition/learning; pass through |
| Linux/fcitx5 | `InputContext` content type flags | Same |

Additional rules:

1. **Never** display the token in a candidate/auxiliary window when the field is secure.
2. **Never** write secure-field content anywhere, including diagnostics.
3. Secure state is sticky for the session until the field changes; do not "optimistically" re-enable.
4. If the platform gives no signal, default to normal behaviour but never log text.

---

## 5. Logging policy

Allowed in logs: timestamps (coarse), version, OS build, adapter name, error codes, counters, durations,
config schema version, dictionary format version, app **executable name only if the user opted into
diagnostics** and never window titles.

Forbidden: keystrokes, raw tokens, committed text, surrounding text, clipboard, user names, file paths
containing user names, IP addresses.

Enforcement: the logging API accepts only typed, structured fields (no `&str` message formatting from
engine code); a CI test greps for `log::`/`tracing::` calls in engine crates and rejects free-form text.

---

## 6. Local storage security

| File | Permissions | Contents | Protection |
|---|---|---|---|
| `config.toml` | user-only (0600 on Unix; user ACL on Windows) | settings, app rules | no secrets; integrity via validation |
| `learning.log` | user-only | hashed ids (+ opt-in words) | bounded; deletable |
| `logs/*` | user-only | counters/versions | text-free |
| `vi.dict` (installed) | read-only, all users | word list | install-time integrity, CRC |
| `plugins/*.wasm` | user-only | code | sandbox, hash display, optional signature |

No encryption is claimed for local files: full-disk encryption is the OS's job. We do not invent crypto.

---

## 7. Update and supply-chain security (summary; details in 17)

- TLS + **signed manifest** (Ed25519 or platform code signing) with version, SHA-256, and minimum
  allowed version (rollback protection).
- Windows: Authenticode; macOS: Developer ID + notarisation + stapling.
- Public keys are pinned in the binary; key rotation documented.
- No silent auto-update in v1: the user triggers the check and confirms the install.

---

## 8. Plugin security (summary; details in 11)

- WASM interpreter, fuel metering, no I/O imports, token-only input.
- Manual install, permissions displayed, no auto-update, no registry.
- A plugin failure cannot block typing (fail-open).

---

## 9. Privacy commitments (public statements we can defend)

1. Drakey does not send typed text, keystrokes, surrounding text, clipboard content, personal
   dictionaries or file contents anywhere.
2. Drakey has no analytics and no telemetry. Diagnostics stay on the device until the user chooses to
   export them.
3. Drakey works offline. An internet connection is only used if the user asks to check for updates.
4. Drakey never asks for Accessibility, Input Monitoring, screen recording, or full-disk access.
5. Users can delete all local data from settings, and verify the deletion.

If a future feature cannot satisfy these, it does not ship.

---

## 10. Legal / compliance notes (not legal advice)

- Because there is no processing of personal data by the project (no server, no collection), most
  data-protection obligations fall on the user's own device.
- Vietnam's personal-data rules and the EU GDPR may still apply to **distribution** (e.g. crash-report
  processing if ever added, or a website with analytics). Any such feature requires a review. **[?]**
- Licence notices (MIT, Unicode, third-party) must be shipped. See [17 §8](17-packaging-release.md).

---

## 11. Incident response

| Step | Action |
|---|---|
| 1 | Private report via `SECURITY.md` (no public issue) |
| 2 | Acknowledge within 72 h; assign an owner |
| 3 | Reproduce in a sandbox; determine affected versions |
| 4 | Fix on a private branch; add a regression test |
| 5 | Release patch + advisory; rotate keys if supply chain is involved |
| 6 | Post-mortem in `docs/security/` without user data |

Severity guidance: any path that can leak text, execute code, or corrupt documents is **critical**.

---

## 12. Security checklist for every PR

- [ ] No new network code (or the threat model was updated and approved).
- [ ] No new file format without bounds checks, version field, and CRC.
- [ ] No `unsafe` outside allowlisted crates; every block has `SAFETY:`.
- [ ] No text in logs; no `Debug` printing of tokens in release paths.
- [ ] FFI entry points: null checks, length checks, `catch_unwind`.
- [ ] Secure-field behaviour unchanged or improved.
- [ ] Dependencies: licence allowed, no advisory, MSRV respected.
- [ ] Any new data file has a recorded source and licence.
