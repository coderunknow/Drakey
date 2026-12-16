# Third-party notices

The portable root workspace (`crates/*`) currently has no registry dependencies. The separate settings
application (`apps/settings`) depends directly on `eframe` 0.38 and therefore resolves a third-party GUI
runtime and its transitive crates. This repository has not yet published or packaged a Drakey binary;
this file is **not** a complete generated notice inventory for that application.

The root dependency graph is checked by the `deny` workflow. The settings graph includes `clipboard-win`
5.5.0 under BSL-1.0 through eframe's clipboard feature; `deny.toml` grants only this crate/version a
review exception, and ADR-0013 records the unresolved maintainer approval required before distribution.
Before any settings binary is distributed, generate and ship the complete notices for its resolved dependency
graph with the binary. No third-party code or datasets have been copied into the project; the golden
transcripts are written from published spelling rules.
