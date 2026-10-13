# The menu-bar icon changes at once with Pause, Resume, Shut down and Power on

The maintainer (2026-10-02), with a screenshot: the panel says "Checking" with its Pause button back to ⏸, while the
menu-bar icon still has the amber pause badge: "the menu button still shows paused after unpause". Cause: the app reads
/api/summary every 30 s (app/PRWatch.swift: Timer 30 s → api("/api/summary")), so the badge lags up to 30 s behind a
press. This breaks the decision "Every control shows its change on the page at once" for the app's own icon.

Build: after any press that changes the watcher's state (Pause, Resume, Shut down, Power on, Check now, the hours, the
interval), from the panel, the dashboard in the app's window or a browser tab on this Mac, the app re-reads
/api/summary at once: the page posts to the app (window.webkit.messageHandlers.app, as it does for other things) after
the server's answer, and the server, for presses from a browser tab, makes the next /api/summary answer change the
app's reading within 2 s (e.g. the app's 2 s stat timer watches a small "changed" file the server touches). The 30 s
read stays as the fallback. Opening the panel also re-reads it. Tests: a Resume from the panel page posts the message;
the server touches the file on each state change; the app's code path (test_app on the Swift source, as other app
tests do) re-reads on the message and on the file's change.
