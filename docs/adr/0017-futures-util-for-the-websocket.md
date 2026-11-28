# 0017 - futures-util for the early-warning WebSocket

- **Status**: accepted
- **Date**: 2026-11-28

## Context

ADR-0015 brought in `tokio-tungstenite` for P2P Quake's early-warning WebSocket. Its connection is read and written only through the `Stream` and `Sink` traits of the futures ecosystem; it has no methods of its own for either. Calling them needs those traits in scope, and with them the extension methods `next` and `send`. `futures-util` already builds as part of `tokio-tungstenite`.

## Decision

1. **`futures-util` is a direct dependency of `alerts-infrastructure`**, with no default features and the `sink` feature, for `StreamExt` and `SinkExt` on the WebSocket and nothing else.
2. **`tokio-tungstenite` uses its bare rustls connector feature** (`__rustls-tls`), given the same rustls settings as the HTTP client, so no root certificate store comes with it: certificates are checked by `rustls-platform-verifier` against Windows' own store.

## Consequences

- Positive: no new code enters the build; the WebSocket is used the way its own documentation shows.
- Negative: `__rustls-tls` is a feature tokio-tungstenite does not promise to keep under that name. An update that renames it fails to build, which `cargo xtask verify` reports at once.
- Neutral: `cargo deny` checks `futures-util` like every other crate.

## Alternatives considered

- **`tokio-stream`**: offers `StreamExt` too, but not `SinkExt`, and is a crate the build does not already have.
- **Polling the connection by hand**: still needs the `Stream` and `Sink` traits to be named, so it saves nothing.
- **tokio-tungstenite's `rustls-tls-native-roots`**: a public feature, but it brings `rustls-native-certs` and a second way of finding roots that is never used.
