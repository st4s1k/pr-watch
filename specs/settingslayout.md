# Settings in sections, a sidebar on the left

The maintainer: "anything about improving the layout of the settings to be more intuitive?"; picked the sidebar
("I prefer A, don't want pills everywhere, getting annoying"). Approved mockup: ~/Workspace/pr-watch-tools/mockups/
settings-layout-A.png. Today the sheet is one column of ~40 fields with a paragraph under each.

- Layout: a header (Settings, a search field, ✕), a sidebar of sections on the left, one section at a time on the
  right (its title and a one-line "what this is for"), the Save bar pinned at the bottom (from the Settings save
  item: "2 changes · Checking", Discard, Save). The sidebar marks sections with unsaved changes (a dot) and with a
  problem (red dot).
- Sections, most used first: General (title, theme, GitHub host and login) · Checking (check interval with its
  after-hours value, working hours, notifications, still failing after) · Reviews (automatic review, auto/manual
  approve, the default review level, size and daily limits, wait while the author answers, background: time limit,
  open for questions, model, effort) · Repos & rules (repos, team presets, rules, groups) · Jira & references (Jira
  site and team, tickets folder, reference repos) · Updates (install automatically, look every) · Claude Code (show
  waiting PRs when you start Claude, permission rules) · Phone · then, apart, Advanced (state folder, LaunchAgent
  name, update from branch, and the rest of today's Advanced).
- No pills: the check interval and other time fields use the same compact dropdown picker as the header (not a
  row of pill buttons); section navigation on a phone: see "On a phone" below, not a chip row; group members are a plain list with × at the right of each row (update the rules/groups item's chips
  to rows if it is not built yet; if it is, change them here).
- Each field: label, control, one line of help; the rest behind "More" (expands in place). Existing help texts are
  shortened to their first sentence; nothing is lost (the rest moves under More).
- Search: filters the fields of every section by label and help text; a match shows its section name; Escape clears.
- Deep links keep working (#settings opens General; the old anchors to a field open its section and focus it).
- Same Save rules (DECISIONS): Save shows only after a change, checks as you type, a Save with a problem jumps to the
  first bad field's section.
- Tests: every field of today's sheet is in exactly one section (a test lists them); search finds "Jira" and
  "notifications"; the section dot for unsaved changes; a problem in Reviews jumps there on Save; phone width: the
  section list and one section per screen, no sideways scroll; every theme's contrast.
- DECISIONS: "Settings is in sections with a sidebar" and "No pill rows: pickers are compact dropdowns", with the
  maintainer's words.

## On a phone (narrow screens): a list of sections, then one section
The maintainer: "there should be a different display for phone settings, those we agreed on are good on desktop".
Mockup: ~/Workspace/pr-watch-tools/mockups/settings-layout-phone.png (approved: "yes").
- First screen: "Settings", the search field, then one full-width row per section with its name and a one-line
  summary of its current values ("Checking · every 1 min · working hours off", "Repos & rules · 5 repos · 1 rule ·
  1 group"), a › on the right, a dot on sections with unsaved changes; Advanced last, muted.
- Tapping a row opens that section full screen: "‹ Settings" back link, the section title and its one line, the
  fields stacked (label above its control; switches on the right of their label), help one line with More.
- The Save bar ("2 changes · Discard · Save") is pinned at the bottom on both screens. Back with unsaved changes just
  goes back (the changes stay pending until Save or Discard).
- The desktop sidebar layout is unchanged; the switch between them is by width (below ~700 px).
