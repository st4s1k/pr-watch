# The menu-bar icon comes back after Quit

The maintainer (2026-10-02): "I restarted [quit and reopened] and I don't see the menu button". Cause (since v1.44.0,
"Quit stops everything"): stopEverything() hides the icon at once with `status.isVisible = false`; macOS keeps an
NSStatusItem's visibility in the app's defaults ("NSStatusItem VisibleCC Item-0" = 0 in dev.prwatch.app) and restores
it at the next launch, so the reopened app has no icon (and no way to open its panel). Fixed by hand on this Mac:
the key set back to 1 and the app restarted without Quit.

Build: Quit takes the icon away with `NSStatusBar.system.removeStatusItem(status)` (no visibility saved), never
`isVisible = false`; at launch the app sets `status.isVisible = true` right after creating it (an install already
hit by the bug heals at its next launch). Same for any other place that hides the icon. Tests (test_app, on the Swift
source and the built app's behaviour where the tests can): no `isVisible = false` on the status item; isVisible set
true at launch. CHANGELOG: Fixed, in plain words ("after Quit and reopening, the menu-bar icon was missing").
