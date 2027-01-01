# Japan Disaster Alerts

Japan Disaster Alerts is a Windows app that watches free Japan disaster-alert sources, the Japan Meteorological Agency's feeds and P2P Quake's early-warning stream, and passes the major alerts on to a webhook and a pop-up, for travelers who do not receive Japan's cell-broadcast alerts. It must stay very small in memory and CPU, and easy for anyone to run. It is written in Rust on the rust-base rules; the app is the service `services/alerts`, and `services/example` is the witness the service generator copies.

It replaces the Go program [japan-emergency-alerts](https://github.com/tienduc120/japan-emergency-alerts) and keeps its behaviour. When in doubt about how an alert source, the filter, or a message should behave, read that program and its tests.

The decisions behind it: [docs/adr/](docs/adr/README.md). Do not report a rule as enforced unless a tool in this repo checks it.

## How to work

- **Red, then green.** Write the failing test, run that crate's tests and watch it go red for the right reason, make it pass, run them again: `cargo nextest run -p <crate>`. Between steps that is the only check you run.
- **The hooks run the gates.** The pre-commit hook runs `cargo xtask verify --quick`, the pre-push hook and CI run `cargo xtask verify`, and a rejected commit names exactly what to fix. Run `verify` by hand only to read a failure in full (the logs are in `.xtask/logs`).
- **Write Rust-shaped code**, idiomatic to Rust rather than ported line by line from the Go program. For an idiom you are unsure of, read the [Microsoft Pragmatic Rust Guidelines](https://microsoft.github.io/rust-guidelines/agents/all.txt).

## Commands

Run from the repository root. There is no Make; `cargo xtask` is the command surface.

| Need | Command |
| --- | --- |
| Tests (the TDD loop) | `cargo nextest run -p <crate>` (never `cargo test`: it has no per-test timeout; nextest kills a test after two minutes) |
| Run the gates (hooks and CI do this) | `cargo xtask verify`; `--quick` runs only format, the layer, manifest, and source rules, and spelling |
| Prove every rule fires on its fixture | `cargo xtask rules` |
| Check the toolchain and pinned tools | `cargo xtask doctor` (prints the install command for anything missing) |
| Install the git hooks (once per clone) | `lefthook install` |
| Start a new service | `cargo xtask new-service <name> --aggregate <Name>` (skill: `new-service`) |
| Check a commit message | `cargo xtask commitmsg <file>` (the commit-msg hook calls it) |
| Format | `cargo fmt --all` |
| Make the skills visible to Claude Code (once per clone) | Windows: `cmd /c mklink /J .claude\skills .agents\skills`; Unix: `ln -s ../.agents/skills .claude/skills` |

## Hard rules

- **Test first.** No production code without a test that failed first, for the right reason. Unit tests live in a sibling file (`#[cfg(test)] mod tests;` next to `<module>/tests.rs`), never inline. Follow the `writing-rust-tests` skill.
- **Errors are typed values owned by the layer that raises them.** `Result<T, E>` with a `thiserror` enum per operation; never panic for an expected failure; keep the cause as `#[source]`; only `interfaces` maps an outcome to what the user sees, with an exhaustive `match`. `anyhow` is for the tool only. Follow the `handling-errors` skill (ADR-0011).
- **Concurrency only through `platform-task`, time only through `platform-clock`.** A thread of its own (a message loop) starts with `platform_task::spawn_thread`. clippy refuses `tokio::spawn`, `std::thread::spawn`, `std::thread::sleep`, `SystemTime::now`, `CancellationToken::new`, `std::env::var`, and `std::process::exit` everywhere else (ADR-0009, ADR-0014).
- **`unsafe` lives only in `platform-windows`**, behind safe functions; every block holds one unsafe operation and a safety comment that says why it is sound (ADR-0014).
- **Every network call has an explicit timeout**, for connecting and for the whole request, and stops when its cancellation token fires.
- **Never log or show a webhook URL.** Its path is the secret. reqwest's error text carries the URL, so every error that can hold one is scrubbed before it is returned or logged; test that each new error path does the same.
- **Be a good guest of JMA.** Poll no faster than once a minute (the feeds only change that often), send `If-None-Match`, and never download a telegram twice: JMA blocks addresses that download 10 GB or more a day. Only download from under the data address, never from a URL a feed names elsewhere.
- **Be a good guest of P2P Quake too.** One WebSocket connection (its limit is two per address), pinged every 10 seconds, reconnecting with backoff. Never poll its history API in a loop; it allows 60 requests a minute. It is read once after each connect, at most once every ten seconds, for warnings from the last two minutes.
- **Do not lengthen the ping.** Measured against the live service: pings every 10 seconds kept a connection for over nine minutes, while pings every 30 seconds were cut at 60 or 90 seconds. Re-measure before changing it.
- **Tell the pop-up before the webhook.** A webhook that is down takes up to half a minute to give up; the pop-up only queues.
- **A pop-up never blocks the program.** Showing a message box waits until it is closed, so it happens in a helper process, never in an alert source or in shutdown.
- **Failing to save history never stops the program.** Log it once and carry on.
- **Real webhook URLs never enter the repository**, not in tests, fixtures, or docs.
- **Suppress a lint only with `#[expect(lint, reason = "...")]` on the one item that needs it.** `#[allow]` and crate-wide `#![allow]` are refused. A suppression is debt: say so to the user.
- **A new dependency is a decision, not an edit.** Versions live once in the root `Cargo.toml` (`[workspace.dependencies]`), which is protected; a member writes `{ workspace = true }`. Propose it with an ADR, and credit it in the README.
- **Never weaken a gate to make a change pass.** `Cargo.toml`, `clippy.toml`, `architecture.toml`, `deny.toml`, the other root configs, and `fixtures/` are the rules that judge you: change them only with the user's explicit approval. Fix the cause instead.
- **Every rule has a fixture.** The gates and the fixtures that prove them come from [rust-base](https://github.com/tienduc120/rust-base) by version (ADR-0019): change a shared rule there, then move the tag in the root `Cargo.toml`. A rule of this repository's own gets a violation fixture in `fixtures/violations/<id>/` with a `rule.toml` naming its enforcer and the text it must report. `cargo xtask rules` must stay green.
- **Never bypass git hooks** (`--no-verify`, `LEFTHOOK=0`). `lefthook.yml` runs `verify --quick` before each commit, `commitmsg` on the message, and `verify` before a push.
- **A `refactor:` commit may only add tests**, never change an existing test line (the commit-msg hook enforces it): a changed expectation means behaviour changed, so it is a `fix:` or `feat:`.
- **Evidence, not claims.** "Tests pass" means you ran them and saw the result. Name every step you skipped and why.
- **Comments say why**, never what, and stay short. Conventional Commits: `type(scope): subject`, imperative, lowercase, at most 72 characters.
- **Credit what you reference.** A design, config, or code from a public source goes in the README "Credits" in the same change; copied or adapted material also needs its license and a `NOTICE.md` entry. Only MIT, BSD, and Apache-2.0 material comes in.
- **Do not commit `.local/`** (gitignored notes) and do not install software system-wide without asking.

## Alert content rules

These follow the JMA terms (https://www.jma.go.jp/jma/en/copyright.html) and the Meteorological Service Act. They are our reading, not legal advice.

- **Relay JMA text unchanged.** Select by region and threshold only. Never compute our own forecast, such as an expected intensity at a point or a tsunami arrival time.
- **Every message names the source** ("Source: Japan Meteorological Agency") and says it is an unofficial relay that has been processed.
- **No JMA logos or marks.**
- The early-warning source is a third party relaying JMA data, so the same rules apply to it.

## Architecture

One bounded context per service under `services/<name>/`, one crate per layer. A dependency that crosses a layer the wrong way is a missing Cargo edge, so it does not compile; `cargo xtask verify` also checks every edge against `architecture.toml`:

| Crate | May depend on | External crates |
| --- | --- | --- |
| `<svc>-domain` | nothing of ours | only `thiserror`, `jiff`; the crate is `#![no_std]`, so the compiler keeps I/O, threads, env, and the clock out (ADR-0006) |
| `<svc>-application` | its domain, `platform-clock` | only `thiserror`, `tracing`, `jiff` |
| `<svc>-infrastructure` | its domain and application, any platform | not `anyhow` |
| `<svc>-interfaces` | its application, any platform | not `sqlx`, `anyhow` |
| `<svc>-desktop` | its own layers, any platform | not `anyhow`; nothing depends on it |
| `platform-<name>` | other platform crates, never a service | not `anyhow` |

- A service never depends on another service's crates. Nothing depends on `xtask`.
- Ports are traits declared in `application`, with an explicit `-> impl Future<Output = ...> + Send`. Adapters are chosen in the composition root; use cases are generic over their ports (ADR-0007).
- An aggregate root carries `agent:aggregate` in its doc comment, has a field `id` of a type its crate defines, `new` (checks invariants), and `restore` (rebuilds a stored value). Only infrastructure calls `restore` outside tests (ADR-0007).
- A use case takes a command of plain values and returns its own result and error types; delivery never handles a domain type. Fakes of a crate's ports live in its `testing` module behind the `test-support` feature, so other layers' tests can use them.

Enforced, each with a fixture:

- **Layer rules** (`cargo xtask verify`, `architecture.toml`): the table above, `#![no_std]` in the domain, and every crate under `services/<svc>/<layer>`, `platform/<name>`, or `xtask`.
- **Manifest policy**: `[lints] workspace = true`, package fields inherited from the workspace, the package named after where it lives, external versions only from the workspace.
- **Source rules** (syn): aggregate shape, `restore` only in infrastructure, no `extern crate std` in a `no_std` crate, no inline test modules, no crate-wide `#![allow]`, and outside `platform-windows` the lint name `unsafe_code` only inside `deny(..)` or `forbid(..)`, in any attribute or macro, test code included.
- **Rules from published guides** (`cargo xtask verify`, ADR-0013): no `assert!` outside tests (`debug_assert!` is fine); domain values with private fields and fallible construction (no `pub` field, `Deref`, or `From<primitive>`); no mutable statics in services; no direct file, network, process, or environment access in the application layer; no `#[path]`; error messages lowercase with no trailing period; log values as fields, not inside the message; no glob re-exports; overflow checks on in release and never turned off; no build flags from the environment (`RUSTFLAGS`, `RUSTC_WRAPPER`).
- **Lints** (`Cargo.toml`, `clippy.toml`): clippy `all` and `pedantic` at deny, plus picked restriction lints: no `unwrap`/`expect`/`panic`/`todo`/indexing outside tests, no `println!`, no `mod.rs`, no wildcard arm on an enum, no `#[allow]`, no `unsafe` outside `platform-windows` and none there without a safety comment, functions under 80 lines, no lock guard across an `.await`, every public type implements `Debug`, no `.ok();` that drops an error, no `catch_unwind`, no `Box::leak` or `ManuallyDrop`, no `as _`, public items linted like private ones, and the bans listed under Hard rules.
- **Supply chain** (`deny.toml`, in `verify`): permissive licenses only, advisories, crates.io and the rust-base repository only, and banned crates (`anyhow` outside the tool, `async-trait`, `lazy_static`, `openssl`, deprecated YAML crates, and `ctor`/`inventory`/`linkme`, since no code runs before `main`).
- **Tests**: nextest fails a test after two minutes and fails one that leaks a child process.

## Desktop adaptations

These rules come from a base written for backend services. Japan Disaster Alerts is a Windows desktop app, so a few differ, as ADR-0014 records; every other rule here applies unchanged:

- There is no HTTP server crate. The composition root kind is `desktop`: it wires the adapters, starts the UI toolkit's event loop on the main thread, and its `main.rs` starts with `#![windows_subsystem = "windows"]`.
- `interfaces` maps each outcome to UI state (the message a window shows), with an exhaustive `match`.
- `unsafe_code` is denied, not forbidden. Only `platform-windows` lowers it, once, at its crate root with `#![expect(unsafe_code, reason = "...")]`, written together with its first `unsafe` block.
- `platform-task` keeps tokio and the spawn bans for background work; `platform_task::spawn_thread` starts a thread of its own, such as a Win32 message loop.
- CI runs `verify` on `windows-latest` as well as Linux.

## Agent guard

In Claude Code, `.claude/settings.json` runs `cargo xtask hook` before every edit and shell command.

It asks the user, in Claude Code's permission prompt, before:

- changing a committed rule file (the root configs, `.github/`, `.claude/settings.json`, `fixtures/`, `LICENSE`), by an edit or through the shell. New files are always allowed, so adding a fixture or a gate is fine; protection starts once a file is committed.

It refuses outright, with a reason you can act on:

- skipping the git hooks: `--no-verify`, `git commit -n`, `LEFTHOOK=0`, `core.hooksPath`, `lefthook uninstall`.
- commands that never return or move too much at once: `cargo test` (use nextest), `cargo run` of a `-desktop` or `-worker` binary in the foreground, `cargo watch`, a bare `cargo update`, `docker compose up` without `-d`, following logs, `tail -f`, `Get-Content -Wait`.

The prompt is used only in the permission modes where Claude Code documents that it reaches the user (default, plan, auto). In `acceptEdits`, `bypassPermissions`, and `dontAsk` a protected change is refused instead; there, or for a session of many rule changes, the user starts the session with `XTASK_ALLOW_PROTECTED=1`, which lifts only the protected-file rule (ADR-0012).

When you are refused, fix the cause; do not look for another way to make the same change. Change a rule only when the user asked for it. The guard is a guard rail, not a security boundary: `CODEOWNERS`, the git hooks, and CI are the boundary, and other agents do not run these hooks (ADR-0005).

## Conventions not enforced by a tool

- Markdown: one paragraph or list item per line; never hard-wrap prose.
- A name says what the thing is for in the domain's words; a function does one thing at one level.

## Things that will surprise you

Grow this by correction: when any tool gets something wrong, add the line.

- **The guard runs only in a Claude Code session opened in this folder.** A session started in another folder edits these files unguarded; keep to the rules by hand there.
- **The guard judges paths from the session's directory.** `cd elsewhere && rm Cargo.toml` is judged as if `Cargo.toml` were the repository's, which blocks more, never less. Shell writes to a protected path are refused even before it is committed; write a gate you are still building with the edit tools.
- **Every public type must implement `Debug`** (`missing_debug_implementations`). A type that holds a secret, such as the webhook URL, writes its `Debug` by hand and leaves the secret out.
- **clippy never flags `pub use x::*`**, whatever its settings; the `glob-reexport` gate does.
- **clippy reports the resolved path of a banned call** (`tokio::task::spawn`, not `tokio::spawn`). A fixture's expected text must name the resolved path.
- **An `async fn` impl with nothing to await is refused** (`unused_async_trait_impl`). Return `std::future::ready(..)` from a plain `fn` instead.
- **An `#[expect]` with nothing to meet fails the build** (`unfulfilled_lint_expectations`, denied as a warning). That is why `platform-windows` gains `#![expect(unsafe_code, ...)]` only together with its first `unsafe` block.
- **The text `SAFETY:` in any comment above an item counts as a safety comment**, even inside a crate doc, so `unnecessary_safety_comment` fires on a safe item below it. Write "safety comment" in prose instead.
- **A test in one layer cannot name another layer's types it may not depend on.** Use the fakes from that layer's `testing` module (`features = ["test-support"]` on the dev-dependency).
- **`doc_markdown` wants backticks** around identifiers in doc comments, such as `no_std` or `CreateNote`.
- **Cargo treats a `members` glob that matches nothing as a literal path** and fails to load the workspace.
- **On Windows, a tool installed mid-session is not on the shell's PATH.** In PowerShell, reload it: `$env:Path = [Environment]::GetEnvironmentVariable('Path','User') + ';' + [Environment]::GetEnvironmentVariable('Path','Machine')`. In Git Bash use `/c/Users/...` paths, not `$USERPROFILE`.
- **`XTASK_ALLOW_PROTECTED=1` must reach the process that starts Claude Code.** In VS Code, close every window first: `code` run while VS Code is open hands the folder to the running instance, and the variable never arrives. Check it in the session (`$env:XTASK_ALLOW_PROTECTED` prints `1`) before relying on it.
- **Never name a crate or test binary `httpapi`.** On the maintainer's Windows machine Bitdefender quarantines a test binary called `httpapi*.exe`, and the test run fails with `Access is denied`.
- **JMA's sample telegrams include drills.** `Control/Status` is `通常` (normal), `訓練` (drill) or `試験` (test). Only the last two are refused, on purpose, so a change in how the normal status is written can never silence a real alert.
- **P2P Quake names regions, not prefectures.** A warned region is `東京`, `神奈川`, `北海道道東`, `伊豆諸島` or `宮古島`: the prefecture without its suffix, Hokkaido in four, and some island groups. A region the map does not know warns everyone, with a logged error.
- **Intensity values carry stray whitespace** in real telegrams (`"4 "`), so always parse them through the intensity parser, which trims.
- **For new telegram types, JMA's official sample set** is `jmaxml_*_Samples.zip` on https://xml.kishou.go.jp/tec_material.html; download it into its own empty folder and decode every file of the type once before trusting a decoder.
- **Windows editors and PowerShell add a UTF-8 byte-order mark** to files they write. Every file this program reads skips it. When a script writes such a file, use `[System.IO.File]::WriteAllText(path, text, (New-Object System.Text.UTF8Encoding($false)))`.
- **On Windows, write files with LF endings.** `.gitattributes` forces LF in the repository.
