# Feels like a Mac app, not a web page in a window

The maintainer (2026-10-03): "people often hate on electron apps, this is very much like it, I want to avoid that
hate". Measured 2026-10-03: DMG 1.4 MB, app 3.5 MB on disk, with the window open about 140 MB (app 77 + WebKit page 45
+ dashboard server 18), the system's WebKit (no bundled Chromium). Weight is already far from Electron's; the rest of
the hate is feel: web behaviour inside a Mac window, slow or white first paint, battery.

Build (each point a test where it can be one):
- **Budgets as tests (ratchets with the foundation's):** DMG ≤ 5 MB; resident memory of app + its WebKit page +
  server ≤ 200 MB with the window open and ≤ 120 MB with it closed (measured after 2 min on fixture data); idle CPU of
  all pr-watch processes ≈ 0 (no timers firing while the window and the panel are hidden: no polling, the page's
  timers stop when hidden); the window shows its first painted frame ≤ 300 ms after the click.
- **No white flash, no empty page:** the web view's background is the theme's background before the page loads; the
  window appears only after the first paint; the page draws the last known state at once (the cached cards it keeps)
  and refreshes in place, never a blank "Reading GitHub…" on open.
- **Native behaviour in the web view:** UI text is not selectable (only real content: PR titles, findings, logs);
  no I-beam or hand cursor on plain controls (the arrow, as macOS); no web context menu (Reload, Inspect Element) and
  no web rubber-band on fixed parts; native-looking focus rings; system font everywhere (SF), tabular numbers for
  times; scrollbars as the system shows them; no hover-only actions without a keyboard way.
- **Native app surface:** a real app menu: PR Watch (About, Check for Updates…, Settings… ⌘,, Quit ⌘Q), View
  (Dashboard ⌘1, Logs ⌘L, Errors), PR (Check Now ⌘R, Manual); ⌘W closes the window, ⌘F searches, Esc closes a sheet,
  ⌘, opens Settings; the window remembers size and place; About shows the version natively.
- **Accessibility:** every control has a label VoiceOver reads; the tour and sheets trap focus; contrast tests already
  run per theme.
- Docs: a short "Why PR Watch is light" section in the README with the measured numbers.
