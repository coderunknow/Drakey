# Governance

Drakey is pre-alpha. The maintainer decides what is merged. The decision rules below apply to every
change, and they are checked in review rather than granted by role.

## Decisions

- **Behaviour** (composition, tone placement, method rules) changes only with transcript rows that show
  the new output. A change that contradicts a recorded oracle needs an explanation in the pull request.
- **Scope** follows [`docs/planning/14-roadmap.md`](docs/planning/14-roadmap.md). A task outside the
  current phase needs a note in the pull request that says why it is now in scope.
- **Dependencies** need a reason recorded against
  [`docs/planning/06-rust-stack-and-licenses.md`](docs/planning/06-rust-stack-and-licenses.md). The
  licence allowlist in `deny.toml` is enforced by the `deny` workflow.
- **Open decisions** are listed in [`docs/planning/21-open-decisions.md`](docs/planning/21-open-decisions.md).
  An item stays open until its owner records the answer there.

## Review

- A pull request needs green CI on every platform before it is reviewed.
- Review findings are answered in the pull request, either with a fix or with a stated reason. A finding
  is not closed silently.
- A contributor who changes engine output updates the transcripts in the same pull request.

## Open items

- No maintainer contact or code owners are published in this repository, so `CODEOWNERS` is not set up.
  Naming the owner is a maintainer decision that is not yet recorded in
  [`21-open-decisions.md`](docs/planning/21-open-decisions.md).
