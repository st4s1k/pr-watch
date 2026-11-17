---
name: after-an-update-whats-new-opens-by-itself-once
date: 2026-10-01
section: product
state: in force
---

# After an update, What's new opens by itself, once, with every release since the one it last showed.

That release
is kept by pr-watch in `<state_dir>/ui.json` (`whatsNewSeen`), never in the browser. With none kept, the release the
last update in actions.log came from is used. With neither (a new install), nothing opens. It waits while Settings, a
dialog or the tour is open, never brings the app to the front and never opens in the menu-bar panel. Close marks it
seen. Its "Don't show this after updates" box sets `update_show_whats_new` false, and a short note "Updated to vX"
with What's new shows instead. Settings › Updates turns it back on. Every What's new ends with Earlier releases (five
a press). An update's row in Recent and in Activity opens What's new at the release it went to.
Why: the maintainer: "I wanna see the update what's new page open when app restarts from an update", then "allow to
check a box in the what's new to "don't show anymore" or something like that". The browser's storage belongs to the
port. After nine releases overnight What's new showed the last one alone ("I can see only the last release
changelog"); "I can't even click on recent update and see the changelog".
