# 0016 - The supply-chain check judges the systems the app is built for

- **Status**: accepted
- **Date**: 2026-11-28

## Context

`cargo deny` (ADR-0008) judged the dependency graph for every target Rust knows, because `deny.toml` named none. rustls-platform-verifier, which ADR-0015 brought in, depends on `webpki-root-certs` on WebAssembly only, where it bundles Mozilla's list of root certificates under the CDLA-Permissive-2.0 license. That license is not on the allow list, so the check refused a crate this app never builds: it ships for Windows, and CI also builds it on Linux.

## Decision

1. **`deny.toml` names the targets the app is built for** under `[graph]`: `x86_64-pc-windows-msvc` and `x86_64-unknown-linux-gnu`. Licenses, advisories, bans, and sources are judged for the crates those builds use.
2. **The license allow list does not change.** A crate that enters the Windows or Linux build under any other license is still refused.
3. **A new system the app is built for is added to that list in the same change**, so its crates are judged before they ship.

## Consequences

- Positive: the check judges exactly what is built and shipped, and refuses nothing that is never compiled.
- Negative: a crate used only on a system not in the list is not checked. Building for that system without adding it to the list would skip the check for those crates.
- Neutral: the same check runs locally, in the pre-push hook, and in both CI jobs.

## Alternatives considered

- **Allow CDLA-Permissive-2.0**: it is a permissive license for data, but it widens the policy for every crate on every system to admit a crate that is never built.
- **Drop rustls-platform-verifier**: reqwest's rustls feature without its own provider brings it in anyway, and loading the Windows store by hand would lose its revocation and policy checks.
