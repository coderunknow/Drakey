# 03 — Platform matrix: how each OS accepts Vietnamese text

**Status:** Draft · **Date:** 2026-12-13
**Purpose:** decide integration points and record the compatibility traps *before* writing code.

Legend: **[F]** fact + source in [references.md](references.md) · **[F-2]** secondary source ·
**[A]** our conclusion.

---

## 1. Summary table

| | Windows 10/11 | Linux (X11 + Wayland) | macOS 13+ |
|---|---|---|---|
| Sanctioned IME API | **TSF** (COM in-proc text service) **[F]** | **IBus** or **Fcitx 5** framework (no OS-level IME API) **[F]** | **InputMethodKit** (`IMKServer`) **[F]** |
| Legacy alternative | IMM32 — *blocked for new IMEs* **[F]** | XIM (legacy X11), GTK/Qt IM modules **[F]** | Carbon TIS (deprecated), Text Services Manager **[F]**
| Process model | DLL loaded **into every host app**, per architecture **[F]** | Engine inside the framework daemon (Fcitx 5) or a separate D-Bus service (IBus) **[F]** | Separate IME app process, one per user **[F]** |
| 32/64-bit | Parallel 32-bit and 64-bit DLLs, same CLSID, same filename **[F]** | 64-bit only on modern distros (32-bit apps via multilib rare) | Universal binary (arm64 + x86_64) |
| Permission needed | none (installation needs admin) | none (install into `/usr`) | none (no Accessibility, no Input Monitoring) **[F-2]** |
| Password fields | `InputScope IS_PASSWORD`, `GUID_COMPARTMENT_KEYBOARD_DISABLED` **[F]** | content-type purpose flags; engine must not compose | `NSSecureTextField` forces ASCII-capable source **[F-2]** |
| Crash blast radius | **Host application crashes with us** **[A]** | fcitx5 daemon (all apps lose input until restart) | Drakey process only |
| Update mechanism | installer / signed updater | package manager | signed+notarised pkg/zip |
| Test automation | VM + UI automation, no real IME assertions in CI | Xvfb/Weston headless possible, still partial | macOS runner cannot assert IME UI reliably |

---

## 2. Windows

### 2.1 What the platform requires

- Microsoft: *"Use the Text Services Framework (TSF) to implement IMEs. Previously, you had the option
  of using the Input Method Manager (IMM32) … Now the system blocks IMEs that are implemented by using
  Input Method Manager (IMM32)."* **[F]**
- TSF is a COM framework: the **text service** is an in-proc COM server that registers with TSF; the
  **TSF manager** mediates all communication between app and service; a text service never talks to
  the app directly. **[F]**
- Minimum supported client for the core interfaces is Windows 2000; TSF is present on every supported
  Windows today. **[F]**

### 2.2 Bitness (non-negotiable)

- A 32-bit DLL cannot be loaded by a 64-bit process and vice versa; WOW64 does **not** mitigate this. **[F]**
- Recommended and supported configuration: build **parallel 32-bit and 64-bit DLLs**, same CLSID, same
  file name, registered independently; 32-bit registration is redirected to
  `HKCR\Wow6432Node\CLSID`. Installing only 32-bit on 64-bit Windows is "neither recommended nor
  supported"; a 64-bit app loading a 32-bit service fails silently. **[F]**
- The 64-bit and 32-bit services can run simultaneously, so **shared state must be coordinated**
  (our dictionary mmap + journal design, [10](10-spec-dictionary.md)). **[F]**
- On 64-bit Windows two `ctfmon.exe` processes exist (one per bitness); only the 64-bit language bar
  UI is shown, and it is substituted automatically for 32-bit services. **[F]**
- ARM64 Windows (Snapdragon) is a real target: UniKey ships a native ARM64 build (2025) and GitHub
  offers `windows-11-arm` runners. **[F]** → we build `x86_64-pc-windows-msvc`,
  `i686-pc-windows-msvc`, `aarch64-pc-windows-msvc`.

### 2.3 Registration (what the installer must do)

Facts: the supported way to register a profile is `ITfInputProcessorProfiles::Register` +
`AddLanguageProfile`, categories via `ITfCategoryMgr::RegisterCategory`, and for immediate
availability `InstallLayoutOrTip`; writing `HKLM\SOFTWARE\Microsoft\CTF\TIP` by hand is unsupported
system-internal state and is a common cause of "listed but not loadable". **[F]** (Microsoft documents
`ITfInputProcessorProfileMgr::RegisterProfile`; community samples confirm the same flow.) **[F-2]**

Minimum artefacts:

