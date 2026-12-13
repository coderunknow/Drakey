# 11 — Plugin ABI specification (v1, post-1.0)

**Status:** Draft design, not implemented · **Date:** 2026-12-13 · **Decision:** ADR-0010
**Constraint:** plugins are untrusted code. They get the smallest possible surface and cannot leak input.

---

## 1. Why WASM, and why an interpreter

| Option | Verdict |
|---|---|
| Native dynamic libraries (`.dll`/`.dylib`/`.so`) | Rejected: no sandbox, ABI drift per compiler, arbitrary code execution inside every host app on Windows, notarisation/entitlement pain on macOS |
| Lua/Rhai/JS scripting | Rejected: new language runtime per platform, weaker sandbox story, larger dependency surface |
| **WASM via `wasmi`** | **Chosen**: deterministic, memory-safe, fuel-metered, no JIT (so no `allow-jit` entitlement on macOS), audited twice, MIT/Apache **[F]** |

`wasmtime` is rejected specifically because JIT requires executable memory, which conflicts with the
macOS hardened-runtime requirements we must satisfy for notarisation. **[F]**

---

## 2. What a plugin can do (v1)

| Capability | Default | Notes |
|---|---|---|
| Observe the current token (raw keys, method id) | **granted** | This is the only input a plugin sees |
| Return a transformed token or one effect | **granted** | Host validates and bounds it |
| Read its own config section | granted | Read-only, namespace-isolated |
| Read a dictionary | **denied** by default | Opt-in per plugin, read-only |
| Write learning data | denied | Only the host writes |
| Filesystem | denied | No WASI FS |
| Network | denied | No WASI sockets; no host imports |
| Clock/random | denied | Keeps determinism |
| Add UI | denied in v1 | Settings page only via declarative manifest |

A plugin **never** sees surrounding text, clipboard, other tokens, or past input.

---

## 3. ABI

### 3.1 Module exports

```wat
;; Required
(export "drakey_abi_version" (func (result i32)))     ;; must return 1
(export "drakey_plugin_info" (func (result i32)))     ;; ptr to UTF-8 JSON in linear memory
(export "drakey_alloc" (func (param i32) (result i32)))
(export "drakey_free" (func (param i32 i32)))

;; Optional (any subset; at least one hook)
(export "drakey_on_key" (func (param i32 i32) (result i32)))
(export "drakey_on_commit" (func (param i32 i32) (result i32)))
```

### 3.2 Host imports (the complete list)

```wat
(import "drakey" "log" (func (param i32 i32 i32)))          ;; level, ptr, len (text-free policy applies)
(import "drakey" "config_get" (func (param i32 i32 i32 i32) (result i32)))
(import "drakey" "dict_lookup" (func (param i32 i32 i32) (result i32))) ;; only if granted
```

No other imports are provided. A module that imports anything else fails validation and is rejected.

### 3.3 Data format

JSON, UTF-8, length-prefixed, schema-versioned:

```json
{
  "abi": 1,
  "event": "key",
  "token": { "raw": "vieejt", "output": "việt", "method": "telex", "valid": true },
  "key": { "ch": "j", "mods": {"shift": false}, "seq": 42 },
  "limits": { "max_output_chars": 64 }
}
```

Response:

```json
{ "abi": 1, "action": "replace", "text": "việt", "consumed": true }
```

Allowed actions: `pass`, `replace` (token text), `effect` (a single effect from a restricted subset),
`reject` (plugin declines; host continues). Anything else is an error, and the plugin is disabled for
the session.

---

## 4. Sandbox and resource limits

| Resource | Limit | Enforcement |
|---|---|---|
| Linear memory | 16 MiB | wasmi memory limits |
| Fuel per call | equivalent to ≤ 1 ms on reference hardware | fuel metering |
| Wall-clock guard | 2 ms, then abort call | host watchdog (defensive; fuel is primary) |
| Output size | ≤ 64 chars, ≤ 4 KiB JSON | host validation |
| Module size | ≤ 2 MiB | load-time check |
| Startup | ≤ 10 ms | load-time measurement, disable if exceeded |
| Calls per key | 1 | host |

On any violation: the plugin call is aborted, the key passes through unchanged, the plugin is marked
failed, and after 3 failures it is disabled until the app restarts.

---

## 5. Manifest and installation

```toml
# drakey-plugin.toml
abi = 1
id = "com.example.teencode"
name = "Teencode helper"
version = "0.1.0"
author = "..."
license = "MIT"
entry = "plugin.wasm"
sha256 = "…"
permissions = ["token:read", "config:read"]
min_drakey = "1.2.0"
```

Installation rules:

1. Plugins are installed **by the user**, from a file they chose; no store, no auto-download.
2. The settings app shows the requested permissions in plain language before enabling.
3. Signature: optional in v1; if present, verified and displayed. (Code-signing plugins is a Phase 5+
   decision.)
4. Disabling or deleting a plugin removes its config and any cached data.
5. Plugins cannot request new permissions at runtime.

---

## 6. Versioning and compatibility

- `drakey_abi_version` is an integer; the host supports exactly one version per release.
- Additive JSON fields are allowed within a version; unknown fields are ignored.
- A plugin built for a newer ABI is refused with a clear message.
- Deprecation policy: one release of overlap before removing an import or action.
- The host never loads a plugin during typing; loading happens at focus/activation, off the key path.

---

## 7. Threat model additions

| Threat | Mitigation |
|---|---|
| Malicious plugin exfiltrates keystrokes | No network/filesystem imports; token is the only input; host logs the plugin's `log` calls |
| Plugin stalls the UI | Fuel + watchdog; abort and disable |
| Plugin produces destructive deletes | Effects are restricted; `ReplaceBefore` limited to the token's own length |
| Plugin impersonates another | Manifest `id` unique; UI shows author + hash; no auto-update |
| Supply chain | Manual install, hash displayed, optional signature, no registry |

---

## 8. Explicit non-goals for plugin v1

- Native code plugins.
- Plugins that render UI inside the candidate window.
- Plugins that change encodings (charset stays in core).
- Plugins that touch the clipboard or the filesystem.
- Plugins that run on the key path before the core has produced a token.

---

## 9. Why this is deferred until after 1.0

Plugins add a sandbox, an ABI, a permission UI, a threat model and a distribution policy. None of that
is needed to prove the product thesis (correct, native, private Vietnamese typing). The **data-driven
method files** in [08](08-spec-methods.md) already cover the most requested extension (custom typing
rules) with zero code execution. Plugins exist for the long tail, not for the MVP.
