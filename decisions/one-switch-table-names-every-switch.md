---
name: one-switch-table-names-every-switch
date: 2026-10-27
section: product
state: in force
---

# One switch table names every switch.

`bin/settings/switchhelp.py` holds, per switch, its one name, the flow step
it belongs to, its config key and its words. The words are one sentence, what on gives, what off means, and the
default. The dashboard, the panel, Settings › Automation, the tour, settings.log, `pr-watch-ctl.sh switches` and the
PR card read it; the server sends it to the page. A switch keeps the name the PR card shows (Auto-fix, Auto-push,
Auto-rebase, Auto-merge); one not on the card keeps its Settings name. The flow keeps its short step names (Review,
Fix, Push, Merge; Plan, Build), which are the table's `step`. No name and no help text is written anywhere else; a
test greps for one. The Settings fields of Notifications and Working hours keep their own help line, and the setup
page its own first-run texts. It replaces the names "Enable Auto-fix", "Enable Auto-push", "Rebase when main moves",
"Merge when approved", "Look into checks" and "My PRs Auto review". Each switch with a config key keeps it as `{"on":
…}`, read by one reader (`switches.on`). An update moves an older config once (a boolean becomes `{"on": …}`,
auto_review's `enabled` becomes `on`), with a settings.log line. A rule's or a repo's own `auto_approve`,
`suggest_conflicts` and `investigate_checks` stay booleans, because they are rule values, not switches. Then
(2026-10-29) the grey explaining lines of Settings (every section) and of the first-run setup page go behind a "?"
after their name. It is the same "?" as a switch's (`ui/switchhelp/`, placed by `ui/tipplace/`). The words are
unchanged, a "More" link sits at the tooltip's end, and the tooltip stays open while the pointer is on it. What a
setup step cannot be done without (where to find a token) stays on the page. Why: on 2026-10-29, the maintainer asked to hide grey explanatory text behind question-mark tooltips to reduce noise in both Settings and the setup page. In the Rust pages it is one piece, `tip(words, docs, page)` (`Templates::tip` in `crates/features/pages/src/templates.rs`,
`static/tip.js`, `templates/help.css`). The More link goes to the section's docs page where the copy is installed from
(the app's `UPSTREAM` or the checkout's remote). It is left out where that is not known. Was: the Settings fields of
Notifications and Working hours keep their own help line, the setup page its own first-run texts, shown under each
field. Why: on 2026-10-27, the maintainer approved queuing a bug fix after the order audit. `auto_fix.on` was "Enable Auto-fix" and "Fix", while `investigate_checks` had four names. You turned on "Fix" while the card and log said "Auto-fix". They also folded in unifying the stored switch shape. Then (2026-11-08)
a Settings field's help is one dim line under it again, as the old app had it. Its More opens the field's section of
docs/configuration in place. A field the docs do not name has the line and no More. The section heading, "What these
may never do" and the setup page keep the "?". Why: on 2026-11-08, the maintainer picked options 2 and 4 to see how they perform, since phones lack hover tips. Then (2026-12-22) the `auto_review.on` switch is named "Auto review" everywhere on screen, in logs and in the docs. Was: "Automatic review" in Settings and the menu bar panel, and "Auto review" in Repos, column heads, Detail and Undo. Why: on 2026-12-22, the maintainer settled on one name for the switch so Settings and the rest of the app agree, and "Auto review" fits the narrow heads.