| Artefact | Purpose |
|---|---|
| `InprocServer32` (per bitness) | COM class registration, `ThreadingModel=Apartment` |
| `HKLM\SOFTWARE\Microsoft\CTF\TIP\{CLSID}` | TIP registration (via API, not hand-written) |
| Language profile | `vi-VN` (LANGID `0x042A`), stable profile GUID, display name/icon |
| Category `GUID_TFCAT_TIP_KEYBOARD` | "This is a keyboard TIP" |
| `GUID_TFCAT_TIPCAP_IMMERSIVESUPPORT` | UWP/immersive apps (taskbar search, Settings) **[F]** |
| `InstallLayoutOrTip` | User can type immediately after install **[F]** |

### 2.4 Compatibility behaviours we must implement (learned from shipping IMEs)

| Behaviour | Why | Source |
|---|---|---|
| Honour `GUID_COMPARTMENT_KEYBOARD_DISABLED` (per context) and `GUID_COMPARTMENT_KEYBOARD_OPENCLOSE` (per thread): pass keys through untouched | Games (Unreal) and password fields set these; ignoring them "eats WASD" | **[F]**
| Do **not** treat `GUID_COMPARTMENT_EMPTYCONTEXT` alone as "disabled" | Broke typing in WoW for at least one IME; Microsoft's own IMEs work there | **[F]**
| Detect `InputScope = IS_PASSWORD` and disable composition + learning | Otherwise passwords get composed and learned | **[F]**
| Never thrash `KEYBOARD_OPENCLOSE` on transient focus changes | Electron/Chromium pass through a disabled document for ~60 ms; rewriting compartments causes stuck states | **[F]**
| Survive hosts whose document manager is null (`pdim=0`) | Cursor/Electron can leave focus in a null document; TSF delivers no keys until the host re-focuses — not our bug, but must not hang | **[F]**
| Work in IMM32-only apps via **CUAS** (Cicero Unaware Application Support) | CUAS emulates IMM32↔TSF and is on by default since Vista; composition can end at every key in old apps | **[F]**
| Don't create windows that ignore light-dismiss / owned-window rules | Candidate windows must be owned by the app window; otherwise they linger over other apps | **[F]** |
| Implement UILess mode if we want Windows Search integration | Microsoft lists UILess APIs as a criterion | **[F]** |
| Apps already running at install time may need a restart | Their TSF thread manager loads our DLL lazily | **[F-2]**

### 2.5 What TSF gives us for free (and what it does not)

