# Docs: every Settings section explained, with its picture

The maintainer (2026-10-01): "docs need to cover settings as well ... everything needs to be documented and explained
with screenshots, well structured docs, for example configuration can have subdirectories for each tab in
configuration with a screenshot and explanation, walkthrough is one thing, good documentation is another".
Today docs/configuration/README.md is one page (config.json keys, one Settings picture at its top).

Build:
- docs/configuration/README.md becomes the overview: what Settings is, how to open it (⚙, `#settings/<section>`),
  Save and its checks, an empty field means its default, Undo last save, the phone layout; then one line per
  section linking to its folder.
- One folder per Settings section, in the sidebar's order, each with README.md and its picture:
  general/, checking/, reviews/, repos-and-rules/, jira-and-references/, updates/, claude-code/, phone/, advanced/
  (names from the sidebar; if the page has others, one folder each). Each README: the picture of that section
  (1240 wide, Spring Night theme, from the test fixtures), then every field in the order it shows: what it gives and
  when you need it first, in plain words (DECISIONS: "Every option says what it gives and when you need it, first"),
  then its config.json key, default, allowed values and rule (from `RULES` in bin/setup.py, never a second copy
  that can drift: a test checks every key in RULES and every Settings field is named in exactly one section's
  README).
- Repos & rules also shows a rule being made (a second picture), and team presets.
- Pictures: docs/development/make-screenshots.sh takes them (`settings-<section>.png`, each section opened with
  `#settings/<section>`), and its placement rule finds pictures in nested folders (docs/configuration/<section>/),
  so bin/release.sh retakes them at each release with the others (DECISIONS: README pictures retaken at every
  release). Fixture values only: no personal or company strings.
- docs/README.md lists the sections under Configuration.
- Tests (test_docs): every Settings section has its folder, README and picture; every RULES key and every field is
  documented once; every link and picture resolves; the screenshot script lists every section.
