# Third-party notices

Drakey currently bundles **no third-party code, data or crates**. Every crate in the workspace
depends only on other workspace crates (see `crates/*/Cargo.toml`), and the golden transcripts in
`crates/drakey-core/tests/data/` are written from the published spelling rules, not copied from any
other engine.

The licence allowlist and the source rules are enforced by `deny.toml` in the `deny` workflow. A new
third-party dependency, or any copied data, must be added here in the same pull request with its
licence and copyright notice.
