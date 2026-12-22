---
name: the-desktop-app-is-a-swift-app-today-and-moves-to
date: 2026-10-29
section: product
state: in force
---

# The window is drawn in Rust with egui on macOS, Windows and Linux, with no browser in it.

First launch opens
the setup. App installs update by swapping the app from the release, git checkouts by fast-forward; both follow tags.
Was: The desktop app is a small native Swift app, shipped as a DMG built by GitHub Actions on each release.
Why: pr-watch is macOS-only. Electron would bundle Chrome and Node (about 150 MB). Tauri needs Rust. A DMG is how Mac
apps install, so a developer only downloads it.
Then (2026-10-29): no longer macOS-only. The window moves to Tauri ("PR Watch runs on Windows, Linux and macOS").
Then (2026-10-31): Swift on the Mac and Tauri elsewhere was weighed and dropped. Two shells mean every menu, panel,
notification and update built and fixed twice, for no gain in the page (Tauri uses the same WKWebView). The
The maintainer chose Tauri. The Swift app stays until Tauri matches it, then goes.
Then (2026-11-20): the window is drawn with egui (eframe) and egui_tiles, not Tauri. It is a Rust window with no web
view, the same toolkit as the devboard, on Windows, Linux and macOS. Panes dock freely, and the layout is saved. It
moves screen by screen: the web window stays until each screen has moved, then the Swift shell goes. Why: the
maintainer wants no browser inside the window. Tauri 2.0 left inspection, refresh and browser keys in on scenario-rs.
The dig compared web in Tauri, egui, Slint, GPUI Kit, Iced, Freya and Dioxus native (`dev/topics/ui-stack.md`). The
The egui mockup in `dev/mockups/egui-app/` felt sturdy, smooth, and snappy with no microlags. The maintainer approved it on 2026-11-20.
Then (2026-11-21): the egui window reads state through `prw serve`'s answers, as the page does, not in process through
the state crates. Why: the check loop and its live state run in `prw serve` ("The check loop runs inside `prw serve`").
So the web window and the egui window show the same answers until the web window goes. `prw-window` then needs no state
crate, and the crate graph gets no deeper. The shared toolkit (`prw-ui`) knows nothing of PR Watch's state, so the
devboard can use it too. Every later part of the move reads state the same way.
Then (2026-11-22): the window's keys are kept by `prw` in `memory`, row `keys`, only the changed ones; a look, with no
Save and no Undo. Why: the window keeps nothing but its layout, and a key is a look like the theme. `prw` refuses a key
on two actions, and a key with no Cmd, Ctrl or Alt. So the window and every later reader agree on what a key may be.

Then (2026-12-22): the move is done. The Swift app and the web window are gone, and no Tauri window was built. The Then of 2026-11-21, that the window reads through `prw serve`, ended with "There is no server".
Was: The desktop app is a Swift app today and moves to a Tauri window on Windows, Linux and macOS.
