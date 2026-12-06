# 0018 - Releases on GitHub and through the Microsoft Store

- **Status**: accepted
- **Date**: 2026-11-29

## Context

The people this app is for are travelers who download one file and double-click it. An unsigned download from GitHub makes SmartScreen warn, and Smart App Control blocks it with no way to allow it. Signing for an individual outside the US and Canada costs money every year, while the Microsoft Store registers individual developers for free and signs the MSIX package it delivers, which both accept. The owner reserved the name Japan Disaster Alerts in Partner Center (identity `TienDuc.JapanDisasterAlerts`). CuaKey, under the same owner, ships the same way.

A packaged app runs differently: its writes under `HKCU` and new files under `%APPDATA%` go to a private copy, the folder it is installed in changes with every version, and Windows never reads that private copy of the `Run` key.

## Decision

1. **A version tag builds the release** (`release.yml`): the executable on its own, named `japan-disaster-alerts_<tag>_windows_amd64.exe`, a zip with it and the README, license, notice, and privacy policy, and `SHA256SUMS` for both, in a draft release the maintainer checks and publishes. They are unsigned.
2. **The same run packs the Store package** with `cargo xtask msix`, from `services/alerts/desktop/package/AppxManifest.xml` and its logos, with MakeAppx from the Windows SDK and a resource index from MakePri (without it Windows draws the small logo on a square of the accent color), and keeps it as a workflow artifact; the maintainer uploads it in Partner Center. An unsigned package installs nowhere else, so it is not a release asset.
3. **The package version is the workspace version with a fourth part of 0**, and a tag that differs from the workspace version fails the run.
4. **Starting with Windows** uses the per-user `Run` value with the autostart marker for the loose executable, and the package's startup task (`windows.startupTask`, off until the person turns it on) for a Store install.
5. **The manifest asks only for `runFullTrust` and `internetClient`.** The app needs no elevation.
6. **An update never closes a running copy**: `uap17:UpdateWhileInUse` is `defer`.
7. **The privacy policy the Store asks for is `PRIVACY.md`**: settings stay on the PC, and the app connects only to JMA, P2P Quake, and the webhook the person set.

## Consequences

- Positive: free, trusted by SmartScreen and Smart App Control through the Store, updated by the Store, and installable with `winget install --source msstore`. Travelers who prefer a download still get one file.
- Negative: every Store release waits for certification. The downloaded executable warns until it builds a reputation. A Store install started by its startup task cannot be given the autostart marker, so it cannot yet tell such a start from a person's. Uninstalling the Store app deletes its settings.
- Neutral: Partner Center (identity, listing, certification) is outside this repository, and no tool here checks it.

## Alternatives considered

- **SignPath Foundation**: free signing for open source, but it asks for a reputation the project does not have yet.
- **A purchased certificate**: signs the download too, but costs money every year.
- **winget alone**: easy to install and update, but signs nothing.