Gives: per-context focus events, composition ranges with OS-rendered underline, reading surrounding
text (when the app's text store supports it), candidate UI integration, language-bar/profile switching,
works in elevated apps and app containers (with restrictions). **[F]**

Does not give: any guarantee that the app exposes surrounding text; any protection against our own
crashes; any way to see text when the document manager is absent.

### 2.6 App-container and store restrictions

- The IME DLL inherits the host app's AppContainer restrictions; read-only dictionary files must live
  under `Program Files` or `Windows` to be readable, and **internet access may be unavailable**. **[F]**
- Consequence: the engine must be able to run with `%LOCALAPPDATA%` unwritable and with no network. **[A]**

### 2.7 Windows risk list

| Risk | Mitigation |
|---|---|
| Crash in our DLL kills Word/Excel/Chrome | `catch_unwind` at every FFI entry, fail-open, no panics in `DllMain`, watchdog flag to disable engine after repeated faults |
| Loader-lock deadlock | `DllMain` does nothing but `DisableThreadLibraryCalls`; all init on first `Activate` |
| 32-bit apps silently get no IME | Ship + register both architectures in one installer; test with a real 32-bit app |
| Antivirus/SmartScreen flags unsigned DLL injected into every process | Code signing, reputation, transparent source, no hooking |
| Multiple copies (x86 + x64) racing on learning file | Append-only journal with advisory lock ([10](10-spec-dictionary.md)) |
| Games swallow keys | Honour compartments; per-app disable list |

---

## 3. Linux

### 3.1 The real integration model: frameworks, not protocols

- Applications receive text through: Wayland `text-input` protocol, X11 XIM, or toolkit IM modules
  (GTK/Qt). **[F]**
- IMEs do not talk to applications directly; they plug into a framework (**IBus** or **Fcitx 5**) which
  owns the desktop integration. **[F]**
- **GNOME does not implement Wayland's `input-method` protocol**, which Fcitx 5's Wayland frontend
  needs for popups and communication; a Kimpanel extension is the usual workaround. **IBus works on
  GNOME Wayland out of the box** because GNOME Shell integrates IBus directly. **[F]**
- Plasma Wayland requires the input method process to be started by KWin (System Settings → Virtual
  Keyboard → Fcitx 5). **[F]**
- GTK 4 relies on the Wayland `text-input` protocol; `GTK_IM_MODULE=fcitx` has **no effect** on GTK4
  Wayland apps (GTK ≥ 4.19.2 made this explicit; `GTK_IM_MODULE=simple` is the escape hatch for
  compositors without the protocol). **[F]**
- Chromium/Electron default to `text-input-v1` and often need `--enable-wayland-ime` or
  `--gtk-version=4`. **[F]**
- Wayland `zwp_input_method_v2` limits strings to 4000 bytes per message and uses byte indices. **[F]**

**[A] Conclusion:** integrate with **IBus** (covers GNOME, the default desktop) and **Fcitx 5** (covers
KDE and power users). Do not implement a raw Wayland input-method client in v1: only some compositors
support it and popup positioning is compositor-specific.

### 3.2 IBus

- Engine API (`IBusEngine`) exposes exactly what we need: `process_key_event`, `focus_in/out`, `reset`,
  `set_cursor_location`, `set_capabilities`, `set_surrounding_text`, `set_content_type`,
  `update_preedit_text`, `commit_text`, `update_lookup_table`, `delete_surrounding_text`,
  `forward_key_event`, properties (language bar). **[F]**
- Engines are separate processes that speak D-Bus; ibus-bamboo is written in Go and does exactly
  this, which proves the model is language-agnostic. **[F]**
- Component registration is an XML file under the IBus component directory; the engine is launched on
  demand by `ibus-daemon`. **[F-2]**
- GNOME is IBus-native; Ubuntu ships IBus by default. **[F]**

**Consequences for us [A]:** implement the IBus engine as a Rust binary over `zbus`; no C dependency,
no LGPL linking (D-Bus only). `delete_surrounding_text` availability depends on the client exposing
surrounding text, so inline editing must degrade to preedit.

### 3.3 Fcitx 5

- Addons are C++ shared libraries loaded into the fcitx5 process; an input method implements
  `fcitx::InputMethodEngineV2` (or later) and exports an `AddonFactory`. **[F]**
- Install paths: `<prefix>/lib/fcitx5/<name>.so`, `<prefix>/share/fcitx5/addon/<name>.conf`,
  `<prefix>/share/fcitx5/inputmethod/<name>.conf`; addon `.conf` carries `Name`, `Type=SharedLibrary`,
  `Library`, `Category=InputMethod`, `Version`, `OnDemand`, `Configurable`. **[F]**
- Per-input-context state is an `InputContextProperty`; configuration uses `Configuration`/`RawConfig`
  and `$XDG_CONFIG_HOME`. **[F]**
- The C++ ABI is not stable across versions, so the addon must be rebuilt per fcitx5 release and
  declare a minimum version. **[A]** (headers carry `@since` markers and deprecations, e.g.
  `updateSurroundingText` is deprecated.)
- Existing Rust precedent: fcitx5-cskk (C++ facade over libcskk), fcitx5-vnkey (Rust core + thin C++
  facade). **[F]**

**Consequences for us [A]:** a **thin C++ facade** (≈300–600 lines, no logic) implementing
`InputMethodEngineV2` + an `InputContextProperty`, calling the Rust core through the C ABI in
[05 §7](05-architecture.md). The facade is the only C++ in the repo and is documented as a boundary.

### 3.4 X11 vs Wayland behaviour matrix

| Client | X11 session | Wayland session |
|---|---|---|
| GTK 3 | IM module (`GTK_IM_MODULE`) or XIM | `text-input-v3` (framework frontend) |
| GTK 4 | IM module | `text-input-v3` only; `GTK_IM_MODULE` ignored |
| Qt 5/6 | IM module | `text-input-v2/v3` or `QT_IM_MODULE` |
| Chromium/Electron | XIM/IM module | needs `--enable-wayland-ime` or `--gtk-version=4` |
| Terminals (kitty, alacritty…) | XIM | many do not implement text-input; often broken |
| Legacy X11 apps | XIM | XWayland + XIM |

### 3.5 Linux risk list

| Risk | Mitigation |
|---|---|
| GNOME Wayland: no `input-method-v2` → Fcitx popups misplaced/absent | IBus first-class; document Kimpanel; test on GNOME + KDE |
| Fcitx 5 C++ ABI breakage every release | Pin minimum versions, build matrix against 5.1.x and newest; runtime version check; fail gracefully |
| Terminal apps lose composition | Document; per-app disable; preedit fallback |
| Distro packaging drift (paths, `/usr/lib64`) | CMake install rules from `Fcitx5Core` variables; CI on Ubuntu 22.04/24.04/26.04 + Fedora + Arch |
| Flatpak/Snap confinement blocks IME↔compositor communication | Ship native packages only; explicitly unsupported |
| Proprietary apps with their own input stacks (some Electron apps) | Compatibility matrix + per-app rules |

---

## 4. macOS

### 4.1 Integration facts

- InputMethodKit (IMK) since OS X 10.5; **fully integrated with the Text Services Manager**; supports
  32-bit apps talking to 64-bit IMEs. **[F]**
- An IME is a background app that creates one `IMKServer` in `main`, and one `IMKInputController` per
  input session/client. `IMKCandidates` provides a candidate window. **[F]**
- `Info.plist` keys: `InputMethodConnectionName`, `InputMethodServerControllerClass`,
  `tsInputMethodCharacterRepertoireKey`, `LSBackgroundOnly=1`, `ComponentInputModeDict`
  (`tsInputModeListKey`, `tsVisibleInputModeOrderedArrayKey`), icons. **[F]**
- The bundle identifier must contain `.inputmethod.` or macOS will not discover the input source. **[F-2]**
- Install location: `/Library/Input Methods` (all users) or `~/Library/Input Methods` (one user);
  log out/in may be required for the input source to appear. **[F-2]**
- No Accessibility/Input Monitoring permission is needed — the OS routes keys to the IME. **[F-2]**

### 4.2 Packaging and distribution

- Notarisation requires: Developer ID certificate, hardened runtime, secure timestamp, no
  `get-task-allow`, macOS 10.9+ SDK, properly formatted entitlements. **[F]**
- Notarisation applies to apps, non-app bundles, disk images and flat installer packages. **[F]**
- Plug-ins inside a hardened-runtime host inherit the host's entitlements; a JIT/interpreter plugin
  requires `allow-jit`/`allow-unsigned-executable-memory` on the host. **[F]** → this is one more reason
  to choose a **WASM interpreter (wasmi)**, not a JIT, for plugins (ADR-0010).
- A non-relocatable component plist is required for an IME `.pkg`, otherwise Installer may "relocate"
  the app and the input source registers a wrong path. **[F-2]**

### 4.3 Secure input and password fields

- `NSSecureTextField` restricts input sources to Roman/ASCII-capable ones to avoid showing password
  text as marked text. **[F-2]**
- While any process holds **Secure Event Input**, event taps receive no key events; IMEs are the
  sanctioned text path, but composition must not be shown. **[F]**
- Apple's TN2150 defines the rules for enabling secure event input fairly. **[F]**

**Our obligations [A]:** never log text; detect secure input (`IsSecureEventInputEnabled`) and stop
composition; never request Accessibility; never install an event tap.

### 4.4 macOS risk list

| Risk | Mitigation |
|---|---|
| Gatekeeper/SmartScreen-equivalent blocks unsigned builds on macOS 15+ | Sign + notarise + staple; document first-run |
| Input source does not appear until logout | Installer guidance; `TISRegisterInputSource` where appropriate |
| Candidate window placement on multi-monitor / Spaces | Use client-provided caret rect; test matrix |
| Secure-field behaviour differs per app (WebKit vs native) | Behaviour tests; default to no composition in secure fields |
| App Sandbox breaks IMK connection | Do **not** enable App Sandbox for the IME bundle (documented decision) |
| Universal binary size | Thin Rust staticlib per arch, `lipo` at package time |

---

## 5. Capability matrix the engine must accept

Adapters report capabilities; the session adapts (never assumes):

| Capability | Windows TSF | IBus | Fcitx 5 | macOS IMK |
|---|---|---|---|---|
| Insert text at caret | yes | yes | yes | yes |
| Delete N code points before caret | yes (range) | if surrounding text | if surrounding text | yes (replacementRange) |
| Read surrounding text | often | if client supports | if frontend supports | yes (attributed substring) |
| Inline (no preedit) editing | yes | conditional | conditional | yes |
| Preedit with underline | yes (composition) | yes | yes | yes (marked text) |
| Candidate list UI | yes (+ UILess) | lookup table | InputPanel | IMKCandidates/custom panel |
| Per-app context id | HINSTANCE/process | app name via focus | program name | bundle id |
| Secure/password signal | InputScope + compartments | content type | content type | secure input + Roman-only |
| Byte (legacy) output | technically no (UTF-16 text) | no (D-Bus `s`) | no (UTF-8) | no (NSString) |

**Conclusion [A]:** legacy 1-byte encodings cannot be delivered through any sanctioned modern text
path. They belong in a **converter** (ADR-0009), not in live typing, except possibly a Windows-only
injection mode that we deliberately do not ship in v1.
