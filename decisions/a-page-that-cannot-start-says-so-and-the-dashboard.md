---
name: a-page-that-cannot-start-says-so-and-the-dashboard
date: 2026-11-11
section: product
state: in force
---

# A page that cannot start says so, and the dashboard always runs the code on disk.

A script of its own runs before
every other (`startguard.js`). An error before the page's first data, or none 10 s after it first shows, puts "The
page could not start: …" with Reload over the grey cards. It also puts one record in Errors. The app's window loads a
page with no first data after 15 s once more from server.py's address. Then it says what is wrong itself (Reload, Open
Errors). Both counts run only while the page shows. A window that is closed, minimised or covered by other windows
does not show (2026-11-11). A page with no first data keeps reading every 2 s, hidden or not. The server looks at its
code on disk every 15 s and restarts when it changed (no page needed; phone access does not stop it). A start reuses a
running dashboard only when it runs the code on disk, else stops it and takes its port.
Why: the maintainer, on a grey window with "…" in the chip: "wtf is happening", "there should be something informing
the user (me) of a problem". A server from v1.57.0 lived through seven updates, and v1.62.0's page died at its first
line on it.
