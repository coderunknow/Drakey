# Human test plan: current Drakey preview

**Status:** Ready for manual evaluation of the engine and settings preview only. This is not native IME, platform compatibility, or release evidence.

## Safety boundary

Drakey has no Windows TSF, macOS InputMethodKit, IBus, or Fcitx adapter. It cannot type into host applications. Use the CLI and settings preview only; do not rely on it for critical text entry. Do not record private text, screenshots of private text, or complete configuration contents. A passing step below does not satisfy the native app matrix or the 30-minute MVP human-typing criterion.

## Before starting

From the repository root, note the commit SHA and OS/architecture:

```sh
git rev-parse HEAD
cargo run -p drakey-cli -- --version
cargo run -p drakey-cli -- diagnose --json --config data/config/drakey.toml
```

Check the report before sharing it. It includes the configuration basename and diagnostic counts, but intentionally omits full paths, warning text and typed text.

## Engine smoke cases

Run one command per row and compare the exact output:

| Method | Command | Expected |
|---|---|---|
| Telex | `cargo run -p drakey-cli -- type --method telex vieejt nam` | `việt nam` |
| Simple Telex | `cargo run -p drakey-cli -- type --method simple-telex vieejt nam` | `việt nam` |
| VNI | `cargo run -p drakey-cli -- type --method vni d9u7o7ng2` | `đường` |
| VIQR | `cargo run -p drakey-cli -- type --method viqr "tie^'ng"` | `tiếng` |
| Old tone placement | `cargo run -p drakey-cli -- type --tone-style old hoaf` | `hòa` |
| New tone placement | `cargo run -p drakey-cli -- type --tone-style new hoaf` | `hoà` |

To exercise editing effects, replay the non-private fixture that covers a character, a tone key, Backspace and Escape:

```sh
cargo run -p drakey-cli -- replay crates/drakey-cli/tests/editing-keys.jsonl
```

Expected: `ok: 4 keys replayed`. This is an engine replay; it does not verify a real keyboard or host app.

## Settings-window preview

The settings app is a separate workspace and may require OS GUI development libraries:

```sh
cd apps/settings
cargo test --all-targets
cargo run --release
```

In the window:

1. Edit the **Settings file** field to a path under a disposable temporary directory (for example, `/tmp/drakey-preview/drakey.toml` on Linux/macOS or `%TEMP%\drakey-preview\drakey.toml` on Windows), create the parent directory first, then press **Reload**. Confirm the missing file is reported and is not created until Save.
2. Try `vieejt nam` and confirm the preview reads `việt nam`.
3. Change method, tone placement and Unicode output form; confirm the preview changes and Save preserves unrelated configuration lines.
4. Paste more than 64 KiB of harmless ASCII. Confirm preview pauses with a notice, retains the input, and resumes after reducing it below the limit.
5. Change the file externally after loading. Confirm Save refuses and asks for Reload rather than silently overwriting the edit.
6. Remove the temporary file when finished.

Do not interpret this as an accessibility audit or a native input-source test.

## Record a result

Record only: commit SHA, OS/architecture, Rust version, step number, pass/fail, and a short non-sensitive observation. A failure should include the command and exit status, but no private text or full configuration. Use `diagnose --json` if environment details help. Keep native-platform items marked **blocked** until an adapter and real-device test exist.
