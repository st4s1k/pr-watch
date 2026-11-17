---
name: the-desktop-app-is-a-swift-app-today-and-moves-to
date: 2026-10-29
section: product
state: in force
---

# The desktop app is a Swift app today and moves to a Tauri window on Windows, Linux and macOS.

First launch opens
the setup. App installs update by swapping the app from the release, git checkouts by fast-forward; both follow tags.
Was: The desktop app is a small native Swift app, shipped as a DMG built by GitHub Actions on each release.
Why: pr-watch is macOS-only. Electron would bundle Chrome and Node (about 150 MB). Tauri needs Rust. A DMG is how Mac
apps install, so a developer only downloads it.
Then (2026-10-29): no longer macOS-only. The window moves to Tauri ("PR Watch runs on Windows, Linux and macOS").
Then (2026-10-31): Swift on the Mac and Tauri elsewhere was weighed and dropped. Two shells mean every menu, panel,
notification and update built and fixed twice, for no gain in the page (Tauri uses the same WKWebView). The
maintainer: "ok tauri then". The Swift app stays until Tauri matches it, then goes.
