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
| A file of an older or unknown schema version is refused | unit test + integration test |
| A newer schema version is read with the defaults and a warning (ADR-0012) | unit test `a_newer_schema_is_read_with_the_defaults_and_a_warning`; the policy file the same way: `AppPolicy::load` (session unit test) and the C ABI (`a_session_reads_a_newer_policy_as_the_defaults`) |
| The configuration and policy readers return a value or an error for any file (5 000 seeded generated files each) | `crates/drakey-config/tests/robustness.rs` |
| A method id names a method file; a profile naming a built-in clears it | unit tests `an_unknown_method_name_is_a_method_id`, `a_profile_naming_a_built_in_clears_the_method_id` |
| A method id is found in the implicit `methods/` directory and can be selected by a named profile; `config check` validates all profile references | unit tests `a_method_id_is_found_in_the_implicit_methods_directory`, `a_profile_can_select_a_custom_method_id_and_replace_the_base_source`, and `config_method_validation_checks_profile_method_files` (`drakey-cli`); CLI CI E2E includes missing profile path and ID cases |
| Duplicate method IDs fail closed instead of choosing by filename order | `duplicate_method_ids_are_rejected_instead_of_choosing_a_file` and `config_method_validation_checks_ids_once_and_rejects_ambiguity` (`drakey-cli`), plus CLI CI E2E for `type`, `methods`, and `config check` |
| Diagnostics count an explicit file only once when it is also discovered in a method directory | `cli-config-method-sources` (`.github/scripts/check-method-config.sh`) checks that `diagnose` reports one discovered file and zero failures |
| A file with an unknown field is refused | unit test |
| A method id obeys the method loader's rule (`drakey_methods::is_valid_method_id`) | unit test `a_method_id_obeys_the_loader_rule` |
| `method` and `method_file` at the top level together are valid: the file is read instead of the built-in | the shipped file (`data/config/drakey.toml`) and unit test `the_file_may_name_the_method_file` |
| A profile that names a method file does not inherit the file's method id | unit test `a_profile_with_a_method_file_does_not_inherit_the_id` |
| A non-string `reason` is refused, in the configuration and in the policy | unit test `a_non_string_reason_is_refused` |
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

The schema version comes first and is checked before anything else is read: a file of an older or
unknown version is refused, never half-understood; a newer version is read with the defaults and a
warning. An unknown field is an error as well, so a typo in a setting cannot be silently ignored.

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

- A method id in top-level or profile `method` names exactly one file in `method_dir` or the implicit
  `<config_dir>/methods/` (T-109b); `drakey type --config` resolves it. Duplicate valid IDs are refused.
  `--method-file F` and profile `method_file` select a specific path explicitly.
- Per-application `method` overrides still name built-in methods only; dispatch by focused application
  remains blocked on native adapters.
- A profile has no inheritance and no condition of its own: it is a flat set of settings that is
  chosen by name.
- The rules are read but not yet applied by an adapter: the session uses the preedit list and the
  per-application method, but the *dispatch* to the session (which application has the focus) is the
  job of the platform adapter, which does not exist yet.
- The application list in `data/apps/preedit.toml` is still empty, and it stays empty until an
  application is observed to break the inline editing.
- No migration framework: the schema version is checked, but there is only version 1. A newer schema
  is read with the defaults and a warning, not migrated.
- ADR-0012 says unknown keys are ignored; the reader refuses them. That gap is open for the owner.
- The C ABI has no warning channel: a host that sets a newer policy gets the defaults without a message.
- A newer schema is read with the defaults only when the file parses. The reader does not support TOML
  dates or times, so a newer file that uses one is still refused, not read with the defaults. ADR-0012's
  unknown-keys question covers this too and is an owner decision.
