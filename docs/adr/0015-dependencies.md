# 0015 - Dependencies of the app

- **Status**: proposed
- **Date**: 2026-11-28

## Context

The base brings only the crates its tooling and witness need. The app needs more: it reads JMA's feeds over HTTPS, holds a WebSocket to P2P Quake, posts to a webhook, parses JMA's XML, keeps its settings and history as JSON, draws a settings window, and calls Win32 for the tray, the single-instance lock, and starting with Windows. It must stay small in memory, ship as one file for Windows, keep its alert sources free of Windows code so another system can come later, and take only permissively licensed crates (`deny.toml`).

## Decision

Each crate enters the root `Cargo.toml` in the change that first uses it, with `default-features = false` and only the features that change uses.

1. **`reqwest`** for HTTPS (JMA's feeds and the webhook), on **`rustls`** with the **`ring`** provider and **`rustls-platform-verifier`**, which checks certificates against Windows' own store, so no root list is bundled. reqwest's default provider, aws-lc-rs, is not used: part of it is under the OpenSSL license, which `deny.toml` refuses, and it needs NASM to build on Windows.
2. **`tokio-tungstenite`** for P2P Quake's WebSocket, on the same rustls configuration.
3. **`quick-xml`** with its serde support, for JMA's Atom feeds and telegrams. It reads a document as a stream, and JMA's long feeds are large.
4. **`serde`** and **`serde_json`**, already in the workspace for the tool, now also for the settings, history, and status files and the webhook's JSON body.
5. **`egui`** and **`eframe`** (the `glow` renderer) for the settings window, as CuaKey uses them. The window runs in its own process, only while it is open, so the background process never holds a graphics context.
6. **`windows`** (Microsoft's bindings) in `platform-windows` only, for the tray icon, the message window, the single-instance mutex, the per-user `Run` value and the Store's startup task, the message box, and trimming the working set. The tray is written on Win32, as CuaKey's is, not with a tray crate.
7. **`winresource`**, in the desktop root's build script only, for the executable's icon and version information.

## Consequences

- Positive: every crate is MIT, Apache-2.0, or ISC, and `cargo deny` checks it. The alert sources and the webhook use no Windows code. Certificates are trusted exactly as Windows trusts them, and nothing needs updating when a root changes.
- Negative: rustls, ring, and an HTTP stack add a few megabytes to the executable, and ring is built from C and assembly by `cc`. The background process's memory must be measured against the Go program's 7 MB once the sources run.
- Neutral: reqwest and tokio-tungstenite each carry their own copy of the TLS configuration code; both are given the same rustls `ClientConfig`.

## Alternatives considered

- **WinHTTP through `windows`**: Windows' own HTTP, TLS, and WebSocket, no extra crates, and the smallest memory. But every call is `unsafe` in `platform-windows`, its callbacks must be bridged into tokio, and it ties the alert sources to Windows, against keeping them portable.
- **`native-tls`**: Windows' Schannel here, but OpenSSL on Linux, and `openssl` is banned.
- **`ureq`**: simpler and blocking, but a thread per source, and it has no WebSocket.
- **`roxmltree`**: a friendlier tree API, but it holds a whole document in memory.
- **`tray-icon`**: a portable tray, but it brings a windowing layer of its own, and CuaKey's Win32 tray already exists under the same owner.
