# References

All URLs accessed **2026-12-13** unless noted. Facts in the planning docs cite these by name.
Secondary sources (vendor blogs, community wikis, project READMEs) are marked **[F-2]** in the text.

---

## Microsoft / Windows

1. **Text Services Framework (overview)** — Microsoft Learn.
   https://learn.microsoft.com/en-us/windows/win32/tsf/text-services-framework
2. **About Text Services Framework** — Microsoft Learn.
   https://learn.microsoft.com/en-us/windows/win32/tsf/about-text-services-framework
3. **Architecture (TSF)** — text service is an in-proc COM server; manager mediates; app never talks
   to the service directly.
   https://learn.microsoft.com/en-us/windows/win32/tsf/architecture
4. **ITfTextInputProcessor** — activation/deactivation by the TSF manager.
   https://learn.microsoft.com/en-us/windows/win32/api/msctf/nn-msctf-itftextinputprocessor
5. **ITfTextInputProcessorEx** — `ActivateEx` semantics.
   https://learn.microsoft.com/en-us/windows/win32/api/msctf/nn-msctf-itftextinputprocessorex
6. **64-Bit Considerations** — parallel 32/64-bit DLLs, same CLSID, WOW64 redirection, silent load
   failure, two ctfmon processes, language bar.
   https://learn.microsoft.com/en-gb/windows/win32/tsf/64-bit-platform-considerations
7. **Input Method Editor (IME) requirements** — "use TSF", IMM32 blocked, AppContainer restrictions,
   UILess/search integration, categories, `InstallLayoutOrTip`.
   https://learn.microsoft.com/en-us/windows/apps/develop/input/input-method-editor-requirements
8. **Predefined Compartments** — `GUID_COMPARTMENT_KEYBOARD_DISABLED`, `KEYBOARD_OPENCLOSE`,
   `EMPTYCONTEXT`.
   https://github.com/MicrosoftDocs/win32/blob/docs/desktop-src/TSF/predefined-compartments.md
9. **InprocServer32** — COM threading model / registration.
   https://learn.microsoft.com/en-us/windows/win32/com/inprocserver32
10. **Text Services Framework reference index** — interface list (`ITfKeyEventSink`,
    `ITfCompositionSink`, `ITfInputProcessorProfiles`, …).
    https://learn.microsoft.com/en-us/windows/win32/api/_tsf/

## Apple / macOS

11. **InputMethodKit** — framework overview, `IMKServer`, `IMKInputController`, `IMKCandidates`,
    integration with Text Services Manager.
    https://developer.apple.com/documentation/inputmethodkit
12. **Notarizing macOS software before distribution** — Developer ID, hardened runtime, secure
    timestamp, entitlements, notarisation of apps/bundles/pkgs.
    https://developer.apple.com/documentation/security/notarizing-macos-software-before-distribution
13. **IMKServer.h (SDK header)** — `IMKServer`, `IMKModeDictionary`, `IMKControllerClass`,
    `initWithName:bundleIdentifier:`.
    https://jenkins.heirloomcomputing.com/downloads/MacOSX10.8.sdk/System/Library/Frameworks/InputMethodKit.framework/Headers/IMKServer.h
14. **TN2150: Using Secure Event Input Fairly** — `EnableSecureEventInput`, `IsSecureEventInputEnabled`.
    https://leopard-adc.pepas.com/technotes/tn2007/tn2150.html
15. **NSSecureTextField restricts input sources** [F-2] — Stack Overflow answer quoting Apple's
    "About Input Methods".
    https://stackoverflow.com/questions/19679105/why-does-nssecuretextfield-not-support-strings-in-some-languages
16. **Write your own IME on macOS** [F-2] — bundle keys (`InputMethodConnectionName`,
    `InputMethodServerControllerClass`, `tsInputMethodCharacterRepertoireKey`), `/Library/Input Methods`,
    sandbox/NSConnection caveat.
    https://blog.inoki.cc/2021/06/19/Write-your-own-IME-on-macOS-1/
17. **goftam** [F-2] — install locations, input-mode registration, candidate window behaviour.
    https://github.com/brettferdosi/goftam
18. **cqlb (macOS IME)** [F-2] — `.inputmethod.` bundle-id requirement, non-relocatable pkg component,
    notarisation/stapling commands, Info.plist keys.
    https://github.com/cch123/cqlb

## Linux / IBus / Fcitx / Wayland

