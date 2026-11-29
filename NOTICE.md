# Third-party material

Only MIT, BSD, and Apache-2.0 material is brought in. For each item keep the upstream license text in the repository, record the upstream and version below, and prefer a dependency to a copy. A new dependency needs an ADR.

## Vendored or adapted

- `icon/app.ico` is the icon of japan-emergency-alerts, the owner's own artwork, under the project license.
- The rules, gates, and skills come from rust-base, and the desktop changes to them from CuaKey, as do the Win32 modules in `platform/windows` (tray, message window, single instance, known folders, package and startup task, working set, browser, monitor) and the settings window's Windows 11 theme, checkbox, radio button, and theme button in `services/alerts/interfaces` (`theme.rs`, `widgets.rs`): both are the owner's own MIT-licensed work, under the same copyright holder as this repository.

## Crates (used as dependencies, not copied)

Their versions are pinned once in the root `Cargo.toml` and their licenses are checked by `cargo deny check licenses` against the allowlist in `deny.toml`. `anyhow`, `clap`, `syn`, `cargo_metadata`, `toml_edit`, and `walkdir` belong to `xtask` only.

## Developer tools (installed, not copied)

cargo-nextest, cargo-deny, cargo-shear, typos, lefthook, zizmor. Each keeps its own license; `cargo xtask doctor` checks their versions.

## Test data

- `services/alerts/infrastructure/testdata/jma/*.xml` are real telegrams taken from JMA's public XML feeds, or sample telegrams from JMA's technical material (https://xml.kishou.go.jp/tec_material.html), trimmed to what the tests need and in some cases edited. They are fixtures, not JMA's current output, and are used under the JMA terms of use (https://www.jma.go.jp/jma/en/copyright.html).
- `services/alerts/infrastructure/testdata/eew/*.json` are modelled on real P2P Quake messages, with invented event numbers and trimmed regions.
