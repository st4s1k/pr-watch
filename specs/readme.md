# A short README, the details in docs/

The maintainer: "can we move some of the text from readme to docs/ seems very verbose and unformatted". Today
README.md is 384 lines, ~9,800 words: long paragraphs, table cells of 80+ words, every detail inline.

## README.md (target: under ~120 lines, readable in one screen or two)
- Title, the one-line pitch, `docs/themes.png`.
- What it does: the 6 bullets, one short line each.
- Install: the app in 3 numbered steps (download the DMG, drag to Applications, first launch: Open Anyway, link);
  a git checkout in 2 lines (clone, `Install PR Watch.command`); "What macOS will ask" as 4 one-line bullets.
- Daily use: `docs/dashboard-all.png` and a table of the ~8 most used actions, each cell one short sentence
  (Check now, Manual and the interval, Pause, Shut down, Review now, Unblock, Open terminal, Settings).
- "More" : a list of links to the docs pages below, each with a one-line what-you-find-there.
- License / support lines as today.

## docs/*.md (the rest, moved, not lost; reformatted)
- `docs/install.md`: the setup steps in full, Desktop app, The app is not signed, Before you install, Jira
  credentials, Updating, Uninstall.
- `docs/using.md`: the full "You want to…" table, the chip, Recent, Errors, Activity, the logs, the menu-bar panel,
  Open on your phone.
- `docs/configuration.md`: Configuration (every key), Team presets.
- `docs/reviews.md`: Automatic reviews with Claude Code, background sessions, a session you open, on/off/limited,
  the permission rules.
- `docs/how-it-works.md`: How it fits together (the diagram), where things live (config, state, logs).
- `docs/troubleshooting.md`: Troubleshooting.
- `docs/development.md`: Development.
Format: short paragraphs (3 lines max), bullets for lists, tables only for one-line cells, a key term in bold once,
code in backticks; each page starts with one line saying what it covers and a link back to the README. Nothing
dropped: every fact in today's README lands on one page (check by listing today's section headings and where each
went, in the commit message). Fix every link and anchor (README ↔ docs, docs ↔ docs; the pictures' paths).

## Checks
- Tests or checks that read README.md (grep tests/ for README) follow the text to its new page.
- The company-string check passes on the new files. Changelog: **Changed** "The README is short; the details moved
  to docs/". No DECISIONS change except where a rule names a README section.

## Also: a picture of the menu-bar panel
The maintainer: "there's no tray view preview in the readme btw". `docs/make-screenshots.sh` also takes the panel
(the local server's panel page, at the popover's size, Dark theme, the fixtures with rows in each band) as
`docs/menubar-panel.png`; the README shows it next to the Daily use picture (small, e.g. width 320), and
`docs/using.md` in its menu-bar section. `bin/release.sh` retakes it with the others.

## Also: the pictures in Spring Night
The maintainer: "use spring dark for readme screenshots examples". Every README/docs picture that is taken in Dark
today (docs/make-screenshots.sh: `theme="dark"`, `&theme=dark`, the setup page's `?theme=dark`, the panel picture)
is taken in Spring Night (id `springnight`, a dark theme: keep `page.dark(True)`); `docs/themes.png` still shows every
theme. Replace DECISIONS' "README pictures are in the Dark theme" with Spring Night and the maintainer's words; the
screenshot script's header comment and the check that "a page not in its theme ... stops" follow. The pictures in
the repo are retaken by the next release as usual (not by hand).
