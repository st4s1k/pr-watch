# Docs: one folder per doc, shown when opened

The maintainer (2026-10-01): "organize docs better a dir with a readme and required images if any, so that it's
displayed already when opened", then "dir per doc I mean". On GitHub a folder's README.md shows as soon as the folder
opens; today docs/ is one flat folder of .md files, pictures and two scripts.

Build:
- One folder per doc, its text in README.md, its pictures beside it:
  - docs/install/ (setup-wizard.png, dashboard-update.png)
  - docs/using/ (dashboard-all.png, dashboard-tab.png, menubar-panel.png, themes.png: the themes are part of using)
  - docs/configuration/ (dashboard-settings.png)
  - docs/reviews/, docs/how-it-works/, docs/troubleshooting/
  - docs/development/ (make-screenshots.sh and make-theme-preview.sh move here: they make the docs' pictures)
  A picture used by several docs lives with the one it belongs to; the others link to it there (the root README's
  themes.png, dashboard-all.png, menubar-panel.png: from docs/using/).
- docs/README.md: the list of docs (the root README's "Docs" list, one line each), so opening docs/ shows it.
- Every link follows: the root README, the docs' links to each other (anchors kept), CHANGELOG's latest sections
  (older released sections stay as they were written), DECISIONS.md (the pictures rule names the scripts),
  bin/release.sh, install.sh, tests/run.sh, the skills, the dashboard's help links and error fix hints that point at
  docs/…md, and the tests. No stubs at the old paths.
- Tests: test_docs checks every relative link and picture in README.md and docs/**/README.md resolves, every picture
  in docs/ is used, no .md is left directly in docs/ but README.md; release.sh's picture step runs from the new place
  (dry run with the fixtures).
