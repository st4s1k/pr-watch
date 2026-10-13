# The menu-bar panel opens over a full-screen app

The maintainer: "tray doesn't behave adequately when accessed in a screen with a fullscreen app, it opens the tray
on desktop instead of on top of that fullscreen app".

Cause: app/PRWatch.swift `statusClicked` shows the NSPopover, then `NSApp.activate(ignoringOtherApps: true)`:
activating an app that has a window on another Space (the dashboard window on the desktop) makes macOS switch to
that Space, and the panel shows there.

Fix:
- The panel opens where you clicked, on the current Space, also over a full-screen app, without switching Spaces:
  no app-wide activation when it opens. Use a borderless non-activating NSPanel (styleMask .nonactivatingPanel,
  collectionBehavior [.canJoinAllSpaces, .fullScreenAuxiliary, .transient], level .popUpMenu), placed under the
  icon like the popover was (same size, rounded corners, the arrow may go), holding the same WKWebView; it can
  become key so its buttons and keyboard work; it closes on a click outside (global mouse monitor), Escape, or
  a Space change (NSWorkspace.activeSpaceDidChangeNotification).
- An action in the panel that opens the dashboard or Settings still activates the app and shows the window (that one
  may move you to the desktop Space: that is where its window is); the panel closes first.
- The right-click menu is unchanged.
- Tests (test_app, source and build level; no Space switching in CI): the panel window has .fullScreenAuxiliary and
  .canJoinAllSpaces and .nonactivatingPanel; statusClicked no longer calls NSApp.activate; the app builds.
  One manual check line in the commit message for the maintainer: open a full-screen app, click the icon.
