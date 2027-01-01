# 0019 - The gates come from rust-base by version

- **Status**: accepted
- **Date**: 2027-01-02

## Context

This repository owned a copy of rust-base's gates, agent guard, and fixtures, with their tests. A fix there did not arrive here, and every check ran the copy's tests again. rust-base now offers them as the crate `gates`, which needs Rust 1.101 (its ADR-0016).

## Decision

1. **`xtask` runs `gates::Command`** from `gates = { git = "https://github.com/tienduc120/rust-base", tag = "v0.1.0" }`. `Cargo.lock` pins the commit. `deny.toml` allows this one git source, which replaces "no git sources" in ADR-0008.
2. **The differences are settings in `architecture.toml`.** `unsafe_crate` names `platform-windows` (ADR-0014), and the shared rule takes over the id `unsafe-scope` from `unsafe-outside-platform-windows`. `[skip_fixtures]` leaves out `axum-serve`: there is no server here.
3. **What is only ours stays here.** `arch-desktop-root` and `undocumented-unsafe` stay in `fixtures/violations/`, and so does the command `msix` in `xtask`.
4. **`cargo xtask verify` is now every gate**, and `--quick` only format, the layer, manifest, and source rules, and spelling. The pre-commit hook runs `--quick`; the pre-push hook and CI run `verify`. This replaces the `--full` option of ADR-0002 and ADR-0003.
5. **Rust 1.101.0, and the tools `gates` pins**: cargo-nextest 0.9.155, cargo-deny 0.22.3, cargo-shear 1.14.1, typos 1.54.0, and zizmor 1.34.0 in CI, with every other library at its newest compatible version in `Cargo.lock`. This moves the pin of ADR-0001.
6. **The `ring` provider stays** (ADR-0015). rustls 0.23.48 marks its constructor deprecated because `ring` has no post-quantum key exchange; `http.rs` expects that one note. Changing the provider is a decision of its own.

## Consequences

- Positive: a rule is fixed or added in one place, and a newer tag brings it here. The shared fixtures still run against this repository's own configuration, so a loosened rule fails by name.
- Negative: a change to a shared rule starts in rust-base. Lints and tests now run before a push and no longer before each commit.
- Neutral: new major versions are left for changes of their own: egui 0.38, windows 0.101, quick-xml 0.43, and jiff 1.

## Alternatives considered

- **Keep the copy**: no dependency on another repository, and the same fix made by hand in each app.
- **Follow rust-base's `main` instead of a tag**: a new rule would arrive unannounced with the next lock update.