19. **Fcitx 5 `InputMethodEngine` header** — `InputMethodEngineV2/V3/V4`, `keyEvent`, `activate`,
    `reset`, `subMode`; LGPL-2.1-or-later.
    https://raw.githubusercontent.com/fcitx/fcitx5/master/src/lib/fcitx/inputmethodengine.h
20. **Fcitx 5 "Develop an simple input method"** [F-2] — addon layout (`lib/fcitx5`,
    `share/fcitx5/addon`, `share/fcitx5/inputmethod`), `.conf` keys, `FCITX_ADDON_FACTORY`, C++17,
    config API.
    https://fcitx-im.org/wiki/Develop_an_simple_input_method
21. **Fcitx 5 on Wayland** [F-2] — GNOME lacks the input-method protocol, Kimpanel workaround, KWin
    requirement, GTK4/qt text-input notes.
    https://fcitx-im.org/wiki/Using_Fcitx_5_on_Wayland
22. **IBus `IBusEngine` header** — `process_key_event`, `focus_in/out`, `reset`, `set_surrounding_text`,
    `set_content_type`, `commit_text`, `update_preedit_text`, `update_lookup_table`,
    `delete_surrounding_text`, `forward_key_event`; LGPL-2.1-or-later.
    https://raw.githubusercontent.com/ibus/ibus/main/src/ibusengine.h
23. **ArchWiki: Fcitx5** [F-2] — Wayland/text-input matrix, GNOME input-method limitation, IM module
    env vars, Chromium/Qt caveats.
    https://wiki.archlinux.org/title/Fcitx5
24. **ArchWiki: IBus** [F-2] — GNOME integration, Wayland env vars, `--type wayland`, panel options.
    https://wiki.archlinux.org/title/IBus
25. **Wayland `input-method-unstable-v2`** — protocol, UTF-8, 4000-byte message limit,
    `commit_string`, `set_preedit_string`, `delete_surrounding_text`, popup surface.
    https://wayland.app/protocols/input-method-unstable-v2
26. **GTK4 ignores `GTK_IM_MODULE` on Wayland / relies on text-input** [F-2] — Debian bug thread
    quoting GTK 4.19.2 release note.
    https://www.mail-archive.com/debian-bugs-dist@lists.debian.org/msg2071796.html
27. **GTK4 input methods on Wayland** [F-2] — compose/dead keys need the text protocol; `simple`
    fallback.
    https://whynothugo.nl/journal/2026/06/22/input-methods-in-gtk4-apps-on-wayland/

## IME behaviour, prior art, compatibility evidence

28. **UniKey official site** — versions, encodings, methods, GPL, per-app on/off, ARM64 build.
    https://www.unikey.org/en/
29. **UniKey 4.6 RC2 release notes** — Simple Telex semantics (leading `W` not converted; only after
    U/O/A).
    https://www.unikey.org/en/version_4_6_2.html
30. **UniKey (Wikipedia)** [F-2] — history, GPL-3.0, C++, macOS/iOS engine lineage.
    https://en.wikipedia.org/wiki/UniKey_(software)
31. **`bamboo-core` (Rust, MIT) 0.7.0** — zero-alloc engine, delta edits, custom methods, legacy
    charset conversion, `ươ/uơ` nuances, C API/WASM.
    https://github.com/bamboo-vi/bamboo-core
32. **`BambooEngine/bamboo-core` (Go, MIT)** — original engine.
    https://github.com/BambooEngine/bamboo-core
33. **`ibus-bamboo` (Go, GPL-3.0)** — Linux IBus engine, activity, stars.
    https://github.com/BambooEngine/ibus-bamboo
34. **`OpenKey` (C++, GPL-3.0)** — macOS/Windows/Linux IME.
    https://github.com/tuyenvm/OpenKey
35. **`fcitx5-lotus` (GPL-3.0)** — Fcitx 5 addon, C++ port of bamboo-core, privileged uinput server,
    composition modes.
    https://github.com/LotusInputMethod/fcitx5-lotus
36. **`fcitx5-vnkey` (Unlicense)** — Rust core + thin C++ fcitx5 facade; evidence the pattern works.
    https://github.com/lulkien/fcitx5-vnkey
37. **Liyarana TSF IME (Rust)** [F-2] — `ITfTextInputProcessor(Ex)`, `ITfKeyEventSink`,
    `ITfEditSession`, composition, COM activation, registration tool.
    https://github.com/harishoke/Liyarana/pull/3
38. **koyubi (Rust TSF SKK IME)** [F-2] — Rust TSF architecture and registration flow.
    https://github.com/barewalker/koyubi
