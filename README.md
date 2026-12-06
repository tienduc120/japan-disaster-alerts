# Japan Disaster Alerts

A small Windows app for travelers in Japan who do not receive Japan's cell-broadcast alerts. It watches the Japan Meteorological Agency's feeds and P2P Quake's earthquake early-warning stream, and passes the major alerts for the places you choose to a pop-up on your PC and to a webhook, such as a Discord channel on your phone.

It is an unofficial relay: it does not replace the alerts on a Japanese phone.

<a href="https://apps.microsoft.com/detail/9NLJGQQ6MGVP?cid=DevShareMCLPCS"><img src="https://get.microsoft.com/images/en-us%20dark.svg" alt="Get it from Microsoft" width="200"></a>

## Install

**Official version, from the Microsoft Store** (recommended): free, signed by Microsoft so Windows trusts it, and it updates itself. Click the badge above, or search for **Japan Disaster Alerts** in the Microsoft Store app, or open Terminal and run:

```
winget install 9NLJGQQ6MGVP
```

**Unofficial version, outside the Store**: the same app, but not signed, so Windows may warn about it, and it updates only when you run `winget upgrade`. Open Terminal and run:

```
winget install -e --id TienDuc.JapanDisasterAlerts
```

Or download `japan-disaster-alerts_<version>_windows_amd64.exe` from [Releases](https://github.com/tienduc120/japan-disaster-alerts/releases) and check it against `SHA256SUMS`.

Install only one of the two versions.

## Use

Open Japan Disaster Alerts from the Start menu, choose where alerts go (a pop-up, a webhook, or both) and where you are, and press Save. It keeps watching from the tray icon; Close hides the window, Exit stops the program. Settings and history from japan-emergency-alerts are taken over on the first start.

![The settings window: how each alert source is doing, the webhook, earthquake strength, pop-up, and tray icon, and the sections that fold](docs/images/settings-window.png)

## How it works

- A background process holds one WebSocket to P2P Quake for early warnings and reads JMA's feeds once a minute, catching up on anything published while the PC was off.
- It keeps the alerts for your prefectures at or above your chosen earthquake strength (tsunami, volcano, and emergency weather warnings always pass), and sends each one once.
- A small settings window and a tray icon; the window runs in its own process only while it is open, so the background stays small.

Written in Rust on strict layer rules: see [AGENTS.md](AGENTS.md) and [docs/adr/](docs/adr/README.md).

## Building

You need rustup (it reads `rust-toolchain.toml`), Git, and the Visual Studio Build Tools with the C++ workload.

```sh
cargo xtask doctor            # checks the toolchain and the pinned tools
lefthook install              # runs the gates on every commit and push
cargo xtask verify            # every gate; --full adds cargo-deny, unused deps, docs, and the rules proof
cargo nextest run -p <crate>  # the test loop
```

## Contributing

Issues and pull requests are welcome. Read [AGENTS.md](AGENTS.md) first: tests come first, the git hooks run the gates, and commits follow Conventional Commits.

## License

MIT, Copyright (c) 2026 Luu Tien Duc. See [LICENSE](LICENSE).

## Credits

Material that is copied or adapted is listed in [NOTICE.md](NOTICE.md) with its license; this section thanks everyone whose work shaped a decision.

**Data**

- [Japan Meteorological Agency](https://www.jma.go.jp/) disaster-prevention XML feeds, used under the [JMA terms of use](https://www.jma.go.jp/jma/en/copyright.html). The test fixtures in `services/alerts/infrastructure/testdata/jma` are real or sample JMA telegrams, trimmed.
- [P2P Quake](https://www.p2pquake.net/) (P2P地震情報), whose API relays JMA's earthquake early warnings, used under its [secondary use terms](https://www.p2pquake.net/secondary_use/). The fixtures in `services/alerts/infrastructure/testdata/eew` are modelled on its real messages.

**Used**

- The Rust project: the language, cargo, rustfmt, clippy, and rustdoc.
- Crates we depend on: [tokio](https://github.com/tokio-rs/tokio), tokio-util, [reqwest](https://github.com/seanmonstar/reqwest), [rustls](https://github.com/rustls/rustls) with [ring](https://github.com/briansmith/ring) and [rustls-platform-verifier](https://github.com/rustls/rustls-platform-verifier), [quick-xml](https://github.com/tafia/quick-xml), [tokio-tungstenite](https://github.com/snapview/tokio-tungstenite), [futures-util](https://github.com/rust-lang/futures-rs), [windows](https://github.com/microsoft/windows-rs) (Microsoft), [winresource](https://github.com/BenjaminRi/winresource) for the executable's icon and version information, [egui](https://github.com/emilk/egui) and its [eframe](https://github.com/emilk/egui/tree/main/crates/eframe) for the settings window, [serde](https://github.com/serde-rs/serde), [serde_json](https://github.com/serde-rs/json), [thiserror](https://github.com/dtolnay/thiserror), [anyhow](https://github.com/dtolnay/anyhow), [tracing](https://github.com/tokio-rs/tracing), [jiff](https://github.com/BurntSushi/jiff), [clap](https://github.com/clap-rs/clap), [syn](https://github.com/dtolnay/syn), [proc-macro2](https://github.com/dtolnay/proc-macro2), [cargo_metadata](https://github.com/oli-obk/cargo_metadata), [toml and toml_edit](https://github.com/toml-rs/toml), [walkdir](https://github.com/BurntSushi/walkdir).
- Developer tools we run, not copy: [cargo-nextest](https://github.com/nextest-rs/nextest), [cargo-deny](https://github.com/EmbarkStudios/cargo-deny) (Embark Studios), [cargo-shear](https://github.com/Boshen/cargo-shear), [typos](https://github.com/crate-ci/typos), [lefthook](https://github.com/evilmartians/lefthook) (Evil Martians), [cargo-binstall](https://github.com/cargo-bins/cargo-binstall), [zizmor](https://github.com/zizmorcore/zizmor), [taiki-e/install-action](https://github.com/taiki-e/install-action), [Swatinem/rust-cache](https://github.com/Swatinem/rust-cache), [actions/upload-artifact](https://github.com/actions/upload-artifact), and MakeAppx and MakePri from the Windows SDK (Microsoft) for the Store package.

**Referenced for design** (no code copied)

| Source | What shaped us |
| --- | --- |
| [japan-emergency-alerts](https://github.com/tienduc120/japan-emergency-alerts) | every behaviour of the alert sources, the filter, and the messages |
| [go-base](https://github.com/tienduc120/go-base) | the whole shape: every rule proven by a fixture, one command surface, the agent guard, the layer rules |
| [matklad's cargo xtask](https://github.com/matklad/cargo-xtask) | tooling written in Rust and run with `cargo xtask` instead of Make |
| [zed](https://github.com/zed-industries/zed) | forbidden crate edges checked from the dependency graph; no `mod.rs` files |
| [openai/codex](https://github.com/openai/codex) | `unwrap_used`/`expect_used` at deny with test exemptions; cargo-deny `wrappers`; the clean-worktree check in CI |
| [astral-sh/uv](https://github.com/astral-sh/uv) and [ruff](https://github.com/astral-sh/ruff) | `CARGO_BUILD_WARNINGS=deny`; nextest timeouts; agent rules on panics, `#[expect]`, and exhaustive matches |
| [rust-analyzer](https://github.com/rust-lang/rust-analyzer) | tidy checks as tests in xtask; new dependencies and public items as architectural changes |
| [Microsoft Pragmatic Rust Guidelines](https://microsoft.github.io/rust-guidelines/) | lint posture, `#[expect]` over `#[allow]`, errors per layer, Rust-shaped code from agents |
| [How To Code It: hexagonal architecture in Rust](https://www.howtocodeit.com/articles/master-hexagonal-architecture-rust) | ports as traits with explicit `Send` futures, generics over `dyn` |
| [AGENTS.md](https://agents.md) | the shared agent instruction format |
| [Google Rust Style Guide](https://google.github.io/styleguide/rustguide.html) | no `catch_unwind`, no code before `main`, lowercase hex literals |
| [Chromium Rust documents](https://chromium.googlesource.com/chromium/src/+/main/docs/rust/) | unsafe kept to one opted-in crate, each block justified |
| [Android lint configuration](https://android.googlesource.com/platform/build/soong/+/HEAD/rust/config/lints.go) | `undocumented_unsafe_blocks` and `unsafe_op_in_unsafe_fn` at deny; overflow checks on |
| [Fuchsia Rust API rubric](https://fuchsia.dev/fuchsia-src/development/api/rust) | `Debug` on every public type; unsafe operations in their own blocks |
| [Linux kernel Rust coding guidelines](https://docs.kernel.org/rust/coding-guidelines.html) | `SAFETY:` comments, named cast targets, the unsafe lint set |
| [ANSSI Secure Rust Guidelines](https://anssi-fr.github.io/rust-guide/) | no assert in production, no deliberate leaks, overflow checks never off, no build flags from the environment |
| [Rust API Guidelines](https://rust-lang.github.io/api-guidelines/) and [Rust Style Guide](https://doc.rust-lang.org/style-guide/) | lowercase error messages, acronyms as one word, no `#[path]` |
| [Rust Foundation safety-critical coding guidelines](https://coding-guidelines.arewesafetycriticalyet.org/) (draft) | no `as _` casts |
| [Canonical Rust best practices](https://canonical.github.io/rust-best-practices/) | lowercase hex literals, unsafe discipline |
