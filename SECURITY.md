# Security policy

## What this project is

A Vietnamese input method engine. It runs inside text fields, which means it is exposed to everything a
user types — including passwords, private messages and business documents. That shapes the entire
security model:

- **The engine has no I/O.** `drakey-core` performs no disk, network, clock or environment access. It
  transforms keys into edits and returns them.
- **No telemetry, no cloud.** There is no code path that transmits typed text, keystrokes, clipboard
  contents, surrounding text or personal dictionaries. This is a design constraint, not a setting.
- **No logging of text.** Adapters may log lifecycle events (focus, method switch, errors) but never the
  characters a user typed.
- **Secure input fields are honoured.** Platforms that mark a field as password/secure must receive raw
  keys only: no composition, no candidates, no learning.

Threat model, data flows and per-platform rules: [`docs/planning/16-privacy-security.md`](docs/planning/16-privacy-security.md).

## Supported versions

Pre-alpha: only the `main` branch and the latest commit are supported. There are no releases yet.

## Reporting a vulnerability

Report privately through GitHub's **"Report a vulnerability"** (Security → Advisories) on this
repository. Do not open a public issue for:

- any code path that could transmit user input or text;
- memory-safety issues at an FFI boundary;
- a way to make the engine log or persist typed text;
- privilege issues in an adapter or installer.

Please include: affected version/commit, OS and version, the application, reproduction steps, and the
impact you believe it has. If the issue involves real text, replace it with a neutral reproduction.

We aim to acknowledge within 7 days, agree a disclosure date with you, and credit you unless you prefer
otherwise.

## Out of scope

- The operating system's own input stack (TSF, InputMethodKit, IBus, Fcitx) — report those to the vendor.
- Applications that ignore secure-input signals; report the application, and to us if an adapter fails to
  honour the signal it was given.
- Social engineering and physical access.
- Missing hardening with no demonstrated impact.

## Our commitments

1. No feature will ever require typed text to leave the device.
2. Any network access must be explicit, documented and limited to update checks.
3. Security-relevant changes need review by a second person before release.
4. If an incident occurs, we disclose it publicly, including what was affected and what changed.