39. **MinimalTSFIME (C++)** [F-2] — registration pitfalls, 32/64 registration, category flags,
    candidate positioning.
    https://github.com/shiwusanga/MinimalTSFIME
40. **DIME issue #155** [F-2] — `EMPTYCONTEXT` misuse breaks WoW; compartment ordering.
    https://github.com/jrywu/DIME/issues/155
41. **SebType issue #665** [F-2] — games set `KEYBOARD_DISABLED`; must honour it or eat WASD.
    https://github.com/S-Sebb/SebType/issues/665
42. **ZZhuyin issue #2** [F-2] — Electron/Cursor null document manager (`pdim=0`); compartment
    thrashing on focus changes.
    https://github.com/BuglifeStudio/ZZhuyin/issues/2
43. **Mozc discussion #1137** [F-2] — IMM32 vs TSF, CUAS translation, `KEYBOARD_OPENCLOSE`.
    https://github.com/google/mozc/discussions/1137
44. **glfw issue #2097** [F-2] — CUAS behaviour for IMM32 apps; TSF vs IMM32 trade-offs.
    https://github.com/glfw/glfw/issues/2097
45. **InputKey (Rust-first Vietnamese IME)** [F-2] — TSF primary path, boundary policies, correction
    cases; licence/status unverified.
    https://github.com/vuminhquang/InputKey
46. **Vikey DECISIONS.md** [F-2] — Telex `[`→ơ, `]`→ư, Simple Telex variants, teencode rules, measured
    accuracy methodology.
    https://github.com/tonyminibot/Vikey/blob/main/DECISIONS.md

## Vietnamese orthography and language

47. **Quy tắc đặt dấu thanh của chữ Quốc ngữ (Wikipedia tiếng Việt)** [F-2] — old vs new tone placement;
    differences limited to `oa`, `oe`, `uy` without coda; `gi`/`qu` treatment.
    https://vi.wikipedia.org/wiki/Quy_tắc_đặt_dấu_thanh_của_chữ_Quốc_ngữ
48. **Các quy tắc chính tả quốc ngữ (Đông Tác)** [F-2] — tone placement rules and the `qu`/`gi`
    simplification.
    https://dongtac.hncity.org/spip.php?article2796=

## Rust ecosystem (crates.io / lib.rs, observed 2026-12-13)

49. `windows` 0.62.2 — MIT/Apache-2.0. https://lib.rs/crates/windows
50. `zbus` 6.6.0 — MIT. https://lib.rs/crates/zbus
51. `objc2` 0.6.5 — MIT (MSRV currently 1.71). https://lib.rs/crates/objc2
52. `wasmi` 2.0.5 — MIT/Apache-2.0, audited twice. https://lib.rs/crates/wasmi
53. `unicode-normalization` 0.1.26 — (MIT OR Apache-2.0) AND Unicode-3.0.
    https://lib.rs/crates/unicode-normalization
54. `serde` 1.0.230 — MIT/Apache-2.0. https://lib.rs/crates/serde
55. `toml` 1.2.3 — MIT/Apache-2.0. https://lib.rs/crates/toml
56. `egui` 0.38.0 — MIT/Apache-2.0, no `unsafe`. https://lib.rs/crates/egui
57. `vi` 0.8.0 — MIT (Vietnamese IME library, for reference). https://github.com/ZeroX-DG/vi-rs
58. `bamboo-core` 0.7.0 (crates.io) — MIT, 3.4k downloads.
    https://crates.io/api/v1/crates/bamboo-core

## CI / infrastructure

59. **GitHub-hosted runners reference** — public-repo runners free/unlimited; `windows-latest`,
    `windows-11-arm`, `macos-latest` (arm64), `macos-15-intel`, `ubuntu-22.04/24.04/26.04`.
    https://docs.github.com/en/actions/reference/runners/github-hosted-runners

## Human-factors / latency

60. **Effects of Text Input Latency on Performance and Task Load** (ACM, 2024) — baseline end-to-end
    latency ~20 ms; added latency increases perceived effort/frustration.
    https://dl.acm.org/doi/fullHtml/10.1145/3626705.3627784
61. **Boyle & Lanzetta (1984), The Perception of Display Delays during Single and Multiple
    Keystroking** — thresholds ~165 ms (single) / ~100 ms (multiple).
    https://journals.sagepub.com/doi/10.1177/154193128402800315

---

## How to cite inside this repo

Cite by name and link to the entry, e.g.
`TSF text services are in-proc COM servers ([F], Microsoft "Architecture (TSF)").`

When adding a source, append it here with the date accessed and mark whether it is primary or secondary.
Do not cite a source you have not opened.
