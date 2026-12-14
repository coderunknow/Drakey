# Evidence — the configuration file (T-201, T-202)

**Date:** 2026-12-14 · **Branch:** `arena/c685f0bc-drakey` · **Build:** CI (`ubuntu-latest`,
`windows-latest`, `macos-latest`), `cargo test --workspace --all-targets`

## What this covers

That the settings of the engine and the rules that depend on the application in focus live in one
file, that the file is read strictly, and that the rules are data ([14 T-201/T-202](../14-roadmap.md)).

| Claim | Where it is checked |
|---|---|
| A file with every setting is read | unit test in `crates/drakey-config/src/lib.rs` |
| The settings become engine options | unit test + integration test in `crates/drakey-config/tests/config.rs` |
| A file without a schema is refused | unit test + integration test |
| A file of an unknown schema version is refused | unit test + integration test |
| A file with an unknown field is refused | unit test |
| An unknown method, tone style, policy or Unicode form is refused | unit tests |
| A per-application rule overrides the method | integration test |
| A per-application rule can switch the engine off | integration test |
| The preedit list is built from the rules | integration test |
| An application is matched case-insensitively | unit test + integration test |
| A profile changes the settings of the file | unit test + integration test |
| A profile can carry its own application rules | unit test |
| An unknown profile is refused | unit test + integration test |
| The shipped file is valid | integration test (`data/config/drakey.toml`) |
| The CLI reads and shows the file | `drakey config check`, `drakey config show`, checked in CI |

## The file

```toml
schema = 1

method = "telex"          # telex, simple-telex, vni, viqr
tone_style = "old"        # old, new
inline_edit = "auto"      # always, auto, never
unicode = "nfc"           # nfc, nfd
max_token_chars = 32      # 1..=256

[[app]]
name = "Some Editor"
preedit = true            # compose in a preedit window
reason = "rewrites the text after a commit"

[[app]]
name = "Some Terminal"
enabled = false          # the Vietnamese engine stays out
method = "vni"            # a method for that application

[[profile]]
name = "vni"              # a named set of settings
method = "vni"

[[profile.app]]
name = "Some Terminal"
enabled = false           # the rules of the profile win over the ones of the file
```

The schema version comes first and is checked before anything else is read: a file of an unknown
version is refused, never half-understood. An unknown field is an error as well, so a typo in a
setting cannot be silently ignored.

## Reproduction

```bash
cargo run -p drakey-cli -- config check data/config/drakey.toml
cargo run -p drakey-cli -- config show data/config/drakey.toml
cargo run -p drakey-cli -- config show data/config/drakey.toml --profile vni
cargo run -p drakey-cli -- type --config data/config/drakey.toml --profile vni vie6t5
cargo run -p drakey-cli -- type --config data/config/drakey.toml vieejt
cargo test -p drakey-config
```

## What is not covered

- The **user method directory** is partly done: the configuration names it with `method_dir`, and
  `drakey methods --config` lists and checks its `*.toml` files. The directory is never implied (there
  is no implicit `<config_dir>/methods/`), a profile cannot name one, and `drakey type` still takes a
  single method file (`--method-file F`), not a name from the directory.
- A profile has no inheritance and no condition of its own: it is a flat set of settings that is
  chosen by name.
- The rules are read but not yet applied by an adapter: the session uses the preedit list and the
  per-application method, but the *dispatch* to the session (which application has the focus) is the
  job of the platform adapter, which does not exist yet.
- The application list in `data/apps/preedit.toml` is still empty, and it stays empty until an
  application is observed to break the inline editing.
- No migration framework: the schema version is checked, but there is only version 1.
