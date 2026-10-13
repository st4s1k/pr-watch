# The theme survives a restart

The maintainer (2026-10-02): "also when I restarted my theme was back to dark", "probably auto". Cause: the theme is
kept only in the page's localStorage (common.js, "prwatch.theme"), which belongs to the page's address
http://127.0.0.1:<port>. The server takes its saved port again only when it is free at once (server.py: bind(
HANDOVER_PORT or SAVED_PORT, retry=False), else bind(0)); after Quit and reopening, or a restart, it often gets a new
port, and the page starts with empty storage: Auto (dark on a dark Mac). The app's WebKit storage on this Mac has five
origin folders, one per port it had.

Build:
- The theme is kept by pr-watch, not the browser: the picker saves it to the server (one small action, written in
  `<state_dir>/ui.json`, not config.json: it is a look, not a setting), and the server puts it into each page it
  serves (setup, dashboard, panel, logs) before the page paints, as it does with common.js. localStorage stays only as
  the copy for the moment before the first answer; ?theme= still shows a theme without saving it. The app's window,
  the panel, a browser tab and the phone show the same theme; changing it in one changes the others at their next
  read.
- The port stays the same when it can: a server that starts with a saved port (no handover) tries it again for up to
  3 s before taking a new one; Quit keeps `.dashboard.json` so the reopened app asks for the same port.
- Other things the pages keep in localStorage that should survive a restart (the Logs window's tab, folded parts,
  What's new seen…): list them in the commit; the ones a person would miss go to ui.json the same way, the rest stay.
- Tests: the theme saved on one page shows on another page of a new server on another port; ?theme= does not save;
  a saved port taken for 1 s is taken back; ui.json written with mode 600 like the other state files.
