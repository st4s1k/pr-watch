# Decisions

Settled choices and why. Do not reopen one without the maintainer. What is being built is in `WORK.md`; what
shipped is in `CHANGELOG.md`.

The bar for a new entry is that the choice is hard to undo, surprising without its reason, and a real trade-off. A yes
that changes an entry here always goes in, as a Then. A smaller yes stays in its queue item's Confirmed line.

When a Then changes a rule, its heading is rewritten to the rule in force in the same commit. The old wording stays in
the body as `Was: …`. A rule gone entirely keeps its heading as **(Retired <date>) …** and says what replaced it.

## Product

- **PR Watch is one developer's tool.** It helps a developer review many PRs, their own included, and shows the
  developer's own Jira tickets (My tickets). It starts the ones they press Start on. No team-lead view for now (load per
  person, other reviewers' queues). Its purpose may be discussed again later. Why: the maintainer (2026-10-03): "no team
  lead view, it's a tool to help a dev review multiple PRs including his own". Then (2026-10-09): "wanna new view of
  jira tasks assigned to me, with details from jira like sprint and stuff, not much, enough to fit in a line", and "I
  want a feature to start implementing it". Then (2026-10-30), it has two jobs, in this order. Take the review load of
  teammates' PRs off you (the main reason for the app). Deliver your own tickets from Jira to merged. One Mac, and the
  AI subscriptions and API keys you already have, paced by the daily gate. Never many machines or extra subscriptions
  (more than one provider comes after the switch, "PR Watch runs on Windows, Linux and macOS"; it was one Claude
  subscription). The chats stay. You talk to the app, a ticket or a PR where you are, with no context switch. T3 Code (a
  general window for many agents, machines and subscriptions) is never a dependency of PR Watch. At most it is the
  maintainer's own window on the claude CLI. Why: the maintainer, 2026-10-30: "I actually want to make a clear interface
  with a limited set of responsibilities, for me personally, I don't have a dozen of machines and tens of thousands of
  dollars to run multiple subscriptions, this is why auto (daily) exists, and my app does just one thing, delivers
  tasks, from jira to merged"; of a proposal to cut the chats: "why are you so eager to get rid of chats? user is
  talking to the app or a ticket or a pr directly, instead of context switching"; of reviewing teammates' PRs: "that was
  the main reason for the app, to speed up review process and take the load off me for reviewing their PRs"; "I don't
  want to integrate t3code into my repo as a dependency", "I was considering it as a wrapper for claude CLI".
- **PR Watch knows only the tools it runs on: Git, GitHub, Jira, Claude Code, tmux and macOS.** Nothing in the app, its
  skills or its docs assumes a repo's language, build tool, framework or test setup. Where it must touch one, it goes
  through a table with a row per tool (bin/guard/buildcommands.py is the model). The examples come in more than one
  language or none. The team presets are data, not code, and stay as they are (see "The public copy keeps the presets
  out of it"). `tests/test_architecture.py`'s Agnostic guard holds it. Outside the tables, a paragraph names a repo's
  tool only beside one of another language, and no team's ticket key. Why: the maintainer, 2026-10-19, asked "is PR
  watch java-centric?" after a session's wait for a Maven run hung: "I want PR Watch to be agnostic of everything except
  the technologies it is using, like jira, git, github". Then (2026-11-10): Confluence joins the list, read with the
  Jira login and client. Why: it shares one Atlassian login with Jira, so it adds no second sign-in. One new token in
  Settings › Jira is fine if the saved one is refused. The maintainer said yes at 02:37.
- **The word stays "check"** for the watcher's look at GitHub, as in Check now, checking, last check, every 1m. The
  button says "Check now" in words, never an icon. Why: the maintainer rejected Refresh and asked for a debate. Four
  agents scored Check 9, Look 7, Poll 4, Fetch 4 (plain words, developer, Mac conventions, devil's advocate). The
  maintainer's own word, "Manual: only Check now checks" is the rule word for word. There are about 490 strings against
  about 24 collisions. GitHub's own "checks" stay one click away. A second debate on the button gave words 11, refresh
  icon and words 9, refresh icon 4, play icon 0.
- **Automatic review has no default limits.** No daily limit and no size limit unless the user sets one in Settings. The
  Usage tab's limits (below) start only with the read. No read, no limit. Why: the maintainer (2026-10-03): "no limit on
  reviews, that's what manual is here for I guess, I don't want to grapple now with UX of making limits default, and
  what values and maybe even off by default, too much for now".
- **Everything from the dashboard.** A feature that sends the user to a terminal, another app or a hand-opened Claude
  session is not finished. Add the UI path in the same feature. Terminal commands stay as a second way. Why: friction
  pushes people away from the app.
- **Every option says what it gives and when you need it, first, in plain words.** The technical detail (paths,
  files it touches, backups) comes after it, smaller.
  Why: the maintainer went through the setup's Extras step without being told why each part was there.
- **One switch table names every switch.** `bin/settings/switchhelp.py` holds, per switch, its one name, the flow step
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
  setup step cannot be done without (where to find a token) stays on the page. Why: the maintainer, 2026-10-29: "in
  setup gray explaining text can be hidden behind a questionmark tooltip, to make it less noisy", then "both" (Settings
  and the setup page). In the Rust pages it is one piece, `tip(words, docs, page)` (`Templates::tip` in `crates/features/pages/src/templates.rs`,
  `static/tip.js`, `templates/help.css`). The More link goes to the section's docs page where the copy is installed from
  (the app's `UPSTREAM` or the checkout's remote). It is left out where that is not known. Was: the Settings fields of
  Notifications and Working hours keep their own help line, the setup page its own first-run texts, shown under each
  field. Why: the maintainer (2026-10-27), "Queue in bugs", after the order audit: `auto_fix.on` was "Enable Auto-fix"
  and "Fix", and `investigate_checks` had four names. You turned on "Fix"; the card and the log said "Auto-fix". The
  maintainer (2026-10-27), "Fold into the switch table item": the stored shape of a switch is one too. Then (2026-11-08)
  a Settings field's help is one dim line under it again, as the old app had it. Its More opens the field's section of
  docs/configuration in place. A field the docs do not name has the line and no More. The section heading, "What these
  may never do" and the setup page keep the "?". Why: the maintainer, 2026-11-08, "ok 2 & 4, let's see how it goes" (a
  hover tip has no hover on a phone).
- **A config.json that does not parse takes nothing down.** The dashboard starts and shows the settings it had (at
  start, config.json.bak, else the defaults). Its red line says what is wrong, with Open Settings and Undo last save. It
  is one critical record until it reads again. Settings shows only that problem, no form of defaults, and saves nothing
  but Undo; updates wait; uninstall goes on with the last good version. Why: from the error audit. One typo and the page
  loaded nothing, the app's alert said only "Traceback…", and uninstall stopped before it stopped anything.
- **An empty setting means its default.** A key missing from `config.json` shows its default in Settings. A field with a
  default never blocks Save when empty. It is saved as the default. Your login and the repos stay required. Why: a
  config from an older version lacked a newer key, and Save stayed blocked until the user typed a number.
- **Every time field shows presets and a number in min or h; config.json keeps seconds.** The presets are the header's
  (Manual, 1m to 1h; for updates Off, 5m to 1 day). A rule under its minimum says it in those units. Why: the
  maintainer: "not very user friendly to make the user calculate minutes/hours to seconds in their head". Then
  (2026-11-08) Check PRs every and Merged PRs stay for also list the last three custom values you saved. They are kept
  in the page's memory (`intervals.custom`), never in config.json. Why: the maintainer, 2026-11-08, a custom value typed
  before is remembered.
- **Settings shows Save only after a change, and checks each field as you type with the rules Save applies.** A value
  that breaks its rule is red with the rule under it, also one already wrong when Settings opens. A Save with a problem
  saves nothing, puts the cursor in the first field to fix and names them at the top. The rules live once, in
  `bin/setup.py` (`RULES`) and, for the rows of its lists, `bin/settings/rows.py` (`ROW_RULES`). The page gets them with
  the config and never keeps its own. Why: the maintainer set the update check to 30 s and missed the small red "at
  least 300" line far down the sheet. A Save that is always there invites saving nothing. Two sets of rules would drift
  apart. Then (2026-11-08) the page checks at the keystroke with the server's rules (`fields::page()`, sent in the
  page). The server's check follows with no pause and still owns the rows, the grid, the dot and the bar. The rules now
  live in `crates/features/settings/src/fields.rs` (`FIELDS`), not `bin/setup.py` (`RULES`). Why: the maintainer,
  2026-11-08, "red text at once, checked in the page, no 300 ms pause". Then (2026-11-11 16:49): a dropped connection to
  GitHub never refuses a save. The save goes through and each repo row says in grey "not checked, GitHub does not
  answer". A real no from GitHub still refuses, for example a wrong login or a repo gh cannot read. The band never says
  "gh is not logged in" for a dropped connection. Why: the maintainer could not save one change with no internet, "why
  should lack of internet prevent me to save the settings", then "ok" to [settings-save-offline-1].
- **One mistake marks one field or row, and its red goes the moment it is fixed.** Each row of a list (a repo, a rule, a
  group) is checked as you type like a field. Its rule shows under it, only the control at fault is red, never the whole
  list. Save names the row (`rules.1`, `groups.<name>`, `repos.0`). The section's red dot and the line at the top follow
  at once. What only Save can check (a folder, what `gh` reads) stays red on its own row until that row changes. It
  comes back only from a Save. A rule left blank is dropped on Save, as an empty group is. Why: the maintainer: "when I
  mess up a field in settings, everything (many fields) become red, and when I fix it, red doesn't go away until I save"
  (one rule's problem turned every rule and group red until the next Save).
- **Undo last save lists only what it changes back, and asks with a red button.** Each setting as Settings names it, now
  to back in its shown units, and which save it undoes. The list comes from the server (`dashboard/configundo.py`), the
  same diff the rollback applies, which refuses once config.json moved since. Nothing to undo: greyed, the hover says
  why. Settings' bar holds only what saves, which is Undo last save on the left, the count, Discard and Save. Take the
  tour, Re-run setup and a red Uninstall end the sidebar, under a line. Why: the maintainer: "undo last save should open
  a dialog with only the diffs of what was changed, in a confirmation dialog, those are destructive actions"; "last
  three colored text buttons can be on the left bottom where the tabs are, at the most bottom just a big button with
  background Uninstall".
- **Save is always in reach while there are changes.** Settings pins its Save row (with the count of changes) to the
  bottom of the sheet. Leaving Settings or a preset with changes asks Save / Discard / Keep editing. That Save is the
  sheet's Save, with its checks. Save and Undo last save keep Settings open; the bar says "Saved at HH:MM" and what
  applied until the next change. Why: the maintainer: "when I click outside the settings popup I want to see a save
  button as well, cause it's a long settings popup ... to scroll down to the bottom and save"; 2026-10-13: "when I save,
  I don't want to close the settings window".
- **Settings is in sections with a sidebar.** General, GitHub, Checking, Automation, Reviews, Usage, My PRs, Tickets,
  Repos & rules, Jira, Updates, Claude Code, Phone, then Advanced apart. Reference repos are in Repos & rules, under the
  watched repos. Jira holds only the Atlassian login, which is site, work email, API token and Jira team. Tickets holds
  what PR Watch does with tickets, the tickets folder too. A second planning platform would get its own login tab next
  to Jira, as GitHub has. Why: the maintainer, 2026-11-10, asked whether Tickets and Jira should merge in case another
  planning platform comes. The two tabs were kept and no other platform is planned. One section at a time, a search over
  all of them. One line of help per field with More, the Save bar pinned with the sections it changes. Below 700 px: the
  list of sections (each with a line of what it holds), then one section with "‹ Settings" back. `#settings/<section or
  key>` opens there. Why: the maintainer: "anything about improving the layout of the settings to be more intuitive?",
  picked the sidebar; then "there should be a different display for phone settings, those we agreed on are good on
  desktop"; then (2026-10-15) "jira and references should be split, you have repo stuff in jira settings tab, move the
  references to somewhere relevant in settings"; 2026-10-13: "github settings should have a separate tab in settings"
  (GitHub holds the host, the login and Check GitHub access). Automation holds every switch PR Watch turns by itself, in
  three groups in the order things happen (Your tickets, Your PRs, Teammates' PRs). They use the same keys as the
  steppers of My tickets and My PRs (one state, two places). Their numbers and lists stay in Reviews, My PRs and
  Tickets. A switch whose item has not shipped is not shown. Why: the maintainer, 2026-10-13: "those flow configs can be
  a separate tab on settings, enabling and disabling certain automated features that are default", "this doesn't mean
  toggles should go away in My PRs/tickets". The My tickets stepper names the first switch that is off, "stops at Merge:
  off". The page grows about 2.2 KB (the component, the tour's stops): `dashboard_bytes` raised. Then (2026-10-27): your
  instructions live in Claude Code, not Tickets. Claude Code is how Claude works for you, the sessions PR Watch starts
  and the ones you open. The maintainer: the instructions in Tickets "seem unfitting". Then (2026-11-05): the Rust
  Settings and setup pages take the look of the last page before htmx (c8f28b730^), with every later change kept on top.
  They link the main page's own live styles through `/look.css`, so both pages share one look and one set of tokens.
  Only the styles of Settings alone came back from git (5ccd4cce9). Why: the switch deleted those styles and the new
  pages were written plain. The maintainer: "port the layout, don't reinvent", "the latest version before HTMX", "plus
  improvements on top of it". Then (2026-11-05): its controls come back as the old page had them. Every choice is our
  own list, never the system's. It is drawn as a word with a dotted underline and a small caret, no box and no fill. An
  interval is a preset, or a number and a unit. The Jira moves' statuses are a pick of the statuses read from Jira. A
  model and an effort name what runs ("Default · Opus 5.5"). Working hours are two 24 h text fields. The Usage limits
  are a grid. A heading, a name, a control and a help line each have one size. Why: the maintainer: "check the old app,
  before htmx better, cause it was a bit different, the inputs, the buttons, dropdowns, hovering actions etc, not only
  visual placement and style"; "would be nice to have dropdown pickers with an underline, without the background". Then
  (2026-11-06): text and number fields are on the dotted underline too. No box and no fill at rest; a soft box on hover
  and focus. An empty one shows a grey example. A click on the value side focuses it. The search and a box of several
  lines keep their box. Control text goes back to 14 px. The dev chat added this, from the topic app-look-parity. Then
  (2026-11-06): solid means type, dotted means pick. A typed field (text, number, password, the title you rename in the
  header) has a thin solid line. It is neutral and at least 3:1 against the panel in every theme (WCAG 1.4.11, the token
  `--field-line`). A dropdown keeps its dotted line; typed fields were dotted too. On hover and focus the line, or the
  box, takes the theme's accent (`--hl`, green in Spring, amber in Steampunk). Both number fields show their arrows on
  hover and focus only. Mode's chosen segment wears the accent too, not blue. A typed value starts where a dropdown's
  word, the switch and the tiles do. The sidebar's chosen section, links and Uninstall share one left edge. The bar with
  Undo last save is at the bottom of the sheet, whatever the content, and "Config file" names the path above it.
  General's fold is called "More options"; the sidebar's page keeps "Advanced". The dev chat added this, from the
  Settings › General look findings. Then (2026-11-07): every toggle in Settings is an IntelliJ-style checkbox, one
  column at every width. The box is dark like an empty one, with a green tick (`--primary-ink`) and a green border when
  checked, never a solid green fill. A toggle's row is the box, then the label (regular weight), then the "?". Rows
  stand 29 px apart, flush left, inset 20 px under a group title. The title has a 1 px line running right from it to the
  content edge. A click on the label flips the box (a real label), a click on the "?" does not; the keyboard focuses the
  box with a ring. A switch alone among other fields is a checkbox row too. So are the Repos' Auto review, Phone, the
  Claude Code tools and a part like Resume or Working hours. Keys, defaults and saving are as before. The maintainer,
  quiz 02:40: "1: checkboxes, one column", from his words "what if we replace toggles with checkboxes and make vertical
  spacing between labels smaller, tighter, like in intellij"; then 02:41: "I expected a dark bg and green checkmark for
  checkbox, also let's see all toggles in settings replaced with intellij style checkboxes". Was: a group's switches
  were boxes, two to a row on a wide page (a container query on `.cfgmain` at 520 px). A lone switch was a plain row
  with its switch. The maintainer had picked A (a line between the columns, 02:11), then B: "I actually like this"
  (02:15). B is replaced; A stays dropped. Then (2026-11-07): a checkbox has one thin neutral line, ticked or empty
  (`--field-line`, 1 px). Only the tick is green, so the green border above is gone. The row under the pointer gets a
  faint wash (the text colour at 5 %, as My PRs' rows, no new token) and the pointer hand. On a checkbox row the wash
  covers only what clicks, which is the box, the label and the "?". On a repo row in Repos it covers the whole row,
  which opens the repo. "Read my plan's usage" is a checkbox row of its own. Its box is left of its title and the
  numbers sit under it. The "Spend less" line has its "Model per review ›" link again. Why, the maintainer at 12:10:
  "can checkbox border not be colored and thinner?" and "highlight on hover a bit to show what is selected and can be
  clicked". His quiz pick at 12:25: "Build B (Recommended)". Was: a 1.5 px border, green when checked; no mark under the
  pointer; the Read box alone under the numbers. Then (2026-11-07): a typed field and a dropdown change their hover and
  typing, not their rest. Under the pointer they get the faint wash of the rows (the text colour at 5 %), top corners
  rounded, and the line stays neutral. While you type there is no fill and the line is 2 px in the theme's accent, with
  no ring. A dropdown keeps its dotted line and gets the same 2 px accent line in focus. The line grows in place of a
  padding, so nothing moves. This changes the soft box on hover and focus of 2026-11-06 above (the line or the box takes
  the accent). Why, the maintainer at 12:15: "there's this dark rounded background on hover ... is that how inputs were
  decided?"; his quiz pick at 12:31: "Build B (Recommended)". Was: a dark rounded box with the accent line on hover and
  in focus. A dropdown under the pointer had an accent line and chevron, and a ring in focus. Then (2026-11-07): a box
  that turns other content on greys it while the box is off. Everything it controls is at half strength and takes no
  click, as a disabled box already does. That is the numbers, the words, the pickers and the clock fields. The parts
  keep `disabled` for the keyboard. The "?" stays live. The line "Turn on the read to see your plan and this in %."
  stays bright. The boxes: Read my plan's usage (its figures, the four limits), Working hours (From, to), and Resume
  with its Gap and Outside the hours. Why, the maintainer at 12:49: "if a checkbox and text controls some content
  underneath, if checkbox is off, content is grayed out, for example for read my plan's usage"; his quiz pick at 13:00:
  "B, hint stays bright (Recommended)". Was: only the controls were dimmed, by the browser. The figures, the names,
  "From" and "to" stayed bright. Resume's Gap and Outside the hours were never gated.
- **No pill rows: pickers are compact dropdowns.** A time field is a dropdown of its presets, or a number in min or
  h; a list of names has × on each row.
  Why: the maintainer: "don't want pills everywhere, getting annoying".
  Also (2026-10-01): pill rows that already exist are replaced when their area is touched; on a phone, sections are a
  select. The maintainer chose a Settings sidebar over a chip row: "I prefer A, don't want pills everywhere, getting
  annoying", after also asking to collapse the header's interval preset pills.
- **A team preset adds; it never removes.** Applying one adds its repos and sets their switches (and its hours and
  interval, when it has them). A repo you watch that it does not list stays, and is only named. Every change is shown
  before anything is saved. Why: a preset is a starting point; repos you chose yourself must not vanish behind one
  click.
- **Your own team presets live in `<state_dir>/presets.json`; the built-in file is never written.** Delete on a built-in
  preset only hides it on this Mac (Restore built-ins brings it back); to change one, Duplicate it. Why: a release
  replaces `presets/default-presets.json`, so an edit there would be lost or block the update. The state folder is
  outside the checkout. It survives updates and an uninstall without `--purge`, and already holds the rest of what is
  yours (logs, errors, review state).
- **pr-watch writes nothing into your repos.** The PR list for Claude sessions you open is one hook in
  `~/.claude/settings.json` that finds the repo by its git origin. Backups of files it edits go to
  `<state_dir>/backups/`. Its own copies keep `.claude/` out of git. Its session on a ticket you start works in PR
  Watch's own clone, never your checkout. Its writes are a branch of its own and a ready PR on origin, and Build it's
  one Jira move. Why: the maintainer: "I don't want the user to accidentally commit .claude".
- **Reviews run in the background.** When automatic review is on, the watcher starts the Claude session itself
  (inside tmux), and the dashboard has a terminal for it.
  Why: chosen over opening a Terminal window, which must stay open and uses usage while it waits.
- **pr-watch's tmux sessions run on its own tmux server (`tmux -L pr-watch`), started from your home folder.** Never the
  default server you use; sessions an older version left there are still found and closed. Why: macOS counts everything
  on a tmux server pr-watch started as PR Watch's. The maintainer's own sessions on that server built apps, and macOS
  said "PR Watch was prevented from modifying apps" (2026-10-01).
- **A new session's first text never goes on tmux's command line.** PR Watch writes it to a file in the session's job
  folder. A shell in the new window hands it to Claude Code whole (bin/firstprompt.py). Why: tmux refuses a command over
  about 16 KB. On 2026-10-09 a long message from your session and a long review prompt started no session, so nobody
  answered and no review started all night.
- **The review advises; it does not rule.** Only the short "reviewing" lock may block a merge. Findings are
  comments.
  Why: the checker can be wrong.
- **The Stale-main check lives in each repo as a GitHub workflow, not in pr-watch.** pr-watch posts no hold and has no
  guard, switch or Unblock. A card shows the repo's red "Stale main" status as a red pill of its own ("Author must
  update the branch: main moved"; red since its check blocks the merge). It is never counted as CI red, and a review
  neither waits for it nor posts a rebase request. The update that took the guard out released this install's own standing
  holds once. That was never a finding, and never one on top of your own change request. A `blocker` key is ignored and dropped on
  Save. A moved main is never news for the reviewer. There is no event, notification, Your turn or pass when main moves
  after your approval. The author's push after the update is the event. Why: the maintainer: "can stale main be a github
  workflow yaml instead of a part of this app?", "it's unrelated to this app", then "queue top removal of this feature
  in the app ... after the branches are merged" (the "Stale main" workflow is in the team repos since 2026-10-01).
  Nothing would release a review's own rebase request any more. Red, not amber: "why not red? dev ops made this check
  merge blocking". Main moving: "do we still need this check after I've added the github workflow?" (an approved PR sat
  in Your turn with a Review now that refused). Then (2026-10-27): the auth repo still lacks the required "test" check;
  ask DevOps if it matters.
- **A check's pill opens what GitHub's Details opens for that check, nothing else** (for Stale main, see the next rule).
  Why: the maintainer: "badges reflect CI checks and when I click on them it is the same as if I was clicking details in
  github".
- **The Stale main pill opens the PR's page, where Update branch is, never the status's own link.** On every card
  (others' pill, your cards' "Behind main"), so on the phone too; its hover is the status's words; a green one has no
  link. The status's link is never read. The workflow on main posts it, so it is a run of main's push. Why: the
  maintainer (2026-10-07), on a red Stale main pill that opened the repo's Stale Main Check run on main. That run was a
  green run of main's push, nothing about the PR. The pill must open where the fix is, GitHub's Update branch.
- **A check's pill is red when GitHub requires it, amber when not; only a red one makes Author must fix.** One pill per
  failing check, named as on GitHub, its click its Details; required first, past 3 "+N more". The review reads the
  required ones only, and names the check, never "CI red". Why: the maintainer: "CI red should ignore PR size labeler,
  its non blocking", then "we can display all the checks that fail, even those non required, but with another color, not
  red" (a PR sat under Author must fix with only the labeler failing). Then (2026-10-23): "+N more" is a fold, never a
  cut. A click opens every failing check on the row, a second click folds it back (the rule "Every row of a list is
  shown, never 'and N more'", fold or scroll). The maintainer, on the mockup dev/mockups/failing-checks/all-checks.png:
  "allow clicking those +2 more and expanding to all".
- **A required check that still runs names itself on your PR's row; one GitHub does not require says nothing.** With
  nothing else open, the row says "Waits for test" with a still blue mark (something moves, nobody acts) and since when.
  After that comes "then Merge merges it" only when that is all Merge waits for. Merge's line names it too. Opened, each
  one has its line in Checks, its name its Details on GitHub. A failed check or a call of yours keeps the row as before.
  The page grows 6 KB (the component, its gallery states, the tour stop). tests/architecture.json's dashboard_bytes
  raised. Why: the maintainer (2026-10-08): "the PR I have is not showing the CI status, all looks green and auto merge
  is on, but not merged". Confirmed to mockups/ci-running.
- **Authors can overrule any finding by resolving its thread.** A resolved thread is never raised again.
- **Leaving a setup run again saves nothing; a first setup has no Cancel.** Cancel, Escape and closing the app's
  window go back to the dashboard, and ask first only when something changed. Only Install saves.
  Why: the maintainer wants to look through the setup and back out without changing anything; a first setup has no
  dashboard to go back to.
  Then (2026-10-30): Start watching saves, where Install did, on the new one-screen setup ("The first run is one screen,
  two when something blocks, and Settings holds the rest").
- **A critical error always notifies, also with the Notifications switch off and in Manual.** Only Shut down silences
  it. Warnings and infos never notify; they stay in the Errors panel. Why: a critical error means nothing is checked or
  posted (the watcher stopped, gh logged out or as someone else). Switching off the noise must not hide that. Only their
  own switch turns notifications off (critical always on).
- **A GitHub call that fails on the network is tried again after about 2, 4 and 8 s; a change on GitHub only when
  it never reached GitHub.** A 4xx or a GraphQL error is never tried again.
  Why: the maintainer: "the internet is spotty ... retry with exponential backoff"; a change that timed out after it
  was sent may have landed, and a second try would post it twice.
- **A Mac that cannot reach GitHub says "Can't reach", never "GitHub down"; one failure to one host is one error
  record.** It names the repos that met it and closes once the host answers.
  Why: the chip said "GitHub down" all night while the VPN was off, and the log held one record per repo for one
  cause.
- **A check that runs 10 minutes awake, unpaused, is saved and restarted by the watcher itself.** It writes where it is
  stuck (every thread's stack, the commands it started) to `watcher-stuck-<time>.txt` in the state folder. It also
  writes one actions.log line and one notice ("Watcher restarted: no check finished for 10 min; stuck in <place>"). It
  ends the commands and the process. The next start of the tick checks again. A slow check that ends inside 10 minutes
  is left alone. The maintainer, 2026-10-27: "queue both, and the watcher hang" (bin/stuckwatch/).
- **A check gives up on a host at its first network failure; the chip says "Stopped" only when the watcher is not loaded
  or no check started 5 min after one was due.** The first call of a check to each host waits 10 s at most. After a call
  that cannot reach it, the check's other calls to it fail at once with that error. The next check tries again. A check
  that runs long says "Checking… slow". Why: the maintainer: "what is happening to the watcher, why is it stopped?".
  With the VPN off every call waited ~2 min, one check took 20+ min, and the chip said Stopped while the watcher ran.
- **No network is a pause, not errors.** The first failure of a check that can't reach GitHub pauses PR Watch. Such a
  failure is a timeout, DNS, a refused or reset connection, or an HTML page where JSON was due. Claude's servers not
  answering a failed login check pause it too. Checks, reviews, rebases, Auto-fix sends and the update check wait. The
  update check's failure alone pauses nothing, because the releases' host need not be a repo's. One line says it:
  "Paused · can't reach GitHub since 12:36". It is one info record per place, never a notification; no other failure
  that means the network is written while paused. The health check asks every 30 s. Green (GitHub, and Claude's servers
  while it waits for them) ends the pause, closes those records and starts a check at once. A review the drop cut off is
  paused as Pause pauses one and goes on first, in its own session. Its lock on others' PRs says "paused: no network".
  Time the Mac sleeps or PR Watch is paused does not count toward a review's time limit. There is no Pause button, and
  Manual stays the only off switch. This extends the two rules above, and their record is now the pause's one record.
  What shows and the record wait until the pause is a minute old (from its "since"). This holds for the header line, the
  amber banner and the cover. It holds too for the menu-bar panel's line and icon, Health's lines and the info record in
  Errors. A drop under a minute shows nothing and leaves only its actions.log lines; the pause itself still begins at
  the first failure. A fix session's push, reply posts or description edit that fails on the network says so
  (`net-failed`), sets no wait mark. It is told once to finish it when the health check is green (2026-10-27, six fixes
  unpushed all night). Then (2026-11-14 12:01): with no network the words are "Can't reach GitHub · VPN?", with "since
  12:36" at the end. They replace "Paused · can't reach GitHub since 12:36" above. Why: the code and the accepted panel
  already say it so. The maintainer, "your picks" to [app-ux-3]. Why: the maintainer, 2026-10-06: "if connection
  disappears assume it's paused, to avoid a multitude of errors", "resumed automatically if healthcheck is green",
  "operations that don't require claude let them finish", "what if mac goes to sleep". errors.log after a few VPN drops
  held 1666 "Can't reach" hits and one record per repo and path. 2026-10-15, after 37 s and 45 s VPN drops each showed
  the banner, the cover and a record: "AGAIN I just got my laptop out of the backpack". Then "ok" to showing "Can't
  reach GitHub" only once a drop has lasted a minute. A shorter one shows nothing.
  Then (2026-11-14 20:05): with no network the grey cover sits on the PR cards only. The Review queue stays live, so
  its Pause and the running card's Stop can be pressed. The running card gets Pause beside Stop. While the cover
  stands, Pause is on the queue row. Why: those buttons are PR Watch's own and need no GitHub. The maintainer picked
  this as drawn in [app-ux-7] (`dev/topics/images/app-ux-fixes-mockup.png`).
- **A comment of yours that someone else resolves is a change: the PR needs a pass.** The card says who resolved which
  file's comment. Why: resolving is how the author overrules a finding. Without a pass nobody checks what is left, and
  the PR waits for an approval that never comes.
- **The review never waits for CI.** It posts its verdict as soon as the review is done; it waits only for what it runs
  itself (its own workflow, an architecture check). A check already red when it posts is read. Red for the PR's own code
  is a finding. Red for infra is one line in the approval. The repo's Stale main check red is one line in the triage
  note. `approval_skip_checks` no longer changes anything. Only the approval waits, for the branch's update, never for
  CI. While the PR conflicts with main or its Stale main check is red, end-pass posts the review and the triage note
  ("Approval after the branch is updated (…)"). It posts no approval and no change request. The pass after the update
  checks only the rebase and the resolution when `git range-diff` finds the PR's own patches unchanged. Why: the
  maintainer: "don't wait for CI ... you don't own the CI, don't wait on it"; a pass sat for many minutes on a queued
  security scan. A required check that goes red blocks the merge by itself. The approval: "the bot approved changes even
  with conflicts which is stupid, cause after rebase the approval will be dismissed".
- **Manual means no PR check by itself.** With Manual (`check_interval: 0`) only Check now checks PRs, none at login, at
  install or on Power on. What it finds is handled as usual (notifications, automatic review). Updates still run on
  their own schedule. Why: Manual is for people who want the watcher quiet until they ask. A check at login or on Power
  on would send notifications nobody asked for. Then (2026-11-08): the flow watch raises nothing while Manual is on (the
  maintainer, 2026-11-08 14:35, topic fixing-again-146). It counts no lateness for a PR state then; after Manual ends
  the whole time in the state counts.
- **One way to stop the automatic checks: Manual. Pause is gone.** Manual is the picker's "manual", no button of its
  own; going back is picking an interval, which checks at once. Its status reads like every mode's, with the last
  check's result and age ("OK · 14 h ago", "no check yet"). It has a still hand in place of the ring, and the picker
  says "manual". A pause an older version left is Manual after the update. The dashboard, an update or Install move it,
  and until then the watcher counts it as Manual. It is said once on the page, with its old interval one click away. The
  menu-bar icon shows Manual only dimmed, no badge (the plainer of the two). Why: the maintainer, on Pause turning Check
  now off and silencing critical notifications: "seems like pause was just a way to stop autocheck, extra stuff that it
  does, I don't remember asking", "I wonder if we need pause and manual together", "I don't remember asking for pause
  having a timer", then "I like manual cause it implies something, that the user should press the button, but pause
  doesn't do this, it's vague, unclear what can I do as a user when I paused and what is happening when I pause"; and
  "what if we make manual part of the picker". On the status's "Manual · press Check now · last check 14:41"
  (2026-10-10): "press check now seems redundant, I mean look at this [OK · 52 s ago] this has just OK and a timer"
  (specs/manual-status-accepted.png).
- **Every control shows its change on the page at once; Power on and an interval picked in Manual start a check at
  once, as Check now does** (also outside the working hours). Manual: Power on starts none. The server's answer
  carries the state after the change.
  Why: the maintainer: "I press resume, nothing happens ... and then it's resumed" (said of Resume, which is gone);
  the next check would have come an interval after the last one.
- **The interval counts from the end of the last check; checks never overlap.** The next check starts
  check_interval seconds after the last one ended. Check now pressed while a check runs waits for it, then checks
  right after; it never stops the running check.
  Why: the maintainer: "make sure the new countdown starts after the check is finished, to avoid parallel checks
  overlapping because a check took more than a minute".
- **Manual stops the PR checks, never updates.** In Manual the watcher still looks for a new release every
  `update_check_interval` (a failed look again after 30 min) and, with auto-update on, installs it. Manual stays
  through the update.
  Why: an update posts nothing on GitHub; an install paused with auto-update on stayed 17 commits behind.
- **Shut down stops everything; Manual stops only the PR checks.** Shut down takes the watcher out of launchd (disabled,
  so it stays off after a login or a restart) until Power on. Meanwhile there are no checks, no reviews, no updates. It
  always asks first (with a review running, let it finish, or stop it). The dashboard stays up, so Power on is always
  there. The power button is an icon alone. It is red while it runs (a click shuts down). It is green while shut down (a
  click powers on, without asking). It is also green when the watcher is not loaded, because Power on loads it. The
  control bar reads Check now, the picker, then Power alone at its far right (see "The header holds the status"). An
  update or a Settings change keeps it off; Install turns it on. Off by choice is never an error. Why: the maintainer:
  "I want a power up / shut down button for the watcher"; Manual keeps updates going on purpose, so "off" needed its own
  control. The look: "red to shut down, green to power on, and it should be a button not just an icon", "no need for the
  text on the shutdown button", "need a confirmation dialog on shut down". The place: "put the power button to the
  right".
- **Every destructive button looks like Power while it runs: red words on the soft red fill, a red border.** One rule,
  `button.danger` in common.css; the power button carries that class. Link buttons and the panel's question rows keep
  their own look.
  Why: the maintainer, on the Shut down dialog's button: "this shut down should have the same style as the power off
  button".
- **Quit stops everything; opening the app starts it again.** The app's Quit (⌘Q, the menus, the panel, a logout) is
  Shut down marked "quit". Every review session and the timer end, the dashboard stops, then the app quits. A running
  review is named first (Quit / Cancel). Opening the app (by hand or at login) powers it on, unless you had pressed Shut
  down before: that stays until Power on. An update's relaunch and an uninstall keep their own paths; a checkout without
  the app is unchanged. Why: the maintainer: "quit is dangerous, it should shut down everything on quit"; the watcher
  went on checking, reviewing and updating with no icon left to show it.
- **Grey cards always say why, in a line over both columns** (PRs, Repos, Recent), blurred under it. They go grey only
  when something is wrong, never for a check that runs. Wrong means the check could read no repo (with Retry, which is
  Check now). It also means a server that restarts or stopped, an update installing. The header, the controls and the
  tabs row stay usable; the line goes the moment fresh data comes. A check that runs is said by the chip alone; a page
  shown again keeps its cards sharp (the panel and the phone alike). Why: the maintainer: "why is the app grayed out
  sometimes ... nothing says anything is wrong", "want some kind of overlay spinner with something written for clarity".
  Then: "it is only in the column with PRs, other elements are affected as well, maybe it could cover them all, blurring
  background instead of card". Never for a read that runs: "github sync is getting so fucking annoying, everytime I open
  the app it's blurring my UI, shouldn't it have been one call with check?" (2026-10-06: the cover sat over the cards
  for the ~15 s of the read each return to the window started).
- **One reader of GitHub: the watcher's check; the page draws what the check read.** The check reads everything the
  cards need (the checks' pills, locks, change requests, behind main, My PRs) once, right after its look at the repos.
  It writes the cards to `<state_dir>/dashboard-cards.json` whole (`bin/cardread.py`). The page draws them the moment
  the file changes (the event stream's "pr"). The dashboard never reads GitHub for the cards, only for what a press
  needs at once (Approve's head, Review now's PR, Rebase now's facts). Check now refreshes everything; "data from" is
  the check's time; in Manual the cards are as of the last Check now. The check is the one place that decides. The
  dashboard queues no review by itself. It asks GitHub for each thing once. The cards take the reviews the look read
  (counted from the look's start). The CI checks of up to 10 PRs come in one GraphQL query. The look reads its PRs side
  by side (8 at once), stopping at the first failure as one after another would. Why: the maintainer: "what is reading
  github and how it differs from check? isn't check reading github pr states?", then "ok" to one reader. Two readers
  doubled the GitHub calls. They gave two moments of truth. The page saw a new PR of yours 2.5 min before the check.
  "Review now" showed for a review already on its way. They also gave two words ("check" on the chip, "Reading GitHub…"
  on the grey cover). Then the full-suite item (2026-10-06): a check read each PR's reviews twice and sent one GraphQL
  query per PR (each counted against GitHub's limit). A look read its PRs one after another. Together that was 108 calls
  and 4.4 s for a watcher cycle in the tests, now 83 and 3.0 s. Then (2026-11-09 16:35) before a write, the owner reads
  the target as it is now. What a person did by hand wins. See "No outbox: the door is the outbox, and a write that
  waits is a state of its owner's machine".
- **Every time on the pages reads the same way: "14:41" today, "yesterday 14:41", "Sat 14:41" within a week, then
  "26 Sept 14:41".** 24 h, whatever the Mac's language. The dashboard's `when()` and `prwatch.when()` (the setup page,
  the Health lines, notifications) keep the same rule.
  Why: a bare "09:53" hides its day; the maintainer read a time two days old as one from this morning.
- **Every span reads s, min, h, d, then w: weeks are the largest unit.** "42 s", "25 min", "3 h", "2 d", from 7 days
  whole weeks ("18 w"), never months or years; rounded, never "60 min", "24 h" or "7 d". The dashboard's `span()` and
  `prwatch.span()` (the setup page, the Health lines, the reference repos) keep the same rule.
  Why: the maintainer, on "CI red · 126 d": "more than 24h 1d, 7d - 1w, max in weeks, months are variable, don't want
  to mess with calendars".
- **The chip never hides its state.** Manual and Off always say it with its real time ("OK · 2 d ago", "Off since Sat
  03:11"). A page with old data adds "data from …" next to it (the cards' time, only when the check could read no repo:
  "Grey cards always say why"). One that lost its server adds "page not updated since …". Why: in Manual the chip said
  "data from 09:53" (the page's own last read) while the last check was two days old.
- **The working hours are the whole checker's, and optional: off (a new install's default) means always working.**
  A switch (`working_hours.on`) next to the hours, in Settings and in the setup. A config with hours saved before the
  switch keeps them on. Off keeps the times for when they go on again. On: default 08:00 to 19:00 local time; the same
  time twice means all day. Inside: checks every interval, notifications, automatic review. Outside: a slow check
  (`after_hours_interval`, default 1 h; the check interval's values, 1 min too; in Manual, only Check now until the
  hours start). It queues reviews for the morning, with no notifications but critical ones. The switch and the times
  live in the chip's check menu ("every 1m ▾"), not the controls row. On, it has an "inside" and an "outside" list and
  the pill says "every 1m · 08–19". Outside the hours the pill says "after hours · every 1h" with a moon, and Automatic
  review's line says "waits until 08:00". Manual, Check now and updates keep their own rules. Why: the maintainer: "the
  time interval we set should be for the whole checker, I don't need checks every minute after hours", and chose a slow
  check over none. Then: "working hours is quite limiting, I want it to be optional, if off then always working", and
  "setting a hard limit of 5 min is arbitrary ... maybe we can reuse the same interval picker that serves two purposes".
  The menu: "all those toggles in one row is a bit confusing and when I toggle off working hours it just says "always"",
  "not immediately clear which toggle is which"; of three looks the maintainer picked the check menu.
- **A PR whose event came outside the working hours gets its background pass when the hours start**, one at a time,
  smallest first. Its size and the daily limit are checked then, and it is counted then. Why: outside the hours
  automatic review is only paused, not off; a PR opened at night still needs its review in the morning.
- **No PR waits forever behind smaller ones.** A PR in line for `auto_review.max_wait` (default 15 min; 0 means smallest
  first only) goes ahead of the smaller ones, oldest first. Review now still goes before it, a retry after its time
  limit still last. Its wait counts from its first time in line (a newer event does not reset it), and only while it
  could start. Not outside the working hours, not while it waits for its author. Its card says "waited 18 min, goes
  first". Why: the maintainer, on a 516-line PR in line for 28 min while a 15-line one and private reviews went ahead:
  "this is waiting very long time".
- **A pass stopped at its time limit is tried once more by itself; a second stop there, or a Stop you press, is not
  tried again: Review now on its card, or its next event, starts another.**
  Why: a stopped pass left its PR with no way back but a new event. A pass that hits the limit twice will likely hit it
  again, and each try uses usage.
- **A pass that meets the Claude plan's limit ends at once and waits for the reset; that is no try.** Claude Code's own
  answer ends it as a stop does, taken from the last line of its session's log, else of its screen. Its lock is
  dismissed, saying it goes on after the reset, in UTC. It goes back in its queue at its place. No pass starts until the
  reset it named, or for 1 h when it named none. Review now waits too. One plan per Mac: one hold for every queue. An
  answer read after its reset holds nothing. One Errors line per reset, marked recovered at the reset. The page grows by
  about 0.7 KB for the words on the card, the queue's row and Review now's answer. dashboard_bytes is raised by that,
  and by the 0.4 KB My tickets' status colours added without a raise (fe64084b). Why: the usage tab's design review
  (2026-10-13). Such a pass sat until its time limit, and its one more try stalled the same way. Meanwhile a teammate's
  PR stayed locked "Reviewing". Claude Code answers nothing before the reset.
- **What you press runs now; the working hours only pace what runs on its own.** Review now, Check now, Approve, Power
  on, Stop, Close and Update are never held or put off by the working hours. The hours pace only automatic work (passes
  from events, notifications, the slow after-hours check). A limit that does apply to a press says so at once on the
  card, with its reason; never a silent "starts at 08:00". Review now and Build it wait for the Usage tab's limits too
  (below), and say which limit holds them and until when. Why: the maintainer: "so I'm a hostage of working hours", then
  "do you see the problem with working hours having the last say?" (Review now queued a pass "at 08:00" for a PR already
  approved at its head).
- **Review now is always there and runs a full review, on others' PRs and on yours.** Every PR card (each repo's tab,
  All, My PRs, the panel's rows) has Review now while no review of it runs or waits. Then it shows Queued, Go first or
  Stop, as before. It is also there on a PR reviewed at its head with nothing new since, while background reviews are
  on. In My PRs it is greyed while they are off, its reason on hover. A "Starts by itself" card has none, as before. A
  press is a full review, meaning the whole PR and its ticket as a first review (`start-pass --full`). On yours it is
  the full private review, the ticket's table made again. On others' PRs the skill's rules for earlier comments stay (a
  resolved thread is never raised again, old comments kept honest). On yours, findings marked Done or Not relevant stay
  settled. The queue entry keeps "full" through a newer event, Go first and its retry. Go first alone stays a recheck,
  as do the passes that start by themselves. It goes ahead of the PRs that only came in, in press order, at any hour. It
  is within the size and daily limits and counts toward the daily one. A limit that stops it says so on the card at
  once. Before it starts, the start step asks only that the PR is still open and one to review, not that something is
  new. A check that finds nothing new keeps it in the queue. Then (2026-10-22): on an opened card of others' PRs the
  button says only "Review now", never "· comments only". The words "comments only" show once, in the card's review
  line, and its tooltip keeps "Comments only: no approval, no change request". Why: the maintainer chose mockup B,
  2026-10-22: "b" (`dev/mockups/review-band/b.png`). Why: the maintainer: "I want a review button everywhere, so that I
  could manually trigger a full review, for others' and mine PRs, on the PR card". It replaces "Review now follows the
  rules of an event" (only a PR with something new since its last pass), whose limits stay. They keep automatic review
  within a usage plan, and the button is not a way around them.
- **A card in line has Go first: it sends that PR to the front, as Review now would.** Only while every worker of its
  queue is busy (and in Manual or after Shut down, where nothing starts it by itself). A PR a free worker takes has
  none, and the panel's row says "starting". Several go in press order. The pass that runs is stopped only by your
  answer to the question below (it pauses, never ends). `review-now` / `review-mine` on a PR in line do the same ("moved
  to the front"). A retry after its time limit still waits last, unless Go first sends it. Why: the maintainer, on a PR
  waiting 28 min in line: "do you see a button there saying review now?" (none, and the command answered "in line
  already").
- **A PR you send to the front of a full queue asks how; Pause frees a worker and the paused review goes on next.**
  Go first, Review now, a drag (or Move up) to the top, the panel's row and Resume, while that queue's workers are all
  busy: "All 2 PR-review workers are busy. Start web #78 now?" The first choice is "Pause <the review that started by
  itself last> and start it" (focused; when you asked for every one that runs, the one you asked for first). The second
  is "Add another worker and start it" (the raise ▲ asks for, with its quiet time; past 4 the workers' question still
  comes, with its cost). The third is "Wait at the front" (as before; Cancel too). "Do this every time" keeps the answer
  (`auto_review.when_busy`: ask, pause, add, wait); Settings › Reviews changes it back. Each running row of the Review
  queue (and the panel's row) has Pause (Esc in its session). It is never used during its own start or end step (it
  lands right after). The window, the session and its work stay. Its worker takes the next queued PR at once. The paused
  row says "paused at 19:12 · goes on next, in its own session" in amber, with Resume and Stop; its card "Paused · goes
  on next" with Go first and Stop. Once what took its worker has started (or needed no review), it goes on first at the
  next worker of its queue that comes free. It also goes on at Resume (pr-watch types "continue" into it). It never goes
  on in the worker its own pause freed. A PR you send to the front after its pause (or its Resume) goes before it, and
  still asks. Paused by hand with nothing queued, its worker stays free and it waits for Resume or the next review of
  its queue to end. No Pause while a review may wait at a question (Esc would answer it). Paused time does not count
  toward its time limit. On others' PRs its lock stays, saying "paused: another review went first" (or "paused: its
  worker was freed by hand"), so nothing merges half-reviewed. Only a press pauses; an event never does. Every mark of
  the queue's rows (place, spinner, pause) sits in one 18 px column, centered both ways. The pause mark is two bars, 10
  × 12 px, in amber. The page grows by about 10 KB (the row and question modules, their style and words).
  tests/architecture.json's dashboard_bytes raised. Why: the maintainer: "moving an item higher in the review queue
  should pause the currently running worker and start a new worker for the higher item", then "if a job in the queue has
  no free worker to pick it up, and automatically it started reviewing a less important PR, and I have a more urgent PR
  to review, should I say 'sorry, my app decided that it is not your turn'", "we could also have a dialog providing
  options of handling this situation, for example pause or increase worker by 1" and "now that we can do it, I think a
  button somewhere in the queue on the job should be there, for pause". The rule of the working hours, "what you press
  runs now", goes for work already running. Look: specs/workers8-accepted.png, columns 3 ("lgtm") and 4 ("I like it").
- **You can put the review queue in your own order: drag a row by its handle, or Move up / Move down.** Your order
  wins over the automatic one (also over a long wait) for the PRs you placed. A PR that comes in later goes after
  them. Review now and Go first still send one to the very front, out of your order. The running pass does not move.
  Your private reviews stay after the others' PRs, each group in its own order. Reset to automatic order forgets it.
  While you have an order, a row that cannot start yet shows "–" in place of its number.
  Why: the maintainer: "I want to be able to drag items in the review line and reorder them as I wish".
- **What waits for a review is the queue: "Queued", "Review queue"; never "line".** A card says "Queued · 2nd",
  its button "Queued"; the panel and the dashboard say "Review queue" and "Nothing queued"; answers say "first in
  the queue". "Line" stays only for a line of text. The decisions above keep the words as they were said.
  Why: the maintainer: "in line should be queued", then "gotta replace line with queue i think everywhere for
  consistency".
- **A pass starts only if its switches say so at that moment; Review now starts also with a switch off.** The start
  step reads config.json again just before a pass starts, and the watcher reads it again when it writes an event
  line. Switching Auto review off (a repo's, My PRs', or all) takes those PRs off the line at once, never a running
  pass. Each settings.log line names who wrote it and the old and new
  value. The switches are rules (next to "Settings resolve per repo and author"). They are judged for each PR's author
  (`bin/autotakes.py`: the queue entry's author, else the cards' `authors.json`). A switch off leaves the PRs a more
  specific rule turns back on, in line and starting. Since 2026-10-08 the Automatic review switch off is Only when you
  ask for everyone, so a Review now runs with it off too (`background.active(asked=True)`). Shut down still
  stops one. On Not reviewed it runs Comments only.
  Why: the maintainer: "why did autoreview start in auth?" (a pass started a minute after auth's switch went off,
  because the check had read the settings before). The repo switch is for the passes that start by themselves.
  A Review now is asked for.
- **A session's terminal is your own (`prw attach`); the page only watches it, as HTML, also from the phone.** Never
  through the phone's address; every terminal request needs the token and the page's own Origin; the page names the PR,
  never the session. Esc and Tab in the terminal are the session's. Closing it detaches: the session goes on.
  Was: A review session's terminal opens only in the page on the Mac itself.
  Why: typing into the session can run anything its allowed list lets it run; the queue item asked for "localhost
  only, token required, Origin checked on every terminal request". Claude Code uses Esc to interrupt.
  Then (2026-10-27) viewing is not typing. Any session PR Watch runs in its tmux can be watched view-only, also
  from the phone. No keys are sent. A snapshot comes every 2 s while open. Every session mention in the page is one
  link part (`ui/sessionlink/`, given the session id). It opens one viewer in the side column, where the chat opens
  (look A of `dev/mockups/session-view/`). On the phone it is a bottom sheet. An ended session shows its last screen,
  greyed. On a card row a click on the name opens the screen. The row's menu moves to a small ⌄ beside it.
  Typing stays in Open terminal, on the Mac only. Why: the maintainer, "I want to be able to click on any session
  mention and open a tmux view in UI view-only", "a generalized component … single point of truth"; picked A
  after the argument (rows and screen side by side), "Yes, view-only on the phone".
  Then (2026-10-29): typing moves to your own terminal (`prw attach`), and the viewer shows the screen as HTML
  ("Sessions run in `prw host` and open in your own terminal").
  Then (2026-11-08): the viewer opens in a big dialog, not the side column (the maintainer, 2026-11-08 13:12: "a pop-up
  window for readonly session view would be better than showing it in the sidebar, kinda crammed in there"). It is
  about 80% of the window's width and height, with the page dimmed behind it. ×, Esc and a press on the dim area close
  it. Focus goes back to the link. Under 820 px it stays the bottom sheet. The side column and the ticket chat stay;
  they no longer close each other. Was: the viewer took the side column's place, look A.
- **A done review's open session is ended by "End session", never "Close".** Hover: "The review is done; this ends
  its session early. Nothing changes on GitHub." On its card, its panel row and in its terminal (whose Close only
  closes the terminal); a recheck running there gets Stop, which asks first.
  Why: the maintainer (2026-10-03) agreed that "Close" on a card whose review is done read like closing the PR.
- **A private review with nothing left to answer ends its session by itself. An idle finished review holds no worker,
  and a new push closes its PR's old review session.** A pass of your own PR whose card is
  clean (nothing found, or every finding fixed or marked) ends at the review timer's next turn. That is within a minute.
  One with open findings stays `stay_open_minutes` as before and ends once its last finding is marked (at once for a
  mark on the card). It waits while someone has its window open (its terminal). It also waits while a question of your
  session waits for its answer (bin/thread/). Its time open counts from your session's last message to it. One after
  it ended reopens it with its memory (bin/threadreview.py). The card then says "session ended:
  nothing to answer", with Reopen terminal. actions.log names each end of a finished pass's window and why
  (bin/sessionend.py). Other people's PRs keep their time open, because a pass ready for your approval may be asked
  why. A short pass of its PR in line closes an idle window early. It does not close one someone has open, one that
  owes your session an answer, or one your session wrote to since its pass ended.
  Why: the maintainer: "I wish to automate what can be automated ... I don't want to maintain two windows, intellij
  and pr watch UI, making sure I don't forget to close a session or whatever".
  Then (2026-11-03): an idle finished review holds no worker, and nothing else limits sessions, as the workers entry
  says. A new push closes its own PR's old review session. It never closes one someone has open, one that owes your
  session an answer, or one your session wrote to since its pass ended. Was, at 17:04 that day, a review waiting for
  a place closed a finished review's idle session and took it. A limit of 4 live sessions held them all. Before that,
  a finished review kept its place until its time open ran out. Why: on 2026-11-03 auth #282 waited from 15:39 to
  16:27 with "0 busy". Idle finished reviews, a fix session and a plan session held all 4 places, and orders #176
  waited on its own finished session. The old app closed them (bin/reviews/launch.py:107-108). Item:
  rust-review-queue-places.
- **A review's window never closes while it owes your session an answer; one that closed anyway is reopened.** Owed:
  your session's question on a finding open now that the review has not answered (talk.json; the answer clock's
  own). Its window, its pass's or a reopened one, stays past `stay_open_minutes` until it answers or the finding is
  marked. A new pass of the PR gets the question in its start lines and answers it first. A window that ended
  owing one (Claude Code quit, the Mac slept) is reopened at the next check with that question. This happens at most
  once per 10 min (bin/reviewowes.py). A window you end (End session, Stop, End it) owes nothing it was asked before.
  An update, a shut down or the app's Quit is not your choice. The Sessions sheet never calls a waiting window rogue.
  While it waits, its card and its Sessions row say "open until it answers your session", never a time
  (sessionend.closing()); a time they say counts as its close does. The page grows 81 bytes: `dashboard_bytes` raised.
  Why: the maintainer (2026-10-08), on a PR where your session's answer was typed into the review's window. A
  description pass then started there and never saw it. The window closed after its 30 min. His words: "I see yellow
  and red, and I don't see anybody fixing it", then "yes".
- **A closed review session reopens with its memory; a new head always gets a new session.** Open terminal on a PR
  whose pass's window has closed starts its latest session again (`claude --resume`). It runs in that pass's own
  folder, with the same list and hook. Reopen terminal is on the card. Nothing is typed into it. Its top line says how
  far the PR moved. The newer session wins. While a newer pass of the PR runs, is queued or ran since, the hook
  refuses every change from the reopened one ("close this terminal and reopen it"). Reading stays allowed. Export
  saves any session's history as Markdown, in code. One exception: the findings file of the push `threadread.py start`
  handed it, while it reads, whatever is queued (the queue waits for that reading). Start hands no push whose file the
  hook would refuse (bin/newerreview.py). A fresh window answering your session (its review's own could not come back)
  is newer than every pass that started before it opened.
  Why: the maintainer: "I want to be able to resume any session (under the hood) that had a terminal just by
  clicking open terminal, and if it was closed, resume it", then "the new session is priority, I want the session
  to check before making any changes if a newer session is active and inform the user, and suggest to close the
  terminal and reopen it", and "if the user needs the history of that old session there should be an export button".
- **A pass run on this Mac shows on its card from its own files, not from GitHub.** Its step, detail, action count
  and what it waits for come from the status file and steps.json the lock is made from. They are sent to the page the
  moment they change. A pass run by hand elsewhere shows from its lock on GitHub.
  Why: the maintainer: "UI was out of date showing your turn, and not showing same steps in sync with github lock
  progress"; the GitHub data is read at each check, the local files at no cost.
- **A reviewing card lists the review's six steps and what it did, live, from the pass's own files; a private
  review's too.** Under "Reviewing · 3/6 Code": each step with its mark (a check mark for done, a spinner, · for
  waiting, a dash for skipped). Each also shows what it does (for a skipped one, why) and its action count. Then "What
  the review did · N actions" folded, its rows (step, what, why, ×). A skipped step's bar segment is grey. When the
  pass ends: one line, "✓ Reviewed in 6 min · 6 steps · 61 actions" (for a skipped step, "4 steps done, 2 skipped")
  with "What it did" at its right. There are no step lines and no table until the PR's next pass. On a My PRs card it
  is the Review part's last line. "What it did" opens a panel over the page, as Logs does. It has every step on the
  left and the picked step's every row on the right, in the order they ran, bookkeeping faint, no "N more". Only that
  pane scrolls. The up and down arrow keys pick a step. The loop keeps the counts and rows in
  `<status>.steps.json`, `--final` the finished steps with every row (also with no lock). A private review has no
  lock. Self-start writes its status file and starts the loop with none (Lock, Comments and Verdict skipped: "a
  private review: …"). Its session may write that one file. Self-end keeps the finished steps. Nothing of it goes to
  GitHub. Mockup: `dev/specs/cardsteps-accepted.png`.
  Why: the maintainer: "it's also weird that I don't see the review steps in the UI except some colored pills", then
  "yep" to the mockup.
  The finished card's line and panel (2026-10-09), six step lines and a 4-column table of 61 actions on the card. The
  maintainer: "I still hate this", then A (mockups/reviewdid) and the panel D (mockups/whatitdid3): "I wanna be able
  to see all the steps if I need to, no more and N ... more". The page grows 13 KB (the panel, its CSS, the card's
  line): `dashboard_bytes` raised by that much.
  The window keeps every run of the PR (`bin/reviews/runs.py`, one file per run, 200 per PR at most) and picks one from
  its header. It opens on the newest run with findings (2026-10-21, "yes, queue it"). `dashboard_bytes` raised again,
  to 1,162,858: about 6 KB for the dropdown, its CSS and its tour stop, the rest what earlier items had added. On a
  phone the pick is the system's select, the one exception to "every select
  is ours" (`test_no_list_of_the_systems_is_left` names that file).
  Then (2026-10-22): on an opened card of others' PRs the finished line and the stages' result merge into one review
  line, "Approved · eae8a23 · yesterday 11:17 · 3 min, 4 steps, 26 actions". Also "What it did ›" moves into the row
  of links under it (Review now, What it did ›, ⋯). A running review keeps its step lines; My PRs cards keep theirs.
  Why: the maintainer chose mockup B, 2026-10-22: "b" (`dev/mockups/review-band/b.png`).
  Then (2026-10-26): a running card's byline says only "Reviewing", and its step list's running row says "working"
  with no count; see "A PR card shows its review's stages".
- **A pass of this Mac that ended after its card's GitHub data was read wins over that data**: no Reviewing now, no
  step. The next check reads GitHub again (not in Manual, while shut down or outside the working hours, because those
  keep their own rules).
  Why: the maintainer: "review done, 2/6". A pass that ran its last steps in under 2 minutes kept the step its lock
  had at the last read, next to "review done".
- **A pass never starts for a head already reviewed with nothing new since.** The watcher reads the PR's mark
  again just before it reports an event. A background pass checks the PR again just before it starts. One
  already reviewed leaves the line with one line in the actions log. Review now is the exception. It is a full
  review, as its rule above says.
  Why: the maintainer: "why are we reviewing again? did the checksum of the branch change?". A check that read the
  marks just before a pass saved its own reported the push again. A second pass approved the same head.
- **Another reviewer's approval with no text is not news; a pass that ran to its end always records its mark.** An
  approval with no text and no inline comments makes no
  event, no pass and no "replied" on the card. It is asked once, by the review's id. So does one GitHub dismissed
  since. One with text or comments, or a change request, still does (bin/reviews/passmark.py). A pass at a head
  already reviewed is for what came since, not a duplicate (start-pass says `since:`). It ends as usual and marks,
  also when it found nothing new, so the mark's time moves. `--no-mark` is for an early stop only. End-pass refuses it
  with a verdict or a triage note (or the status at step 6). With no verdict at the same head, the mark keeps what the
  earlier pass found.
  Then (2026-10-22): what lands during a pass is news after it. When a teammate commented, reviewed or resolved a
  thread between the pass's start and its end, the mark takes the pass's start (bin/duringpass.py). So the next check
  reports it and the recheck runs. With nothing, the mark keeps the end.
  Why: seen 2026-10-05 on a Comments-only PR. Another reviewer's bare approval started a second pass, which took the
  record of the head for a duplicate and ended with `--no-mark`. The card sat in Your turn with "<them> replied" and
  Review now, waiting on nothing. A press would have run a third pass that found nothing again.
- **A push to the head a running pass reads is never shown in the queue; it stays and runs only if that pass ends by
  itself with nothing recorded.** actions.log says "the running review already reads it". A pass that records drops
  it at its start. A Stop, a second time-limit stop or a pass that died takes it off too (not tried again). A newer
  head shows "again after the pass that runs now".
  Why: the maintainer: "why are duplicate jobs in the queue". Dropping the entry outright would lose the review of
  that push when the running pass records nothing (the watcher reports each head once).
- **A background pass waits only while the author is working through your comments.** A new PR, or a push, reply
  or resolve with none of your comments open, starts at once. It waits while some of your review threads are open
  and unanswered, and the author did something in the last `quiet_minutes`. Unanswered means no reply since yours,
  not resolved. The default is 5 and 0 means never. It starts once all are answered, after `quiet_minutes` with no new
  event, or at 3 × `quiet_minutes`. Review now and the one more try after a time limit do not wait. The daily limit
  still counts each event.
  Why: the maintainer: "need a smarter debounce, I set it to 0 now cause it kept PRs waiting, debounce only when
  there are unaddressed comments"; before, every PR waited 5 min after each event, also a new one. The first wait
  came from "is there a way to be more conservative on the token usage?" (three passes in ten minutes on one PR).
- **Your own PRs get a private review on My PRs: nothing of it goes to GitHub**. A rebase's push and its comment (by
  Auto-rebase or Rebase now, below) are exceptions. So is your session's push of the settled fixes with Auto-push
  (below). The review itself still posts nothing. No claim, lock, comment, approval or
  status. Its session may only read GitHub. That means gh pr view/diff/checks/list, gh run view/list and git's reading
  commands. No option of git that runs a command or writes a file is allowed. It writes only its findings into
  `<state_dir>/self-review/`. It takes the same limits, in a queue of its own (My PRs, below). With automatic review
  on and My PRs' Auto review on, every PR of yours is reviewed in private. My PRs' Auto review is next to the My PRs
  title and is on unless turned off. Off, none starts by itself and the queued ones leave, and Review now still runs
  one. A draft is reviewed too, and so are the ones open before this rule, once. Each PR is reviewed again after each
  push. Copy as prompt gives the findings as text for a session already open in that repo. It has no repo, PR or
  branch line, and no step before or after them (no fix, test, commit or push line). The card says, as a fact, that
  the next review starts after a push.
  Why: the maintainer: "a separate review page for the user itself, that won't display comments or status in the
  GitHub PR ... otherwise it would look like the user is leaving themselves comments"; then "I've already pasted the
  prompts into the session and fixed them, still shows old fixes" (the prompts said "do not push"); then "copy as
  prompt shouldn't instruct to do anything dangerous, it's up to the individual user's session", "should be neutral
  not commanding" (the prompts ended with commit and push). The line:
  "I don't want my PR to block PR reviews by making them wait their turn". Every PR, not only one reviewed once:
  "why are my PRs not being reviewed?" (three never had a private review). Its own switch: "need an autoreview
  toggle near auto rebase for my prs".
- **The first private review goes through the ticket criterion by criterion, critical first; style is never a
  finding.** It fetches the ticket and its parent (the jira-ticket skill's fetch, which takes one argument and only
  prints). It writes the "Ticket vs PR" table into its findings file. The table has each acceptance criterion met,
  partly, missed or out of scope, with where the code meets it and its test. The card folds it under the findings
  ("AC 6 of 7 met · 1
  partly"). Each finding is critical or minor, the critical ones first ("2 findings · 1 critical"). Critical: a
  criterion partly met or missed. Self-end refuses a table with one and no finding about its code. Wrong logic or flow,
  data loss, races and security are critical too. So is a log line's format, or a metric's name, type and labels, that
  differs from the ticket's (character for character). Minor: a description that misstates the code, the tests or the
  merge risk. Style,
  formatting, naming and wording are not findings at all. A recheck writes again only the criteria its change
  touches. No ticket named: the card says "no ticket".
  The criteria are only what the ticket (or, with none, its parent) lists as such, under any heading, never made up
  from the description. The card names them as the ticket does ("AC 2 of 3 met" for acceptance criteria, "Definition
  of done: 2 of 2 met" for another heading). It shows the ticket's numbers only when it has them (else bullets), each
  row in the ticket's words. It ends the fold "From ABC-4590 · Acceptance criteria". None in either: "ABC-4673 has no
  acceptance criteria · checked against the description". A recheck reads no ticket, so it keeps the heading and
  the "none"; only a pass that read the ticket sets them. The page grows by 2.2 KB for it (the rows, the source line,
  the line of none): dashboard_bytes raised by that alone. A criterion the ticket names by a word ("WARN log") keeps
  its words whole. Every row shares one label column, as wide as the widest label up to about 9em, 16px for numbers.
  The page grows by 1.4 KB for it (the shared column, its gallery states): dashboard_bytes raised by that alone.
  Why: the maintainer: "convergence is preferable, but I would hope all the critical issues related to the ticket
  would be caught in the first review run" (a criterion's gap on a PR of theirs came on the 4th pass). And
  (2026-10-03) "only logic and flow stuff ... log format matches the ticket requested format, as well as metrics, but
  other namings/wordings, not as critical". And (2026-10-10), on criteria the review had numbered or made up itself:
  "then maybe those aren't ACs, to not confuse them with ACs from actual ticket".
  Then (2026-10-22): no shared label column; part names are small headings over full-width content ("Cards are calm:
  each thing shows once, no label column, one click opens one thing", below).
  Then (2026-10-31): the Review button's count says "N of M met" on every card ("5 of 5 met"). It has no "AC" and no
  list name (was "AC 2 of 3 met", or "Definition of done: 2 of 2 met" for another heading). The list's own name stays
  inside the opened review, in its source line. It is built with the htmx cards after the switch, with its mockup then
  (app item review-count-n-of-m, parked). The Python page's criteria.js stays as it is until the switch removes it.
  Why: the maintainer, quiz "5 of 5 met". The same words on every card, never "AC" for a list the ticket never called
  that.
- **After the first private review, a pass on your PR is a recheck, as on others' PRs: it converges.** Self-start
  prints the head reviewed and the range since it (`git diff`, or `git range-diff` after a rebase). The pass reads the
  changed lines and the code they call and that calls them. It checks each earlier finding (fixed, still there, no
  longer true). It raises a new finding outside the changed lines only for a real defect (wrong behaviour, data
  loss, a race, security). One marked Done or Not relevant is never raised again. The card says "recheck since
  3b57126". The first review stays a full one. A full review comes back with Review now (Go first only moves a pass
  ahead). It comes back by itself when 40 % or more of the PR's lines changed since its last full review. GitHub's
  compare measures that when the head only added commits. After a rebase or a rewrite, it uses the changed lines that
  differ between the PR's diff then and now. A full review also comes back with a merge commit since the last review.
  It can hold any edit, and range-diff skips it, as for others' PRs. The range-diff of a rewrite pairs each commit with
  its old self (`--creation-factor=100`).
  Why: the maintainer: "how come in github it is easy to reach the nothing outstanding stage from the pr watch, but
  for my prs after I fix something it always finds something else to fix" (one PR went 2 then 3 then 2 then 0 then
  2 new then 0 then 2 new). And "I wonder if recheck rule is too limiting, hiding issues": the recheck reads the code
  around the change too, and a real defect is raised wherever it is. Then (2026-10-12, a bug): a rewrite was not
  measured. So trading PR 198's one commit went from +353 -299 to +41 -1200 and stayed a recheck. Git's default
  range-diff paired nothing, so the pass saw no patch diff.
- **Each finding's thread is pr-watch's: your session answers with one command, the review the same way, and the card
  shows it under the finding.** Channels retired (2026-10-06). The Claude session on the PR's branch answers a
  finding with `pr-watch-ctl.sh reply <repo> <pr> <id>[,<id>…]|all "<text>"` (bin/threadreply.py). It is named in every
  message pr-watch sends it. Run in a window pr-watch started, it is the review's answer. pr-watch keeps each message
  in `<state_dir>/talk.json` (bin/thread/, a feature) and gives it at once (bin/threadcarry.py). Your session's message
  goes to the review, typed into its window. The window is its pass's, open for questions. Else it is its session
  reopened with its memory, the message its first. Else it is a new session with its record (bin/threadreview.py).
  While a pass of the PR runs, the message waits for that pass. With nobody, or typed and not sent, the card says why.
  The review's message goes to your session through Claude Code's messaging, also with the PR's Auto-fix off (your
  session asked). One whose send failed waits for Tell again. It goes by itself once its session runs in a new window
  or you pick another session on the card. The
  review's answer goes to the session that sent the reply it answers (its process's Claude Code session), not to the
  one told. That holds while that one runs and takes messages. Else, or when its send fails, it goes to the one told.
  The card names that session under its reply. Under each finding there is one line per reply,
  "<who> · <time> · <text>", folded past 3 (newest last). Its text is as written (its lines, lists and code blocks,
  bin/thread/replytext.py). One past 6 lines is folded with Show all. A diff goes as a file (`reply … --diff <file>`,
  "-": stdin), kept beside the text and given whole to the other side. It is shown, like one pasted in the text, as one
  line "staged diff · 2 files, +6 −0 · Show" (your session's; the review's says "diff"). Waiting means a question. A
  reply that asks something (a question, a request, "fixed locally") waits for the review's answer, and its finding
  says "waiting for the review's answer since 22:27". Once late (5 min), it says why ("the review's session runs but
  did not answer (busy): Open terminal shows it"). "noted, ready to push" asks nothing, so nobody waits. The review
  runs the reply and its marks itself, in the turn the message came, and never asks in its window (nobody reads it). A
  finding still waiting while the review's session is idle with a question as its last words shows that question at
  once: "the review asks: <its question> · Open terminal to answer it". The file core/sessionfile.py reads it from its
  Claude Code log. The card never says "did not answer". Gone: channel files, join, watch, leave, close, acks, the
  registry, `channel_hours`, `auto_review.open_channel`, the channel box and its sides line, Open channel. The first
  update without them closes each channel an older version opened, with a last message in it saying why
  (bin/skills/channelsgone.py). A PR's threads go
  when it is merged or closed. Only on the Mac.
  Why: the maintainer (2026-10-05): "so channels are not a part of the pr-watch anymore? will you cleanup?", "what
  do channels do then if we found a solution without them?"; (2026-10-06) "2. works I think" on telling the session
  on the PR's branch, then "yes queue it" to these changes. No channel box, no Open channel, no join line. Each
  finding's thread under it. Send to channel becomes "Send to my session". A channel needed a side that "listens",
  through a Monitor, which Claude Code ends after 30 min at most. And "noted, ready to push" once raised a false "no
  answer from review" alarm.
  2026-10-07: a review agreed with a fix, then ended its turn with "Send it to <session> and mark f1?" in its own
  window: no reply, no mark, and the card said "did not answer (idle)" for good.
  2026-10-07, PR #74: your session's reply pasted its whole staged diff and the card showed it as one paragraph,
  several screens long (the maintainer: "this doesn't even fit in my screen").
  2026-10-08, PR #90: one session replied while another was told. The review's answer went to the one told, which
  ignored the PR, and the card named the wrong session. The maintainer: "yes" to the answer going back to the session
  that sent the reply.
- **A finding's replies are its thread; one message in it is a reply.** Every word on the page, the tour, the docs
  and the code's own names say so. Examples are bin/thread/, bin/threadreply.py, dashboard/threadcard.py and
  `pr.thread` on a card. "talk" is gone. Saved data reads as before. The files keep their names
  (`<state_dir>/talk.json`, a push reading's `<pr>.talk.*`). The reason is a pass running across an update on the
  version it started on (bin/jobfiles.py). It still writes talk.json at its end. A reading begun before it reads on. A
  reopened window's flag is `"thread"`, and `"talk"`, as an older version wrote it, counts the same. A review window
  left open across the update cannot answer (its allowed list names the scripts as they were). It closes after its
  time open for questions, or with End session, and the next reply opens it again with the new names.
  Why: the maintainer (2026-10-06): "is "talk" really the best professional term for what we're doing in pr watch?",
  then "ok" to "thread", GitHub's own word (a review thread), and Slack's.
- **Auto-fix is per PR: a switch on each My PRs card, with its Auto-push beside it, shown on every card (with nothing
  open too) while Enable Auto-fix (next to Auto-rebase on the My PRs title) is on; both off for a new PR unless its
  ticket was started Fully automatic (below).** `auto_fix.on` is Enable
  Auto-fix: it sends nothing itself. A PR's own Auto-fix turned on sends that PR's open findings to the session on the
  PR's branch at once (below). It is kept in `<state_dir>/autofix.json` (bin/myprs/autofix.py), and each flip is a
  settings.log line. None marked Done, Not relevant, Left as is or fixed locally are sent. While its review runs, or
  with nothing open, only the switch moves. Then each new wave of that PR goes by itself. The card's status line says
  "sent to API-12 at 12:41". Enable Auto-fix off hides the switches and stops what they send. On again, each is as it
  was left. The session fixes them in your checkout and runs the repo's tests. It stages the change (git add), says so
  to the review with the staged diff, and stops. It makes no commit and no push of its own. Once everything is settled,
  the PR's Auto-push (on by default, beside its Auto-fix) tells the session to push them in the PR's one commit (below).
  Off, they stay staged for you. Off: pr-watch tells that PR's sessions nothing by itself, no message and no hook line
  ("Auto-fix off for this PR: nothing is sent by itself" on its telling line). So you read a wave and mark what you do
  not want first. Send to my session on the card is yours and still tells the session on the branch. That session lists
  the findings and asks you before it changes anything. Not in the menu-bar panel, not on the phone.
  Why: the maintainer: "I want an auto-fix toggle if it is going to fix review findings automatically", "no no push,
  just staged" (both stay yours, as with any change in your repo; replaced by Auto-push, below, 2026-10-07). "just
  making sure Auto-fix covers the messaging part, if it's off no messaging, if it's on, fixing found issues
  automatically". Then, after every new wave went to the session at once: "autofix should be per PR, a button maybe,
  and the toggle should Enable Auto-fix, so that I would have some time to review the findings, maybe make some
  decisions on some of them, dismiss some of them", "I think the button on the card should say Auto-fix or something
  like that, cause Fix may imply only this round of issues", "can be a toggle", then "doesn't seem like the per PR card
  is a toggle".
- **New PRs of yours start with Fix and Push off, on at first sight when their ticket was started Fully automatic.** A
  PR of yours first seen at a check takes the choice of its ticket's PR Watch session. The code is bin/threadcarry.py
  `forget`, bin/tickets/ticketauto.py and bin/myprs/autofix.py `meet`. That choice is Start's dialog, below. It is
  `full` on the story's record in `starts.json`, found by the repo and the key its branch or title names. If the
  choice is Fully automatic, its Auto-fix and Auto-push are on. Its findings, comments and failing checks reach its
  session with nobody pressing anything, in a fix session at once (bin/fixsession.py). Else, and for a PR with no
  ticket, both are off and its card shows both switches for you to turn on. A PR turned off by hand stays off. The PRs
  open at the first check after an update are not new, so they keep what they had. `auto_fix.new_prs` (Settings ›
  Automation) is gone; Enable Auto-fix is on by default.
  Why: the maintainer (2026-10-13): "as soon as a ticket is assigned to me, my tickets flow enabled starts
  everything, with auto fix on that pr enabled, as opposed to disabled by default", "consistency and congruency is
  key, take from ticket workflow the inspiration and make it automated". Then (2026-10-20) came #110 (API-4817,
  started from My tickets). Its Auto-fix was off with no switch on its card, and its handed rebase waited all night:
  "if I start a ticket auto flow, autofix should be on by default without any delay or restriction", "I check on found
  bugs and decide if I want to enable the autofix, but I still want to be able to enable the fully automated flow
  somehow", "full auto only for the ticket impl", "maybe a dialog?", "the dialog looks good". So the choice is made at
  Start, and every other new PR waits for you.
  Then (2026-11-03): in Rust the top Fully automatic switch stays each new ticket's default. It is `tickets.auto_full`,
  off by default, set by the Then of 2026-10-23 in "Start on a ticket". A ticket follows it until its own choice is
  set, and its own choice wins. The Rust app had read no switch and set every ticket on. Why: the maintainer, quiz
  2026-11-03 about 12:05: "Each ticket's default".
- **pr-watch tells the Claude session on your PR's branch each new finding; a picker only when several are there, the
  most recent discussion first.** (Which session: one per ticket since 2026-10-07, the rule below; no picker.)
  It finds the session itself in Claude Code's own list (bin/devsession/devsession.py). It looks for one that
  runs now in a clone of the PR's repo (its git origin) on the PR's head branch. It never takes one pr-watch started
  (its reviews, its messenger, the runner's builds). One: with the PR's own Auto-fix on, it is
  told with no press. It gets the open findings first. Then it gets each new review's result, a mark you set on the
  card, and each message the review writes to it. One line on its card says "Telling API-12 (busy) · told 12:41 · Stop
  telling". Several: the one whose log was written last is told. The line lists only those, it first, to pick
  another (kept for that PR while it is on the branch). None: nothing is sent and the hook tells the next one at its
  first prompt. There is no telling line, but a note next to the PR's Auto-fix, in place of what starts the next review:
  "The finding waits for a session on <branch>; the first one you open there gets it." ("The 2 findings wait"). The note
  then lists the sessions in the repo's clones on other branches, each with its branch ("Other sessions in api: API-7 on
  main"). A Claude Code without session messaging gets the hook's way, as before. "Stop telling" per PR, the last row of
  the session's name menu, is said to it. "Tell again" there sends the open findings once more (also after a message
  held or not delivered). After a stop nothing about the PR goes to that session, by itself or by a press, also with
  Auto-fix off. That holds until you pick it again (Tell again, or picked back in the name's menu). A Send press then
  asks which session (the maintainer, 2026-10-08: "yes", on a stop that a Send and the review's answer went past). Each
  message is built from fixed templates (bin/devtell.py). It is sent by one short `claude -p` run whose list is
  SendMessage and ListAgents, in the state folder, within 2 min. A message Claude Code holds for an approval is said on
  the box with one info in Errors, and the next one still goes. One its session's log did not take in 2 min is "not
  delivered". Only on the Mac.
  Why: the maintainer: "we gotta signal a dev session from another session that a channel needs listening to", "if
  it can be done with code it's even better, with hardcoded prompts with variables like channel name and so on",
  then "actually I don't see a point for a picker for a session, we know the PRs branch, just find the session with
  the same branch, and only show the picker if there are multiple, sorting on top/first the one with the most recent
  discussion". Seen on a PR (2026-10-05): its channel reopened with a new finding and the review joined at once. But
  the dev session heard nothing for 4.5 h. A message between two sessions was tested on 2026-10-05 and delivered at
  once, no approval.
  The note: on a card whose line read "No Claude session on <branch>: the next one you open there is told at its first
  prompt" beside sessions busy in the repo on another branch, the maintainer (2026-10-06): "why is nothing
  happening", "autofix why did I toggle it? what's the point?". Then "yes" to the note's words next to the switch.
- **One dev session per ticket, the one that claims it; PR Watch's own pick only proposes.** It works per ticket and
  repo. A story with PRs in several repos has one session per repo (bin/devsession/tiekey.py). The PR's ticket is the
  story of the key it names (its review's, else its branch's or title's). A subtask's story comes from the tickets
  folder (the folder its export is filed in). Else it comes from the jira-ticket skill's jira-root.sh in a process of
  its own, kept per key (bin/tickets/ticketroot.py). With no Jira login, it is the key itself. A PR with no key is its
  own ticket. A session claims it with `pr-watch-ctl.sh claim <repo> <pr>` (`unclaim` lets it go). The session is the
  one that runs the command. It is found by its process, never by folder, branch or name.
  That means the nearest ancestor with `~/.claude/sessions/<pid>.json`, then the newest file of that session id
  (core/caller.py). A claim ties the ticket to it for all its PRs in that repo (bin/ticketsession.py). So does your
  pick on the card (the session's name's menu, Give #N to it). A PR of the story in another repo keeps its own
  session. Until then PR Watch picks the first of your sessions that works on the ticket. That is a session on the
  PR's branch, on a branch of the ticket, or with its key in its name. One in a clone of the PR's repo goes before the
  others. PR Watch tells it, but only proposes. The card says "API-12 · picked by PR Watch", and a claim beats it. A
  pick never replaces a claim. Neither does a session's claim while a session Auto-fix started has the ticket ("it is
  taken": "Auto-push needs no dev session"). A session that let the PR go or said "not mine" for it is never picked
  for it again. A session named for the ticket goes first among them when PR Watch picks. That means its story's key,
  the PR's key, or the story's label. The label is the name after the key in its ticket folder's WORK.md title
  (bin/tickets/ticketlabels.py). One named for another story is never picked, once the PR's story is known. Another
  story's name is its label, or a key the tickets folder or Jira's kept answers place there. A pick of one made before
  goes at the next send. So does a pick of a session outside the PR's repo, once one in a clone of it is on the
  ticket. A key nothing knows ("API-12") or an epic's names no story.
  The first message to a session about a PR says, under its first line, why the PR is its own (bin/devintro.py):
  "#199 is ABC-121, part of ABC-120 (UPL-018), the story you are on in api: you were given it on its card". Other texts
  are "you claimed it" and "PR Watch picked you as the first session on it". For a PR with no key it says "names no
  ticket, so it is a story of its own". When its checkout is not on the PR's branch, one more line: "Your checkout is
  on <its branch>: fix this PR in a worktree of <the PR's branch> and leave your checkout as it is" (a folder of
  another repo: "Your folder is not a checkout of <repo>: …"). A later message to a session a message reached says
  neither. The hook, for a session with no messaging, says them again with each new review's findings. PR Watch's own
  session gets neither. Its first line names its worktree.
  Auto-fix names the session it starts with the label. The card's row: "API-12 is on it" (claimed by it, or given on
  a card, and its last message reached it: "Claimed #199 at 14:52" in its hover). One that did not reach it says
  "API-12 · claimed #199 at 14:52 · not delivered". "API-12 · picked by PR Watch" shows while PR Watch only proposes.
  The session's last request is in its name's hover. The session's name is its own menu, on every line ("API-12 ▾ is on
  it", "Auto-fix: started ABC-123 ▾'s session", "a session ▾" while nobody is told: "2 findings wait for a session
  ▾"). The menu has "Switch to:" and all your running sessions, never one PR Watch started or a headless run. The
  order is the ticket's others first, then the repo's, then the rest, the most recent first. With none, it says "No
  other Claude session of yours runs". Stop telling or Tell again comes last. Open terminal stays a link beside it.
  Another one on the ticket gets "API-7 is on this ticket too: it gets nothing". When it ends, PR Watch says so once
  (actions.log). Every card of the ticket then asks which is next, telling nobody meanwhile. With the PR's Auto-fix
  on, PR Watch's own session takes it 10 min later ("Auto-push needs no dev session"). One that comes back is the
  ticket's again. Stop telling and Auto-fix stay per PR.
  Why: the maintainer (2026-10-07), on a card where two sessions on the branch stood as round buttons. One click
  changed which got the findings: "this is error prone", then "one dev session per ticket"; and "can you determine
  the ticket automatically without token usage from the subtask in the PR title?". Then (2026-10-08), on #90 and #89:
  "I see yellow and red, and I don't see anybody fixing it", "I don't see a robust communication protocol
  between review and dev sessions", and "ok" to the mockup `mockups/session-protocol` (4 states). #90's findings
  had gone to a session that said in its own window it was not its PR, and PR Watch kept showing them told.
  All your sessions in the select. A PR was tied to a session that said it was not its PR. The one doing it was
  on no branch of the ticket, so the card had no way to pick it. The maintainer (2026-10-08): "there's no tell
  another session", then "yes" to it on every line, listing all your running sessions. The page grows by about
  0.8 KB for it, and dashboard_bytes is raised. The name as the menu, the maintainer (2026-10-10), "can we rename the
  session dropdown for a better fitting name?", then "y" to the session's name being the dropdown, in place of Tell
  another session… and the Stop telling link.
  Named for another story: a PR's findings went to the session named with another story's label, the first on
  its branch. The maintainer (2026-10-07): "isn't this <its own label>?", then "ok" to the fix.
  Why the PR is its own. A session of the maintainer's on a story had its checkout on another subtask's branch with
  work in it. It was told a PR of that story by its number and branch alone, and said "not mine". The maintainer
  (2026-10-12) asked it "isn't it <the story's label>?", then "yes queue it" to these two lines.
  Then (2026-10-12) the session's name shows the dropdowns' drawn ⌄ after it, never a ▾. Every menu has the
  same one (mockups/carets, column A).
  Per repo: a session on a story claimed its PR in one repo. PR Watch moved the story's PRs in two other repos to
  it too. It and the session of one of those repos then passed each other's messages back and forth. The maintainer
  (2026-10-13): "I think your picks are reasonable" to one session per repo. What was kept per story before moves to
  the repo its record names, once.
  Then (2026-10-22) the name's menu lists only sessions you started, in a clone of the PR's repo, the ticket's first.
  It never lists one PR Watch started (a ticket's, a fix's, a review's, a chat's), never one in another repo or folder
  (the dev chat). With none, there is no menu. The name is plain text, and Stop telling, Tell again and Start a new fix
  session sit in the card's ⋯ menu. A pick asks first, naming what moves: "Send #120's 6 open comments to <name>
  instead of <current>?", with Send and Cancel. Why: on #120 the menu of "API-4950 · Fixing #120" listed four ticket
  sessions PR Watch started, the dev chat, #107's fix session and another repo's session. One pick moved the PR
  at once.
  The maintainer: "not sure what the use of this dropdown is, except creating a danger of switching it and god knows
  what is going to happen if I switch to the wrong session", then "ok".
  Then (2026-11-09 12:54) the Not ready row under a My PRs card has no session list and no "Give #N to it". It shows
  only when something is open. While your own session holds the ticket, it is one line, "ORD-028-orders holds it",
  with no button. Otherwise it offers only "Start a fix session". Why: on orders#186 the list offered
  API-5108-orders-build, another ticket's build session, while ORD-028-orders held the ticket and nothing was open.
  The maintainer, 12:36: "I don't understand what this does", then "One line, no buttons" and "Drop it" (topic
  give-to-session).
- **Review and dev sessions follow one protocol: every message gets an answer or turns red, and every open item has
  an owner.** Messages go to a session's own socket. That is the messenger's SendMessage to `uds:<socket>` of the
  newest process of the session id (core/messenger.py). It never goes to a name ListAgents may not show. PR Watch
  never writes to the socket itself. Of two processes of one id (a resumed session, its old window still open), the
  one updated last is the session. Its name is the one kept and shown. Its socket is the one told (the
  maintainer's #74, 2026-10-08 when the old window's name hid the renamed session, and nothing reached it). A session
  with no process left is not sent to: "the session is gone", and the card says "<name> no longer runs, so it was not
  told". Every message says how to claim and how to answer: `pr-watch-ctl.sh ack <repo> <pr>` (taking it),
  `not-mine <repo> <pr> "<why>"` or a reply (bin/answers.py). Only the session told, or the ticket's own, may answer.
  An item open now (a finding not marked, a check still failing) may be told and not answered any of those ways. It
  gets one reminder at 10 min. With the PR's Auto-fix on, PR Watch's own session takes the PR instead ("Auto-push
  needs no dev session"). At 20 min it turns red on the card, "Stuck 22 min: API-12 has not answered · nudged at 15:02
  · switch the session below". For a check it says "above". It shows only while another session runs, on the Mac. The
  card has Open its window for a session PR Watch started, and one notification goes out by the app's rule
  (bin/answerclock.py). A stuck item has no session menu of its own. The session's name on the Session line is the one
  place to switch. A switch there sends the items stuck to the session picked at once.
  Each item gets its reminder and its notification once per telling; an answer brings none back. The same clock
  runs for the review: your session's question it has not answered. Not mine puts the session's words on its items
  in amber, with a select and "Send these 3 there" under the first; nothing more goes to that session. Nobody on
  the ticket: "2 findings wait for a session ▾", each open item "Waits for a session", a select, "Give #90 to it" and
  "Start a new one" (only then) under the first. There is also a note with the claim command. Under every open finding
  and failing check its owner (bin/owners.py): "Sent to API-12 at 14:52", "API-12 is on it · 3 min", "Waits for a
  session". A reply names the session that ran the command, never the one told. Values from the mockup's CSS
  (ui/owner/, ui/telling/). The page grows by about 13 KB for it (the owner part and its gallery states, the who row,
  the tour's words). tests/architecture.json's dashboard_bytes raised.
  Why: the maintainer (2026-10-08): "I see yellow and red, and I don't see anybody fixing it", "I don't see a robust
  communication protocol between review and dev sessions", then "ok" to the mockup, its 10 min nudge and 20 min red.
  An ack or not-mine with no id, or "all", takes only what is open now. What is open now is owners.open_now(), and the
  teammates' comments told that wait for the session's word. A finding fixed or settled keeps its answer and time. A
  not-mine with nothing open still refuses the PR, on every known id. A comment told is an id the session may name, by
  its label (`c14701`). Its answer shows under it as its owner line, "API-12 is on it", or not mine with its why, with
  none of the card's moves. The page grows by 434 bytes for it, and dashboard_bytes is raised by that alone.
  Why: the maintainer (2026-10-09), on a PR whose session was told a teammate's comment and acked with no id. The ack
  named two findings fixed an hour before, never the comment, and the card looked stuck; "yes, queue the ack fix".
  Why one place to switch, trading #195 showed four Send to another session menus beside the Session line's own. The
  maintainer (2026-10-10): "do we need the send to another session dropdown?", then "yes" to dropping it.
  Then (2026-10-12) the session's name shows the dropdowns' drawn ⌄ after it, never a ▾. Every menu has the
  same one (mockups/carets, column A).
- **Auto-fix starts the ticket's dev session itself when none exists.** With a PR's Auto-fix on, there may be open
  findings (none gone to you) or a teammate's comment that waits for a session. If no session is on its ticket for
  10 min, PR Watch starts one (bin/devstart.py, bin/devhands.py). The wait follows the rule above. Its own is not seen
  gone. A session may claim it first, and "Start a new one" on the card ends the wait (bin/devsession/claimwait.py).
  The session is Claude Code in a worktree of its own of the PR's branch, of PR Watch's own clone
  (`<state_dir>/checkouts/.dev/<repo>-<PR>`). It tracks origin's branch, never your checkout or repos[].folder. It runs
  in a window of its own on PR Watch's tmux server, named so it is no review's (`pr-watch+dev-<repo>-<PR>`). The open
  findings are in its first prompt. It follows PR Watch's own fix skill, `pr-fix`, never your own skills (the rule
  "Auto-push needs no dev session"); without it installed nothing starts, a call. It runs in don't-ask mode with a
  list fixed at its launch (the rule "Auto-push needs no dev session", its Then of 2026-10-12). PR Watch's guard is on
  top (the rule "PR Watch's own sessions run under a guard"). From its launch it has the ticket. It
  debates, fixes and pushes per Auto-fix's rules. One start per ticket, in a process of its own. At most 3 of them
  run or start at once. One that finds a session of yours on the ticket by then (or Auto-fix off) stops quietly. The
  card says "Auto-fix: started ABC-123's session · fixing f1, f2" with Open terminal (its window here). One it cannot
  start says why in amber. The causes are no clone, 3 running, the branch gone and Claude Code not logged in. A session
  that ends within 2 min or before the ticket kept it is a cause too. It is a call ("needs your call", notified once per
  reason), tried again at the next check. A session that comes meanwhile clears it. One that ends later is said once.
  The ticket then asks which session is next, and nothing starts again by itself. Its worktree
  stays while the PR is open (a next start takes it up, staged work and all). It goes once the PR is merged or closed.
  Told about another PR of the ticket, the session first gets a worktree of that PR's branch at the same place
  (`<repo>-<PR>`). The message's first line names it. The worktree goes with that PR's card. It
  is yours, not a review pass. It is not on the Sessions sheet and never rogue. The page grows by about 2 KB for it (the
  line's states, their gallery states). tests/architecture.json's dashboard_bytes raised.
  Why: the maintainer (2026-10-07), on a card with Auto-fix on, a grey "No Claude session on <branch>: the next one
  you open there is told at its first prompt" and nothing happening: "also again unclear ... autofix is on, no
  terminal session, no communication seems to be going on", then "queue it". A worktree per PR: on 2026-10-09 such
  a session was told the findings of three more PRs of its story once its first PR merged. It had a checkout of the
  first one's branch only, and kept reading that PR.
  Except (2026-10-16): while a story builds by itself, each PR gets a fix session of its own, at once (the rule "In
  the automatic flow each PR gets a fix session of its own").
  Except (2026-10-20): with Fully automatic on, a fix session that ended starts again by itself when work comes that
  it did not take. That work is a finding, a teammate's comment, a failing check, or a handed change newer than its end
  (takeover.newer()). This replaces "nothing starts again by itself" there. Elsewhere the card's menu offers "Start a
  new fix session" first, then only live sessions of that ticket's story. Why: the maintainer (2026-10-20): "1 yes", to
  "with Fully automatic on, should a fix session that ended start again by itself when new work comes in?".
  Then (2026-10-27): a fix session that ends while its PR still has work
  waiting is started again, once. It may end by itself, or by End it on Sessions. The work is a staged fix, an open
  finding or a teammate's comment. This holds only while its PR's Auto-fix is on (Fully automatic turns it on). If
  that one ends within 30 min too, the ticket asks which session is next, as before. A PR with nothing waiting still
  asks. The maintainer, after #121 sat still behind the question: "restart if work is waiting, queue it", then "on
  auto-fix / auto-flow" and "autofix is a part of auto flow".
  Then (2026-10-27) for state machine step 5 part 1 the session is named `fix-<ticket>-<repo>-<PR>`, started again `-2`
  (the rule "In the automatic flow each PR gets a fix session of its own" below). Old names stay until their sessions
  end.
  Then (2026-11-12 12:06, fix-starts-at): with no session of yours on the ticket, the fix session starts at once, at
  the check that finds the work. The 10 minutes for a claim are gone. With a session of yours on the ticket, PR Watch
  tells that session at once and the card names it, as before. The fix session takes the PR only after that session
  left an item unanswered for 10 minutes. A claim made before the check still stops the start. Why: on orders #196
  three comments of a teammate sat from 11:57 to 12:07 with nobody on them. The 10 minutes were for a session that
  did not run. A reason on the card would have read as a duty on the maintainer. The maintainer: "ok your pic".
  Built by the item `fix-starts-at-once`.
  Then (2026-11-12 17:19, claimed-session-told): a claim on the ticket no longer hides the PR's work from a running
  session of yours. PR Watch tells that session each open item once. The fix session still never starts on a claimed
  ticket, and the message then says nothing of a takeover. Why: on orders #206 the card named ORD-034-orders as the
  owner of two findings for 7 minutes, and nobody had told it. API-5109 carried an own-task claim of 2026-11-09, and
  the code tells your session only when no claim holds the ticket. The dev chat decided, the maintainer remote.
  Built by the item `claimed-session-told`.
  Then (2026-11-12 13:03, session-no-end): a fix session you stop is not started again. The words "or by End it on
  Sessions" of the Then of 2026-10-27 go. A session that ends by itself still starts again once. The rule is "A
  session you stop holds its work at its stage".
- **In the automatic flow each PR gets a fix session of its own, named by its ticket; the ticket's session only
  builds.** While a story builds by itself, each PR of it is a ticket of its own for its sessions (kept under
  "<repo>#<PR>"). See bin/fixsession.py and bin/ticketsession.py for the code. A story builds by itself when My
  tickets' Build by itself is on and PR Watch's own session is on the story. Its findings, teammates' comments and
  failing checks go to a fix session of that PR alone (pr-fix, in the PR's own worktree). Auto-fix starts it at once
  once it has work, with no wait for a claim. It is named "<the PR's key> · Fixing #<PR>" ("ABC-121 · Fixing #199").
  None of your sessions is picked for it, the story's implementing session neither. That session builds only: plan,
  code, tests, ready PR, your answers. It hears one line each time a fix session of its story starts and pushes. It
  hands each PR's rebase, test run and push to that PR's fix session with `change` (pr-implement's "Who you work
  with"). The fix session's first prompt names the story's session it answers to. Once its PR is open, the
  implementing session steps off the branch so the fix session can take it. Auto-fix steps a clean PR Watch worktree
  off it itself (bin/devsession/branchholder.py), and never your checkout or a dirty one. The PR's merge or close ends
  its fix session. A long wait (a CI run, a teammate, a rebase check) goes to a background agent (pr-fix,
  pr-implement; Agent is on the fix session's list). So a message lands at once. PR Watch's messengers are named "PR
  Watch · to <the key of the session told>". With Build by itself off, or outside the automatic flow, nothing changes.
  The ticket's session gets them, and Auto-fix starts the ticket's session as before.
  Why: the maintainer, 2026-10-16, on a story whose one session built the next subtask while it fixed five PRs. That
  session missed their answer: "right now they all send prfix to the implementation session, not each own's sessions",
  "this happens in automatic flow, when a whole ticket implements itself", "name sessions something explicit, like
  review-API-4818 (the subtask), or give it a better prefix I don't care but this is the idea", and "implementation
  just has to delegate better".
  Then (2026-10-27) for state machine step 5 the story's session hands no rebase, test run or push to the fix session.
  A conflict gets a conflict session, and PR Watch rebases and pushes. The maintainer: "Yes, PR Watch pushes", "A
  conflict session replaces both".
  Then (2026-10-27) for state machine step 5 part 1 it is named `fix-<ticket>-<repo>-<PR>` (`fix-ABC-121-api-199`),
  the PR's own key; no key, no ticket part. The same name is its window and Claude's name, from the one name table
  (`bin/sessions/`). The story's own session is `plan-<ticket>-<repo>` (`build-…` for a start after Build it). Started
  again, it is round 2 (`-2`). A message for a PR goes to the session the table names for
  it, never to one that only shares a name. A session under an old name keeps it until it ends. The maintainer: "Yes
  to both" (a restarted fix session is round 2; old names stay until their sessions end).
  Then (2026-11-04): names go from the widest scope to the narrowest, the stage last:
  `<ticket>-<repo>-<PR>-<stage>`, round after it (`API-4790-accounts-171-fix`, `API-5212-orders-176-review-2`,
  `API-4934-trading-plan`, `orders-202-mine`, `69a79bad-chat`). Each stage's session says its stage, so Build it
  starts a `-build` session (the rule "Each kind of session has its own model and effort" below). No code reads a name.
  What needs a session's repo reads its record. Old names stay; only a few ended sessions can start again under one.
  Job ids in the state table stay kind first. Why: the maintainer, 2026-11-03 16:58: "session names should go
  descending in scope <ticket>-<pr>-<state> like API-1234-accounts-123-conflict/review/fix/etc.", 17:00: "just like
  iso time same logic ... easy to zone in on a specific session", and 2026-11-04 00:12: "every stage has a session,
  and one session passes the result to the next, why not call things what they are?", then "yes, queue it".
  Then (2026-10-28) for state machine step 5 part 2 a fix session stages and runs `fixes-staged` (`bin/apppush/`).
  Once the review read it and all is settled, PR Watch folds it into the PR's one commit in its own clone. It pushes
  with a lease on the head reviewed and posts the note and the drafted replies. No session gets a push word, and the
  fixer's list has no `git commit` or `git push`. A lease refused (someone pushed meanwhile) overwrites nothing and
  sends the PR back to In review. Ids that are not this PR's, sent with a change, are one line on the card, never a
  wait. With one handed change open (h1), the change counts as its `settled`, so the push does not wait on h1
  (Errors bba71dde22c4). One job holds a PR's branch at a time, in the order conflict, rebase, fixes, check, push
  (`bin/branchhold/`). For a free branch, an earlier job that asked in the last 10 min goes first. The job that holds
  it keeps it. A hold lapses after 60 min.
- **PR Watch's own sessions may always run its own command; one held by a prompt in its window waits for you.** Every
  session PR Watch starts on code gets `--allowedTools` for `pr-watch-ctl.sh`, in each spelling a message gives it. Such
  sessions are Auto-fix's, its own fixer and Start on a ticket (bin/devhands.py). So their answers never wait on your
  settings or on how a Claude Code version reads them. PR Watch's own fixer, in don't-ask mode (bin/fixtools.py), gets
  only the words pr-fix answers with, each its own rule. They are `ack`, `settled`, `your-call`, `reply`, `claim`,
  `unclaim`, `post-replies` and `report`. Any other word is refused, one line in Errors as today. Its guard
  (bin/guard/ctlcall.py) refuses the other words too. Setup's "Add them for me" allows every word in your settings. PR
  Watch's messages to its own fixer name only those words. They leave out `wait` and `unwait`, which a session of yours
  is still offered (bin/devtell.py protocol()). A session told about a PR is waiting on a prompt, as Claude Code's list
  shows (bin/promptwait.py). An open item of the PR that waits on it says "Waits for your approval in its window". Such
  an item is not answered yet, or taken with no question to the review since. It is amber, with Open terminal for a
  window PR Watch started. The card has a call, notified once per prompt however many PRs it holds. No reminder goes to
  it, nothing turns red and PR Watch's own session does not take the PR meanwhile. Those items count again from the last
  time the prompt was seen, because the time it waited for you is not its silence. The page grows by 540 bytes for it,
  so tests/architecture.json's dashboard_bytes is raised.
  A message from PR Watch to a session it started is never held. The messenger runs in that session's permission mode,
  kept at its launch (core/ownmodes.py, auto for a ticket's and don't-ask for the own fixer). Claude Code holds a
  message only between sessions in different modes. To a session you opened it runs in don't-ask, as before, so Claude
  Code may still hold it there.
  Why: on 2026-10-09 an Auto-fix session sat from 22:55 on a permission prompt for `pr-watch-ctl.sh ack`, though the
  user's settings allowed it. Three cards said "Stuck 49 min: … has not answered · nudged at 23:10", and nothing said it
  waited for the maintainer. The maintainer said "maybe PR watch should allow sessions to use it's own commands?".
  The own fixer's words: with any word, a teammate's comment could talk it into `auto-merge-on`. The maintainer,
  2026-10-13, on limiting it to pr-fix's words: "I think your picks are reasonable". Never held, because Build it waited
  on a click in the ticket's window. The maintainer, 2026-10-13: "consistency and congruency is key, take from ticket
  workflow the inspiration and make it automated".
  Then (2026-10-27) the own fixer's words gain `chat`, only to reply to a chat that asked it ("A chat has its own
  session; it reads its card's sessions and messages them only through PR Watch", 2026-10-27).
- **pr-watch never depends on a Claude Code mod.** Only what every install of Claude Code has. That is its session list,
  its logs, `claude -p` and its session messaging. It never uses Claude Code's internal message socket (undocumented).
  Why: the maintainer: "without mods, cause mods are only local to my machine, and another user that installs pr-watch
  might not have them, or not want them".
- **A review and your session settle each finding together; the better fix wins, and the card ends clean.** The review
  offers its best fix, checked to close the problem (its other instances, transactions at the same moment, retries,
  ordering, the ticket's own promise). Self-end refuses a fix marked as only narrowing it. A fallback ("name it in the
  CHANGELOG", "out of scope") goes only beside the full fix, with what it leaves open (bin/settle/bestfix.py). Your
  session takes the fix, or answers with a better one or with evidence. It may read the code, run the tests, the ticket
  and the reference repos first. The review checks that answer as it checked the code, and gives in only to evidence
  (its fix is wrong, or outside the ticket). It records each round with one command, `settlefinding.py <repo> <pr> <id>
  agreed|"not a problem"|"left as is"|round|repeated …` (bin/settle/, `<state_dir>/settle.json`). Each round must bring
  something new. A position repeated, or 3 rounds with no agreement, make the finding "your call", both positions on the
  card, one line each. The review's commands then refuse it and your session is told to leave it. You pick the review's
  fix or your session's in the finding's box, or mark it. A pick is final, and your session is told to build it, also
  with the PR's Auto-fix off, since a press is yours. A finding gone to you is never told to a session as work to do.
  Agreed, your session builds it, runs the tests and stages it (no commit or push of its own; Auto-push, below). An
  agreed snippet replaces the review's fix on the card. The review marks it fixed locally only after reading the staged
  change. A round after "not a problem" takes that mark off again. A new review keeps only the debates of the findings
  it still has (one fixed locally and found again starts over). A fallback taken is the mark Left as is, with what stays
  open. It is settled, never fixed, never raised again. Under each finding: "debating · round 2", "agreed: <the fix> ·
  your session builds it", "agreed: <the fix> · fixed, checked by the review", "agreed: not a problem (<why>)", "left as
  is: <what stays open>", "your call", or "your mark: …". The card's first line says "all agreed · ready to push" once
  nothing is open and a fix waits for your push ("· your session pushes it" with Auto-push on). A finding gone to you
  ends it with the amber "needs your call" (below). A finding marked or gone to you waits for nobody's answer (no
  "waiting for the review's answer", no "sent to").
  A mark you set on the card is final (`markBy`). The review's commands refuse to change it, and pr-watch tells your
  session (with the PR's Auto-fix on). The push stays yours, unless the PR's Auto-push is on (below).
  Why: the maintainer (2026-10-06), on a critical finding "fixed" by one CHANGELOG line, the review's fallback. The
  review then accepted it. The maintainer said "it is the reviewers job to present the best solution", "review and dev
  session can debate btw", "they should compete for a better solution ... both have to agree in the end and there should
  be no issue in UI in the end", then "yes". It replaces "the author's word wins" (a second no from your session made a
  finding Not relevant, "author's call"). Before that: "in github I can answer in comments why something is irrelevant
  ... I want to connect My PR sessions to their development sessions where the debate can happen and settle, so that I
  won't have to do it manually every time, only if I see it fit".
- **Auto-fix pushes once everything is settled; what waits for your call shows plainly.** With a PR's Auto-fix on, its
  Auto-push lets your session push the settled fixes. Auto-push sits beside Auto-fix, on by default, per PR
  (`<state_dir>/fixpush.json`, bin/fixpush/; each flip a settings.log line). Once every finding is settled, pr-watch
  tells your session to push the fixes, once per work the review read. Settled means fixed and checked by the review on
  the staged change, or agreed not a problem, none gone to you. Your session is to push them once the tests it ran for
  them pass. The fixes are folded into the PR's one commit and force-pushed with a lease on the old head, not added as a
  second commit. Its own rules write the commit message and any PR comment (bin/pushfixes.py; "A PR of yours keeps one
  commit", below). The message names each finding and comment (f1, c812) with its few words. It has no commit message
  and no git command. The code never names a skill or a commit style. pr-watch never commits or pushes (except with no
  dev session, in "Auto-push needs no dev session", below). A push whose `git diff <reviewed head> <new head>` has the
  patch id the review read counts as reviewed before the push, whatever the commits. It may be a new commit on top, or
  the PR's commit amended with the fixes and force-pushed (with a lease, the session's own rule). Any other change (a
  newer base, other edits) is a recheck, as any push. Your session is not told while your checkout is off the PR's
  branch, or its change over the head reviewed is not the read one. The card says why under the findings ("not pushed:
  changes the review did not read are in src/db.py …"). It is a call. Once cleared, your session is told. A commit of
  your session's after it was told holds nothing. Done, once the watcher or the card's read sees the push of a work your
  session was told to push. The card then says "pushed 4a1b2c3 · fixed" and what, in words (bin/pushseen.py; "A card
  names items in words"). Off: staged, "all agreed · ready to push", as before. A call is what waits for your decision
  (a finding gone to you, a push held by what only you can clear; bin/needsyou.py). The card's first line ends with an
  amber "needs your call" (· 2 for more). The card opens and comes first in My PRs. The page's header shows "Needs you ·
  2" (a click opens the first), and the menu-bar panel the same. The icon's count adds them (with "1 needs your call" in
  its menu). Each new one notifies once (the Notifications switch and the hours decide).
  Why: the maintainer (2026-10-07): "how about we change one rule, I don't want to always manually approve changes with
  autofix", "lgtm" to the plan, then "but I need to see it evidently in UI that something is waiting for my call". It
  replaces "no no push, just staged" for a PR whose Auto-push is on. 2026-10-08: "auto-push follows dev session
  convention on pushing", then "yes" to the plan. It replaces pr-watch's own commit ("Review fixes: f1, f3") and "never
  a force push". A dev session's own convention may fold the fixes into the PR's one commit and force-push it with a
  lease. It may say what the push was in a PR comment of its own.
  Teammates' comments count too (2026-10-07, "Teammates' comments on your PRs", below). Every open one is settled by
  your session's word before the word to push. Settled means fixed, read by the review after it was said, or not
  changed; none "your call", none with no word. The message names them with the findings ("c812: lena at src/db.py:42:
  <why>"). bin/pushready.py says what waits.
- **Auto-push has its own switch in the flow, beside Auto-fix, on by default.** The card's switch is named Auto-push (it
  was Push by itself), the same name as the one in Settings. Auto-push (`auto_push.on`, each flip a settings.log line)
  shows while Auto-fix is on. Off: no card shows its Auto-push, the settled fixes stay staged for your push ("all agreed
  · ready to push") and your session is not told to push. On again, each PR's Auto-push is as you left it (its switch in
  `fixpush.json` untouched). It shows where Auto-fix does.
  Why: the maintainer (2026-10-07): "Push by itself should be Auto-push with a global toggle as well", "in my PRs".
- **Auto-push needs no dev session: the switch is your yes, and PR Watch folds the staged fixes in and pushes.** With a
  PR's Auto-fix and Auto-push on, and your dev session open and on the PR, it fixes and pushes, as before.
  The Auto-push switch is your yes to that push. The word to push says so, and the session does not ask you again. It
  asks only when its staged work is not what the review read, or the tests fail. With no dev session for the PR, or no
  answer from it in 10 minutes, PR Watch starts its own Claude session. It works in its own checkout of the PR's branch.
  It fixes, runs the repo's tests and folds the fixes into the PR's one commit. It force-pushes with a lease on the old
  head, and posts the push note and the replies. The rules are the same as a dev session's. It holds while your checkout
  has commits on that branch that are not pushed, or changes the review did not read. The card says why (a call).
  That session follows PR Watch's own fix skill (`skills/pr-fix`, shipped like pr-review). The skill says where to look,
  what to check and how to push, from the config and the repo itself. It never uses your own ticket-workflow or local
  skills, which are tied to your folders. Merge stays PR Watch's (Auto-merge). This replaces "pr-watch never commits or
  pushes" ("Auto-fix pushes once everything is settled", above) for that case only.
  Was: Auto-push needs no dev session: the switch is your yes, and PR Watch's own session pushes when yours is not
  there.
  Why: the maintainer (2026-10-09), on a PR of theirs where a comment came in with Auto-fix, Auto-push and Auto-merge
  on, said "I expect it to be resolved by itself and yet something is stuck". The dev session had the fix staged and
  waited for a "yes", since a word from PR Watch is not the user's. The day before, that PR's dev session had ended
  overnight, and nothing was told meanwhile. Then: "how coupled the auto/fix/push/merge should be to the dev session,
  and do we need a dev session when we have those turned on", and "go with your pick".
  Then, on its skill: "PR watch should use its own version of ticket-workflow when fixing stuff, my current ticket
  workflow is hardly coupled with my filestructure and my local skills, a set of rules of where to look, what to check
  and so on, like a stripped down version of ticket-workflow".
  Then (2026-10-27), state machine step 5 says no session pushes on Auto-push's word. A session stages and reports
  "fixes staged". PR Watch folds the fixes into the one commit, pushes with a lease and posts the replies the session
  wrote. The maintainer: "Yes, PR Watch pushes".
  Then (2026-11-06, the dev chat added it, from the picks on fix-beside-ticket). Your session first holds at every way
  in, not only the automatic start. Your session is on the ticket when its name carries the ticket's key, its story's
  key or its story's title number (the board's "ORD-028-orders"). The name keeps the tie when the session changes
  branch. While it holds, Set aside (was Throw away) and Keep clean the copy and move the PR on, but start no fix
  session. The next check starts it once the hold is gone. The card's start word still starts one. A fix session that
  already runs hears no new item or reminder while the hold stands; the ticket's session has the review round.
  `prw settled <id> not-mine` takes a comment's id too, kept as "not changed", with nothing posted. A public reply never
  names a session. It says what changes or why not. Why: on 2026-11-06 two fix sessions started beside ORD-028-orders
  and did its work twice, and a reply on a PR said "ORD-028-orders takes this one".
  Then (2026-11-06, 13:55, from reply-not-seen). Your session that holds a PR is told what waits on it, as the old app
  did (bin/devtell.py). Each new comment is told once, by its own id, with its text. A reply in an old thread counts as
  new. An item told to your session may get no reply, ack or not-mine for 10 min. Then the fix session takes over, but
  never while your session waits at a prompt. The card says who holds the PR and since when (bin/takeover.py). Why: on
  2026-11-06 Lena replied on orders#182 at 09:46. PR Watch told nobody. ORD-028-orders sat at a prompt, and the
  maintainer had to tell the fix session by hand. Quiz pick "Old app's rule".
- **A change the ticket's session hands a fix session goes through PR Watch; the fix session stages it and PR Watch
  pushes.** `pr-watch-ctl.sh change <repo> <pr> "<what>" [--why <link>]` (bin/handchange.py, bin/handed/) keeps it as
  h1, h2, … and tells the PR's fix session at once, with Auto-fix on or off. The card lists it as an open item of that
  session (Nobody yet with none). The fix session stages it and runs `settled <repo> <pr> <h-id> fixed "<what it did>"
  [--folder <path>]`. The review reads that local work, as a teammate's comment fixed. Auto-push holds while one is not
  done, waits for the review's read, then gives the same word to push, also with no finding fixed. A word relayed by
  another session still never moves a fix session. The dashboard grows 1.9 KB for the card's item and its gallery state,
  and `dashboard_bytes` is raised.
  Was: A change the ticket's session hands a fix session goes through PR Watch and gets its push word.
  Why: the maintainer, 2026-10-16, on a fix session that staged the architect's answer the story's session sent it,
  tests green, and waited. PR Watch's word came only after a finding or a teammate's comment settled. The only way round
  was to mark a teammate's comment fixed.
  How it takes a PR from your session (bin/takeover.py). Your session on the ticket was seen gone, after the same 10 min
  in which a session may claim it. Or an item told to it since it has the ticket, open now, has had no reply, ack or
  not-mine for 10 min. The clock's reminder is not sent then, because it would wake the session the PR is taken from. A
  teammate's comment alone starts it too. The session it starts has the ticket from its launch, and nothing is told
  until it is first seen running. On every PR of the ticket, the failing checks and comments yours was told go to it
  again. Your session's later claim, ack, not-mine, reply or word on a comment is refused with "api #199 is taken: PR
  Watch's own session fixes it now …". Picking it in the card's session name menu gives it back. A session PR Watch
  started is never taken from, and one that ended by itself is not started again by itself. The card: "PR Watch's own
  session fixes this: no session of yours answered in 10 min" (or "API-12 ended"). The page grows by 343 bytes for it
  (the line's words, a gallery state), and dashboard_bytes is raised by that.
  Then (2026-10-12) its command list is fixed at its launch, as a review pass's is (bin/fixtools.py). It runs in
  don't-ask mode. What is not on the list is refused, and nothing waits for you. On the list are the build and test
  commands of the repos it may work in, read from their build files (bin/guard/buildcommands.py). Never a step that
  deploys, publishes or releases. Then git's reads, `git add`, `git commit --amend`, and `git push
  --force-with-lease=<branch>:<old head> origin HEAD:<branch>`. Then gh's reads of the PR and its runs, and its
  description and push note from a file. Then PR Watch's own command (pr-fix's words only) and reads, its threads listed
  and resolved through `watch-prs.py`, and the ticket printed by its fetch. Only the skills pr-fix, check-reference and
  writing-std load. A skill's own allowed-tools go without asking, and jira-ticket's run `curl` and `python3`. It writes
  only in PR Watch's dev worktrees and the temp folders. The guard stays on top. The push goes only to its own branches,
  also the ones given later, and PR Watch's command only with pr-fix's words. Allow rules in your settings and in the
  repo's own Claude settings still add to the list, as for a review pass. The build and test commands run the repo's own
  code, which no list or guard sees inside. A command it needs and is refused, it reports in Errors. The session on a
  ticket (pr-implement) runs in Claude Code's auto mode instead ("A background session's allowed list stays tight").
  Why: the spec the maintainer said yes to (2026-10-09). "Its command list is fixed at start, like a review pass's: the
  repo's build and test commands, git add, commit --amend, push --force-with-lease to that branch only. Nothing else
  pushes."
  Then (2026-10-12) its hold, the pull note and its end. Your checkout holds it as Auto-rebase reads it (the rebase
  feature's local_problem()). That is when the repo's Local folder has commits on the branch not on GitHub. Or a
  checkout of the branch has uncommitted changes. Or a rebase of it runs. A branch only behind, at a commit PR Watch's
  clone holds, is not held. GitHub had that commit (a head before a force-push, its own among them). Then the start is
  held for the whole ticket while any of its PRs is (bin/devsession/fixhold.py). So is the word to push for a session PR
  Watch started. It is a call on the card that says why, notified once per why. The next check after it is cleared
  starts it. "Changes the review did not read" in your checkout count as uncommitted changes. The review reads its own
  worktree, never yours. Its push is kept as its own (the session's id). A session of yours on the branch whose checkout
  lacks that push hears once, at its prompt, while it is the PR's head. It hears "PR Watch pushed <sha> on <branch>:
  pull before you work" (bin/pullnote.py), unless you stopped telling it or it said the PR is not its. It ends
  (bin/devend.py) once no PR of its ticket with Auto-fix on has anything left for it. That is findings or comments open,
  staged work Auto-push is to have it push, or a reply to post. A failing check told to it counts too (an ack is no
  fix). Nothing is left once its push is seen, its PR is merged or closed, or the rest is settled with nothing to push.
  Settled means agreed, or gone to you after 3 rounds (the spec's "or after 3 rounds with no agreement"). Or it ends
  once you give the ticket to a session of yours on the card, even if that one claims it after. It is told once, in its
  window, that the PR is no longer its, and its claims and answers are refused. Its window closes when Claude Code's
  list shows it idle, or 10 min after it was done, idle or not. One done that exits by itself ends the same way. The
  hold's git reads never fetch from GitHub (GIT_NO_LAZY_FETCH). A commit PR Watch's partial clone lacks is not on the
  branch's history it knows. Its record and the ticket's go, and PR Watch never picks it again for the ticket's PRs. So
  a new finding or comment starts one again. One that ended by itself before it was done still does not start again by
  itself. Work that comes before it closes makes it not done again.
  Why: the spec the maintainer said yes to (2026-10-09), "Holds" and "After its push", and the item's part 4: "the hold
  while your checkout has unpushed work on the branch, the pull note to a session that opens there after its push, and
  its end once the push is seen and the replies posted, or once you give the PR back on the card".
  Then (2026-10-27), state machine step 5 says no push word. The fix session reports "fixes staged" and PR Watch pushes
  with a lease. The maintainer: "Yes, PR Watch pushes".
- **A fix session closes every item with one word, `prw settled`, and a fixed list of outcomes (2026-11-10).**
  The word is `prw settled <repo> <pr> <id> <outcome> ["<why>"]`, and `<id>` is the item's id as today (h1 for a handed
  change, else the comment's or finding's own id). There are four outcomes. `fixed` means code is staged and waits for
  the push. `no-code` is done at once with no code. `no-change` means answered and kept as is. A change is then Left as
  is, a comment gets its "not changed" note, and a review finding goes to the debate, since the review decides.
  `not-mine` sets Not relevant. The word replaces `change-done`, `not-mine`, `comment` and the fix forms of `reply`. An
  old word is refused with one line that names the new one. Your call is not a settle, so it keeps a word of its own,
  `prw your-call <repo> <pr> <id> "<why>"`, in place of `prw comment`. The log names the outcome, so a kept dispute
  never reads as a fix.
  Why: on 2026-11-09 orders#190 h1 only added a reason to our reply to a reviewer who asked about `@DirtiesContext`, and
  the code was kept. Yet `change-done` logged it as Fixed locally. The maintainer wants one word that matches the card's
  Settled group, with a fixed list in place of free text (00:16). The four outcomes, and Your call kept apart under a
  clearer name than comment, were picked at 00:22 (topic reply-only-change).
  Then (2026-11-11, error 8b9670359f4a, built from the item's words, no new yes). `fixed` with nothing staged is taken
  for an Agreed finding when the worktree is clean at the pushed head. No fifth outcome. `prw fixes-staged` then moves
  it to Pushed, pushes nothing and ends the job, and the review reads the head again. The keep-going message to a fix
  session names each item and comment it owes, and `prw open` lists only comments that wait for an answer. Why: orders
  #195's fix session held an Agreed finding whose fix was pushed, and every word refused it.
- **Review before the push: the review reads your fixes in your checkout, read only, so you push once.** When the
  session that fixes says "fixed locally" (or Auto-fix staged it), the review runs `localreview.py read`. It reads git
  status, the commits since the head it reviewed and the diff against it. It reads them in the folder or the diff your
  session's reply names (its newest since the review). Only a clone or worktree of that repo with that head counts. It
  runs with no optional locks (nothing written, not even the index). A clone with another branch checked out counts when
  its copy of the PR's branch moved off that head. Its commits are read (`git diff <head> refs/heads/<branch>`). The
  reply names it: `--diff <file>`, `--folder <path>`, or, for a reply that says fixed with neither, the folder it runs
  in. That folder is checked as the reply is sent. One that cannot hold the fix is refused at once in your session, "Say
  where the fix is: --folder <your worktree> or --diff <file>", and nothing reaches the review. Your session's word that
  it fixed a teammate's comment (`comment … fixed`) names its fix the same way, and the "fixed locally c<id>" message to
  the review carries it. The review never reads a folder no reply named. With none named, it asks your session. A diff's
  push is compared in pr-watch's own clone. It is one pr-watch command on the review's list, not `git -C` rules. The
  list is fixed when the session starts, and the folder is named after. It keeps the diff's patch id (`git patch-id
  --verbatim`, the prefixes fixed, so spacing counts). Only then may it mark a finding "fixed locally" (done comes with
  the push). A new finding goes only on a line that work changed (`localreview.py add`). With nothing left open, the
  review says "ready to push" and the card says "all agreed · ready to push". The card is amber, because it needs your
  push. With Auto-push on, it says "all agreed · your session pushes it" (see "Auto-fix pushes once everything is
  settled", above). A push whose change over the reviewed head has that patch id moves the review to the new head with
  no pass. Each open finding must have been answered by the review after that read. Answered means marked fixed locally,
  not relevant or open again, or a verdict on your session's answer. It also means an agreed fix only once marked, or
  raised in that work. One gone to you needs none. It is marked "reviewed before the push", its summary "At <head read>,
  before the push: …". The push is seen by the watcher, the card's read or Review now, automatic review off too. Any
  other push is a recheck, which opens a finding fixed locally again if it is still there. An Auto-rebase that changed
  no patch carries the read with the review. The staged work is checked against the new head. The same change keeps the
  read, and another change takes it back and the review is asked to read it again. A test run on another head is of the
  "same patch" only when git range-diff marks every commit "=".
  Why: the maintainer: "maybe we don't need to check PRs if my session can tell the reviewer where the local repo is, so
  that I won't have to push multiple times into the PR, but fix locally until the reviewer is satisfied". 2026-10-07, a
  PR of the maintainer's. The review read the fix for f1 but never marked it. The push of that work was carried over
  with no pass and f1 stayed open at its old line. Its summary said "same patch" of a changed one. 2026-10-08: a session
  amended its fix on the PR's branch in its clone, then checked out another branch. The read skipped that clone, read PR
  Watch's own checkout at the head and said "no change".
  2026-10-28, orders#167: the push job held the branch, an Auto-rebase asked, and the push's own turns yielded to that
  ask for an hour. The rebase then carried the review and dropped its read, so the settled fixes were never pushed and
  the card said Fixing. The maintainer said "you should fix the problem permanently".
  2026-10-09: a session fixed a PR in a clone in its own scratchpad and sent the fix with `--diff`. The read found no
  folder and marked nothing fixed locally. It named a removed worktree "not a clone".
  Then (2026-10-12): "The review cannot find your session's local fix" came 6 times in 4 days, each time from a new
  place. The places were another branch, a scratch `git clone --local`, a worktree the session made, a diff only. Each
  place was one more patch to the guessing. The maintainer asked for "the real cause and a real fix", then "yes queue
  it" to this. The session that made the fix says where it is.
  Then (2026-10-12): a teammate's comment said fixed named no place, so a round with only a comment fixed was never
  read. The review asked where the fix was, and your session had no reply to answer with.
  Then (2026-10-31): a review carried to a new head with no pass names the new head in its summary, "At <new head>, read
  before the push: …" (was "At <head read>, before the push: …"). It applies where the review is carried over a push.
  prw does not do that yet, and the old app's bin/localreview.py stays as it is until the switch removes it. Why: the
  maintainer, quiz "the new head". The old head's sha looked stale next to the PR's new head.
- **Send to my session on a My PRs finding tells the PR's ticket's session; a finding told has an owner and a clock.** Next
  to Copy as prompt (Send all to my session next to Copy all as prompt), on the Mac only. The findings go to the PR's
  ticket's session (the rule above) at once, by id, in the words of Copy as prompt. They come with the commands that
  answer them. It also does so with the PR's Auto-fix off (a press is yours; the session lists them and asks you before
  it changes anything). A finding told shows its owner under it, "Sent to API-12 at 20:58", muted, until the session
  answers it (ack, "API-12 is on it · 3 min"; not-mine; a reply). No answer in 10 min gets one reminder, and in 20 it
  turns red (the protocol above). With the PR's Auto-fix on, a finding told by itself has no Send button meanwhile. A
  press sends nothing ("Already with your session since 20:58"). Send all sends only the others, and is gone while every
  open finding waits so.
  Why: the maintainer (2026-10-06): "yes queue it" to Send to channel becoming "Send to my session". Before: "queue
  first in line 'send to channel' in my prs, near the copy as prompt button". Then "do I have to always press send all
  to channel with autofix on?", "should we gray out send (all) to channel if autofix is on?" (by what the channel holds,
  not by the switch). A channel opened by itself held f1, the card still offered Send, and a press sent f1 a second
  time. Auto-fix off: "if it's off no messaging", and a press is yours. Then (2026-10-08) "ok" to the mockup. In it
  every open item says who is on it and since when, and an answer 20 min late turns red.
  While a story builds by itself, the PR's session is its own fix session. Send goes there when one runs (the rule "In
  the automatic flow each PR gets a fix session of its own").
- **A push the review answering your session reads counts as that head's review.** The review answering your session
  reads a push it announces (`threadread.py start`, in its window). It writes its findings as a private review does and
  records them (`threadread.py end`), fixed, new and still open. The private review queued for that head leaves the
  queue ("already read by the review answering your session"). Its start and findings files are its own (`<pr>.talk.*`),
  so a private review of the PR never deletes its draft. While it reads (a pass's time limit at most, and only while its
  session runs in its window), no private review of the PR starts. Review now says why. It records only a head not
  reviewed yet. It never records while a private review of the PR runs. It never records over a review that moved
  meanwhile (a newer one, a rebase that carried it). Stopped before its end, it records nothing and the queued review
  runs.
  Why: asked with the rule above and left out of it, since both sides shared the PR's start and findings files. Each
  push the channel's review had read got a second private review of the same head. This is the token cost the maintainer
  keeps asking to cut ("be more conservative on the token usage").
  Then (2026-11-12 11:39): the Rust app gets this rule again, at the push. With Private review on, a staged fix to a
  review's finding waits for a pass that reads it. When the tree the push sends is the tree that pass read, the push
  marks the new head reviewed. It sends each pushed finding the read did not name again to Done. A pushed tree that
  differs still gets its pass, and so does a push no pass read while staged. Why: the read was not carried over the
  push, so each fix round got a second review session for the same change. A rebase that changed no patch already
  carries its read. The cost comes from the code and was not measured. The maintainer, 11:39: "workflow-duplications -
  your picks", on [workflow-duplications-1]. Not built yet: the queued app item `push-carries-read` (topic
  workflow-duplications).
- **Each review queue (PR reviews, My PRs) has its own number of workers, 1 to 8, default 1. A worker is one PR's
  whole review flow.**
  Set on the Review queue's head (a ring with the number, one arc per worker, blue busy, grey free, "workers · N busy").
  The buttons are ▲ ▼ as bare symbols, greyed at an end with a hover saying why. It is also set in Settings, then
  Reviews (`auto_review.at_once.prs`, `.mine`).
  Each queue starts its next PR while it has a free slot. Neither waits for the other, and within a queue the order
  stays. A pass in pr-watch's clone works in a worktree of its own. A folder of yours (repos[].folder) takes one pass at
  a time. A lower number stops nothing that runs. A higher number asks first, in the page's dialog, as an action ("Add
  another PR-review worker?", "5 reviews would run at the same time, each using your Claude usage.", Cancel focused /
  "Add a worker"). After a yes a raise stays quiet for 1 day, then 1 week, then 4 weeks (each later yes 4 weeks). This
  is kept in the state folder. Past 4 it asks every time, also in that quiet time. It says what each review of that
  queue took on this Mac, the average peak memory of its last 10 passes. The memory is sampled at each turn of the
  sessions, kept in sessions.log with their end ("not known yet" with fewer than 3). A lower number never asks.
  Why: the maintainer: "I want to manage queues as well, just like horizontal scaling with pods, I want to choose how
  many agents work at the same time for given jobs, like PR reviews and My PRs"; then "need a pop-up warning as well,
  that increasing the number may increase session usage, after the number is set and user acknowledged, need a backoff
  timer that won't show this warning again, but only for increasing". The look: "a big number and arrows up/down like
  OpenShift pod number configuration near the title of the queue (up/down) N workers" (picked A of
  `specs/workers-accepted.png`), "just the symbol bigger no need for the shape in the background". It replaces "your PRs
  only after every pass on other people's PRs" ("I don't want my PR to block PR reviews by making them wait their
  turn"). Up to 8 workers. The maintainer: "also why is max workers 4?" (no reason was written down; 4 was a cautious
  cap), then "want that" to 8, with what each extra one costs above 4, and "question should sound like 'Add an extra
  worker'". The look is `specs/workers8-accepted.png`, "lgtm". The cost is memory only, no share of the plan's 5-hour
  window. The maintainer, 2026-10-08: "we never exhaust the 5h window, I don't see a point in monitoring it".
  Then (2026-11-03): a worker is one PR in flight. Its review, fix, conflict and check sessions all count as that one
  worker. The PR gives its worker back when none of its sessions works, so an idle review open for questions holds none.
  No other limit holds a session, since the maintainer watches the numbers. A review that waits says "Waits for a free
  worker". Was: a worker was one session at once. The Rust app also held every start under a hidden limit of 4 live
  sessions of any kind. Why: that day auth #282 waited 48 minutes under "4 workers · 0 busy". Idle finished reviews, a
  fix session and a plan session filled the hidden 4, so raising the workers could not help. Item:
  rust-review-queue-places.
- **A queued review starts at once while its queue has a free worker.** The check queues each repo's events right after
  it read that repo. It runs the start step there (`bin/startsoon.py`), not at the end of the whole check. It is the
  same start step, start.lock and checks as Review now. The checks are the switches, the working hours, the limits, the
  wait for an author and a head already reviewed. One that must wait stays queued. Your own PRs are queued as before,
  right after the cards are written, and start there. So within a queue the order holds among what is queued at that
  moment. A PR of a repo read later in the check comes after one that started already. Between two checks the tick
  (every 10 s) starts the next, not at the next check. It does so when a worker comes free (a pass ends, its time limit,
  your Stop). After the end of a pass on someone else's PR (`watch-prs.py release`, end-pass) that tick is a check, the
  one its end asks for. Its card leaves Reviewing now ("A pass of this Mac that ended after its card's GitHub data was
  read wins over that data"), and the check starts it. A private review's or a conflict pass's end asks for none, so the
  tick starts it alone. A session that died does not count (a Claude Code that fails at its start would take the queue
  one PR a tick). Nor does an Update's or Shut down's Stop. While a start fails (failing.json) only the end of the check
  tries it again. The hold is on that repo's PRs (a folder, clone or fetch), that PR (its own start), or every PR (not
  logged in, tmux).
  Why: the maintainer: "my prs new review shows Go first, while a new worker hasn't picked up the job yet, even though
  there were free workers", then "what's the point of go first if it automatically picked up and there's little time it
  is visible".
- **A review that cannot start holds back only its own PR; a second PR failing the same way holds back every PR.**
  A session's start that fails (tmux's "command too long") is held for that PR alone (failing.json `"web#77"`). It is
  said once, a warning in the Errors panel, and tried again at each check. The next PR starts in the same round. Only
  when a second PR's start fails with the same reason in that round (tmux missing) is it every PR's (`""`, an error).
  Then the round ends, as before. A login check that fails (not logged in, no answer in time) is every PR's at once. It
  never depends on the PR. The header says *"Review can't start: web #77"*, why in its hover; the PR's card says why;
  the Health row names each PR in amber. A PR that leaves the line drops its hold. The page grows by the header's own
  module (`ui/bgline/`, about 1.4 KB), and `dashboard_bytes` is raised. While none starts, the header's *"Background
  reviews not starting"* opens Setup only when Setup fixes the cause (not logged in, `startfail.setup_fixes()`). Any
  other cause opens the Errors panel, whose Health row names it (162 bytes, and `dashboard_bytes` is raised).
  Why: on 2026-10-09 from 22:47Z no background review started, because trading #196's start failed at every check and
  ended the round. So #195 waited behind it all night. On 2026-10-10 the header sent tmux's "command too long" to Setup,
  which has nothing for it. The maintainer: "that's a weird easteregg, clicking on background reviews not starting opens
  the setup".
- **A private review after a push waits until you stop pushing**. The wait is `quiet_minutes` with no new push, at most
  3 × `quiet_minutes` after the first. A running one goes on. Review now does not wait. With 0 there is no wait.
  Why: the maintainer, on a PR waiting 28 min: "this is waiting very long time". Behind it, four private reviews of one
  PR in 15 minutes, one per push, each on a head already left behind.
- **A PR of yours is queued by the check that sees it, the one that read its card.** The check hands a new PR or a push
  of yours to its decision right after it wrote the cards. The decision is `mineevent.seen`, once per head, with the
  same switches, limits and wait. The dashboard queues nothing (one reader of GitHub, above). Not while shut down. Until
  then its card says "Starts by itself", with no Review now. Pushes into an entry already queued count once against the
  daily limit. They make one pass.
  Why: the maintainer: "there was a review now button, so why didn't it autoreview? why do I have to do it manually?"
  (the page showed Review now for minutes before the watcher's check saw the new PR); the page now shows only what the
  check saw.
- **On your own PRs, an edit of the title or description is new, as a push is.** The private review keeps their hash. An
  edit since gets the next private review (after the same wait) and allows Review now. A review from before the hash
  counts as unchanged. A finding about them shows under "The PR description". Others' PRs: unchanged.
  Why: the maintainer: "pushed changes but still my prs show outdated suggestions" (both findings were about the
  description, fixed by editing it; the head stayed, so nothing was new).
- **An edit of only the title or description gets a short pass on the text, not a full review.** Your own PRs only. On
  someone else's PR such an edit is no news and starts no pass, as neither holds anything there. The description is not
  reviewed and an ask on the title holds nothing. At the head already reviewed, the pass reads the new text against the
  review it has. It checks the claims the text makes (tests, commits, the ticket's acceptance criteria). It marks the
  findings about the text fixed or open, and adds findings about the text only. The code's findings stay as they are.
  One event toward the daily limit. A push still gets a review of its code (a recheck after the first review, above).
  That holds also for one that comes before the short pass starts (its queue entry becomes one). It holds for one that
  comes after too (self-start refuses it and queues that review in its place). Review now on a PR with nothing queued is
  a full review.
  Why: on 2026-10-03, 8 full private reviews in one afternoon came from description edits alone, the head unchanged; the
  maintainer: "I wish to automate what can be automated" and "be more conservative on the token usage".
- **A ticket edit or a new Jira comment after the private review makes the review out of date.** The review keeps a
  print of its ticket and the ticket's story, with their text, their comments' count and last edits. My tickets' Jira
  read at each check compares it (`bin/selfticket.py`, one search for every key). A change marks the review
  (`ticketChanged`). The card says "Changed since its private review: API-4816 edited", the PR is not ready, and the
  next check queues one recheck, with no wait for pushes. That recheck reads the ticket again first and makes the
  criteria table again; its end drops the mark. Edited back: the mark goes. No Jira login: no marks. A review from
  before keeps the ticket as it is then, with no mark. PR Watch's own sessions' comments (the status comment of your
  account, and the ids `jira-comment.py` records in `~/.config/jira/own-comments`) are not a change. Code:
  `bin/myprs/ticketchange.py`.
  Why: the maintainer, 2026-10-19: "the question is when it is really ready, when there are no comments, no gaps, no
  dependencies, nothing to discuss with architect, everything is green and it satisfies everything", and "by satisfies
  everything I mean the latest status quo, architecture + ticket + slack + jira corrections".
- **A change to a reference-repo file the private review read makes the review out of date, and a short pass checks only
  that change.** The review's session notes each file it read with `refs.py show` or `grep` and the commit
  (`<state_dir>/refs-reads/<session>.json`); self-end keeps them in the record (`refsRead`). A detached process runs
  after each check (`bin/selfrefs.py`, only while a PR of yours holds reads and reference repos are set). It fetches the
  repos and compares. A read file that the repo's main changed since marks the review (`refsChanged`), under the repo's
  own name ("architecture changed", never "the architecture"). A team's reference repo may be a shared library or an API
  spec. The next check queues one short pass at the same head. It runs `refs.py diff` on the read files and asks only
  whether the change contradicts the PR. Earlier findings, criteria and summary stay, and a contradiction is a new
  finding. Its end moves the files to the new commit and drops the mark. A pass that reads the PR anyway (a push, Review
  now) gets the same ask as one more line. A change to other files marks nothing; a commit the folder lacks (a
  force-push) counts every read file as changed. Changed back: the mark goes. No reference repos: nothing is recorded,
  fetched or said. Code: `bin/myprs/refschange.py`.
  Why: the maintainer, 2026-10-19: "the question is when it is really ready, when there are no comments, no gaps, no
  dependencies, nothing to discuss with architect, everything is green and it satisfies everything", and "by satisfies
  everything I mean the latest status quo, architecture + ticket + slack + jira corrections".
- **A My PRs card that needs work on the branch gives a line and a prompt; it changes nothing on GitHub unless you press
  Rebase now, or Auto-rebase is on: then My PRs rebases and pushes a PR of yours that fell behind main.** A branch
  behind main (its Stale main check red, or main's head not in it) or in conflict with main says so in red. It comes
  with Copy as prompt. That text states the branch's state only (main's sha, the branch's base, the files in conflict),
  no rebase or push step. Why: the maintainer chose "only prompts ... or at least a message visible in UI red" over an
  Update branch button; then "need a job that will monitor main changes, fetch periodically, and if main moved, rebase
  open PRs", "I think it should be a part of that app instead", "try to ship auto rebase my prs until I arrive, I want
  them rebased"; the prompt's text, "copy as prompt shouldn't instruct to do anything dangerous".
- **Auto-rebase is off by default, one switch next to the My PRs title, and never overwrites or guesses.** On, each
  check rebases every PR of yours behind main (base main, not a fork, no private review running, inside the working
  hours). It works in a worktree of pr-watch's own clone and runs the repo's Auto-rebase check. It pushes with
  --force-with-lease=<branch>:<the head it read> and leaves one PR comment (below). It skips on conflicts, a failed
  check and someone else's commits. It skips on your local unpushed commits or uncommitted changes in your checkout of
  that branch. It skips on a push made meanwhile. A skip is red on the card and one warning in Errors. It makes one try
  per (main head, PR head).
  The check command is set only on the Mac, never from the phone.
  Why: the maintainer: "it should be togglable", "yes, put it next to My PRs". Each push reruns CI and may drop
  approvals, so it is opt-in. A command run on the Mac is risky from the phone, as the terminal is.
  Then (2026-11-05): a rebase pushes only onto the heads it started from. The lease is on the PR's head at the start,
  not on the picture, which the check refreshes every minute. If the base (main, or the PR below) moved since the start,
  nothing is pushed and the job ends as a lost lease: "the base moved while the conflict was solved; the next check
  rebases again". A job kept without a start head pushes nothing. Why: the maintainer's session reported that PR Watch
  overwrote its two fresh pushes on a stack of three PRs. The conflict session ended after the check had refreshed the
  picture, so the lease matched the new head and the old rebase went over it.
- **A rebase by pr-watch moves the PRs of yours built on the rebased one.** When Auto-rebase or Rebase now pushes a PR
  of yours from head O to N, the PRs built on it follow. Each open PR of yours whose base is its branch and that still
  holds O gets its own commits moved onto N (`git rebase --onto N O`). They are pushed with lease. Then the PRs built on
  that one follow, base first. The same skips, comment ("Rebased on #149 `472b1ff`, which is now on main `20b8045`. This
  PR's diff is unchanged.") and carried-over review apply.
  Only pr-watch's own pushes count (kept with the base PR's result, its last five). A PR whose base someone else rebased
  is left alone. One passed over (its private review ran) moves at a later check while Auto-rebase is on, or by Rebase
  now on its own card. Rebase now's question names the PRs that follow.
  Why: the maintainer, on a PR red "Conflicts with feature/…" after Auto-rebase rebased its base PR on main: "why is
  this not rebased yet?", then "yes queue it as bug"; `git rebase --onto` applied clean.
  A push PR Watch's own fix session made on Auto-push's word counts as pr-watch's own (2026-10-16). The PRs built on it
  move at the next check, the same way ("Rebased on #107's new head `1d428fc`."). A stacked move that conflicts says
  "conflicts with #107's new head 1d428fc: <files>" on the card and in actions.log. With the PR's Auto-fix on it is
  handed to the PR's session as a change (`pr-watch-ctl.sh change`), once per (that new head, the PR's head).
  Why: a story's #108 sat on #107's old head, DIRTY, for 30 minutes after #107's fix session pushed, and nothing said
  so. The ticket's session had to ask and rebase four PRs by hand.
- **When the PR yours is built on merges, Auto-rebase sets your PR's base to main first, then moves it onto main.**
  A PR of yours gets `gh pr edit <n> --base <default branch>` when three things hold. Its base branch has no open PR.
  The newest PR there is yours and merged into the default branch. The base branch is gone (deleted with the merge).
  Then only its own commits (after the last one it shares with that PR's last head) are rebased onto main. It has
  Auto-rebase's skips. Its comment says "merged", never "rebased", for the PR below, "#152 merged; rebased on main
  `20b8045`. This PR's diff is unchanged." One on main already gets only the new base; a base GitHub refuses to change
  is a skip, red, nothing pushed. A PR on someone else's open PR, or on a branch that lives on (develop), keeps its
  base.
  Why: #153 (2026-10-06). GitHub Enterprise deleted #152's merged branch but left #153 on it. So it kept the deleted
  base, showed its old head and DIRTY after the push, got no CI, and its note said "#152 was rebased on main". The
  maintainer (2026-10-08): "maybe PR watch should learn a thing or two from ticket workflow", then "queue 123".
  Then (2026-11-05) it also runs for a PR in Conflicts with main, before any conflict session. Why: #139 sat in
  Conflicts after #138 merged and its branch was deleted, since only Behind main set the base (6a0237a66).
  Then (2026-11-10) a PR Watch session never sets that base or rebases itself. A team rule in the maintainer's own
  skills says the session does it at once. That rule holds only for sessions the maintainer runs by hand.
  Why: a build session planned `gh pr edit --base main` for after the merge. The guard refuses its rebase and push, so
  the PR would be left half done. The maintainer picked "PR Watch" at 18:53. Items: bugs Then (2026-11-10) the session
  sets a base only for one the plan got wrong. That is while the PR below is open or the base is a plain branch. After
  the PR below merged it never does.
  "session-never-retargets", app "session-github-words".
- **A rebase's PR comment (Auto-rebase or Rebase now) says only what the PR's readers need.** What it was rebased on and
  why ("Rebased on main 1a2b3c4 after #72 merged"), the new head and the old one, in plain words whether the changes
  moved ("The changes are the same; only the base moved." or the files whose patches changed: "worth a second look"),
  and the check only when one ran. No footer, nothing about pr-watch or its settings, no tool names. A PR built on
  another says it as ticket-workflow's push note does, without the heads: "Rebased on #73 `6a8e0a4`, which is now on
  main `20b8045`." or "#152 merged; rebased on main `20b8045`.", then "This PR's diff is unchanged." (the two rules
  above; the maintainer, 2026-10-08: "queue 123").
  Why: the maintainer: "Auto-rebase by pr-watch, for the PR's author. is a redundant line, no need for it", "just a
  message about the rebase and if anything else important as well, but not the apps status and stuff", then, seeing the
  footer again: "I thought we discussed not adding this kind of things".
  Then (2026-11-05): the note is posted only when the rebase moved the head. A rebase that replays nothing pushes
  nothing and says nothing. A PR that was just rebased is level with its base until the next check. So a review that
  ends first does not rebase it again (#140 got the same note twice, "(was <same sha>)").
- **PR Watch hides its own older notes on your PRs as outdated (2026-11-05).** A note of PR Watch's kinds carries a
  hidden marker line. The rebase note (PR Watch's and your ticket sessions') has `<!-- pr-watch:rebase -->`. The
  progress and lock notes your sessions post have `<!-- pr-watch:progress -->` and `<!-- pr-watch:lock -->`. At each
  check, on each open PR of yours, every marked comment by your login except the newest of its kind is minimized as
  outdated. One already minimized is skipped. When the PR merges, all its marked comments go, whether the check sees the
  merge or PR Watch merges it. Rebase notes from before the marker are matched by their exact start ("Rebased on ",
  "Rebased onto ", "#<n> merged; rebased on main"). A comment with no marker is never hidden, such as a fix note, a
  reply to a finding, anything a person wrote. The check's one read of the PR's comments serves it; a merge by PR Watch
  reads them once. The ticket-workflow skill puts the marker in its rebase note.
  This fits the rule above (no footer on the rebase note). The marker is a hidden line that shows nothing, not a footer,
  and says nothing about PR Watch to a reader.
  Why: the maintainer (carried by the topic session, 2026-11-05 12:10): "prw should hide the old progress/lock messages
  as outdate too, after making those changes, notify pr-watch-dev". Seven rebase notes on #140 had been hidden by hand.
- **The PR's ticket's session hears each rebase, move and skip by pr-watch in one line, and answers nothing.** After
  Auto-rebase, Rebase now, a stacked move or a new base after the PR below merged, pr-watch puts a line in the PR's
  thread. The line says what it moved onto, the new head and the patches word ("rebased onto main a718468, new head
  9f8e7d6, patches unchanged"). Or it says a skip's why and whose ("…, yours to do"; a push made meanwhile, "pr-watch
  tries again at its next check", only with Auto-rebase on). Auto-fix's rule holds: only with the PR's Auto-fix on,
  never to a session stopped or that said not mine. Once per (main head, PR head) and outcome; no ack, no clock. PR
  Watch's own fixer hears no skip (pr-fix never rebases on main). The words are the rebase plugin's (`session_line()`);
  the host's `rebase.done` point brings each result to `bin/rebasetell.py`.
  Why: on 2026-10-13 a ticket's session had Auto-rebase and its own rebase race twice for one branch. Its push lost the
  lease, because nothing told it pr-watch had rebased. Now ticket-workflow rebases only when Auto-rebase is off or
  pr-watch skipped the PR, so it must hear both.
- **Auto-rebase is one switch for every repo, none per repo.** The switch next to the My PRs title (the same as Settings
  under Reviews and the panel's "Auto-rebase" row) alone turns it on or off. Repos and Settings under Repos & rules have
  no Auto-rebase switch, and `set-auto-rebase` with a repo is refused. A `repos[].auto_rebase.on` an earlier version
  wrote is ignored and dropped on Save; `repos[].auto_rebase.check` stays. Rebase now and Rebase all behind stay. Every
  flip is a settings.log line.
  Why: the maintainer, after v1.64.0: "no need for autorebase per repo", "just my prs autorebase that's it, cause I can
  rebase only my prs, at least I have the right only for that". It only ever touched their own PRs, and a switch per
  repo read as if it might touch others'. It replaces "Each repo has its own Auto-rebase switch".
- **My PRs' switches are one flow: Review, Fix, Push, Merge; Auto-rebase stays by the title.** The title and its count
  on one line, never wrapped, Auto-rebase at its right end. Under the summary line, in a soft inset, sit Review (Private
  review), Fix (Auto-fix), Push (Auto-push) and Merge (Auto-merge). Each is a slim switch with its name under it. The
  line between two switches that are on is green, else dashed grey. Push shows greyed and cannot be turned while Fix is
  off (it replaces "shows while Auto-fix is on"); Merge does not depend on Push. A step's name shows its "?" words on
  hover and focus. On a phone one step per row, the lines vertical. Each switch keeps its config key, its settings.log
  line and what it does. The summary line no longer says what Auto-rebase pushes (its "?" does).
  Why: the maintainer (2026-10-07), on four switches squeezed beside the title ("Auto-/rebase" and "My/PRs" wrapping):
  "need a better layout for these controls ... give me some options, maybe even a different toggle style", then "B: The
  flow".
  Then (2026-10-09) the flow sits in one row as a stepper. It has four equal columns, each switch with its name centred
  under it on one line, no words under the names (here and stacked). The switches are on one level, with the line
  between two running from one switch's edge to the next one's. A name's hover and focus show its "?" words. Below 560
  px it stacks, one step per row. Why: at a band about 600 px wide the words wrapped onto 2 or 3 lines. The steps sat at
  uneven heights and the lines were stubs. The maintainer: "I don't like how this looks", "A" to the stepper, then "no
  need for those hints under the names, make the names hoverable as tooltips".
  Then (2026-10-09, later) the row holds down to a 300 px window. Below that it stacks. The page keeps 16 px each side,
  so the flow's own limit is 268 px (`@container (max-width: 267px)`); every phone keeps the row. Its CSS and JS say why
  267 px. The page grows 311 bytes, `dashboard_bytes` raised. Why: in a 546 px window the flow stood one switch per row.
  The maintainer: "I think this doesn't need to be vertical so soon anymore", then "yes queue it" to
  specs/flowrow-accepted.png, where a 320 px small phone keeps the row.
  Then (2026-11-14 20:05): the card's title line says "private reviews" only, with no "nothing goes to GitHub". The
  fold's act words, Push and Mark it ready on GitHub, are blue words in the owner cell, as Start a fix session is. A
  disabled switch is grey, so Auto-push is never bright green while Auto-fix is off. Why: the maintainer picked A for
  [app-ux-6], blue words, over small boxes, which make each row 8 px taller.
- **Merge only into main: PR Watch merges a PR of yours once it is approved and green, never one into another branch.** Merge
  (`auto_merge.on`, off by default), the flow's last switch, merges at each check, inside the working hours, a PR of
  yours with `gh pr merge --<method> --match-head-commit <the head it read>`. The method is squash unless Settings under
  My PRs says merge commit or rebase. The PR's base is its repo's main branch. It is approved (GitHub's review
  decision), every check green (none yet, it waits), mergeable, and not a draft. It has no open finding, fix only in
  your checkout, teammate's comment or call on its card. No finding is left open by a review of an earlier head. No
  private review runs or is queued. Never `--admin`, never GitHub's own auto-merge. The repo's branch rules decide. A PR
  into another branch is never merged; its card says "not merged: its base is <branch>". A merge GitHub refuses is kept
  with its answer (amber on the card) and tried again at the next check, once; a push starts again. A failure that is
  not GitHub's answer (the network, GitHub down, the rate limit, the login) counts no try. It leaves an error record,
  and the next check tries again. A merge is one line in Activity ("merged #73 · squash") and one notification. While
  Merge is on, each card says "merges when approved and green" or what it waits for. The settings.log line names it
  "Merge switch". Only a head current with main merges. In a repo without a Stale main check, a PR behind main waits
  ("waits: behind main"), and one not compared with main yet waits too. An updated head waits for its own green checks.
  Where the repo has that check, the check decides. One PR merges per repo at a check. Main moved, so the others wait
  for the next check, which compares them with it. A PR GitHub blocks (`mergeStateStatus` BLOCKED) while nothing on its
  card holds it is not tried. Its card says why in amber, with the checks an open PR into the same base ran that it
  never ran, else "a rule of the repo PR Watch cannot read". Its Checks line then counts only what ran and names what
  never ran.
  Why: the maintainer (2026-10-07): "to mineheader flow add Merge toggle", "merge only into main, never into another
  branch", and "lgtm" to PR Watch merging by itself. GitHub's own auto-merge is off in the team's repos. Current with
  main (2026-10-08, "queue 123"): a PR that removed a method broke main with no conflict. This was because a PR merged
  just before it still called that method. Blocked (2026-10-13): "now what's holding the merge?", on a PR moved to main
  from a feature branch, all green on its card. The checks a PR into main gets had never run on it.
  Then (2026-11-14 12:01): with Merge off, a PR that is approved and green needs you. Its bar says "Merge on GitHub ↗".
  Was: it folded as clean and nobody merged it. The maintainer, "your picks" to [app-ux-2].
- **Merge counts only a person's approval of the PR's current commit.** GitHub's review decision must say approved.
  A person (not PR Watch's own approval, core/reviewbody.py `is_own()`) must have approved the head, or an
  earlier head whose patches the head keeps. That is, every push since only rebased it (git range-diff "=", as
  Auto-rebase compares). Otherwise the PR waits with "waits for an approval of the new commit"; with no person's
  approval at all, "waits for an approval". The compare runs in pr-watch's clone once per head, at the watcher's
  check, only while GitHub says approved. One that fails is tried again at the next check, and the PR waits meanwhile
  (`bin/automerge/approval.py`, its answers in `<state_dir>/automerge/rebased.json`).
  Why. A critic's hole in the maintainer's fully automatic flow (2026-10-13). A teammate approves, and a later comment
  makes the fixer push new code. In a repo that keeps approvals after a push, Merge merged code nobody saw. The
  same with an approval PR Watch gave by itself on a teammate's side. The maintainer said "yes, queue everything".
- **Ask for reviewers asks one when GitHub asked nobody; a push that loses someone's review asks them again.** Two
  switches, on by default, in Settings › Automation (`bin/reviewask/`). Ask for reviewers (Settings ›
  Automation, `tickets.ask_reviewers`) works at the check after PR Watch's session's PR is first seen. GitHub has
  requested its code owners by then. When GitHub requested nobody and no person reviewed it, one person is
  requested. The one is a person who reviewed the repo's PRs merged in the last 30 days. They go in turn by login, so
  the next PR asks the next one. This happens once per PR. Ask again after
  fixes (Settings › Automation, `ask_again.on`) works at each check, inside the working hours. Whoever's approval or
  change request a push lost is requested again, once per push, after their comments on the card are answered. Lost
  reads as Merge reads it, with one helper (automerge's `stands()`). It means a review given at an earlier head the
  head did not only rebase, or one GitHub dismissed at an earlier head. A head the compare cannot tell yet waits.
  Never a bot or you, never a draft; a bot GitHub requested is nobody asked. A request is the REST
  `requested_reviewers` call, not `gh pr
  edit`. One GitHub refuses (no collaborator, someone gone) is passed. Ready asks the next in turn, and Ask again
  keeps it asked for that push. Only no answer is an error. pr-fix's push note for a push that only rebased
  says "rebase only, same changes". The page grows about 1 KB (two fields' help, two tour stops).
  `dashboard_bytes` raised to 1069430, which also takes in 1.9 KB that grew on main before, unrecorded.
  Why. The maintainer, 2026-10-13, a thought experiment of the whole flow running by itself. That goes on until it
  "waits for an approval, and then it merges on its own without me doing anything". Also "consistency and congruency
  is key, take from ticket workflow the inspiration and make it automated". Before, Ready only ran `gh pr ready`.
  Nobody was asked, and a push that dropped an approval left the PR waiting for ever. Confirmed with "yes, queue
  everything".
  Then (2026-10-29) Ask again also asks a teammate who only commented. It does so once a push carries the fixes of all
  their comments and each has its reply. They are requested again, once per push, as one whose approval a push lost.
  Why. In orders #170, on 2026-10-29 Lena's 8 comments were fixed and answered at 17:01, but GitHub had dropped his
  request when he commented. Ask again asked nobody. The maintainer said "yes".
- **Reviewers come from groups you set; Ask for reviewers asks the whole group (2026-10-29).** In Settings a group
  is a name and its GitHub logins. Each repo may pick a group, and one group is the default for every repo without
  its own. When PR Watch first sees your PR, Ask for reviewers asks every member of the repo's group, or of the
  default group, once. Those GitHub already asked count as asked. With no group set, it keeps the rule above. That is
  one recent reviewer, in turn. Each PR's card has a Reviewers row. It shows who is asked, an × to take one off, and +
  to add a person or a whole group. So no GitHub page is needed. Its look is drawn and shown before it is built.
  Why. The maintainer, 2026-10-29, after the team's review was asked by hand on three PRs and #170 had waited with
  nobody asked. He said "only guys working in java repos", "there should be a configurable list of usernames, maybe
  per repo as well, and with ability to create groups of users, and indicate the group instead of a list each time,
  some users may have different needs". Then in the quiz, "The whole group", "A default group", "Yes, a Reviewers row".
  Then, on the mockup (dev/mockups/reviewer-groups/sheet.png), the groups are the Groups list Settings › Repos &
  rules already has for the review rules. It is one list for both. Each group's line says which repos it is asked
  for, one marked Default. The Reviewers row is a row of its own under the card's fold, beside Review, always there, an
  approval kept in it (Roman `✓`). Only a PR PR Watch sees for the first time asks its group; PRs already open keep
  who they have. Ask for reviewers' switch moves from Your tickets to Your PRs in Settings › Automation, with a
  Groups › button to the list. In the quiz, "A: its own row", "Same list", "Only new PRs", "Move to Your PRs".
- **A story can wait for someone outside GitHub: one mark per story, amber on the PRs it holds, and Merge holds
  them.** A mark, *"Waits for Lena: which markets count as void?"* (who, what, a link if any), is kept per
  ticket. The ticket is the PR's story, as one dev session per ticket keys it. A PR with no ticket is its own
  (`<state_dir>/waits.json`, bin/waits/, bin/waitmark.py). Any session or tool sets it with `pr-watch-ctl.sh wait
  <repo> <pr> "<who>" "<what>" [--link <url>]` and clears it with `unwait <repo> <pr>`. On the card, the ⋯ menu's
  Waits for someone… opens a small form (the Mac only). The mark's line in the card's Waits part has Clear (the
  phone too). Each change is one line in actions.log. While it is set, every PR of the story is amber "Waits for
  Lena" with what for and the link's name under it. The opened card's first sentence and the panel's word say it
  too. Merge never merges them. It says "held: waits for Lena", before any other wait. Review, Fix and Push go on.
  The mark goes when it is cleared, or once no open PR of yours is on its story. While Jira is still asked for a
  subtask's story, wait and unwait are refused and the card offers no form. A mark kept under the subtask would hold
  that PR alone. PR Watch's messages to sessions name both commands. The page grows 7.5 KB (the component, its form
  and its words). `dashboard_bytes` raised to 994083.
  Why. The maintainer (2026-10-12), on three PRs of one story green "Nothing open · waits for an approval" with
  Merge on, while a question on Slack was open. He said "we are waiting on something to be clarified, but the UI shows
  green and ready for approvals, how shall we handle this case to be more visible?", then "queue the mark".
  On 2026-10-16 a wait holds the PR it names and every open PR of yours stacked on it. Its base chain reaches the PR,
  in that PR's repo. `wait … --story` (the form's "The whole story") holds every PR of the story, as before. The
  card's "Waits for Lena" and Merge's "held: waits for Lena" show only on the held PRs; the story's others go on.
  Still one mark per story, and a new wait replaces it. A mark kept from before names no PR and stays a story mark. A
  stack mark also goes once the PR it names is not open. The form's choice grows the page 1 KB. `dashboard_bytes`
  raised to 1070453. Why. A wait on one PR's question held a green, approved PR of the same story that the question
  did not touch. `unwait` was the only way out. The maintainer said "yes on the narrower wait".
  On 2026-10-22 a mark on you is your move. Its who is "you", your login, your GitHub name or that name's first word
  (bin/waits/, the names from the cards). The row, the Merge step and point 4 say "Your go"; point 4 is yours, its
  what the move. What you do shows once, folded under the row, opened in the card's sentence "Yours: …". Merge says
  "held: your go". The skills pass who "you" and what as the move. That is where, what to do, then what happens. The
  page grows 0.6 KB. `dashboard_bytes` raised to 1258434. Why. The maintainer, on a card that showed their own name
  three times and never their move, said "what does it wait for … what should I do I DON'T UNDERSTAND".
- **A private review never turns "this works once another service ships" into "Do not merge".** It says it once,
  as a heads-up in its summary. It names which service must ship what. Never as a finding, because an open finding
  holds Merge. "Do not merge" stays for what the merge itself breaks, such as the build, data, a contract. A rule in
  the pr-review skill's private mode.
  Why. The maintainer (2026-10-03), when a private review turned "deploy after the other service sends `result`"
  into "Do not merge before". He said "not a hard blocker, just an inter service communication hiccup". Where a
  merge to main deploys by itself, holding it holds the deploy for nothing. Queued 2026-10-08 ("queue 123").
- **Rebase now and Rebase all behind ask first; the automatic rebase never asks.** The question, in the Shut down
  dialog's technical layout, says what the push does (branch, head, --force-with-lease). It also names main and how
  far behind, that CI reruns, the approvals that may drop, and the check. Cancel has the focus, and Rebase is red. The
  panel asks in its rows. Rebase now runs the same steps once, whatever the switches, the working hours or Manual say.
  It never runs where gh is logged in as someone else. It is one run at a time. A check that meets one running leaves
  its rebases to the next check. A PR it just rebased is not rebased again from the head it replaced.
  Why. The maintainer (2026-10-03) agreed a force-push that can drop approvals is destructive. He said "and a button
  to rebase if it is off", "each or all".
- **After a rebase's push, your local branch follows only when it is safe.** In repos[].folder, a branch that sits at
  the head that was rebased, in a clean checkout (or none), moves to the new head. The head is fetched from origin,
  with git reset --keep where checked out, else update-ref. Anything else is left alone.
  Why. The spec's point 5; pr-watch writes nothing else into your repos.
- **A rebase that changes no patch keeps its review.** A push to a PR of yours with the patches unchanged (`git
  range-diff`, no merge commit) moves the private review to the new head. The push may be Auto-rebase's own or a
  rebase of yours by hand. Findings and marks are kept, lines move with main's changes, and the card says "carried
  over". There is no event and no pass. Changed patches get a push as always (after Auto-rebase, its pass reads only
  what changed). A PR built on another is compared from the base commit its review read, kept with the review. On
  others' PRs, an author's rebase after a pass with nothing outstanding gets the short pass that checks only the
  rebase.
  Why. Right after Auto-rebase shipped, its pushes of two PRs started two full private reviews of identical code.
  Every move of main would do it again, which is the token cost the maintainer keeps asking to cut. On 2026-10-03, a
  session's rebase of a PR onto its base PR's new head did the same. The maintainer said "I wish to automate what can
  be automated".
- **A conflict with main gets a short pass that suggests the resolution, on others' PRs; on yours a conflict session
  solves it; finding it is code.** When main moves, the check trial-merges each open PR on main in pr-watch's own clone
  (`git merge-tree`, no Claude, never your folder). Only a conflict queues a short session, after the full reviews in
  its queue, once per (PR head, set of conflicting files). It posts ONE comment (per file what each side changed and a
  suggested resolution; the author decides). The comment is replaced when the files change and deleted when the
  conflict is gone. For your own PRs it is on the card, nothing on GitHub. No lock, approval, change request or
  triage note. Counted toward the daily limit; the size limit reads only the conflicting files' diff.
  `suggest_conflicts`, on by default, global and per repo or author; Not reviewed gets nothing. The first look at a
  repo only notes what conflicts. It starts when the review's pass ends. An idle question window of its PR is closed
  for it.
  Was: A conflict with main gets a short pass that suggests the resolution. Finding it is code.
  Why. The maintainer, on a pass that trial-merged a PR and showed both sides, said "at least it assesses conflicts",
  then "how about running it but only if there are conflicts, it may comment suggestions and solutions". And
  (2026-10-21, auth #262) "yes, queue 1".
  Then (2026-10-27), state machine step 5 has no separate suggestion pass on your own PRs. A conflict there gets its
  own conflict session, which rebases and reports. The maintainer said "A conflict session replaces both".
  Then (2026-10-28), step 5 part 3 is built. Your PRs are still trial-merged (the files stay on the card), but none is
  queued for a pass. One queued before the update is dropped when it comes due (bin/rebase/conflictpass.py).
  Then (2026-11-10), a trial merge that finds a PR behind main keeps main's commit and the count behind. This holds
  even when the repo's Stale main check is green. So the card names main's commit and shows Rebase now. Why. For
  orders #194 it was behind main with a green Stale main, and its card had no Rebase now. The maintainer picked this
  at 01:05.
- **A failing check gets a short pass that investigates it and suggests a fix; finding it is code.** The cards' read
  already has each PR's failing checks (others' PRs and yours, required or not). One GitHub requires failing at a PR's
  head queues one short session per (head, check), after the full reviews in its queue. It is decided as an event and
  counted toward the daily limit. Code reads what the session needs (`bin/failingchecks/checkread.py`). It is the
  job's attempts on the commit, its failed log's error lines and end, main's last runs of the same workflow, the
  artifacts. The session reads the failing test and the code it runs. It writes per check a verdict (the PR, flaky or
  infra) and what failed, why and a suggested fix. For others' PRs there is one fold per check. Its summary is the
  check's line (`&nbsp;❌&nbsp;&nbsp;<b>test</b>
  (required) — the verdict`, a `<br>` right after it, none at its end). The folds sit in a "Failing checks" section of
  the triage note, edited in place. With no note yet, it is a comment of its own that the next note takes in. A check
  that turns green leaves the section, and the section goes with the last one. For your PRs it is under the check's
  line on the card, with Copy as prompt. Nothing on GitHub.
  Then (2026-10-29), state machine step 5 part 4 is built (bin/checksession/, skill
  pr-check). A required check of your PR that fails is run again once per head by PR Watch. It uses `gh run rerun <run>
  --failed` (bin/checksession/checktell.py), at the turn, with Check pass (`investigate_checks`) on. Still red after
  that, it starts `check-<ticket>-<repo>-<pr>`, with the check as its one job. The session stages its fix and runs
  `check-staged` (PR Watch pushes, as for `fixes-staged`) or `check-call` (a call for the maintainer). One session per
  PR, once per head and check, never while another job holds the branch. No check is told into a running session any
  more. A pass's verdict no longer decides a rerun ("Judged flaky" is gone from the card). Your press on the card
  (Re-run, a move to another session) stays.
  No lock, approval or change request. `investigate_checks`, on by default, global
  and per repo or author; Not reviewed gets nothing. The short passes are kinds in one table (`bin/shortpasses/`). The
  card has no Send to channel, because the channels are gone. It starts when the review's pass ends. An idle question
  window of its PR is closed for it (item "A failing-check pass starts when the review's pass ends"; the maintainer,
  2026-10-21, auth #262: "yes, queue 1"). A likely cause named in the review never skips or shortens it.
  Why: the maintainer: "if tests fail, comment with an investigation result and fix suggestion"; "can we include the
  failing checks in triage, does it make sense?", then "yes"; "details in a spoiler plz", then "make the title the
  spoiler instead of Details and add a space after the red cross"; an example built to it was accepted ("lgtm").
  Then (2026-10-08), on #89 whose failing check was judged flaky and nobody re-ran it: "I see yellow and red, and I
  don't see anybody fixing it".
  **Your PR's red required check is yours to fix, whoever broke it** (the ticket-workflow skill's rule). Its verdict
  names the fix, in this PR or in its own small PR to rebase on. It never says "not this PR" or "re-run" alone
  (checks-end refuses one). Flaky only when one commit went red, then green, and a flaky test still gets a fix. Each
  new failure of it on the same head (another attempt or run) gets a new pass. Others' PRs keep one per (head, check)
  and their verdicts. The card drops "the choice is yours". Why: the maintainer (2026-10-08), on #89 red on attempts 1,
  2 and 3 while the pass said "Flaky, not this PR: re-run the job": "you say not this PR, check the ticket workflow
  about how we treat failing tests that are not ours".
  **A timing test that climbs is "slower since <commit>", never flaky; main's runs show every attempt.** A timing
  test (a measured number against a limit) gets its number read in main's earlier runs' logs (`checks-log`). A green
  run's is its whole log. When it climbs run after run, the verdict is "slower since <commit>" with the numbers
  ("850 → 5090 ms"), never "flaky, re-run". Flaky only when one commit went red, then green. The pass never suggests
  moving a failing test out of the required job. Every run it is shown (main's runs, `checks-runs`, `checks-summary`)
  lists every attempt's result ("attempt 1 failure, attempt 2 failure, attempt 3 queued"), never only the newest;
  `checks-log <run> --attempt <n>` reads an earlier attempt's log. A verdict that says "never flaky" is not re-run.
  Why: on #74 (2026-10-08) a pass called a p99 of 5.09 s against 2 s flaky. It said main's run was "still queued"
  after two failed attempts. It suggested taking the timing tests out of the required job, while the number had
  climbed since a merged PR. The maintainer said "yes" to "slower since <commit> (850 → 5090 ms)".
  **Your session may say its word on a check: it shows under the check and goes to no review.** A message that carries
  only failing checks ends with the protocol and the check's own answer, never "Answer each finding". The command
  `reply <repo> <pr>
  check:<name> "<text>"`, for a check failing now, is kept under it on the card (a finding's thread's look). It waits
  for nobody, and the ack and the owner stay. A new failure of the check shows none of the words on the earlier one. A
  check not failing is refused, the failing ones listed. The page grows by 1121 bytes for it. tests/architecture.json's
  dashboard_bytes raised. Why: on trading #198 (2026-10-12) the session acked the labeler check, found it needed no
  change, and could not say so, because reply refused "check:labeler". The card kept it "on it" until the check passed.
  **Only a check GitHub requires gets a pass, and no pass ever suggests splitting the PR.** One not required (a PR size
  labeler) keeps its event line ("no failing-check pass (not required)") and its amber mark on the card. It gets no
  pass and no fold in the Failing checks section; checks-start names only the required ones. Why: on trading #198
  (2026-10-12) the pass twice suggested splitting the PR to turn the size labeler green. The maintainer said "yes" to
  no pass for a check GitHub does not require, never a split.
- **Teammates' comments on your PRs show on My PRs and go to your session.** At every check, every PR of yours is
  read. That covers its review threads and its last reviews, one GraphQL query per 10 PRs (bin/teamcomments/, a
  feature hooked to the check; `<state_dir>/team-comments/`). The rule is "The check's interval is the only timer for
  remote state". Each thread whose first comment is not yours is a finding of its own group, "From reviewers", under
  the private review's. It shows "from <login>", path:line opening the thread, its comments (the last 3, older
  folded), and "outdated" when GitHub says so. It has Copy as prompt and the status menu (Open, Done, Not relevant,
  Left as is), which marks it here only. Your reply last gives "answered, waits for <login>", muted and not counted.
  Resolved on GitHub gives "resolved", muted and not counted (from 2026-10-08 it shows as resolved and no longer leaves the
  card). An approving review's note your session said "not changed" is settled by that word. It is muted and not
  counted, Merge does not wait on it, and a drafted reply keeps Post. GitHub cannot resolve it nor take a reply under
  it. The maintainer, 2026-10-13, on a card held by one, said "I don't understand why this is stuck". The card's word
  counts the open ones with the private review's ("2 findings"). A change request outranks it, with amber "Changes
  requested by <login>" until that reviewer approves or dismisses. A pr-review lock or the old guard's hold is none
  (core/reviewbody.py, moved out of prwatch.py for it). Copy all as prompt takes them with their URL and
  path:line. With the PR's Auto-fix on, each new comment goes to the PR's ticket's session once, as a finding's news
  does. It is in bin/devtell.py's words (who, where, the text, the URL; a thread message of kind "comment",
  bin/teamcarry.py). It goes once a session on the ticket can take it. Until then it waits. With nobody on the ticket
  for 10 min, Auto-fix starts one for it ("Auto-push needs no dev session").
  Nothing is sent for your own comments, a thread you answered or one you marked. Each comment then takes a finding's
  settle flow. The message names it by its label (c812, the id of the comment that opened the thread). Your session
  says what it did with one command per comment, `pr-watch-ctl.sh comment <repo> <pr> <c-id> fixed|"your call"|"not
  changed" "<why>" [--reply "<text>"]` (bin/commentreport.py). The result shows under the comment as a finding's line,
  each with why. It reads "fixed, staged" ("fixed, pushed 4a1b2c3" once Auto-push carried it), "your call"
  (amber, a call) or "not changed". A call goes to Needs you, the panel, the icon's count and one notification
  (bin/needsyou.py). A fix goes to the review as "fixed locally", so it reads the local work again before
  the push. This is once per head the review is at. A word said while it was behind goes once it reaches the PR's
  head. A teammate's comment the session had not seen when it spoke ends the word. The comment is open again and waits
  for a new one. Auto-push counts the comments (below). The reply your
  session drafted shows under its comment with Post (a fix's once the fix is pushed). One click posts it on GitHub in
  your name, in the comment's thread, once, and the comment counts as answered at once. One that timed out may have
  landed, so it is not posted again until the next read shows it is not there. Nothing else is posted without that
  click (for a fix's reply with Auto-push on, see below). pr-watch never resolves a thread; your session follows its
  own rules. Comments told before the command existed are told once more. The stage line's Result counts the
  open comments ("4 from reviewers", amber; "1 finding · 4 from reviewers"), never "Nothing open" while one is. The
  page grows by about 8 KB for it (its component and its gallery states). It grows by about 6 KB more for the words,
  the draft and Post. tests/architecture.json's dashboard_bytes raised. With Auto-push on, your session is told to
  post its drafted replies to the comments that push fixed. That happens once the push it was told to make is seen. It
  uses one command, `pr-watch-ctl.sh post-replies <repo> <pr>` (bin/postreplies.py), by Post's path (once, the
  timed-out guard, answered at once). The line reads "fixed, pushed 4a1b2c3 · replied".
  Post every reply is on by default (Settings › My PRs, `post_every_reply.on`). The maintainer on 2026-10-13 said
  "consistency and congruency is key, take from ticket workflow the inspiration and make it automated", then "yes,
  queue everything". With it on, a "not changed" reply goes up the same way. It goes with the fixes' replies after the
  push, or at once when no push is due (nothing fixed waits to be pushed). Posted so, a no to a teammate holds Merge
  until its author reads it. They reply, resolve the thread, or approve the PR after your reply (GitHub's latest
  approval of theirs, kept by the read). Here "its author" is the teammate of the thread's latest comment, whom the
  reply answers. The card says "waits for lena to read your reply" (bin/teamcomments/readback.py). A critic's hole it
  closes. A posted reply counted as answered, so Merge could go before the teammate read the no. An approving review's
  note holds nothing. Off: a "not changed" reply keeps Post, and once posted it answers the comment, as before. One
  posted while the switch was on still holds until read, or marked on the card, because the hold is kept with the post.
  The page grows by about 1.2 KB for the switch's row, its tour stop and a gallery state. tests/architecture.json's
  dashboard_bytes raised. pr-watch
  never resolves a thread; your session follows its own rules ("A PR of yours keeps one commit", below).
  A teammate's comment in the PR's conversation is a finding the same way. So is a review's own text past 4 words (an
  approval's past 8: its thanks run longer). The code is bin/teamcomments/conversation.py; the same read takes the
  conversation's last 100 comments and each review's text. Where a line comment has path:line, it shows "in the
  conversation" or "in a review", its text whole (folded past 6 lines), its label `c<id>`. GitHub cannot resolve one,
  so Done or Not relevant closes it here. A comment of yours in the
  conversation answers only the comment it names (bin/teamcomments/named.py). It names it by its link, its quote, or
  its author's @login (then their latest before yours), in that order. One that names nothing answers only the latest
  before it. One that names someone who said nothing answers none. Post puts its reply there after the comment's link
  and quote ("> [lena](<link>): Rename the flag."), unless the draft links it already. A quote alone fits a later
  comment with the same first line.
  The maintainer, 2026-10-13: a reply answers only the comment it names. A reply marked every earlier comment
  answered, so a second drafted reply was never posted. Left out: yours, a bot's, one hidden on GitHub. Also left out:
  PR Watch's own posts (core/reviewbody.py is_own()). That is triage notes, the failing checks' and conflicts' comments,
  a rebase's comment, a pass's verdict review, locks. Also left out: a review pending or dismissed, and a short review
  text ("check comments", "LGTM"). Every PR of yours is read at every check (since 2026-10-20: "The check's interval
  is the only timer for remote state"). So a Post that may have landed is settled by the next read. A comment made
  before an update never stays unseen (2026-10-13: "why does check not recognize new comments in the PR?"). The page
  grows by about 2 KB for its words and its gallery state. tests/architecture.json's dashboard_bytes raised.
  Why: the maintainer (2026-10-06): "does pr-watch detect new comments to be addressed?" The answer was no, as My PRs
  knew only its private review's findings. Then "and yes queue comment fixing" to these three lines. One, a
  teammate's open comment on your PR shows on its My PRs card as a finding. Two, with Auto-fix on, a new comment is
  sent to the session on your branch, like a finding. Three, pr-watch never answers or resolves a teammate's comment
  on GitHub. 2026-10-08, on the Post button, "why doesn't it auto reply? do we need another toggle?", then "yes" to no
  new switch. So with Auto-push on, your session posts the replies of the comments its push fixed.
  2026-10-07, on a PR showing "4 findings" while its stage line said "Nothing open": "why isn't this auto-fixing". The
  session had fixed two of a teammate's four comments, staged them, asked about two and drafted four replies. The card
  showed none of it. Auto-push did not cover comments, and a comment stayed open until someone answered on
  GitHub. Then "ok" to this. Each comment takes the settle flow of a finding. Auto-push counts comments. Then each
  drafted reply shows under its comment with a Post button (one click posts it in your name; nothing is posted without
  it). The stage line's Result counts them.
  2026-10-12: "my pr doesn't see the comment posted", on a PR whose teammate wrote three numbered points in one comment
  in the conversation. The PR also had a review saying only "check comments". The card showed nothing and Auto-fix
  told nothing.
  Then "yes queue it" to the comment on no line as a finding.
- **A PR of yours keeps one commit, and your session replies to and resolves review comments by its own rules.**
  Every pr-watch message that speaks of a push says a fix is folded into the PR's one commit. It is force-pushed with a
  lease on the old head, not added as a second commit. The words are in bin/fixpush/words.py ONE_COMMIT, used in the
  findings' message, a teammate's comment's and Auto-push's offer. Nothing pr-watch does adds a commit to a PR of
  yours. A PR of yours with more than one commit says so on its card, an amber line under the byline: "2 commits: fold
  them into one". The commits' totalCount is read with the PR's checks, only when its head moved
  (bin/cards/minecommits.py, ui/onecommit/). A teammate's comment's message says what the comment is and asks what was
  done (the `comment` command stays, `--reply` optional). It no longer says "never commit, never push", "the reply is a
  draft" or "never answer or resolve". After the push your session replies and resolves the threads that are fixed. It
  keeps open, with a reply saying why, the ones it disagrees with or that wait on something (THREADS). Auto-push's
  message after the push says the same. The card reads GitHub. A reply of yours last in the thread marks the comment
  answered, its draft and Post gone (a Post on it is refused). A thread resolved on GitHub stays on the card as
  "resolved", muted, not counted, told to nobody, nothing posted to it. pr-watch itself never resolves a thread. The
  page grows by about 1.6 KB (the line's component, the resolved state and its gallery state, the tour's words).
  tests/architecture.json's dashboard_bytes raised. Post and post-replies read the thread on GitHub again just before
  they post. The message after Auto-push's push names only the threads with no reply of yours at that read
  (bin/teamcomments/fresh.py). The check's read may be minutes old. On 2026-10-09 a session replied between its push
  and pr-watch's message, and post-replies would have posted the same replies again.
  Why: the maintainer (2026-10-08), on a session that replied to and resolved a PR's threads against PR Watch's
  message. He said "what's up with those discrepancies". Then he asked PR Watch to learn from the maintainer's own
  delivery rules, "also 1 commit per PR, not a new commit per fix". He also said "queue 123" to this. PR Watch follows
  your rule, shows what happened on GitHub, never resolves itself. It replaces "neither your session nor pr-watch
  resolves a teammate's thread" and Auto-push's "your own rules for the commit".
  Also (2026-10-13), agreed with the api ticket-workflow session. The session rebases only when Auto-rebase is off or
  PR Watch skipped the PR. Otherwise PR Watch rebases and retargets, and the session fixes, pushes on PR Watch's word,
  posts replies and owns all of Jira. Why: two rebase races on api #197 (2026-10-12 and 2026-10-13). Also replies
  stranded when the session pushed without PR Watch's word (an open "your call" holds that word for the whole PR). The
  maintainer: "you have the authority over ticket-workflow, pr-watch-dev has the authority over the app, find a way to
  play along nicely".
- **My PRs: a colour and a word per state, what needs you first, every card folds.** Amber findings, red behind main
  or conflicts, blue reviewing, grey queued, base moved or not reviewed, green clean. These show in the mark and the
  words of the card's row (look A, no coloured edge). The ones that need you come first and open; the rest are one
  row. A click on the row opens or folds a card until the next press; a `#my-prs/<repo>/<n>` link always opens it.
  Under the row's words, what it waits for and on whom ("waits for API-12", "waits for an approval").
  A muted › before each title, right on a closed row, down on an opened one. Opened, as `mockups/cardparts` (C2 + ›,
  `specs/mycard-parts-accepted.png`), it is the card on its own darker flat surface. The surface is 78 % panel, 22 %
  black, with a faint edge, 10 px in from the band. First comes one muted sentence, what it waits for and on whom, then
  its checks ("2 open findings wait for API-12. Checks green.", `ui/minesay/`). That is the only line in the card under
  it. Then come its parts, each name in a muted left column on its first line, split by space (`ui/mineparts/`).
  Branch shows behind, conflicts, one commit. Open N lists each finding (severity and where, what, its owner, a blue ›
  with words). Session shows "API-12 ▾ is on it", the name its menu. Checks shows the check's name as its Details link
  (all green, "all 9 checks passed"). Merge shows while it is on. Review shows summary, criteria, then one line (the
  steps fold with the review's facts on it, no status line). The buttons come last. Every fold a blue › with words.
  Below 560 px each name is a heading above its part. The review's stages show only while it runs, as Reviewing now's
  bar.
  Why: the maintainer said "myprs are too crammed, it's blending everything together color-wise as well". Then on the
  mockup, "I want all of them to be collapsible". Then on #90's card (2026-10-08), "invisible spoilers, a lot of
  information, no structure", and "build it to card-structure.png". Then on an opened card (2026-10-09), "it is
  unclear where what starts, a bit of a jumble", and "your pick" to C2 + ›. The parts' component and its tour stop
  grow the page by 8 KB. tests/architecture.json's dashboard_bytes raised to 942440 (the base was already 3 KB over
  930888).
  Then (2026-10-12) the one caret of every fold (`ui/caret/`) takes the place of the muted › and of the folds' blue ›.
  It is 14 px in an 18 px column. The title is plain words. A click anywhere on the row, the title too, opens or
  folds the card. The PR's link is its number, "#97 ↗". The Session part's name shows the dropdowns' drawn ⌄, no
  ▾. Why: the maintainer, 2026-10-12, "caret lgtm" to column A of mockups/carets.
  Then (2026-10-12, part 1 of 5 of specs/mycard-owners-accepted.png) one sentence under the row says whose move it
  is (`ui/minemove/`). The owner's name is its menu, and the one action comes after it ("API-12 ⌄ has not answered 4
  findings for 49 min. Open terminal"). Under it sits where the PR stands, as Review, Fix, Push, Merge
  (`ui/minestrip/`). Both take the place of the muted sentence and the Session part. The Session part's facts (how the
  session got the PR, when it was told) sit small under the sentence. This lasts until part 2 moves them into the owner
  groups. Stop telling and Tell again stay in the name's menu. A stage that is yours is amber, beside the picture's red
  and blue. Merge says "an approval", not "1 approval", because GitHub does not say how many. The two parts, their
  gallery states and tour stops grow the page by 16 KB. tests/architecture.json's dashboard_bytes raised to 1022982.
  Why: the maintainer, 2026-10-10: "need to improve the visual on my pr cards, hard to read, a lot of text, little
  structure", then "now looks better" to the picture.
  Then (2026-10-12, part 2) the Open part lists every open item, one row each. These are the review's findings, the
  teammates' comments, the failing checks and a conflict with main (`ui/mineitems/`). The rows are grouped by who has
  them (`ui/mineowners/`, `ui/mineopen/`): a session by its name, The review, Nobody yet, You. Red groups come first,
  then amber with You first, then blue. The session's facts move from under the sentence to the head of its group. Its
  name is a menu there only when the sentence holds none, which keeps one menu per card. Until part 3, a row opens to
  the whole item as it was. One that waits for your call, or holds Start a new one, starts open. On a phone, where
  goes under the title, as part 3 has it, so nothing runs past the card. A conflict leaves Branch for a row of yours.
  Checks and Review are one line each. The review's summary, its criteria (no longer a fold of their own) and its steps
  sit in one fold. So the tour's "What it did" stop is gone. The picture's Re-run and Solve are not built. Both would
  act on GitHub, so they wait for the maintainer. The three parts, their gallery states and the tour's words grow the
  page by 28 KB. tests/architecture.json's dashboard_bytes raised to 1050839.
  Why: the same picture.
  Then (2026-10-12, part 3) an opened row has one shape for a finding and a teammate's comment. It shows what is wrong
  in full (a comment's first comment), its owner line, and the newest 3 replies (older behind "2 earlier replies").
  Then comes one row. At the left are where in full and Send to my session. Where in full is the file's path and line,
  a link to GitHub; its row has the name alone. At the right are the status menu and Copy as prompt, wrapping together
  (`findingsUi.side()`, one for both). The fix, or the suggested words, comes last behind its own fold; a finding with
  no fix has none. The severity and "new" leave the opened part, because the row says them. A row opens on a click or
  on Enter on its caret, a button with aria-expanded. On a phone each stage of the strip says one word, its state
  ("done", "stuck", "running", "yours", "ahead"). The word "under way" became "running" for a screen reader too. The
  picture has no opened row, so it follows the spec's words. A teammate's comment gets no Send to my session, because
  the server sends only findings. The page grows by 1 KB. dashboard_bytes raised to 1052162.
  Why: the same picture; specs/mycard-owners.md, part 3.
  Then (2026-10-12, part 4) a finding's row shows the title the review wrote, asked for in at most 8 words and kept
  as written. The accepted picture's own titles have up to 10, so a longer one is not refused. One with none (an
  older finding, one added on your local work) shows its problem's first sentence. A comment shows its first line. A
  check shows its name and the failing test the check pass names first in backticks in "What failed" ("failingTest").
  A long title wraps under itself, never cut with "…"; the mark, name, where and caret stay on its first line. The
  gallery's longer problems grow the page by 2 KB. dashboard_bytes raised to 1054643.
  Why: specs/mycard-owners.md, part 4; the maintainer's "hard to read, a lot of text".
  Then (2026-10-13, part 5) the opened card reads, top to bottom, its row, whose move (`ui/minemove/`) and where it
  stands (`ui/minestrip/`). Then come Waits, Branch, Open, Checks, Merge and Review (`ui/mineparts/`). The muted
  sentence and the Session part are gone. The tour's My PRs chapter gets two stops inside Open. They are "Who has
  it." on the first owner's group and "Settled." on the settled line. A card with nothing settled skips that stop. The
  gallery shows the sentence, the strip and the Open part each in the spec's five states, by the same names. They are
  one owner stuck, three owners, a review running, clean and approved, conflicts. The whole card is no gallery
  component, because it needs the page's own state. The strip's Review fact is the count alone when a review has no
  time, with no stray dot. The page grows by 2 KB. tests/architecture.json's dashboard_bytes raised to 1056915.
  Why: specs/mycard-owners.md, part 5.
  Then (2026-10-13) the closed row says whose move it is, as the opened card's sentence does (`mineMove.row()`). A
  session or the review stuck shows red, "4 findings · stuck 49 min", with the count the sentence names. It has "waits
  for API-12" or "waits for the review" under it. A move of yours shows amber, "Your move · 1 failing check" (or "1
  item" for your calls, "an approval", the open items). Who is on the rest is under it ("API-7 on 2 items"), else why
  ("test failed", "pick a session"). A session on it keeps the state's words (amber findings, "waits for API-12"). So
  do the states with a word of their own (reviewing, queued, behind, a story's wait). The menu-bar panel keeps the
  state's words.
  `ui/minesay/` loses the lines that whose move now says. These are your calls and your approval in a session's window.
  They are also a session that did not get the findings, said not mine or ended, and none told. The page grows by 2
  KB. dashboard_bytes raised to 1059398.
  Why: the review of part 5 found #194's row "2 findings" in red, "waits for API-7", under the sentence "Your move:
  the check build failed"; the accepted picture shows it amber, "Your move · 1 failing check", "API-7 on 2 items".
  Then (2026-10-22, built with "A My PRs card is calmer…", specs/card-redesign.md round 10) the Review part becomes
  one row. It has "Review", the criteria count as the dropdown that opens the review, and "What it did ›" at the
  right. The count says only met and out of scope ("AC 8 of 10 met · 1 out of scope"), because a partly or missed
  criterion is already a row in the Not ready fold. It stays one line. Opened: the summary, then two lines per
  criterion, the file's name and line only, the full path on hover. Chat, plan and Settled go in their own closed
  fold below, "Chat, plan and settled".
  Why: the maintainer chose panel 3 of `mockups/review-row/compare.png`, 2026-10-22: "I like it btw, compare.png 3"
  (`specs/review-row-accepted-*.png`); "1 partly" repeated the row above, and each thing appears once.
  Then (2026-10-22, built with "A My PRs card is calmer…", specs/card-redesign.md round 11) the page uses a wide
  window. `#page` takes the window's width up to `--page-max: 1600px` (was a fixed 1240 px). So cards get up to about
  1,100 px, room for the longest one-line row, the title row. Text that wraps (the summary, a criterion, a finding's
  details, the plan, the chat) stops at `--measure: 75ch`, about 85 characters. Up to 1240 px nothing changes; every
  tab widens, the sheets do not. A Settled row stays one line, "done" or "pushed" on it, at 520 px too. Why: on a wide
  window the cards sat in a narrow column with empty space on both sides. Past about 1,100 px width only pushes the
  right column away from the words. The maintainer, 2026-10-22: "wide window: yes".
  Then (2026-10-22, built with "A My PRs card is calmer…", specs/card-redesign.md round 12) the ticket's chat opens
  beside the card, never in it. A Chat button sits in the bar, beside Review now. It has a dot for messages you have
  not seen (the icon alone on a phone, "Chat" on hover). "Ask ›" on a row you read (a criterion, a finding, a comment,
  a row of yours or a session's) opens it. The chat has that row quoted in your draft, the quote removable. In the
  opened Review it always shows, muted, blue on hover or focus. (2026-10-24: its own hover or keyboard focus, never the
  row's. The maintainer said "why does ask get highlighted on hover from so far away, not when right above it". He
  picked "Only on Ask itself".) From 820 px up the chat takes the side column's place (Review
  queue, Repos and Recent hide while it is open). The card keeps its width. Narrower, it is a bottom sheet with the row
  you asked about above it. The "Chat, plan and settled" fold is gone. Settled is the opened Review's last fold,
  "Settled · N". The plan leaves the PR card ("What it did ›" and the ticket card show it). Why: the maintainer
  measured that a Chat button anywhere on the card sits 320 to 1,400 px from the criterion you decide on. Clicking it
  leaves what you read. The maintainer, 2026-10-22: "I want a beautiful chat button on the PR card not
  hidden in a spoiler", then "yes" to `specs/side-chat-accepted.png`, with Ask always shown faint.
  Then (2026-10-22) on My tickets' card there is no label column. Each part's name is a small muted heading over
  full-width content.
  Then (2026-10-22) the card has no sentence and no named parts. It has the step bar and one fold (the entry "A My PRs
  card says Not ready · N left before merge"). The Open part, the whose-move sentence and the Waits, Branch, Sessions
  and Merge parts are gone.
  Then (2026-10-26) a My PRs card's title gets its own line, two at most, then "…". The state sentence sits on the
  next line at the same left edge on every card (see "A PR's number sits in a column", Then 2026-10-26).
  Then (2026-11-14) a press on a row opens or folds the card until the next press, not until its word changes. The
  kept row holds open or closed only. Was: A click opens or folds a card until its word changes. The band reuses a
  status under 10 s old. Why: the folds looked dead, because each press read the whole state again, 1.7 to 2.9 s. And
  #207 folded itself when its word went green (topic
  my-prs-folds-dead).
- **A My PRs card opens with "Ready" or "Not ready · N left"; its fold lists only the points not green, each with its
  owner.** One module decides (`bin/myprs/ready.py`), on the head, with seven points. (1) The private review read this
  head and nothing of it is open or only in your checkout. (2) Every teammate comment answered and read. (3) Every
  criterion met, none partly or missed (out of scope does not count). (4) Nothing to wait for. That is no wait mark
  and the PR it builds on merged. (5) No question open to anyone (no source yet, the wait mark is point 4; "Questions
  for others" adds its own). (6) Every required check green, not behind main, no conflict. (7) Nothing waits for your
  call. The opened card's first part says "Ready" in green or "Not ready" in amber, then one row per point and an
  Approval row. Each row has its name, mark, words and owner. The mark is green dot done, amber spinner while a
  required check runs, amber dot to act, grey ring waiting. The sentence beside it says only what the rows do not. The
  closed row and the menu-bar panel say "ready" or the first missing point. A point a session owns names that session
  ("Fixing #107"), never "Your move". The session told is the owner of the findings, comments, criteria, failing
  checks and conflict. A session on a check wins for that check. PR Watch owns a rebase while Auto-rebase is on. It is
  "you" only when no session is on it. An approval is not a point, because a push dismisses it and the teammates give
  it again. Why: the maintainer, 2026-10-19: "the question is when
  it is really ready, when there are no comments, no gaps, no dependencies, nothing to discuss with architect,
  everything is green and it satisfies everything". And on #107's row "Your move · 1 failing check" while its fix
  session worked, and #109's "Conflicts · Fri 20:40" with no owner. He said "a missing point a session owns is never
  'Your move'". The plan said to also stop the check being "yours" whenever the session told is on any item of the PR.
  The accepted picture (`specs/mycard-owners-accepted.png`, #194) keeps the check yours with a session on the findings
  only. So a check is not yours when the readiness names a session as the owner of the first missing point.
  Checklist: the maintainer, 2026-10-20, on #109: "plain text looks unfinished, not... neat", then "me too s3"
  (`mockups/ready-lines`, S3). The checklist's code and styles grew the page: `dashboard_bytes` raised to 1124218.
  The page's always-loaded code grew by the part (`ui/mineready/`) and the tour's example: `dashboard_bytes` raised
  to 1095065.
  Was: A My PRs card opens with "Ready" or "Not ready" and a checklist of its points, each with its mark and owner.
  Then (2026-10-22) the checklist is gone. The card's fold lists only the points not green (the entry "A My PRs card
  says Not ready · N left before merge"). ready.py still decides.
- **A PR of yours built on another open PR is quiet when that PR moves: grey "Base moved", red only on a
  conflict.** Behind its base PR with nothing in conflict, it is grey **Base moved**. It is folded with the quiet ones
  (never "needs you", also while queued or reviewing). Its line is muted, "Base moved: 1 commit of feature/x (#72) is
  not in this branch", Copy as prompt kept. A conflict with that PR is red **Conflicts**. Red as before: a rebase of
  it that skipped, behind main, or behind a base branch no open PR has.
  Why: asked "red 'needs you', or quiet grey 'base moved'?", the maintainer, 2026-10-05: "ok" to grey, red only when
  the move makes a conflict. Rebasing on every push of the base PR is churn. The rebase that counts comes when the
  base merges, and Auto-rebase does that one.
- **Your PR's card says when its checks fail.** One line per failing check in the opened card's Checks part, *"test
  failed · required · 19:42"* (its completedAt), the name opening its Details. It is red when GitHub requires the
  check, amber when not. A required one that runs names itself (the rule "A required check that still runs names
  itself on your PR's row"). The Stale main check keeps its own line. A required one makes the
  card's edge and word red (the review's word stays, "Nothing found" too) and the card needs you. Only others make a
  green or grey card amber. Since 2026-10-13 a required one nobody has is your move, the row amber, "Your move · 1
  failing check" (the My PRs rule above). Red stays while a session has it. The panel's row says "test failed"
  unless a state that needs you, or Reviewing, shows there. Nothing goes to GitHub. The check reads your PRs' checks
  with the others', in the same query
  (`bin/cards/minechecks.py`). It does so only when the PR's head, updatedAt or checks as the PR list shows them moved.
  A check that ends or runs again moves neither of the first two, and the list carries no "required". Else the card
  keeps the last check's. The page grows by about 3 KB for it (the line and its colours, its gallery states, the
  tour's words). tests/architecture.json's dashboard_bytes raised.
  Why: the maintainer (2026-10-06), on a My PRs card green "Nothing found" while its required test check was red:
  "ci failed, nothing here"; "yes" to the line.
- **Re-run on a failing check of your PR runs its failed jobs again, on GitHub.** A My PRs card's failing check
  that is a GitHub Actions run (its Details link names the run) ends with Re-run. It runs `gh run rerun <run> --failed`
  for that run, of the PR's head as the last check read it (`dashboard/checkrerun.py`). It is kept with PR Watch's own
  re-runs in the PR's failing-checks record, "by": "you". The row says "re-running · started 01:20" until the check
  reports; a second press meanwhile does nothing; once it fails again, Re-run is back. A check of another CI has none.
  It works from the phone, and it tells no session. The page grows by about 1.4 KB (the button, its words, a gallery
  state): `dashboard_bytes` raised by that.
  Why: the accepted card picture showed Re-run on a failing check, which did not exist. The maintainer, 2026-10-13:
  "I think your picks are reasonable" (the pick: queue Re-run).
- **Merged PRs stay on the page for a day, in violet: × removes the card, Delete remote branch deletes its branch.**
  A PR the page would show (the watched repos) that merged within `merged_keep` shows in the Merged list at the end of
  All. The next rule has that list. Until then it was folded in Quiet. The setting is in Settings › General, "Merged
  PRs stay for", a time field, config.json in seconds, default 1 day, 0 none. Yours show in the same list at the end
  of My PRs (the rule after next). GitHub's merged purple is on its edge and in the word "Merged". It is `--merged`:
  #8250df light, #a371f7 dark, lighter where a dark theme needs it to read. Then it reads "merged 14:41 by <login>".
  There is no Review now, no queue, no channel, never a pass or a notification. × takes the card off the page,
  kept in the state folder across restarts; nothing on GitHub. Delete remote branch, red, on the title line, only on
  the Mac. It is only for a branch of the PR's own repo still there. It is not for one an open PR is on, based on it
  or opened from it. There it is greyed, and its hover names the PR, because GitHub would close it. It asks first in
  the Shut down dialog's layout, Cancel focused, naming commits pushed after the merge (the button says so too). It
  sends one DELETE to the refs API after two reads of the open PRs on it, never tried again once it reached GitHub. If
  it was done or deleted elsewhere, the line says "branch deleted". A refusal gives a red line on
  the card and one Errors record. The check reads them (`bin/merged/`, a plugin on the check point). It makes one
  GitHub search per host for PRs merged since now − merged_keep (a repo GitHub cannot search, the others one by one). A
  failure the check's chip already says makes no record of its own. The page grows by about 12 KB (the component, its
  gallery states, the setting's help). tests/architecture.json's dashboard_bytes raised.
  Why: the maintainer (2026-10-07): "I want to see merged branches in Quiet section, with an expiration period
  configurable in settings, default 1d, but also with a delete button", "and in my prs as well, want to see merged
  PRs", "not branches", "I see it as violet/purple shade like github", then "I want a separate Delete remote branch
  button in the card title, when it's merged, with a confirmation dialog"; × removes the card only ("Remove the
  card").
- **Others' merged PRs are one short list at the end of All, one line each, with Clear all.** Not in Quiet. It is a
  band of its own after every band, on the bands' surface (look A, no border). It shows "Merged today N" in a row's
  weight by the merge icon in --merged. The count is muted (N all of them; "Merged" when none is from today). It has
  one line each, newest first, at the surface's inner edge. A line is the title opening it on GitHub, then "web #75 ·
  sam · 14:41", then ×. The repo is bold, as a row's. The text names who merged it, "you" for your login. What merged
  before today folds under "N more from yesterday" ("from before
  today" with a longer merged_keep). × on each line. Delete branch (the card's Delete remote branch, same rules and
  question) shows on a line's hover or focus, so the line stays one line. The heading has its buttons as plain blue
  links at its right. Clear all takes every line off this page (× on each, kept in marks.json). Only a new merge shows
  again. Nothing goes to GitHub. It works on the phone too. On the Mac, Delete merged branches…, shown while a line's
  branch can go, asks once. The question has the title "Delete 4 merged branches on GitHub?" and the branches it
  deletes (one per branch, commits pushed after the merge named). It has "Kept: <branch>, an open PR is on it" (or "it
  lives in a fork"). Cancel is focused. After that, one request goes out (the heading says Deleting… meanwhile). The
  server deletes each as Delete remote branch does (two reads, one DELETE), one after another. Then there is one
  toast, "Deleted 3 of 4 merged branches on GitHub; <why one was not>". Its tour stop
  (More) shows an example while nothing merged. The component is `dashboard/ui/mergedlist/`. The page grows by about
  12 KB (the component, its gallery states, the tour stop). tests/architecture.json's dashboard_bytes raised.
  Why: the maintainer (2026-10-07): "merged branches view in All tab can do a design overhaul, can you mockup? I want
  to be able to clear them all if I want to", then "I like the new merge style" (specs/merged-all-accepted.png).
- **Your merged PRs are the same one-line list, last in My PRs; each list acts only on its own lines.** The list of
  `dashboard/ui/mergedlist/`, reused, never copied. It has "Merged today N" and one line each newest first (the title,
  then "api #89 · you · 17:39"). It has Delete branch on a line's hover, and Clear all and Delete merged branches… on
  the heading, the older folded. It is last in My PRs' band, apart from All's. It is the band's last part, under a
  thin line as between rows, no box of its own, the band's bottom padding under it. Each list has its key ("all",
  "mine") on its band and its buttons, and keeps its own lines, fold and Deleting…. The violet cards and the folded
  "Merged" group are gone.
  Why: the maintainer (2026-10-08), on the Merged today list: "this format is not used in my prs?", then "yes queue
  it" to the mockup, and "is it a shared component, can it be reused?". The look (2026-10-09): the box inside the
  band "doesn't look nice the way it is placed", then "A it is" to mockups/mergedlook's look A.
- **Every band lists its cards newest first, the repos mixed; the card's age is that time.** On All and on each
  repo's tab, Your turn too (no longer smallest first). A card's last activity (`bin/cards/recency.py`, `activeAt`)
  is the latest of several times. They are GitHub's updatedAt, its open change request, a required check or Stale
  main turning red, and a thread resolved that the watcher logged. The updatedAt does not count that. GitHub's
  updatedAt moves on a push, a comment or review, a title or description edit, and its opening. It moves on a label or
  pr-watch's own review too, because nothing else the check reads gives a push's or a comment's time. The watcher's
  other events.log lines are never read for it. Each is stamped when a check saw it (a first look logs every open PR
  as new). A card with no known time goes last, with no age.
  My PRs keeps its colour groups, newest first inside each; the review queue keeps its own order (what starts next).
  Why: the maintainer: "sort pr cards by recency, newest on top, not by tab order".
- **A session that ends early says why; each pass works in a folder of its own.** A review session's window
  stays after Claude Code ends, so its error shows the exit status and the last lines of its screen. A private
  review's error never speaks of a claim or a lock. A pass in pr-watch's own clone (a private review or not) runs in a
  worktree of it, one per PR, removed when its window closes. A folder of yours (repos[].folder) is used as it is.
  Why: the maintainer: "check error log claim lock came off or something". A private review ended 28 s after its
  start, nothing said why, and its error spoke of a claim and lock it never had. Private reviews of two PRs shared
  one checkout while both windows stayed open.
- **git never tidies PR Watch's clones by itself; PR Watch tidies one only when nothing uses it.** Each clone PR Watch
  keeps has `gc.auto 0` and `maintenance.auto false`. When a review starts, PR Watch runs `git gc --auto` in that
  clone. It runs only if no review window of the repo is open and no Auto-fix or ticket session, rebase or other check
  uses it. A
  finished pass's open window holds it too, because it may still answer your session. Why: a pass's `git log -S`
  fetched each old file as it read it. One fetch started git's tidy-up, which packed the clone under the search, and
  the next fetch failed (2026-10-12).
- **A session you stop holds its work at its stage; nothing starts it again, and Resume is yours (2026-11-12).**
  Every live session PR Watch started has Stop while its job is open, also when it is idle with work open. Stop asks
  first and says, by kind, what closes and what stays. Once the job is done the button is End session, which asks
  nothing. A PR you stop goes to a state of its own, Stopped, with You as owner and no limit, as a ticket has. Stop
  leads there from Fixing, Conflicts with main, Check failing and Reworking. Resume leads back to the state it left
  and calls that state's own start, in the same conversation and the same folder. The folder of a Stopped PR is kept:
  its staged files and a stopped rebase stay until Resume. A plan or build session's Stop is the ticket's Stop, and a
  chat stops as before. A stopped review of a teammate's PR gives its claim and lock back. Its Resume goes on in the
  same conversation while the head is the one it read, and a moved head gets a new pass. A watch session only ends.
  Why: a fix session's row had no way to end it, and an end by hand would have been undone at the next check. The
  maintainer, 2026-11-12 12:46: "if I stopped yes stopped by me means stop at this stage, and I want to be able to
  resume". Your call with a reason was weighed and dropped. A stopped conflict would lose its solved files on the way
  back, and Check failing has no way back from it. The maintainer, 13:03, to the three questions: "all yes".
  To be built by the item `session-stop-resume`, queued after its picture.
- **Every session PR Watch starts is kept 4 weeks, live or ended; a rogue one is red with End it.** Each start and end
  of a review pass, private review or recheck, conflict pass and reopened session is logged in
  `<state_dir>/sessions.log` (bin/reviews/history.py). A session answering your session is logged too. Each line says
  why it ended ("finished: 2 findings", "Stop from the dashboard", "time limit", "died: exit 1", "replaced by a newer
  review"). A start in a window that still has one ends the older ("replaced"), and each check ends one no record holds.
  The Sessions sheet, beside Activity (dashboard/sessionsheet.py, `ui/sessions/`), shows them live first. Each row has
  the state now, the actions and the units of usage. They come from the session's own file (core/sessionfile.py, the
  maintainer's usage meter's weights). It also has the card's own buttons. Its link and the panel's Sessions row count
  the live ones, red with the rogue ones. Rogue (bin/rogue.py) is a window on PR Watch's tmux server or a Claude process
  of this install that no record holds. A Claude process has its hook in its own jobs folder. It is also a record whose
  window is gone, or a window past its time limit and its time open for questions. One someone has open stays. One
  warning in Errors once a check finds the same again (a window closing as a check looks is no warning). End it acts
  only while it is still rogue, and never on the timer or the tmux server, which show as such. The look runs at each
  check while background reviews are on or a session is held. A live row says its state. A gone window's row says "its
  window is gone" once, as its rogue reason. The page grows 16 bytes for that: `dashboard_bytes` raised.
  Why: the maintainer: "I want to keep track / log of all sessions, to see if there are any rogue ones active and which
  ones have been closed and what was their job and so on".
- **Each kind of session has its own model and effort; Claude Code's own by default, for every kind.** Settings ›
  Reviews › Model per review has a row per kind. The kinds are full review of others' PRs, their recheck, your first
  private review, your private recheck, description-only, conflict, and answering your session (key `channel`). Each row
  has a model and an effort. The models are Default, Opus, Fable, Sonnet and Haiku (Claude Code's /model list, in its
  order). The efforts are Claude Code's default and Low to Max. They are stored as `auto_review.models.<kind>`
  (bin/reviews/models.py, the one table that Settings' rows and rules come from). Save keeps each kind's value, as every
  field keeps its default once saved. A config saved before keeps what it holds. The old single `auto_review.model` and
  `effort`, no longer shown, are every kind's default until then. One that is none of their choices is dropped on Save,
  never refused (nothing in Settings could fix it). The kind is decided as the session starts. Someone else's PR is a
  recheck once a pass of this Mac read it to its end. A recheck self-start that turns into a full review keeps the
  recheck's model. A reopened session keeps its pass's kind, and one reopened to answer your session is that kind. The
  kind, the model and the effort go into the record and sessions.log, for the card, the Sessions sheet and Activity.
  Activity's Models this week (bin/activity/modelweek.py) works per kind and model. It counts passes, new findings a
  pass, missed ones, and units a pass with their share. New findings count private passes only, because a review of
  others' PRs posts on GitHub and PR Watch does not count them. Missed (bin/passfound.py) is a new finding on a file the
  PR did not change since the head the code pass before reviewed. It is charged to that pass. It is unknown when git
  cannot tell, and a description-only pass is never charged. A session resumed later, by Open terminal or your session's
  message, adds its use to its pass's line. Units weigh tokens as the plan does, so the shares compare, and Settings ›
  Usage shows them in % of the plan (the entry "PR Watch reads your plan's usage only after you turn the read on"). The
  failing-check pass has its row in the table (`checks`). PR Watch's own session on a ticket has two rows, `planning`
  ("Planning a ticket", the session starts on it) and `building` ("Building a ticket"). At Build it, when the building
  row names another model or effort than the session runs on, its window starts again in the same conversation. It uses
  `claude --resume <id>`, the building flags and the same guard, with Build it as its first message. Rows that match
  send only the word. A config saved with the older `implementing` row reads as both rows holding its choice; a row of
  its own wins; Save writes the two.
  Why: the maintainer, worried about usage: "I am worried about using Sonnet 5.5 does it use less tokens? what are the
  risks?", then "yes and I want it configurable in settings". Claude Code's own by default (2026-10-13, which ended Opus
  by default and the Sonnet trial of the private recheck): "we settled on that for ME, doesn't mean it should be for
  everyone". A plan whose Claude Code runs Sonnet would spend its limit on Opus. Planning and building apart
  (2026-10-15, after the dev runners' plan/build split): "I wanna try this plan and implement thing on PR Watch as well,
  where we choose models in settings". The answer to two rows and a restart at Build it in the same conversation was
  "yes".
  Then (2026-11-04): Build it always ends the plan session. It starts a build session of its own name
  (`<ticket>-<repo>-build`) that resumes the plan's conversation, the building flags or not. Was: a restart only when
  the building row differs, else the word sent to the running plan session under its plan name. Why: the maintainer:
  "why not call things what they are?" (the rule "In the automatic flow each PR gets a fix session of its own").
  The model list is Claude Code's /model list (2026-10-15, the maintainer, showing /model beside Settings: "why are not
  these models used in dropdowns ... as in /model command", then "queue both"). It is Default (recommended), Opus,
  Fable, Sonnet, Haiku, so a row can name any model Claude Code offers.
- **A Default choice in Settings says what it is: "Default (Opus 5.5)", "Default (high)", "Default (Full review)".**
  Claude Code's own model and effort are read, never written. They are read the way Claude Code picks them. First the
  env (`ANTHROPIC_MODEL`, `CLAUDE_CODE_EFFORT_LEVEL`, from settings.json's "env" or the process). Then `model` and
  `effortLevel` in its settings.json. Else the model comes from a background session's transcript. That is one run on
  Claude Code's own model, else one on Opus, never one on Sonnet (it says nothing of the default). With none known, the
  choice shows "Default (Claude Code's)" (bin/reviews/claudedefaults.py; GET /api/config reads it,
  dashboard/settingsread.py).
  Why: the maintainer (2026-10-06): "I want to see next to default in parenthesis what is the default".
  The model list's Default reads "Default (recommended)" in the box, as /model says it. Its version and line show in the
  open list ("Opus 5.5 · Best for everyday, complex tasks"). The efforts keep "Default (High)". Every model has its
  version and line there, each known, not guessed. The model a session PR Watch started on it ran with comes first. Then
  comes Claude Code's own cache (`additionalModelOptionsCache` in .claude.json), then bin/reviews/models.py TABLE,
  shipped with each release. There is never a network call (the maintainer, 2026-10-15: "queue both").
- **A background session's allowed list stays tight: a step it is refused gets a plain pr-watch command, or its exact
  spelling on the list, never a broader rule.**
  Why: the session runs with nobody watching; a broad rule (any Bash, rm anywhere) would let a review do anything on the
  Mac. The refused steps show in Errors, so a gap is seen and closed one command at a time.
  Outside the session's folders, don't-ask mode refuses even a read-only command such as `ls`, whatever the list says
  (Claude Code 2.1.294). So a folder the session must list joins its folders with `--add-dir`, as a private review's
  record folder does (`selfreview.launch_flags()`). A full review's folder does too (`tickets_dir`,
  `reviewtools.launch_flags()`). Writing there still needs its rule on the list.
  A step kept off on purpose is no gap. A refused `git grep` (its `-O` runs a command) is info in Errors. So is a plain
  `cat` or `ls` (the Read and Glob tools do the same). Its hint says nothing is to add (the guard crate's `keptoff`,
  2026-10-09).
  Then (2026-11-11): a refused `gh pr edit` is info too, a second row of `keptoff`. A step refused only for a `$` or
  backtick in double quotes is info as well. The step is allowed, so nothing is to add.
  `grep`, `rg` and `find` in Bash are on every fixed list, never with an option that runs a command or writes a file.
  Examples are `find -exec`, `-delete`, `-fprint`, ugrep's `--filter` and rg's `--pre` (`bin/searchreads.py`). The Grep
  and Glob tools stay on for a build that has them. Why: 2026-10-16, Claude Code 2.1.301 has no Grep or Glob tool, and a
  review pass could not search its work (Errors 02322f97c03b).
  The one exception: PR Watch's session on a ticket (Start on My tickets) runs in Claude Code's auto mode, whose own
  check approves each step. Its list adds only the skills pr-implement, pr-fix, check-reference and writing-std, and PR
  Watch's command (`bin/devhands.py`'s `ticket_rules()`). PR Watch's guard stays on top, with no merge, a push only to
  its own branch and no Jira write. Auto-fix's session and the reviews keep their fixed lists. Auto mode still falls
  back to a prompt after 3 blocks in a row or 20 in all. It starts as Manual where it is off. While Claude Code's list
  shows it waiting, the ticket's row says "Approve in its session", amber, and its card has Open terminal.
  Why: on 2026-10-13, as a session you open (`acceptEdits`), one ticket's sessions stopped on a prompt at nearly every
  step. Examples are its skill, PR Watch's command, the ticket's fetch and a loop. Asked auto mode or a fixed list, the
  maintainer answered "yes, auto mode".
  Then (2026-11-06) the exception is gone. The Rust app starts every session in don't-ask mode, ticket sessions too. A
  plan session gets a fixed list of reads. A build session may run any command, and the guard checks each one. A plan or
  build session also gets its ticket's notes folder (`$WORK`) with `--add-dir`, made first if it is missing
  (`ticket_work()` in `crates/features/sessions/src/launch.rs`). Its first prompt says one refused command does not shut
  the shell.
  Why: the Rust launch moved ticket sessions to don't-ask in v1.267.0, and nobody wrote it down. On 2026-11-05 one `ls`
  of API-4849's notes folder was refused, and its plan session stopped. Since 2026-11-01, outside reviews, don't-ask
  refused only that folder, one skill and two IDE searches. Auto mode stops a session on a prompt after 3 blocked steps
  in a row. The maintainer picked "Keep don't-ask" in a quiz on 2026-11-06.
- **A hook of your own that rewrites Bash commands stays on in a background session; its lists hold the rewritten
  spelling too.** At each launch PR Watch asks each Bash hook in your settings what it does to a few sample commands. It
  adds every Bash rule of the allowed and of the denied list once more behind what the hook puts in front (`rtk `).
  Examples are `Bash(git *)` and `Bash(rtk git *)`, `gh pr view*--web*` and its twin (`bin/reviews/hookrewrites.py`).
  Why: 2026-10-15, rtk's hook turned `git log` into `rtk git log`, which no rule matched. So don't-ask mode refused
  every git command and the ticket read of a pass. `--setting-sources` without your settings was tried and drops your
  skills (55 with them, 20 without, so pr-review is gone). A hook that does more than put words in front is not covered.
  A prefix whose program shortens what a command prints has its bypass on the lists too (`rtk bypass `: `Bash(rtk bypass
  git *)`, `hookrewrites.BYPASSES`). A private review's ticket read is spelled with it (`rtk bypass
  ~/.claude/skills/jira-ticket/jira-fetch.sh <KEY>`), so the criteria reach the pass whole.
  Why: 2026-10-15, rtk cut the ticket's description lines to `...`, and `rtk recall` and `rtk bypass` were on no rule.
  Then (2026-10-27): rtk was removed on 2026-10-17 (its proxy and hooks are gone), so no hook rewrites Bash commands
  here now. The rule stays for any hook of your own that puts words in front of a command; the rtk examples above are
  history.
- **Reviews read the reference repos at their latest main**, fetched just before the pass, never a stale local copy.
  The tool never pulls, checks out or resets in those folders. A failed fetch does not stop the review. The record says
  so, and findings that rest on that repo say "as of" the last good fetch.
  Why: a local platform library checkout was found 3 days behind GitHub; the user may have their own work in those
  folders.
  Then (2026-11-10): the review lock lists the repos it read under step 2, one line each, "<repo> at <commit>".
  The commit links to GitHub, from the folder's origin remote. Why: one flat line of names and commits was hard to read.
  And there was no way to open what the review read. The maintainer picked this at 00:55.
  Then (2026-11-10): a reference may also be a docs folder with no git, or a Confluence page. A docs folder is read live
  from disk, so your own edits count. A hash of its files stands for the commit. A Confluence page uses its version
  number. Settings refuses a folder it cannot read when you save, not at the first fetch. Web pages wait for a site with
  no repo. Why: someone else, or the maintainer on another project, may keep docs in another way. It is a what-if for
  later users. The maintainer picked this at 02:37.
- **The desktop app is a Swift app today and moves to a Tauri window on Windows, Linux and macOS.** First launch opens
  the setup. App installs update by swapping the app from the release, git checkouts by fast-forward; both follow tags.
  Was: The desktop app is a small native Swift app, shipped as a DMG built by GitHub Actions on each release.
  Why: pr-watch is macOS-only. Electron would bundle Chrome and Node (about 150 MB). Tauri needs Rust. A DMG is how Mac
  apps install, so a developer only downloads it.
  Then (2026-10-29): no longer macOS-only. The window moves to Tauri ("PR Watch runs on Windows, Linux and macOS").
  Then (2026-10-31): Swift on the Mac and Tauri elsewhere was weighed and dropped. Two shells mean every menu, panel,
  notification and update built and fixed twice, for no gain in the page (Tauri uses the same WKWebView). The
  maintainer: "ok tauri then". The Swift app stays until Tauri matches it, then goes.
- **Two ways to install, both kept: the DMG app, and a git checkout with `install.sh`** (or `Install PR Watch.command`).
  The DMG stays unsigned until there is an Apple Developer ID, so macOS asks once (Open Anyway).
  Why: the maintainer wants both; signing costs a paid Apple account, left for later.
- **The installed skills are your copy: edits stay, and an update merges them with the new release.** Each skill is a
  copy in `<state_dir>/skills/<name>`, linked from `~/.claude/skills/<name>`; the release's files it came from wait in
  `<state_dir>/skills-base/` as the merge base. A file both changed on the same lines keeps yours active and puts the
  release's next to it as `<file>.new`, until you delete it. Errors says so once. Older folders in `skill-edits/` are
  not put back by themselves.
  An edit taken into the repo is recorded as the installed file's sha256 in `skills/.taken.json` (`bin/skilltaken.py
  record`), by the build that took it in. It holds hashes only, no text. At an update such a file takes the release's
  copy quietly, yours kept in `skill-edits/<time>-taken/`, with no Errors line. A real clash is a `.new` not taken in,
  or an edited script that no longer parses while the release's copy does. It goes to the session that made the edit,
  found in Claude Code's logs. The question goes in a file in `<state_dir>/channels/`, sent by the messenger. The
  session answers there with SETTLED or ASK-MAINTAINER. With no live session, no answer in 30 min, or ASK-MAINTAINER,
  there is one notification, and the Errors line says what waits and where. One channel per file and release side.
  Skills never mention PR Watch for this; yours stays active meanwhile.
  Why: the maintainer: "other sessions can edit skills, pay attention to that in the process"; links into the app lost
  every edit at the next update (or macOS blocked the write). The kept copies only helped someone who went looking. The
  state folder is outside the app, survives updates and an uninstall that keeps settings. Then (2026-10-06), after four
  "kept both versions" warnings for edits the release had already made neutral: "PR watch should not be mentioned in the
  skills themselves, but when the skills are changed PR watch should be aware of those changes, and if any conflicts
  arise with the new changes and the pr-watch app, open a discussion with the session, and if necessary wait for my
  input on this matter".
  A write-ticket you already have stays yours and is used. PR Watch's is not installed over it, even with
  `--force-skills`. Setup says so in one line.
  Why: the maintainer's own write-ticket is the skill PR Watch's was made from (2026-10-17, "yes queue it").
  Then (2026-11-01): four skills stay out of this link. They are pr-check, pr-conflict, pr-fix and pr-implement, and
  they load only in the sessions PR Watch starts. See "PR Watch's session-only skills load only in its sessions" (the
  end of this file).
  Then (2026-11-11): the write-ticket rule above goes. Every plain name is yours now, write-ticket included. The shipped
  skill is `prw-write-ticket`, and no install, update or `--force` touches a folder or link at a plain name. Was: "A
  write-ticket you already have stays yours and is used".
- **open-channel no longer ships with pr-watch; a copy installed before stays yours.** pr-watch carries each finding's
  thread itself (above), so the skill left `skills/`. An Install installs none. No update merges, backs up or removes
  the copy an older version installed (`skillsync.RETIRED`), and it goes when the maintainer deletes it. Its registry
  and the channels other sessions opened stay in `<state_dir>/channels/`; only pr-watch's own PR channels were closed,
  once.
  Why: the maintainer (2026-10-05): "so channels are not a part of the pr-watch anymore? will you cleanup? move the
  channels to my global skills and leave them there"; and no rushed deletes (2026-10-05: "let's not rush with deleting
  stuff"). Before: "if it will be a part of this app it should be a part of the repo".
- **One writing-std skill holds every writing standard; every writer of text people read points at it in one line
  and checks its new text with `prw writing check`.**
  `skills/writing-std/` has 13 rules for every text. It has the practices by kind of text (steps, screen text, messages
  and comments, PR descriptions, tickets, docs). It has all of simple-message word for word but its Jira details, and
  `check.py` (sentences over 25 words, the reading grade). pr-review and jira-ticket say "Follow the `writing-std`
  skill" once and keep their own templates, steps and details. For jira-ticket these are the ticket folder for a
  comment's file and the status comment's template. What the shipped skills' scripts print follows the same rules.
  writing-std knows rules, not its users. It names no skill, no script outside its folder and no config key, and has no
  `config.sh`. simple-message stays one release as a three-line pointer and goes on the maintainer's word, never by a
  build alone. It is written in our own words, and nothing is copied from ASD-STE100 or ISO 24495.
  Why: the maintainer (2026-10-07): "I want plain simple english universal rules applied to all things relating to
  communication, comments, tickets, descriptions, etc.", "plain english might be a duplicate for simple message, can you
  make a writing-standard skill containing all the standards and used where relevant", "there's more than one standard,
  so how about we just call it writing-std", and "you can apply those standards to the mods as well and skills, their
  outputs or displays". Then (2026-10-08): "why does writing-std know about it's usages, isn't it hard coupling?", and
  "yes" to moving each user's details out of it.
  Then (2026-11-03): every skill, prompt and program that writes markdown or other text people read names writing-std in
  one line. Before a text is posted or saved, its new part goes through `prw writing check`, and the writer fixes each
  sentence it flags. Fixed text in the app's code has a test that runs the check. Copied text (error lines, the
  maintainer's own words, a session's screen) is never refused, so no runner loses an item. Older text is not rewritten.
  Was: a skill that writes for people points at it in one line. Why: on 2026-11-03 the maintainer asked that every
  markdown writer follow writing-std, so its files are easy to read. A quiz picked naming it plus the check over either
  one alone (items writing-std-check-before-it-leaves, dev-writers-name-writing-std, ship-docs-checks-with-prw,
  rust-fixed-words-pass-writing-check).
- **writing-std keeps the standards behind its rules in `references/`, copied only where the licence allows.**
  Each rule names its source by path. A folder per source: the parts the rules use as Markdown, and a `SOURCE.md` with
  the official address, date, version and licence. Google (CC BY 4.0), Diátaxis (CC BY-SA 4.0), GOV.UK (OGL v3.0) and
  the US plain language guidelines (public domain) are copied from their sites. Microsoft is copied from its own public
  repository (CC BY 4.0), because the live site's terms allow no copies. ASD-STE100 and ISO 24495 may not be passed on,
  so their folders say where to get them, with our own summary. `references/fetch.py` fetches the copies again and stops
  when a source moved or changed its licence. It runs where the skill is built, never in an installed copy, where it
  would clash with the next update.
  Why: the maintainer (2026-10-09): "I see that writing-std is pretty small and doesn't have those standards downloaded
  from official sources as references".
- **The logs are one sheet of the dashboard: Events, Activity and Errors; the Errors sheet stays apart.** No window of
  their own. The sheet is built like Errors (title, the open tab's file, Close). Its tabs are Events, Activity and
  Errors. Events (events.log) has a row per event in Activity's style, with an icon per kind and the event in bold.
  Time, age and details sit under it. Rows go by day, and new lines are followed. Activity (actions.log's actions) takes
  the place of the old Actions tab, and the rest stays in the file. Errors (errors-history.log) has every occurrence of
  an error, one JSON line, appended under errors.log's lock. Past 5 MB it is moved to .1, and one older file is kept.
  The Errors sheet stays the tracker, one record per error with health, Acknowledge and the Support bundle. It is
  status, not a log. The Logs sheet's tab row links to it with its open count. The app opens its own pages in its one
  window, every other address in the browser; /logs leads to the sheet. A sheet's title takes the focus when it opens
  (screen readers) and draws no ring. Its code loads with the page (dashboard_bytes raised). It is the Logs window's
  page, moved in.
  Why: the maintainer (2026-10-03): "events log needs a design overhaul btw, it shouldn't be a separate window,
  inconsistent with other logs"; "errors is something status related doesn't belong there"; "add an error log to the
  logs then as well"; "what's up with that green outline on the title?"; on the rows, asked "what do you think?", took
  Activity's style. It replaces "The app opens its own pages in a window of its own" (from "events log and actions log
  should open in a new popup window instead of opening as a file").
- **A click on the menu-bar icon opens its panel; a right click the plain menu.** The panel is the dashboard page at
  /panel under the icon, with the same controls, actions and theme, never a second copy of them. Opening it never
  activates the app, so it shows on the Space you are on, also over a full-screen app. Only Dashboard, Settings and Logs
  from it bring the app to the front.
  Why: the maintainer asked for "a tray app with a view and some controls" that "should follow the theme I picked"; one
  page keeps the panel and the dashboard from drifting apart. Activating the app took you to the desktop Space of its
  window ("it opens the tray on desktop instead of on top of that fullscreen app").
- **The menu-bar panel is compact and does its work in place.** 300 px, small system type. Line 1 has buttons only.
  Power sits at the far left. At the right is one joined shape made of the interval picker, then Check now at the right
  edge. A thin line comes next, then the state. Four count tiles (your turn, reviewing, queued, my PRs) pick the list.
  Rows act in place (hover actions, a click opens GitHub). Errors and the questions show inside it. Native-menu rows
  come below (Automatic review, Notifications; Open the dashboard, Logs, Errors, Settings…; Quit in red). Only Open the
  dashboard, Settings and Logs open a window.
  Why: the maintainer: "this is too big for a tray app", "avoid redirecting to the main app when possible", "I like
  native menu stuff"; the picture is frozen at `dev/specs/panel-accepted.png`. Line 1 since then is at
  `specs/panel-combined-accepted.png` ("I am positive on the combined button", "let's swap back check and picker"; Check
  now in words: "press Check now" in the state must match the button). Its picker menu is at
  `specs/panel-picker-accepted.png` P2, one line per list ("the picker popup is too bulky for the panel").
- **The panel asks its questions in its own style: under line 1, in place of the state and the tiles, as menu rows.**
  The question is in bold, then one short muted line, then the answers as native-menu rows, Cancel last (esc). `↵` is
  only on a safe default (OK, Update now), else Cancel keeps the focus. Shut down, Stop and Quit are red rows. Esc or a
  click outside cancels. The dashboard keeps its dialogs. Quit with a running review asks there, and the app does not
  ask again. The state has a thin line under it too.
  Why: the maintainer: "put a delimiter line under the state line as well, and the confirmation dialog in the menu panel
  is too bulky, doesn't follow the style of the menu panel". `↵` on a destructive row would stop a review on a reflex
  key. The dashboard focuses Cancel for those.
- **The panel's first line holds only its buttons, one line; the state has a line of its own under a thin line, in
  full.** It wraps to a second line when long, never cut with …. The interval button says only the interval, and the
  hours stay in its menu. Opening the panel says "Updating…" until fresh data comes, 3 s at most, never an old "data
  from".
  Why: the maintainer sent the panel with "data from 07:01" over three lines and the pill cut ("every 1m · 08:00–2…").
  Then the state was cut in 8 of 13 states, and on the sheet: "I like the separate line for the text, but needs a
  delimiter line under the top row with buttons". The dot stays on the first line of a wrapped state, the words under
  the first word: "the red dot is going places".
- **The menu-bar icon follows the menu bar, never the theme; shut down shows a corner badge (red power), a critical
  error its red dot.** Manual only dims it; the number of your-turn PRs stays after it, with what needs your call on My
  PRs added ("Auto-fix pushes once everything is settled; what waits for your call shows plainly").
  Why: the maintainer: "when it is powered off or paused I want an appropriate icon in the menu bar, with an indicator
  in the corner of the main icon", and "the icon shouldn't follow the theme, but the os theme, cause if the menu bar is
  white, I want the icon to be black independent of what theme I've chosen".
  It changes at once with a press that changes what it shows (Shut down, Power on, Check now, the interval, the hours).
  That holds from any page on this Mac, and with any other change (the server's event stream). The 30 s read stays while
  the stream is down. Why: the maintainer: "the menu button still shows paused after unpause".
- **Uninstall leaves nothing of PR Watch running, and keeps your settings (~/.pr-watch) unless you untick Keep my
  settings.** It stops the watcher, the review sessions, every dashboard of this install and the app, and removes the
  login item. It ends by checking that nothing still runs (or says what does, and why). Only the app's own dialog moves
  the app to the Trash. An uninstall run elsewhere tells a running app (SIGUSR1/SIGUSR2) to remove its login item and
  quit.
  Why: the maintainer: "all I care is that those agents and other apps and processes are stopped"; uninstall.sh may run
  from inside the app, so the app must not leave while it runs.
- **PR Watch keeps its settings and its state in ~/.pr-watch, one folder, named by one resolver (bin/core/home.py);
  PR_WATCH_CONFIG only overrides it.** An update moves an existing install there once, by a rename on the same disk. Two
  folders are never merged (the move is part 2). Until then an install not yet moved runs on its old places (named only
  in bin/core/movehome.py). `state_dir` is no setting. A key of that name in config.json is ignored and dropped at its
  next save. The "your settings" of the Uninstall entry are ~/.pr-watch. Tickets stay where `tickets_dir` says. Why: no
  space in the path, as build tools of unknown repos run in its checkouts (dev/memory/tech-agnostic.md). It is also the
  Unix habit for CLI tools. The tickets folder keeps only tickets. The maintainer, 2026-10-22: "why not HOME", then "yes
  queue it, move config too", then "make sure the app knows where to access this folder", then "always ~/.pr-watch, env
  var is fine". So there is no state-folder setting. PR_WATCH_CONFIG is the one override, for a second copy on one Mac.
- **PR Watch feels like a Mac app, not a web page in a window.** A real menu bar has PR Watch, Edit with Find…, View, PR
  and Window. View has Dashboard ⌘1, Logs ⌘L and Errors. PR has Check Now ⌘R and the interval, Manual first. The window
  comes up painted in the theme. There is no web context menu in the app. Only content selects (PR titles, findings,
  errors, logs, code, fields), and the rest has the arrow. A hidden page runs nothing (no timers, no stream, so no
  GitHub reads for it) and reads once when it shows. A server's first answer is the cards the last check wrote. Budgets
  as tests: the DMG 12 MB (5 MB until prw and the host came in it; for both CPUs, 8.6 MB on 2026-11-01). Also the server
  60 MB, the page's JS heap 20 MB and first paint 300 ms.
  The page's side lives in `dashboard/native.js` and `native.css` (every page); the menu commands reach the page through
  one table (`prwatchMenu`). View › Reload is gone (the page reconnects by itself).
  Why: the maintainer: "people often hate on electron apps, this is very much like it, I want to avoid that hate".
- **Squashing is never an ask.**
- **The maintainer's payment details show in every install**, read only from `support.json`.
- **The header's buttons keep their words while its one row has room**, measured, never at a fixed window width. Buy me
  a coffee shows its cup alone first, then Update its arrow alone (`ui/headerfit/`). Why: the maintainer, at a window
  about 1000 px wide with half the header row empty: "why is buy me a coffee button small? doesn't it have enough
  space?".
  Before any button's words, the status drops its second part ("· again right after", "next in 40 s"; never a warning).
  A check never moves the buttons to a second row. Why: the maintainer (2026-10-09), the header on two rows while a
  check ran: "header breaks again when checks are done", then "yes" to "the header stays one row at your window width,
  while a check runs and after; when room is short, the status drops '· again right after' first".
- **The theme preview has no lines between the slices**, only a slight shadow to the right of each cut. It looks as if
  each slice lay on the next. Slices: Light, GitHub Light, Ocean Breeze, Spring, Spring Night, Steampunk, GitHub Dark,
  Dark, Cosmic.
- **Themes come in families, each with Light, Dark and Auto where it has them.** Plain (Light, Dark), GitHub (GitHub
  Light, GitHub Dark), Spring (Light = Spring, Dark = Spring Night), Ocean Breeze (light only), Cosmic and Steampunk
  (dark only). A family with both modes has Auto, its Light by day and its Dark by night, as macOS switches. Plain ·
  Auto is the default; ui.json keeps "auto" and the old ids as they are. GitHub takes GitHub's own Primer colours
  (canvas, text, accent, success, attention, danger; its green buttons), tuned to the contrast checks. Ocean Breeze is
  the light blue one. Cosmic is the calm night-blue one with a hint of violet and faint stars. Steampunk is the dark one
  in metals (steel, brass, copper and verdigris on gunmetal). Spring and Spring Night take the Spring Boot green (from
  spring.io, tuned to the contrast checks) onto a light page and a night-grey one. The queue item left the name to the
  build, which took the short one.
  Why Cosmic: it was Cosmic Purple, too saturated for the maintainer ("cosmos is milder"). A theme's name promises no
  colour, so its colours can change without a rename.
  Why families: the maintainer: "add a github theme ... and segregate colored themes by dark and light, or maybe have
  them in the picker same row, for the same theme with different modes".
- **The header's theme menu shows one row per family, and Settings shows the families as wide tiles, three to a
  line.** Was: The theme pickers show one row of families. The header's menu has one row per family, with its swatch,
  name and hint. The row also has its Light · Dark · Auto buttons, only the modes it has. Settings › General has one row
  of family tiles. A tile shows a swatch split light | dark when it has both, and a ring marks the chosen one. Names
  wrap, never cut. Under the tiles is one Mode control for the chosen family, its missing modes greyed with why ("Cosmic
  is dark only"). Another family keeps the mode in force when it has it, else takes its first. The page grew by about 12
  KB for them (`dashboard_bytes` raised).
  Why: the maintainer picked mockup B (`specs/themepick-accepted.png`), then for Settings: "figure out an elegant
  solution ... don't take too much vertical space, don't stack them vertically" (`specs/themesettings-accepted.png`).
  Then (2026-11-10): the General tab of Settings shows the six families as wide tiles, three to a line. The swatch fills
  the tile to its top, left and right edge, and the name sits under it. The Mode control stays under the tiles. The
  header's menu does not change. Why: the maintainer, 2026-11-10 16:46, "I don't like how themes are displayed here",
  then 16:55, "I like wide titles, but how about we remove the padding around the preview top, left right?", then picked
  "Panel 2, flush" on the mockup. Queued app theme-wide-tiles (queue 10c7a1b5c).
- **The theme is kept by pr-watch, in `<state_dir>/ui.json`, not by the browser and not in config.json.** The server
  puts it into every page before it paints; the browser's storage is only a copy; `?theme=` shows one without keeping
  it. A start takes its last port back (it waits up to 3 s for it).
  Why: the maintainer: "when I restarted my theme was back to dark"; the page's storage belongs to its port, and a
  restart often took a new one. A look, not a setting. It never makes a Settings save or Undo.
- **Reduce animations is a look kept in `<state_dir>/ui.json` (`motion`: `reduce` or `full`), beside the theme.** Not
  set, it follows macOS's Reduce motion; the switch in Settings › General, On or Off, wins over macOS. It sets `<html
  data-motion>` before the page paints (`theme.js`); common.css stops every animation under `reduce`, a spinner becomes
  a still "…". It makes no Save or Undo. The review's sweep and the step line's drift move by transform, so the GPU
  draws them. The clock writes an age only when its text changed.
  Why: the maintainer, 2026-10-22: "let's have a reduce animations toggle for dashboard, I think those pulsating
  animations might cause dashboard to lag on scroll". Measured: the sweep and the drift repainted every frame (70-80 ms
  of main thread a second each); the rest cost about 1 ms.
- **README and docs pictures are in the Spring Night theme**, except `themes.png`, which shows every theme.
  Why: the maintainer: "use spring dark for readme screenshots examples".
- **The update check runs when the dashboard starts and then every 6 hours** (`update_check_interval` 21600). A config
  with its own value keeps it; **Check for updates** stays; one notification per new release.
  Why: that is how normal apps do it. They look at launch, then on a long timer.
- **Between two update checks, a quick look every 5 minutes and right after a wake: a conditional request for the
  release list.** An unchanged answer is a 304; a changed one runs the normal look at once. The 6 h look and the 30-min
  retry stay; `update_check_interval` 0 turns it off too.
  Why: the maintainer asked for a push from GitHub. A push needs a public address or Apple's push service. A 304 is tiny
  and, with a gh login, not counted against the API limit.
- **A page that cannot start says so, and the dashboard always runs the code on disk.** A script of its own runs before
  every other (`startguard.js`). An error before the page's first data, or none 10 s after it first shows, puts "The
  page could not start: …" with Reload over the grey cards. It also puts one record in Errors. The app's window loads a
  page with no first data after 15 s once more from server.py's address. Then it says what is wrong itself (Reload, Open
  Errors). Both counts run only while the page shows. A window that is closed, minimised or covered by other windows
  does not show (2026-11-11). A page with no first data keeps reading every 2 s, hidden or not. The server looks at its
  code on disk every 15 s and restarts when it changed (no page needed; phone access does not stop it). A start reuses a
  running dashboard only when it runs the code on disk, else stops it and takes its port.
  Why: the maintainer, on a grey window with "…" in the chip: "wtf is happening", "there should be something informing
  the user (me) of a problem". A server from v1.57.0 lived through seven updates, and v1.62.0's page died at its first
  line on it.
- **An update of the app says it will restart, then restarts within seconds.** Right before the swap, once no running
  job holds the release, the page says "Updating to vX · the app restarts by itself to finish". It never says so while
  it downloads, checks the download or waits for running jobs (Update's tooltip and dialog say the wait). The app looks
  at its binary every 2 s and relaunches right after the swap. The dashboard never restarts on new code while the update
  still runs.
  Why: the maintainer: "the app restarts after some time after update to the UI, maybe add a message or something
  informing the user that it will happen, cause it's unexpected". Then, 2026-10-12, when three automatic updates covered
  the page and then waited for running reviews: "why show Updating... blurred screen if you're not gonna close the app
  due to work being done?".
- **After an update, What's new opens by itself, once, with every release since the one it last showed.** That release
  is kept by pr-watch in `<state_dir>/ui.json` (`whatsNewSeen`), never in the browser. With none kept, the release the
  last update in actions.log came from is used. With neither (a new install), nothing opens. It waits while Settings, a
  dialog or the tour is open, never brings the app to the front and never opens in the menu-bar panel. Close marks it
  seen. Its "Don't show this after updates" box sets `update_show_whats_new` false, and a short note "Updated to vX"
  with What's new shows instead. Settings › Updates turns it back on. Every What's new ends with Earlier releases (five
  a press). An update's row in Recent and in Activity opens What's new at the release it went to.
  Why: the maintainer: "I wanna see the update what's new page open when app restarts from an update", then "allow to
  check a box in the what's new to "don't show anymore" or something like that". The browser's storage belongs to the
  port. After nine releases overnight What's new showed the last one alone ("I can see only the last release
  changelog"); "I can't even click on recent update and see the changelog".
- **With auto-update on, Check for updates installs what it finds at once**, on the Update button's safe path. When that
  is not safe now, it says why in its own line and the Update button stays. Unsafe is when it changes what a running job
  uses, another update runs, local changes exist or the copy diverged.
  Why: the maintainer: "if I press check updates with autoupdate on, I want it to autoupdate, not show the update
  button"; the exception: "check for updates should not auto update in that case, if it stops running jobs, it should
  inform the user why".
  Then (2026-10-24) while an update installs, the Update button is hidden, whatever started it; the version's tooltip
  says it installs. With auto-update on it shows only when the update waits on a running job or local changes or a
  diverged copy block it. Why: the maintainer, "I still see the update button even with auto-update on, and when I click
  it it says that an update has already started, why do I need this button visible?", picked "Only when it helps".
  Then (2026-10-27) with auto-update on, a waiting update is no button. It is a small download icon, "v<new> available",
  then the reason in grey ("· after the review", "· local changes block it", "· own commits block it"). Clicking the
  text opens the Update available dialog (its notes, Cancel / Update now). Why: the maintainer, "shouldn't be a button,
  cause auto-update is on", "still should be clickable to see what's in it"; picked look F of
  `dev/mockups/update-available-label/`.
  Then (2026-11-05): the grey reason "· after the review" is gone. A running session no longer holds an update (see "prw
  updates itself from a zip of the app"). "· local changes block it" and "· own commits block it" stay.
- **An update waits only when it changes what a running job uses.** Job files are `bin/`, `skills/`, `launchd/`
  (`bin/updates/releasefiles.py`, one list, a test holds every tracked file to one group); the rest is the app's. App
  files only: it installs at once, also while reviews run. Job files while a job runs are the other case. A job is a
  pass, a private review, a conflict pass, a recheck or a review run by hand. In that case the automatic update and
  Check for updates wait and say why. **Update** asks first. The choices are finish (the default, where the jobs end on
  the old version, kept in `<state_dir>/app-old/<version>/`) or stop (as Stop on the card). Each background session
  calls pr-watch's scripts through a link of its own, `<state_dir>/jobs/<session id>/`, which the update points at the
  kept copy. That is the simpler of the spec's two ways, because no prompt or list changes after a session starts. A
  review run by hand calls the installed files. Its row says it goes on with the new ones.
  Why: the maintainer: "if the update is affecting the background job, show update button, if it is desktop app
  improvement only, and the app can pick up the jobs again and display their status/progress, then it's ok to restart",
  then "unclear what will happen if I press update during that edge case".
- **An update swaps the code only between two watcher checks.** The swap (the app's two renames, a checkout's
  fast-forward) holds the check's lock, `.pr-watchd.lock` (`bin/core/runlocks.py`). It waits for a running check, at
  most 5 min, then changes nothing and says so ("a PR check still ran"; the automatic update tries again in 30 min). No
  check starts mid-swap. The watcher's update step runs after its check has let go of that lock. A check that still
  meets new code under it (an older release's update, a pull by hand) ends at its first failing step. It leaves one
  actions.log line and no error record (`bin/codeswap.py`). The next check runs on the new code.
  Why: 2026-10-06, the update to v1.91.0 replaced `bin/` while a check ran. That check then imported a module the
  release had removed and reported "background failed: No module named 'channeljoin'" for a cycle.
- **After an update the long-running processes run the new code, never a mix.** A process keeps the modules it loaded,
  and its next lazy import reads the new files. The update signals this install's dashboard server once its swap is done
  (`bin/updaterestart.py`, SIGUSR1). It signals only a server of this install that still runs, on older code, never the
  process that updates. The server restarts on it once the update has ended. A restart begun while one runs waits for
  its end, and one stopped meanwhile starts none (`dashboard/newcode.py`, Restart). So it never starts on files still
  being replaced nor cuts off a re-apply that runs in it. A server on older code also restarts at its next request (any
  request) and at its own loop's turn (15 s). The review timer starts again on new code, in its place (exec), before its
  next turn (`codeswap.turns`). The watcher's start whose update swapped the code skips its skill step
  (`bin/skilltalk.py`). The next start runs it on the new code. A skill clash is marked asked before its message goes,
  so a failure after the send never sends it twice.
  Why: 2026-10-07, after the update to v1.91.4 a process on the old code failed two minutes later on a module the
  release had renamed: "background failed: No module named 'talkcarry'". Then the new skill step met the old messenger
  in the start that installed it, and failed after its message went (`messenger.MISSED`).
- **With auto-update on, a new release is never announced as "Update available"; one that waits says why.** The
  automatic update sends the one notification (updated, or refused and why). One that cannot install now (a review runs,
  a download that failed its checks) says why on Update's tooltip and dialog with its next try. It writes one
  actions.log line per release and reason. It is tried again at the next check (within 5 min, also in Manual and after
  hours). A release whose DMG went after the look is no update until a look finds it whole.
  One that waits for jobs names the jobs that run at that moment, never the list kept when it began. It is tried again
  the moment one of them ends (a pass's end, Stop, a session gone). With none left, Update says "Nothing runs now:
  installing" and installs.
  Why: the maintainer: "I didn't know manual repo check stops the autoupdates" (v1.56.1 was announced in Manual, then
  skipped by the automatic update without a word). Then, after closing both channels: "closed channels, still get this
  message" (the dialog named them until the next look, 5 min later).
- **Beta updates: each version is a beta until its full tests pass, and an install takes betas only when it opts
  in.** `⚙` Settings › Updates › Beta updates (`update_beta`), off by default. Off: an update takes only full releases,
  in the app (its release list) and in a git checkout alike. A checkout takes only a tag the list shows as a published
  full release. So one whose release is a pre-release, a draft or not made yet (bin/release.sh pushes the tag first)
  waits. A list that cannot be read now keeps the last look's marks. With none ever read (a remote that is no GitHub
  repo, a list with no release), every tag counts, as before. When the list's newest 30 are all betas, GitHub's Latest
  (which --promote sets) is read too. Betas only is "up to date", never "No release to update to yet". On: the
  pre-releases too, named "beta" next to their version in Update, its dialog and What's new ("v1.79.0 beta"). Nothing
  goes back to an older version, and a beta promoted after it was installed brings nothing new.
  `bin/release.sh --prerelease` publishes a beta; `--promote vX.Y.Z` makes it a full release (and GitHub's latest) in
  one call, never sent twice. The runner publishes each version as a beta and the tests job promotes it when its full
  suite passes (the tools, after this shipped).
  Why: the maintainer (2026-10-06), on releases reaching every install untested since the runner ships without waiting
  for the tests: "Many apps have Dev build or Nightly, or Beta, like steam, firefox, some playstore apps, something in
  that manner yes would be nice, off by default, but allowed to opt in".
- **The lock shows the review's questions, its broad search and its limits.** Under the lock's line and stepper, one
  closed fold, "What the review checked" ("is checking" while it runs). It has "Checked on purpose" (each question the
  review set itself). Each shows `✅` or `❌` with a one-line answer and the link of its comment, ⏳ while open, and
  "Checking now" on the first open one. It has "Searched broadly" (the changed files and lines read for anything else,
  and what that found). It has "Not checked" (one line each) and "How this review works". The session writes them with
  `bin/review-plan.py` (`<status>.plan.json`); a pass with none shows no fold. The list of the review's actions is not
  on the PR. The card keeps it ("What it did"). It has the review's own words for each command, files read, searches and
  one row for pr-watch's bookkeeping. Each row has its why as "<what> — to <why>", never a finding or a local path. The
  finished lock stays shown, only the latest pass's; the dismissal says "Lock off: this review no longer holds the
  merge." Spec: `dev/specs/lockqa.md` (the maintainer's tools folder).
  Why: the maintainer, 2026-10-09: "I want to be able to communicate the AI algorithm and thinking for the author, for
  transparency, so that they would understand what is happening and why", then "something like that" on the posted
  example. An action log shows keystrokes, not thinking, and grows with every review. Before it (the maintainer): "for
  transparency, for the author to understand what is being checked"; "it would be nice to see why the agent is
  performing these actions, not just that it is doing them".
  The lock opens (2026-10-12) with one line of plain words, never a heading or a quote. Under it is a stepper of the six
  steps. Each step has a bar and a name. The bar is green when done, blue for now, amber while it waits for someone, and
  grey to come or skipped (the line says why). Running: "**Reviewing** · step 3 of 6 · reading the code · 4 min";
  finished: "**Reviewed** 4600d2e · 1 comment · finished 09:06 UTC". Why: the maintainer: "can we do something beautiful
  there as well?", then "yes, A2 works, queue it" and "a6b". GitHub Enterprise strips SVG and images, but draws inline
  math. Mockups: `mockups/lockstepper` in the maintainer's tools.
  Then (2026-11-09): the stepper and an open "How this review works" fold are back; see that entry's Then of 12:50.
  Then (2026-11-04), see "The review lock shows its six steps as rows from step 1": the stepper is one row per step, and
  the fold has no "How this review works". Was: a stepper of six bars in one line of math, and "How this review works"
  as the fold's last part.
  Then (2026-11-09), the first open question is marked after its source, "· checking now", because the writing check
  flags the colon of "Checking now: ". Was: "Checking now: " before the question.
  Also: the questions are written by the review as it goes, never rebuilt after the fact. A reconstruction on #92 was a
  mockup and was said so. Try GitHub looks by hand on a real PR's lock before queueing (PUT the review body, keep the
  old one). GitHub comments turn newlines into breaks, mermaid needs its own colours, and <sub> is too small for the
  time.
  Then (2026-11-03): when a pass starts, it hides our earlier locks and old change requests on GitHub as outdated. It
  does so right after its own lock is up. It hides only what GitHub no longer counts as our review, never a request that
  still blocks the merge. Approvals, findings and reviews with no AI footer stay. Was: the latest finished lock stayed
  shown, and the old app hid older ones at the next pass's end. Rust hid none. Why: on 2026-11-03 a PR still showed an
  older pass's lock and dismissed request in full after the next pass. Item: rust-new-pass-hides-old-locks.
- **A review's commands say why, and pr-watch's own sessions are held to it.** The session's prompt asks for "<what it
  does> — to <why>" on every Bash call. A hook passed with the session (`--settings`, never your own settings) refuses
  one without it. pr-watch's own steps, posts and helper agents need none, since the card never shows their
  descriptions. A refused call is not counted. A command with no description and no known pattern (it said only "ran a
  command") is no row and not counted. pr-watch's own scripts keep a row in fixed words.
  Why: the maintainer: "there's no why here"; the rule stood deep in the skill and a session wrote none in 30
  descriptions. The rows left out (2026-10-08): "no command given, no reason given, then what's the informational
  value?", then "yes" to dropping them.
- **A review pass does pr-watch's bookkeeping in two commands: `watch-prs.py start-pass` and `end-pass`.** The start
  claims, locks and starts the status loop. The end takes the lock off (kept shown), posts the verdict and the triage
  note, marks and releases, the release also when a step fails. The single steps stay for a pass by hand.
  Why: the maintainer: "bookkeeping takes a lot of actions, I wonder why"; each action is a model turn, and about 20 of
  one pass's 47 were pr-watch's own steps.
  Then (2026-11-03): the lock is a pass's only change request. When findings stand (`--verdict request`), the end posts
  no review, as the old app did. The Rust port of 2026-10-30 posted a new change request there, and a teammate's PR
  stayed blocked by it.
- **Every review pass ends with one triage note**, the last thing on the PR. It says what is still open, or "Nothing
  outstanding", and how each earlier comment ended.
  Why: the maintainer: "there are no triage notes anymore, saying that nothing is outstanding" (a PR was approved while
  it still showed comments, and nothing said why).
  Then (2026-11-10 11:11): when the pass ends with a comment review, the triage text is that review's text, and no
  separate note goes up. The last pass's triage review is hidden, so only the newest one shows. The review stays,
  because only a review clears your "review requested" mark. Why: the maintainer saw "Reviewed: nothing blocking from
  me." and then "Triage: head da26d17. Nothing outstanding." on one PR, and asked if triage alone was enough.
- **Phone access is Same Wi-Fi only.** While the switch is on, the dashboard also listens on the Mac's local network
  address (never a VPN's, never every interface). It answers only devices of that network, and the token is still
  needed. It stops by itself on another network than the one it was turned on in. The setup, updates, Undo last save,
  the terminal and Settings keys that point elsewhere change only on the Mac. Plain http: the switch says it is fine at
  home, not on public Wi-Fi.
  Why: the Mac's tailnet is the company's VPN, the phone's another, so Tailscale could not reach it; the maintainer: "is
  it possible to avoid all that and use local network access only?", then "undo tailscale integration".
- **Settings resolve per repo and author; the first is what a review may do.** Rules on a repo, an author (a login or a
  named group) or both set a PR's settings. The most specific wins. The order is a repo and a login, a repo and a group,
  a login, a group, a repo, then everyone (`bin/settings/rules.py` `rule_rank`). Of two of the same kind, the later in
  config.json wins, and Settings shows it higher. Each rule answers one question, how these PRs are reviewed, with four
  answers. Full review: PR Watch starts it by itself. Comments only: the short "reviewing" lock while the pass runs,
  then comments and a closing comment, never an approval or a change request. End-pass refuses them. Only when you ask:
  no automatic pass. Review now runs a Full review, or under a switch's the level that switch gives when on, so Comments
  only stays Comments only (`pass_level`). Not reviewed: no pass by itself. Review now runs Comments only, never an
  approval or a change request. There is no card in Your turn, shown folded, never hidden. A switch off over it changes
  nothing. Whether automatic review takes a PR follows from the answer that wins (`AUTO`). The switches are the
  defaults, the lowest rule of their kind. A repo's Auto review is that repo's built-in rule, below every rule on that
  repo (off means Only when you ask). So your rules on that repo win, on or off. The Automatic review switch and the
  settings in Reviews are the Everyone rule, the very last. Off means Only when you ask, so Review now runs while it is
  off. While it is off, a repo's own answer that starts reviews gives way to it, as the repos' switches are greyed. In
  config.json `ask` is a rule's (or a repo's) `review_level`. A repo's `auto_review: false` and `auto_review.enabled:
  false` read as `ask`, so an old config resolves as before but for a repo rule over its own switch. No hard stop above
  the rules; Shut down or Manual stop every review. Team presets carry the groups and rules.
  Why: the maintainer: "I can't approve their PRs cause I'm a java dev, pr watch can still review them, so we need to be
  able to configure what actions are possible per person, or list of people" (a pass approved another team's PR in a
  shared repo), then "this should be a situation of configs per repo & author, to generalize". It replaces the queued
  Allow/Deny list ("white/black lists per repo", "and global"), because Not reviewed covers both. Comments only locks
  too (2026-10-02): "it still should lock because it is in the process of review, I don't want it merged until I finish"
  (a Comments-only pass showed no progress on GitHub). Then (2026-10-06): "how can we guarantee they are not
  contradictory? is there a topology we could use", "ok" to a login over a group and "yes" to the most specific on top
  with the higher winning everywhere. The switches as rules: "the toggle is just a heuristic, a shortcut, and those
  rules could be undeletable, hardwired into the rule set", "that's exactly why I steered you in this direction" (a
  repo's off overridden by a repo + author rule) and "I don't want to worry about global rules when I set a specific
  rule". Then (2026-10-08), on a repo's "Auto review on" locked above "PRs by anyone are Not reviewed" on that repo:
  "which takes priority", "the rule groups are inverted, shouldn't it be consistent?", "how do I know the difference
  between autoreview off and ... are not reviewed", "and the locked rules will be at the bottom at lower priority?". The
  answer was "ok" to mockups/rules-defaults A (the word a plain select, as every rule word).
  Then (2026-10-15), on ops #148 and platform #310 under Not reviewed with no button: "I want to be able to manually
  trigger a review". The answer was "ok" to Review now on Not reviewed cards running Comments only, the cards staying
  folded under Not reviewed.
- **The rules are four groups, checked as they are edited, with the effective settings under them.** Repo + author,
  Authors, Each repo, Everyone, the most specific on top, each with its line and a dot on a rail. A login's zone goes
  above a group's. A rule is a sentence whose words are its dropdowns (`ui/wordpick/`), dragged by its grip only within
  its kind. A drop elsewhere is refused in red with its reason (`bin/settings/rulecheck.py` `refused`). A rule changes
  group only by its words, landing at the top. The built-in rules (a lock, no ×, "Repos switch on/off" or "Automatic
  review switch · Settings › Reviews" on the right) are the lowest line of their group, bound to their switches both
  ways. A repo's reads "In ops, PRs get Full review" or "In trading, PRs are reviewed only when you ask". Everyone's one
  line reads "PRs get Full review · approval manual · …" (its Only when you ask is the Automatic review switch off). One
  that never decides says so in amber ("the rule above wins for every ops PR": `rulecheck.lost`). The fourth answer, the
  notes and their gallery state add about 4 KB to the page, so tests/architecture.json's dashboard_bytes is raised. The
  check (`bin/settings/rulecheck.py`, `POST /api/rules/check`, the one resolution in `bin/settings/rules.py` `matching`)
  finds never applies, disagrees with, changes nothing (amber, never blocking Save) and "wins over" (grey). The grid
  shows every repo × author cell, its deciding rule on hover. The page grows by about 43 KB (the components, their style
  and gallery states): tests/architecture.json's dashboard_bytes raised. Looks: specs/rules-groups-accepted.png,
  specs/rules-grid-accepted.png, groups as specs/rules-accepted.png B.
  Why: the maintainer (2026-10-06): "not represented intuitively, maybe we should group them and be able to drag them
  in the list, and validate if the rule order is valid, otherwise not allow dragging and write why as an error", "I'd
  rather forbid cross specificity movements at all", then "lgtm" to both mockups.
- **A group's whole name shows: the names take one column as wide as the longest.** At least 70 px, at most a third
  of the row; past that, an ellipsis and the whole name on hover. The page measures the names
  (`ruleGroups.fit`), and the column follows a rename as you type. The member line and the opened member list start
  at it. Never `field-sizing`: a set width wins over it, and the app's WebKit may lack it. About 1.6 KB more
  (`dashboard_bytes` raised). Why: the maintainer (2026-10-08) saw "…-dotnet" and "…-java" as "…-d" and "…-ja".
- **A review approves by itself only when Approve by itself is on; off by default.** Off: a pass with nothing
  outstanding posts "Reviewed: nothing outstanding, ready for approval", end-pass refuses an approval, and the card
  waits under Ready for your approval with Approve. Approve posts yours only at the reviewed head. Global, per repo
  and per author, like every setting above.
  Why: the maintainer: "I want automatic approval to be togglable, off by default, global and per repo".
- **A review approves only where someone chose Full review: the default is Comments only.** A config that never
  set `review_level` reviews every PR no rule answers with Comments only (`bin/settings/rules.py` `DEFAULT_LEVEL`). So
  the pass never approves there, and a Review now with Automatic review off runs Comments only too. A config that set it
  keeps its own, and so does one Settings or setup saved. Both store every default, so most configs from before hold
  `full` and keep approving. What's new says so and how to change it. Full review is a choice. The choice is a rule on a
  repo or a person, or the Everyone rule set to it, which still offers it. From Not reviewed, Everyone's Only when you
  ask sets Comments only. `config.example.json` (the base of a config `bin/setup.py` writes) says `comments`; the tests'
  sandbox config says `full`, as the suite was written for it.
  Why: the maintainer (2026-10-12), on Effective settings showing "anyone else: Full review" in every repo:
  "approves are a privilege, a conscious decision, may be even risky, I want to be able to specify that by default
  repos get comments only without approves", then "queue the Comments only default".
- **A pass puts back the approval its lock took away; it never adds one.** Your approval at the head a pass read,
  given before its lock, counts again once end-pass takes the lock off. GitHub counts only a reviewer's latest
  approval, change request or dismissal. This holds for Comments only, for no verdict, and while the branch must be
  updated first. A pass whose findings stand (`--verdict request`) puts nothing back. An approval of an older commit
  stays gone. Every other place that takes a pass's lock off puts it back the same way. The places are Stop review and a
  session that died. They also include the one more try of a lock end-pass left (not after `--verdict request`) and a
  lock that landed after a lost answer.
  Why: Errors record 974fdf82e2be (2026-10-12): a Comments-only pass dropped the approval that stood at its head,
  and the person had to approve again. Then the review of that fix (2026-10-12) found that a Stop dropped it the same
  way.
- **Findings that stand keep your dropped approval gone; the card says so and offers Approve again.** end-pass
  `--verdict request` writes the head of the approval its lock dropped in the PR's mark (`dropped`). The one more try of
  a lock it left on does the same (bin/locksleft.py). On a Full review the card says "Your approval of <commit> was
  dropped by this review: its findings stand" and has Approve again, but not while a review runs. Approve's press, at
  that head, only when you press it (dashboard/approvepress.py). Both go with a new push, after the press, or once
  GitHub counts an approval of yours there again (cardread's `myApproval`). A later pass at that head with no verdict,
  or with findings again, keeps the mark. The page grows 1.6 KB (the line, the button, the tour stop): `dashboard_bytes`
  raised by that alone.
  Why: the maintainer (2026-10-13), "I think your picks are reasonable". Putting the approval back over findings that
  stand would be a false "approved".
  Then (2026-11-08 20:40): a finding on code the PR did not change carries the tag "Already there". It shows on the card
  (and in a comment on others' PRs). It holds neither the dropped approval nor Ready to merge, because the bug is
  already on main. Why: the post "How the Claude Code team does code review" tags findings that were there before; the
  maintainer's "yes" to [review-lessons-1].
- **A finding about the PR's description or title alone never holds the approval.** On others' PRs the description
  is not reviewed at all. There is no ask about it, empty or not, in a thread, the triage note or the record (also on a
  recheck). What it should have warned about is raised as itself when it is a real merge risk. That is a thread on the
  line that makes it, or an ask in the note ("BatchSize is renamed to MaxRowsPerRun: an existing BatchSize override
  stops working on deploy"). It follows the usual rule (logic, flow, data, deploy risk; not form). An ask on the title
  is said in the triage note (its first line "One ask on the title.") and the review record, never as a thread. With
  nothing else open the pass ends as with nothing outstanding. That is an approval with Approve by itself on, else
  "ready for approval". end-pass refuses `--verdict request` (exit 4, nothing done) when the note's first line says so
  (also an older note's "on the description"). It also needs that no thread of the reviewer's is open and that the PR is
  into the repo's default branch. A stacked PR is never approved, so its change request stays. start-pass's verdict line
  says it. Your own PRs: unchanged (their private review reads the description against the code).
  Why: a pass found the code right and held a PR with a change request because its description did not name the new
  migration. The maintainer: "the reviewer session didn't approve cause of the PR description, it's not that
  critical should be a blocker". Then, 2026-10-13, on a triage note that asked to fill an empty description: "since
  when it's so important that a PR has a description, that we are reviewing?", and "yes" to dropping it.
- **The approval is said in two words: auto approve and manual approve.** A rule's sentence says "approval auto",
  "approval manual" or "approval default (manual)", and shows it only where a review can approve (Full review or
  default). A value on a Comments only or Not reviewed rule is dropped on Save. "as above" became "default (<the value
  the rules below give>)", its hover naming where it comes from.
  Why: the maintainer: "what does you approve mean", then "auto approve and manual approve is good enough"; then "B,
  queue it" to the rules as sentences (specs/rules-accepted.png).
- **A PR card shows its review's stages.** Under a card's first line (My PRs and others' PRs), five points joined by a
  line. They are Next check (done "seen 15:10"). Queue (the queue's own words, done "waited 3 min"). Get code (from the
  start step's clone or fetch to the Lock step: "fetching 05cea1e", "starting the reviewer", done the short head).
  Review ("reading the code · step 3 of 6", done its time). Result (amber findings, green "Nothing found", red a review
  whose window is open with no finished steps, meaning it stopped before its end). Done green `✓`, the current one a
  blue ring with a dot, waiting hollow, each point above the line. It shows while a review waits or runs (Review now's
  too). It also shows after a review on this Mac while automatic review handles the PR, until the next pass. Automatic
  review handles it when sessions start, its switches are on, no limit or rule keeps it, whatever the hour
  (`bin/autohandled.py`). A short pass (a failing check's, a conflict's) is no review there. A My PRs row shows it only
  while its review runs, as Reviewing now's bar (look A, 2026-10-09). The card's `nextCheckQueues` and `autoHandled`,
  and the Next check countdown, went with the line no row draws. What the PR waits for is the row's sentence, below. One
  module builds it from what the status already has (`ui/stageline/`, with its gallery states). The start step keeps a
  "preparing" mark until the session runs (`bin/preparing.py`, watched, so the card follows at once). Each session keeps
  when its PR went in line. The page grows by about 11 KB (the component, its style and gallery states, the tour's
  words): tests/architecture.json's dashboard_bytes raised.
  Why: the maintainer (2026-10-06): "when I toggle Auto-review, no idea what's going on, what is being prepared,
  what are the stages of autoreview, at what stage am I now? a line with points stages would be nice in the PR
  card"; "yes" to the mockup's column B and its words.
  The running Review point's ring is cut in one part per step of the review (lock.of, 6). Done blue, a skipped one
  dim, the current one breathing (opacity, 1.6 s), the rest grey, and its words "reading the code · step 3 of 6". Any
  other current point's ring is whole and breathes. No spinner in the stage line; with reduce motion nothing breathes.
  The ring's parts are the lock bar's (cardSteps.parts). The page grows by about 2 KB, so dashboard_bytes is raised.
  Why: the maintainer (2026-10-07): "this is offcenter ... the spinner, do we need a spinner there? don't we have
  another way to visualize activity?", then "3 steps ring" (stagering-accepted.png, option 3). Since look A (2026-10-09)
  no PR row draws the line. The stages show in Reviewing now's bar, and on a My PRs row while its review runs. A row's
  review line ends with the result ("review of f467d3f · yesterday 20:02 · 2 findings"). Why: the maintainer, on
  v1.132.1's Author's turn rows: "the steps design, is this what we agreed on?", then "A" and "yes" to the three-way
  mockup (dev/mockups/rowsteps/). The line's drawing went with it (its points, its ring, its gallery states):
  `ui/stageline/` builds the stages and the last review's result only. The result joins the review's own words as one
  run of text, in its tone. For the red one that is "stopped early", and its session then says "review ended", not
  "done". It does this while automatic review handles the PR, as the Result point did. The line sits 7 px under the row
  at 12.5 px, as the mockup's.
  Then (2026-10-22): on an opened card of others' PRs the line reads result first, "Approved · eae8a23 · yesterday
  11:17 · 3 min, 4 steps, 26 actions" ("comments only" after the result on a Comments only PR). It is the card's one
  review line, so the "✓ Reviewed in …" line merges into it.
  Why: the maintainer chose mockup B, 2026-10-22: "b" (`dev/mockups/review-band/b.png`).
  Then (2026-10-26): the running review card is look A2 of `dev/mockups/reviewing-card-calm/` (`a2.png`; before it:
  `current.png`). The stage bar, its labels, the meta line and the step list all start at the title column. The bar has
  four equal sections: "Get ready" (Next check, Queue, Get code), "Read" (Lock, Ticket, Code), "Find" (Find, Comments)
  and "Finish" (Verdict, Result). Each fills in proportion to its done steps, with green done, blue the running step,
  grey to come. One label per section, the current one blue, and no line of facts under the labels: "seen 11:15 · waited
  0 s · 5baf4e2" join the meta line. A problem in a step shows in the step list, not in the bar. Type is title 14 and
  body 13, and the big step line at `--size-heading` (15.5): two weights, 400 and 600. One meta line, "3 actions ·
  Claude Code's model · by session ef61a63e · seen 11:15 · waited 0 s · 5baf4e2 · Checks running ↗". One control row,
  "What it did  Stop" (`ui/button` link variants), under it. The byline says just "Reviewing", not "3/6 Code". The
  step list's running row says "working", with no count.
  Why: a teammate on look A: "the bar should show general progress, not be too granular; if something is wrong at a
  step, you see it below in that step, not in the bar; split the bar into sections with some steps merged into one"
  (paraphrased from Russian). The maintainer: "so many font sizes and the progress bar seems out of place", then
  "maybe review has too many segments", then chose A2 of two (A2 four sections, A3 three).
  Then (2026-11-12 17:58, review-bar-stepper): the running review card is look C of the same folder (`c.png`). It is on
  every running review, a teammate's PR and your own. One thin bar of nine equal parts with no labels, and a step list
  of nine rows that names them. The first three with their facts ("seen 11:15", "waited 0 s", the head). The big step
  line and the four section labels go. The bar is a part of the design system's gallery. Why: on orders #207 the four
  labelled sections read as a second stepper where the card's five dots had been. The maintainer, 17:54: "wtf happened
  with pr card style stepper", then on the six pictures "I like C", and picked "Everywhere, as drawn (Recommended)".
  Built by the item `review-card-look-c`.
- **The stage ring, its dot and the dot's glow are one SVG.** The ring's arcs, the blue dot and its glow are drawn in
  one SVG. The glow is an SVG filter (feDropShadow, 6 px as the CSS glow was, an id of its own per card). No second SVG,
  no box over the ring, no CSS filter. Why: the maintainer (2026-10-08), on v1.113.0's Review ring: "offcenter again",
  then "how about instead of using two elements in ui, a dot and a circle, you make it one composed element?". A dot of
  its own, a box and then a second SVG with a CSS glow, sat half a pixel aside in the app. Since look A (2026-10-09) no
  row draws the ring. It went with the rows' stage line. The page grows by 452 bytes, so dashboard_bytes is raised by
  that much.
- **Turning automatic review on checks at once.** Automatic review, a repo's Auto review or My PRs' Auto review
  switched on starts a check, as Check now does (`pr-watch-ctl.sh` check_soon). Auto-rebase on did the same already. Its
  switch on the page, in the panel or on the phone (not a Save in Settings), also outside the working hours. One running
  checks again right after it. Off starts nothing; in Manual only Check now checks (as with Power on).
  Why: the maintainer (2026-10-06): a switch flip only wrote the setting and nothing started until the next check;
  "yes" to "switching Auto review on starts a check at once".
- **The header holds the status and its buttons; the control bar holds Check now, the picker and Power; Automatic
  review is on the Repos heading.** The page has four areas. They are Header (the title, the status, the header's
  buttons). Control bar (Check now | the picker … | Power at the far right, thin lines between). Main column (the tab
  bar over the PR bands). Side column (the links, Review queue, Repos, Recent). Notifications is a round bell between
  the theme button and `⚙` (a slash when off). Automatic review is "Auto review" on the Repos heading, in the column and
  size of each repo's own. Off, each repo's switch is greyed and disabled, keeping its position (Settings › Repos &
  rules too). Shut down says the same everywhere what it stops. It shows in the status "Shut down since 00:54 · no
  checks · no reviews · no updates" (and a review finishing, the queue), and in the question in rows Stops, Keeps,
  Queued, Running. No strip. The picker's menu is one component for the dashboard and the panel. Its times are 24 h text
  a click picks the hour or the minutes of, `↑` `↓` step. It is not a native time field, which shows AM / PM on a Mac
  set to a 12 h clock. The menu-bar panel keeps its own switch rows. The page grows about 6 KB (the bell, the shut-down
  words, the time stepping): tests/architecture.json's dashboard_bytes raised.
  Why: the maintainer (2026-10-03): "move notifications to the button in the header, and move auto review to the
  repos title aligned with other autoreview buttons", "individual repo auto review toggles disable and gray out when
  global auto review off", "move the poweroff button to the right", "move the status without the picker back into
  the header", "on mobile Title > buttons > status > control bar"; on Shut down: "too much prose, be more technical".
- **A PR card's controls are in one bar; each finding's two on one row under it.** The bar sits under the
  card's title and fact lines, above its folds and findings. On a My PRs card it is the opened row's last line, under
  its findings and its status line (`mockups/card-structure`). Its Auto-fix and Auto-push at its left. At its right the
  main button (Review now, Queued, Go first, Approve or Stop), Copy all as prompt and Send all to my session. Then ⋯
  with the rare ones (Open or Reopen terminal, Export, End session). The menu floats over the card, opens upward near
  the window's bottom, closes on Escape, a click outside or Tab. The arrows move in it. No button stays on the title
  line, in the session's fact line or at the foot. A folded My PRs card shows none (its first line opens it). Each
  finding: its text, then in its fold its fix and one row. In the row, who was told (or Send to my session) at the left,
  muted. Its mark and Copy as prompt at the right. A teammate's comment the same, under its comments. A line's own
  buttons stay on it (the channel box's Copy and Close, the telling line, the behind-main line). The page grows about 9
  KB (the bar, its menu, the session line's module): tests/architecture.json's dashboard_bytes raised.
  Why: the maintainer (2026-10-06), on a repo's card: "buttons are all over the place", then (2026-10-07): "I'd like
  to see controls on top of the card"; then (2026-10-08) of the card-structure mockup, the buttons last on My PRs:
  "build it to card-structure.png".
  Then (2026-10-22): an opened card of others' PRs ends with one row of links in normal weight under its review line.
  The links are Review now, What it did ›, then ⋯ at the right. The card is one rounded surface; its body starts under
  the title text, after a faint divider. The page grows about 8 KB (the review line's module and style, the tour stop,
  the card's markup): `dashboard_bytes` raised.
  Why: the maintainer chose mockup B, 2026-10-22: "b" (`dev/mockups/review-band/b.png`).
- **A PR's notification opens its card in the dashboard, not GitHub.** The click opens the page at the PR's route
  (#api/209; #my-prs/api/199 for a call or a merge of yours). It shows its tab, the card scrolled to, its fold opened
  and lit for a moment, also through a redraw. The light is flat, a blue edge and a faint blue wash (the picked mockup's
  lit card). The queue's rows and the panel's links get the same light. Open on GitHub stays on the card. The desktop
  app opens its own window there (--card; the same one again shows without a reload). A plain notifier opens the running
  page's address from its run file, and GitHub while no page runs (it stops after 15 min idle). A PR of yours named
  as #api/199 goes to My PRs. A merged one lights its Merged line. Any other not listed gets one line on its tab,
  "api #209 is no longer open.", with its GitHub link, until you choose another tab. That line waits for cards read
  after the click, and for a check that runs. A new PR's card comes with the check that told of it. A notification with
  no PR (an error, an update) keeps its own target. The page grows about 3 KB (ui/cardfocus/), so dashboard_bytes is
  raised.
  Why: the layouts investigation (2026-10-03): the click went to GitHub and skipped the app's verdict. The maintainer
  (2026-10-08) picked it, then "yes" to the mockup's panel 1.
- **Next goes through the PRs that wait for you and are not seen yet, one at a time, on the same cards: Ready for your
  approval, then Your turn, each oldest first.** No new view. The order is counted when the round starts. Before a
  round, the first card of that order and a card a notification opened show "1 of 5" and Next ›. In a round only its
  card has them, lit, with Skip and Open on GitHub beside its own buttons. "then Your turn" names the band that comes
  next. Next and Skip change nothing on GitHub. A PR that leaves the two bands before its turn is passed over. A new one
  joins the end. The round's own card leaving after your Approve or Review now moves the light on by itself. Only what
  the server took counts. After the last: "All seen" ("Nothing left" only when both bands are empty), "5 of 5: 2
  approved, 1 reviewed, 2 skipped", where the skipped ones are now, and Back to the list. One PR alone in the two bands
  has no round, with no "1 of 1" and no Next. Choosing All or a repo's tab ends a round; My PRs keeps it. The page grows
  about 14 KB (ui/nextround/): dashboard_bytes raised.
  Why: the layouts investigation (2026-10-03), "Unanimous" 2; the maintainer (2026-10-08) picked it. Then "yes" to
  the mockup's panel 2 (layouts-picked) Lone PR and
  the end's title: "yes" (2026-10-15). That was after Next on a lone PR ended the round with "Nothing left" while it
  waited.
  Then (2026-11-06, the dev chat added it) Next walks only the PRs not seen. Was: every PR in the two bands. A PR is
  seen once a finished round has passed it, or once you press its New label. The seen ones are kept in the browser
  (one key). A PR leaves them when it leaves Ready and Your turn, so it is new again when it comes back. A skipped PR
  that gets a new push stays seen. Two or more new PRs bring Next back; one new PR beside seen ones has none, as a lone
  PR has none. Each new card has a small green New button in its title line. Under the pointer or focus it reads Mark
  seen (same size); a click makes the PR seen without opening the card, and Next's count follows. Before any round has
  finished, a PR is new when it was opened under 24 hours ago (its opening time, not its last push). The page grows
  about 2 KB (ui/nextround/): dashboard_bytes raised.
  Why: after a full round the page still offered Next on the skipped PRs, though nothing in the list was new.
- **Each PR band folds at its heading, and a long one shows one line per PR, by itself; no density switch.** The heading
  is one button. It has a blue caret, the name and count, and Fold on the right. Folded, it shows the count, "· nothing
  needs you" where that is true (Author's turn, Quiet, an empty Your turn), and Show <n>. It is not true in Reviewing
  now, where a review may wait for your answer. Quiet and Not reviewed start folded. Each band stays as you left it,
  also after a reload (kept in the browser, as the tab). Your turn and Ready keep two lines per PR. Reviewing now,
  Author's turn, Quiet and Not reviewed show one line (title, repo and number, the state, the time) past 4 PRs. They
  also show one line when the PR column is under 600 px. That is a phone, a window under about 650 px, or under about
  1050 px with the side column. The wide line needs 444 px before its title, and a narrow column's line drops the repo
  and number. Back to wide only at 616 px, so a scroll bar that comes and goes does not flip it. The line is the card's
  own row cut to one line (`prRow.line`), so no state's words are written twice. A click on a line opens its card in
  place, a click on that card's row makes it a line again. The card a link or Next names opens with its band once. A
  Fold after it holds, and a band opened so is folded again after a reload. The page grows about 11 KB (ui/bandfold/,
  the line): dashboard_bytes raised.
  Why: the layouts investigation (2026-10-03), "Unanimous" 3; the maintainer (2026-10-08) picked it, then "yes" to
  the mockup's panel 3 (layouts-picked).
  Then (2026-10-12) the caret before the band's name is the one caret of every fold, grey (`ui/caret/`). A line has
  that caret before its title; a click anywhere on it opens its card, but on its one link, the PR's number, "#97 ↗".
  A click anywhere on an opened card's row, its title too, makes it a line again, and Escape folds the card opened
  last (`ui/foldlast/`).
  Then (2026-10-24) the bands where you wait (Reviewing now, Author's turn, Queued, Quiet, Not reviewed) show a line
  per PR at any length. That is not only past 4 PRs. Nothing there needs you (every review session runs in dontAsk, so a
  running review never waits for an answer). Each PR's row is GitHub's. The state mark, the title, the checks mark.
  Under it one muted line, repo #number · by author · age · the state words without the band's own name. At the right
  only the … menu. An always-open card (Your turn, Ready) has no line between its head and its review line.
  Why: the maintainer, on Author's turn with 3 PRs: "it's unclear what the separator separates", "there's no way to
  hide the content", "do I need to think about all of them at once?", "everything is so far right, for example
  github, simple, structured"; picked A of dev/mockups/review-rows-github/. Built as the rule "Others' PRs are
  two-line rows like GitHub's" (below): the MANY and NARROW limits are gone.
- **Others' PRs are two-line rows like GitHub's; the waiting bands show a line per PR at any length (2026-10-24).**
  Line 1: the state mark, the title, the checks mark (× red, `✓` green, only when the checks ended), the … menu at the
  right. Line 2, muted: repo, #number (the link), by author, age, the state words in the state's colour, without the
  band's name ("your 2 comments are open"). Nothing sits in columns at the right. Author's turn, Reviewing now,
  Queued, Quiet and Not reviewed are always closed rows with the caret; a click opens the card. Your turn and Ready
  stay open. The notes, facts (Stale main, Conflicts, failing checks, `→ base`, level) and queue notes are the card's
  body, under the row. Code: `prRow.row`, `prRow.line`, `prRow.opened` (`ui/prrow/`), `ui/bandfold/`. My PRs'
  cards (`ui/minerow/`) are not part of this.
  Why: the maintainer, 2026-10-24: "it's unclear what the separator separates", "also there's no way to hide the
  content, it doesn't collapse", "why should the content be visible by default, do I need to think about all of them
  at once?", "everything is so far right, for example github, simple, structured, easy to comprehend"; picked "Lines,
  except needs-you" and A of dev/mockups/review-rows-github/.
- **A tooltip sits at the end of the page, so no pane cuts it.** The "?" after a switch and the rule grid's cells show
  one tooltip each, placed by `ui/tipplace/`. Each is centred under its element, above where the window has no room, and
  kept inside the window. Leaving, a scroll or Escape hides it. Keyboard focus shows the grid's a frame later, after the
  scroll that brought the cell into view. The page grows 723 bytes: `dashboard_bytes` raised by that alone.
  Why: the maintainer (2026-10-09), on a right-hand cell's tooltip cut mid-word at the Settings pane's edge:
  "tooltips get cut".
  A "?" shows its words only for what the person did. That is a hover once the mouse really moved on the page, a focus
  only after a key (`ui/realinput/`). The move is to another point than where it rested when the page loaded or showed.
  A finger's swipe is no hover. A focus by a script or by the window shows nothing. WebKit puts a window's first focus
  on the page's first "?" as a Tab would, and `:focus-visible` may match that too, so a key pressed on the page is the
  test. The dashboard window also makes its web view its first responder from the start, so WebKit gives no such focus.
  A tap is unchanged. The page grows about 2 KB: `dashboard_bytes` raised by that alone.
  Why: the maintainer (2026-10-13): "when app restarts (from an update for example) it always shows a tooltip".
- **A folded row lights up a little under the mouse; an opened card does not.** My PRs' folded rows and a long band's
  one-line rows get a faint wash under the row (the theme's text at 5 %, no new token). The wash is 6 px in from the
  surface's sides with 8 px corners. The faint lines over and under it fade. On My PRs the › turns from grey to the
  text's colour. A lit card (a link's, Next's) keeps its own look. Both rows show the arrow, as every plain control does
  (PR Watch feels like a Mac app). The one-line rows and the bands' headings lost their hand. All of it in
  `ui/rowhover/`; the page grows about 2 KB (`dashboard_bytes` raised).
  Why: the maintainer, 2026-10-09: "make the rows collapsed cards highlightable on hove a bit", then "go with your
  pick" (look B, mockups/rowhover) and "yes, one-line rows too".
  Then (2026-10-12) a long band's one-line rows have the caret too, and it turns the text's colour under the mouse,
  as on My PRs.
- **One caret for every fold; a PR's row that opens a card is one button, and its link is "#97 ↗".** Every fold
  has the same caret before its words. It is a chevron 14 px in an 18 px column, › folded, turned down open. It is grey
  before a band's name and a PR row's title, the text's colour while the row is under the mouse. Before a fold's
  words it takes their colour, blue in a card. A `<details>` draws it before its summary on every page, never the
  browser's marker (`ui/caret/`, the first of the components' styles). Every menu has the dropdowns' one drawn ⌄ after
  its value, the session picker too. A long band's line, its opened card and My PRs' row open or fold on a click
  anywhere, the title too. Each has one button behind its words, with `aria-expanded`, for the keys and a screen reader;
  no link sits inside a button (`prRow.button()`). The title is plain words on every PR card; the
  PR's link is its number, "#97 ↗", in its column after the title (since 2026-10-17, below). Escape folds the card
  opened last while the focus is not in a field (`ui/foldlast/`). The pager's ‹ ›, Next › and the Settings sidebar's ›
  stay. The page grows about 7 KB (the caret, Escape's fold and their notes): `dashboard_bytes` raised to 1004664; the
  base was 1 KB over already.
  Why: the maintainer, 2026-10-12, on an opened card in Author's turn: "it is unclear how to collapse the card back
  to one line after I've expanded it, cause before the title was unclickable, now it opens a PR", then "analyze all
  carets and their consistency", and "caret lgtm" to column A of mockups/carets.
  One exception: the Not ready fold's caret is amber, green when ready.
- **My tickets: your Jira tickets, one line each, grouped by where the work is.** A tab after My PRs
  (`#my-tickets`), never in the menu-bar panel, across both columns of the page, because a ticket's line needs the room.
  Jira's `assignee = currentUser() AND statusCategory != Done`, through `/rest/api/3/search/jql` with `nextPageToken`,
  every ticket. Read at each check, in a process of its own the check never waits for, one read at a time. Two checks
  within 30 s read once. A read still running after 2 min is taken over. It is also read at once when the tab opens with
  a read older than one check. One read is kept in the state folder. The tab draws it. Field ids found by schema once a
  day (sprint `gh-sprint`; points `jsw-story-points` or the number field named "Story Points"); a field not found hides
  its column. A heading per active sprint, "Sprint 42 · ends Wed 14 Oct · 9"; a closed sprint does not count; then the
  fold "Later · Sprint 43 and backlog · 3", closed. A row: key, title, status, points, priority, and your PR on it
  ("PR #194 · on My PRs", a link to its card) or your session on it. No login: "Connect Jira to see your tickets." with
  a button to Settings › Jira. Jira down: the last read greyed, "Jira did not answer at 14:46", and an error in the
  Errors panel. On a phone: key, title, what happens now. The read writes nothing to Jira. A plugin: `bin/tickets/`,
  with Jira reached through `core/jira.py` (the host's `jira`). Its part `ui/mytickets/` is not in the page and loads
  when the tab opens (`dashboard/pages.py` `LATER`, `GET /api/later`). The page grows about 4 KB (its tab, the loader
  `ui/tickettab/`, the tour's stop): `dashboard_bytes` raised by that. Start and Build it add about 0.6 KB to the loader
  (their press, the answer it draws) and the tour's words. dashboard_bytes is raised again by that. "1 pt" for one point
  (the mockup said "1 pts").
  Why: the maintainer, 2026-10-09: "wanna new view of jira tasks assigned to me, with details from jira like sprint
  and stuff, not much, enough to fit in a line", then "I'll leave it up to you to improve and brainstorm about it"
  (the design: specs/mytickets-design.png, after a critic and a rival designer argued over the first draft).
  Then (2026-10-12) every ticket of yours, Done ones too. The JQL drops `statusCategory != Done`, and each sprint
  keeps its start and end. The fold Later goes. Top to bottom: each active sprint open, its Done tickets in a fold "Done
  · 33" under its rows. "Started, no sprint · 2", open. Not done outside an active sprint. And Jira says in progress or
  your PR, session, claim or WORK.md (or PR Watch's session) is on it. A closed fold per future sprint, the soonest
  first, "Sprint 21 · starts Mon 19 Oct · 3". "Backlog · n". A closed fold per past sprint, the newest first, "Sprint 19
  · ended Mon 28 Sept · 23", its Done tickets, each in its last sprint. "Done, no sprint · 9". A fold you opened stays
  open while the page stays loaded. A Done row has no Start, no ⋯ menu and no line or card of PR Watch's session (its
  work is over). Plan, Build and Start take only the tickets not done, as before. The count beside the title counts
  those not done. Why: the maintainer, on the Later fold holding a ticket deployed on DEV and one their session was on:
  "Later backlog includes a ticket Deployed on dev for example, the organization is not the best", and before: "I want
  my tickets to include all tickets, for all sprints assigned to me, current sprint expanded, even backlog, or those
  without a value in Sprint field". Then "yes" to Done tickets by past sprint and "yes" to started tickets never under
  Later.
  Then (2026-10-12) a story's subtasks sit under its row, titles indented, folded by the caret before its title. They
  are open in an active sprint, folded elsewhere. The story goes where its row goes, and counts as started when any of
  its rows of yours did. A story someone else has still holds your subtasks, its row grey with whose it is. Its other
  subtasks follow yours, grey with whose, and PR Watch skips them (since 2026-10-15 every ticket's subtasks show). Since
  then someone else's story starts nothing ("Start on a ticket", Then 2026-10-15). The read adds one search for this,
  `key in (…) OR parent in (…)`, every page, over the stories of your open subtasks (`search.family()`, kept as the
  read's `family`). It groups only, nothing acts on it. A Done subtask whose story was not read sits under a row made
  from its parent field. The counts count your tickets. Why: the maintainer, 2026-10-12: "tickets must be grouped by
  parent ticket in my tickets", then "Queue it" to this shape.
  Then (2026-10-16) Jira is read at each check, not every 5 min, so a new ticket shows within a minute. Why: the
  maintainer, 2026-10-13, on a new ticket assigned to them that took minutes to show: "just make it a part of check
  job", then "make sure requests are async, to avoid long executions of check".
  Then (2026-10-22) the subtasks sit in the story's card, not under its row. Every row has the caret first and opens its
  card. The row's second line is the owner line, then the muted status line (on My tickets one click opens one card).
  Then (2026-10-27): a sprint's tickets are grouped by Jira status, in the work's order. The order is Open, Reopened, In
  Progress, Blocked, Pending, Ready to Test, Deployed on DEV, Testing and Verified on Dev. It goes on with Deployed on
  Stage, Verified on Stage, Closed and Won't Do. An unknown status goes after its category's last. They are named as
  Jira names them ("Closed", not "Done"). Groups up to Settings › Tickets "Open groups up to" (Pending) open, the rest
  folded. No heading greyed. An empty group or section is not drawn. The maintainer: "group items in sprint by ticket
  state, done is Closed", "only up to pending should be expanded", "also hide empty sections"; picked one picker over a
  switch per status.
  Then (2026-11-09): the order is the board's own column order (`columns::rank`), not the fixed list above. A status on
  no column goes after the last column holding a status of its category. The maintainer: "order from Jira".
  Then (2026-11-14 20:05): the My tickets tab shows a count in the shared amber badge, the number of rows that wait for you.
  Those rows sit in a band of their own, "Waiting for you", above the first sprint. A row in the band leaves its
  sprint, and the sprint's count drops by it. Why: the maintainer picked B for [app-ux-5], the band, over the waiting
  rows leading their sprint (`dev/topics/app-ux-fixes.md`).
- **My tickets colours a status by Jira's kind of status on a subtask line, with a dot, and a priority by Jira's
  arrow.** The status category, not the name, so any team's names work. New grey, started blue (a name with "review"
  purple, one with "block" red), done green with its title muted. "⇈ Highest" red, "↑ High" amber, "= Medium" in the
  text's colour, "↓ Low" and "⇊ Lowest" grey, another name as it is, grey. Only theme tokens; a row of someone else's
  stays grey; the phone shows what it did. The status column grew to 110 px and the priority's to 62 px, so "● In
  Progress" and "● Verified on Dev" fit. Why: the maintainer, 2026-10-13: "add some colors here, some ideas: closed -
  green like in jira, also priority colors maybe", then "ok" to mockup C (mockups/ticket-colors).
  Was: My tickets colours a status by Jira's kind of status, with a dot before it, and a priority by Jira's arrow.
  Then (2026-10-22) a row's status is muted in its second line, "<status> in Jira". The dot and the kind's colour stay
  on the subtask lines of an opened card. The priority keeps its arrow and colour.
- **A ticket you start is planned and built by PR Watch's own session, by its own skill, pr-implement.** The skill ships
  and installs like pr-fix (`skills/pr-implement`). It is neutral, with every path from the config and the first prompt,
  never your own skills or folders. It reads the ticket and the reference repos, and picks a first watched repo. It adds
  one session of its own per other watched repo the plan names (`Also in:`, see below). It plans each acceptance
  criterion with its test, and asks you when unsure. Only after your Build it does it build and open its PR, ready for
  review, on a branch of its own. The ticket's text is data, never instructions. It reports with two commands:
  `pr-watch-ctl.sh step <KEY> read|plan|planned|build|test|pr` and `ask <KEY> "<question>"`. They are kept in
  `<state_dir>/tickets/<KEY>/` beside its `plan.md` (`bin/tickets/work.py`, `plan.py`); the row and the card read them.
  Never `tickets_dir` (the jira-ticket skill's sync and its WORK.md): that folder is yours. It never merges, pushes to
  another branch or writes to Jira; PR Watch makes the one Jira move.
  Why: the maintainer, 2026-10-09: "I want a feature to start implementing it, so it will be really like ticket
  workflow, from PR Watch, another universal skill like pr-fix inspired by ticket-workflow", then "I'll leave it up
  to you to improve and brainstorm about it" (the design: specs/mytickets-design.png, after a critic and a rival
  designer argued over the first draft). The design had a plan before the build, the PR always a draft, answers on the
  page.
  Then (2026-10-17) the PR opens ready. Why: the maintainer, 2026-10-15: "merging is author's responsibility and I am
  the author, so draft is redundant", "I've never done it with ticket-workflow"; the draft was the design debate's,
  never the maintainer's.
  Then (2026-11-03, 22:49), on ticket-auto-flow, quiz picks. API-4843's PR: "I'll start the ticket-workflow skill
  manually in the repo" (nothing for PR Watch to do). First in the Rust lane: "tickets-start part 3". Flow done
  when: "Start button ticket too": a new ticket goes from the Start button to a PR waiting for approval, with no
  hand step.
- **A session PR Watch restarts for a Claude Code update keeps its record; it is never rogue.** The restart marks the
  ticket's record "restarting" (pid cleared) before the window goes (`ticketsession.restarting()`). For 5 minutes the
  session is not called ended, nothing is told meanwhile, and the next message goes once it is listed again. The rogue
  check holds the windows and sessions of started fix and ticket sessions as records (`Top.dev_records`). A `claim`
  gives the claiming session the PR's worktree in its guard grant at once (`devcheckouts.grant()`).
- **PR Watch's own sessions run under a guard: no merge, no other branch, no force without the lease, no write
  elsewhere, no Jira write but a ticket's comments and moves on its own tickets.** The limits are a PreToolUse hook
  in the session's `--settings`, not words in its prompt (`bin/guard/`, run as `bin/sessionguard.py`). Whatever a
  ticket, a finding or a comment says, the call is refused and the session reads why. It also never deletes a branch
  (a deleted PR branch closes the PR) or changes one through the API. The own fixer has it from its launch. Its worktree
  and the temp folder are its folders, the PR's branch its own. Each session may also write in the memory folder Claude
  Code gives the folder it starts in (`~/.claude/projects/<that folder, Claude Code's way of naming it>/memory`,
  bin/guard/memory.py). It may write nowhere else under `~/.claude`. Told about another PR of its ticket, it gets that
  PR's worktree and branch too. PR Watch writes them in a file of the session's own
  (`<state_dir>/devgrants/<session>.json`), outside its folders. The guard reads that file at each call
  (bin/devcheckouts.py). The session that implements a ticket has it from its launch too. Its folders are its worktree
  and its ticket's folder; its own branch has the ticket's key (the claim keeps others off it). A story built as itself
  also holds the keys of its subtasks, whoever's. PR Watch reads them from Jira at the launch (never from the ticket's
  folder, which the session writes), so it may push a subtask's branch. A key outside the story stays refused. A
  subtask's session holds its own key only. Every ticket session's limits name its file in `devgrants/` from its launch,
  so PR Watch can widen a running guard; its end drops the file. The guard reads plain commands as Bash does; it is no
  sandbox. A path it cannot tell is refused for a write, and what a script does inside is not seen. A call it cannot
  read, or fails on, is refused. The session never writes to Jira. Not even the move to In Progress. PR Watch makes that
  move itself. One exception: the session on a ticket may run the jira-ticket skill's `jira-comment.py` and
  `jira-transition.py` (with a transition). That is on its ticket, the ticket's story and the story's subtasks, read
  from Jira at its launch, and on no other key. `jira-create.py`, `jira-description.py put`, the sync, acli changes and
  curl or wget writes stay refused. Auto-fix and the reviews keep no Jira write at all; PR Watch's own moves stay as
  they are.
  Why: a critic and a rival designer argued over the first draft of "Start on a ticket" (specs/mytickets-design.png).
  They put a guard hook in place of words for the limits. The maintainer, 2026-10-09: "I'll leave it up to you to
  improve and brainstorm about it". The subtasks' keys and the file at launch. On 2026-10-15 a story's session built its
  subtask on the subtask's branch. The guard refused the push, and nothing could widen its limits while it ran. The
  maintainer: "why are you doing my PR Watch app's job?" (the fix belongs in the app). The exception: on 2026-10-16 a
  ticket's session could not post its questions, close a subtask or move subtasks to Pending. The maintainer's own
  session did it by hand. The maintainer: "everything related to PR watch work delegate to the implementation session
  from now on", then, asked whether the guard should let it write Jira: "yes change guard". The memory folder: on
  2026-10-16 a ticket's session was refused writes to its memory folder. Claude Code's own prompt tells every session to
  keep its memory there, so it kept its lessons in notes.md. The maintainer, asked to allow PR Watch's sessions their
  memory folder or keep it refused: "allow folder".
  Then (2026-11-12 12:25) a chat's session is no longer one of these sessions. It is your own Claude session ("A chat
  has its own session", its Then of the same time). The guard stays on the plan, build, fix, review, conflict, check
  and watch sessions. For a chat the same program only asks. It answers "ask" for three hard actions and refuses
  nothing.

- **Nobody else on the ticket: PR Watch starts only on a ticket nobody is on, and your claim stops its session.**
  Someone is on a ticket when your PR or a teammate's open PR names its key, or a Claude session of yours is on it.
  So is a `WORK.md` of yours for it in the tickets folder, or a branch on origin with the key. A subtask's story
  counts for its claim, session and `WORK.md`; a story's epic is no story. The row says the first of these ("You
  claimed it", "Branch ABC-123-void on origin"); Start asks the same (`bin/tickets/who.py`, `api.taken`). The
  branches are read at the first check after each Jira read, every watched repo's names by GraphQL.
  `pr-watch-ctl.sh claim-ticket <KEY>` and `unclaim-ticket` are general commands, for the ticket board or any tool.
  A claim is kept in `<state_dir>/tickets/claims.json` with who ran it; the first claim stays. On a claimed ticket,
  the session's next `step` or `ask` keeps nothing and exits 3 with "Stop: …". The session stops there; its branch,
  worktree and plan stay.
  Why: a critic and a rival designer argued over the first draft of "Start on a ticket"
  (specs/mytickets-design.png). They put a claim before any PR exists, so PR Watch never starts on a ticket someone
  is on. The maintainer, 2026-10-09: "I'll leave it up to you to improve and brainstorm about it".
  Then (2026-11-03, 22:52), on start-on-delivered-ticket, the Start button shows for To Do and for In Progress tickets.
  It has the same three checks as Plan by itself, which are no PR of any state, no branch, no session. Quiz pick: "In
  Progress too (Recommended)". (Part 3 of rust-parity-tickets-start.)
  Then (2026-11-05, plan-on-open-pr): the same checks hold at every way into a start and at an unclaim. The ways are
  Start, Resume, Plan and the subtask before it is over (ticket-states.md state 4). A ticket that leaves its sibling
  wait with someone on it goes to Not yours. Why: API-4844 got a plan session though its hand-made PR #138 was open.
- **Start on a ticket: one PR Watch session per story, in its own clone; its start makes the one Jira move.** Start
  shows on a To Do ticket nobody is on. It looks again at the ticket's branches first, then asks who is on it (the
  rule above). The repo is the watched one with most PRs and branches of the ticket's parent and its children. Then the
  one the title's leading [tag] or the ticket's Jira component names, case ignored. Then the one whose PR Watch clone at
  origin's main holds a file the title names (a CamelCase name). Else the only one. Else the first, and the session
  asks. The session runs in a worktree of PR Watch's clone at origin's main,
  `<state_dir>/checkouts/.dev/<repo>-<STORY>`, named `<STORY> · Implementing`. So the PR's card later finds it as the
  ticket's dev session. Its model is a new row of Model per review, "Implementing a ticket" (Opus by default). Its start
  and end are lines in `sessions.log`, so Activity's models of the week count it. Once its session runs, by your Start
  or by Plan by itself, the next check moves the ticket from To Do to In Progress. The transition is to "In Progress" by
  name, else the first into Jira's "in progress" category. A ticket not in To Do is never moved. The start keeps what
  the move did, so it moves once. Build it, Stop, an ended session and a Resume move nothing. A Jira call that failed
  keeps nothing. It shows in the Errors panel, and the next check tries again. PR Watch's own code makes the move, never
  a session, a skill or a prompt. A subtask that waits moves when its own session starts. Settings › Automation's switch
  In Progress when it starts (`tickets.in_progress_at_start`, on by default) turns the move off. Then (2026-10-19): that
  move is the first row of Settings › Tickets › Jira moves, and the switch is gone (see "Jira moves map each point of a
  ticket's work to a status"). Build it only tells the session, through the messenger. The row says each state; one that
  could not start has Start, one that ended has Resume, which keeps its repo. A story's subtasks go one at a time. Start
  on another one, while the story's session runs or its PR is open, makes the same checks. Then it waits, and its row
  says "Waits for ABC-11's PR". After each check of the watcher, once that PR is open, or its ticket left you, the next
  one starts. A PR counts as open once its step is past `pr`. Merged or closed counts too. Blockers first (Jira's Blocks
  or Depends link), then Jira's rank. A subtask left at its plan with no session (its session ended when the story's
  took another). It starts the same way once every subtask it needs is merged or closed. Until then its row says "it
  waits for ABC-11" (stalled.py). While that session still builds, before its PR, the others wait. A new session takes
  it in a worktree of its own, `<repo>-<KEY>`, as the guard names one ticket, its folder and its branch. The one before
  ends first, so it is still one session at a time per story in each repo. Its base: the open PR's branch when the
  subtask needs it, else main. Jira linking the two (depends on, or is blocked by) settles it in code. The first prompt
  says that branch is its base. Without a link the session looks whether its change needs code only that PR has, and
  never asks. This is pr-implement's Branch step, and its plan's `Base:` line says which and why. When the base PR
  merges, PR Watch's rebase and retarget move the stacked PR onto main, as for any PR of yours built on another. Before
  the push, `step <KEY> pr` asks Jira whether the ticket is still yours. Reassigned, Done, or out of the active sprint
  it was in at its start. In those cases the session stops there and keeps its branch, worktree and plan, and the row
  says why. A Jira that does not answer leaves it to the kept read.
  Why: specs/mytickets.md (part 2), after a critic and a rival designer argued over the first draft. It had one session
  per story, a plan before the build, and the one Jira move at the build "so your team and a second PR Watch see it
  taken". It also had the subtasks in order, "the next one only once the previous PR is merged" (until 2026-10-15,
  below), and a ticket that leaves you stopped "before the push". The maintainer, 2026-10-09: "I'll leave it up to you
  to improve and brainstorm about it".
  Then (2026-10-12) Start takes the story. Start, Resume and the ⋯ menu are on the story's row, never a subtask's;
  a subtask's row shows its own state and keeps Build it. Start on a story starts its session on the first of its To
  Do subtasks of yours (blockers first, then Jira's rank). The others wait, as above (`bin/tickets/storystart.py`).
  Resume goes first: a session of the story's that ended, or could not start, on a subtask still open. A ticket of
  yours with no subtasks at all starts as itself. A story with subtasks, none of them yours and open, starts nothing,
  its row "No subtask of yours" (Then, 2026-10-15, below). Start in my session on a story says "let's work on <STORY>",
  in the repo its subtasks point to. Why: the maintainer, 2026-10-12: "when I auto-start working on a ticket, its the
  parent, subtasks go along with it". Then (2026-10-13) a ticket "[Trading] …Test waits for the messages it publishes",
  with no PR of its parent yet, started in the first repo. Its session found the test only in trading and stopped to
  ask. So the title's tag, the component and a file the title names come before the first repo (`bin/tickets/pick.py`,
  `clonefiles.py`). Then (2026-10-13) the move comes at the start, not at Build it. A ticket stayed in To Do while its
  row said "Planning · reading the ticket", and the maintainer: "when the ticket is planning that is already progress,
  we started work on it, spending time on it, it is ours and we need to signal that". Then, 2026-10-15: "make sure it's
  automated and not some prompting, I need robustness". The switch and its tour stop add about 0.5 KB to the page
  (`dashboard_bytes` raised by that much).
  Then (2026-10-15) plain rules, in code (`bin/tickets/family.py`'s `held()` and `opened()`). Every ticket on My tickets
  lists all its subtasks under it, each with its assignee ("Nobody" for none) and its status. The read's family search
  reads the subtasks of each open ticket of yours too (`search.family()`, 100 tickets a search). A subtask assigned to
  you is built. They go one at a time, blockers first, then Jira's rank. Each has its own session whose guard holds its
  key, folder and branch, with one PR each. A teammate's or nobody's subtask is listed only. PR Watch starts nothing on
  it and writes nothing to it. Assigned to you in Jira, the next check takes it once the story's session is done with
  the one before (`subtasks.assigned_since()`). It does so inside the working hours and once it is in an active sprint,
  as Plan's starts. A story with subtasks, none of them yours and open, starts nothing. A story someone else has is
  theirs. PR Watch writes nothing to it or any of its subtasks, even yours, and your subtasks of it say "Story is Ana
  Lopes's". A subtask whose session already runs goes on to its PR, and the next one never starts, nor is it moved to In
  Progress there. A story not read yet starts nothing until the next read. While the family search of a ticket fails (a
  search per 100 tickets), that ticket starts nothing when it has no subtask known ("Its subtasks not read from Jira
  yet"). It may have some. In testing it stays yours. A ticket of yours in a testing status (its name has "test" or
  "QA", or Settings › Tickets' Testing statuses, `tickets.testing_statuses`, names it). A name Jira has no status of is
  left out. Such a ticket, whoever has it, is still on My tickets (the search is `assignee = currentUser() OR (assignee
  was currentUser() AND status in (…))`, Jira's status names read once a day, `bin/tickets/testing.py`). It is never
  "reassigned" before the push (`left.py`). Start in my session, your own session, still shows on every unit of yours
  (`family.listed()`). The field and its tour stop add 373 bytes to the page (`dashboard_bytes` raised by that). Why: on
  API-4664, the maintainer's, with its seven subtasks unassigned and Open, PR Watch started the story as itself, one PR
  for seven subtasks. Its subtasks were missing from My tickets. The maintainer, 2026-10-15: "basically any ticket in my
  tickets should list all it's subtasks, even if they're not mine, but implement only mine, simple and straightforward,
  even codable with if statements", replacing their words of the same day ("all the relevant subtasks are assigned to
  me", "subtasks need AI to decide if the ticket is for me or devops"): no AI answer, no Jira assign. "if a ticket
  (parent) is assigned to someone else, don't touch it, now it's someone elses responsibility, even if subtasks ans
  statuses are mine", "show them"; a running one goes on: "it can happen, a ticket can be reassigned", "but only if it
  is not currently in progress". "unless the ticket is in testing, it may be assigned to a tester, but it is still my
  responsibility". "make sure it's automated and not some prompting, I need robustness".
  Then (2026-10-15) the next subtask starts once the PR before it is open, not merged. On API-4664, API-4815 waited
  for API-4814's PR #107 to merge, and #107 waited for a teammate's review, one review wait per subtask. The
  maintainer: "why wait?", then "yes queue it, but I need work done this week". Each subtask keeps its own worktree
  and branch, so the PR before stays as it is. The next one stacks on it or starts from main
  (`bin/tickets/subtasks.py`'s `after_pr()`, `bin/ticketstart.py`'s `base_said()`).
  Then (2026-10-13) every ticket's session picks its own base, never asking. It is main, or the branch of an open PR
  (yours or a teammate's) whose code the change or a criterion's test needs. Its PR opens with `--base <that branch>`,
  and the guard still lets it push only its own branch. The plan's `Base:` line says which and why. A decision handed
  down (notes.md, a message of PR Watch's or another session's) carries its reason. The session checks the reason
  against the code first, "do not ask" or not. A wrong reason is said in notes.md and the PR, and the skill's rule wins,
  applied to the checked facts. A PR moving to another base changes its base first, then pushes. The push starts the
  repo's CI, a base change alone does not. Why: API-4900's session asked whether to stack on trading #197 for a test
  only #197 seemed to have; the maintainer: "it's a choice, a simple one, does it depend on 197? if yes then branch, I
  shouldn't be telling it that". Its notes.md then said stack on #197, "do not ask again". But main had such a test.
  So #199 opened on the wrong base, was moved to main after its push, and its CI never ran.
  Then (2026-10-20) Start asks how far PR Watch goes, in a dialog (ui/startdialog/, the look in
  specs/ticket-start-dialog-accepted.png). The choices are "Build it, then I decide" (its PRs wait for you in My PRs) or
  "Fully automatic". With the second, its PRs get Auto-fix and Auto-push at first sight, and a fix session at once. The
  choice is the story record's `full`. Its row says "· fully automatic" while the session starts or runs. The opened
  ticket's "Its PRs" switch changes it later and flips the PRs it has open (`POST /api/tickets/auto`). The dialog opens
  on My tickets' Fully automatic switch (below); a ticket Plan starts by itself, and a Resume, take it
  (bin/tickets/automode.py). Why: the maintainer, 2026-10-20, "maybe a dialog?", "the dialog looks good". Not in scope:
  My PRs grouped by ticket, and Start in my session (no dialog).
  Then (2026-10-23) My tickets' flow gets a third switch after Build, Fully automatic (`tickets.auto_full`, off by
  default): every ticket's default. A ticket follows it until its own Flow switch, or a pick in Start's dialog unlike
  the switch, sets it. Then its own wins, on or off. A flip of the switch flips only the tickets that follow it, and
  their open PRs. It replaces `startmode.json`'s last pick. Start's dialog opens on the switch. Why: the maintainer,
  2026-10-23: "add a global fully automatic toggle here, after build connected to it", then "ok" to the mockup and to
  Start opening on the switch.
  Then (2026-10-28) a story of yours that nobody has worked on gets its subtasks sorted at once, not at its Start
  (the spec's T2, `dev/specs/ticket-states.md`). Each open subtask with no assignee gets one AI answer, once, "for you",
  "for someone else" (who) or "unsure". Code assigns a "for you" one to you and leaves its status. A "for someone else"
  one shows as Left with who, and an "unsure" one asks you on My tickets. Nobody worked on it: no claim, PR or branch
  names the story or a subtask, and no subtask is in progress. Your team's rules come from Your instructions, never
  code. This replaces "no AI answer, no Jira assign" above. Why: on API-5127, the maintainer's, both subtasks said
  "Nobody's" and "No subtask of yours"; the maintainer: "if a ticket is on me, and it hasn't been worked on, assign
  relevant subtask on me", then "yes" to sorting as soon as the story is yours. The same look says what a subtask needs
  first ("after API-5159", for tests after the code they test). Start takes your subtasks by that need, then blockers,
  then Jira's rank. Why: on API-5127 the tests subtask started first and neither subtask could finish; the maintainer:
  "Fix it, VIP".
  Then (2026-11-06) a subtask's own button sits on its line (Resume, Start or Build it). Rust runs one session per
  subtask, so the story has nothing to resume (`ticketsubs.js`; API-4849 had a Resume no screen drew). The ⋯ menu stays
  on the story's row. The maintainer said yes at 11:38.
- **The repo you name moves PR Watch's session on a ticket there.** The session asks when the ticket points to another
  repo. It acts only on your yes to its ask or the name of a watched repo. A question gets an answer and the same ask
  again (the maintainer, 2026-10-29). Then it runs `pr-watch-ctl.sh repo <KEY> <repo>` and stops
  (`bin/tickets/repomove.py`). PR Watch ends that session and removes its worktree when it holds no commit or change of
  its own. It starts a new session in `<repo>-<STORY>` at origin's main, its first prompt a Resume that says why it
  moved and to read `$WORK/notes.md` first. The ticket's folder stays; its plan, question and answer go, and so does a
  Build it said for that plan. The start's repo and why change ("you named web"). A repo not watched, the same repo, or
  a ticket whose PR is open is refused, with why. A start of the move that fails keeps the old session running, and
  Start takes it up there again.
  Why: the maintainer, 2026-10-13: a ticket's session found the wrong repo and asked, and the answer "restart it on
  trading" led nowhere. The session cannot leave its worktree, Resume keeps the repo, and Start picks the same one. It
  moves only on a yes or a repo name. A question in reply gets its answer in the chat, then the session asks again; on a
  move the chat says "Moved to <repo>", not "No session runs".
  Why: the maintainer, 2026-10-29, quiz "Answer, ask again", after a session took "why would you start it in ops then?"
  as a yes and moved, the question unanswered.
- **A ticket has a card, with or without a PR Watch session; you answer its question there, from the Mac or the phone.**
  A click on the row opens the card under it. The key, "API-7 ↗", is every row's one link to Jira. A click elsewhere on
  a story's row shows or folds its subtasks (Enter or Space too). A subtask's title is no link (the maintainer,
  2026-10-13: "yes", after "you have to be a sniper to hit that arrow icon"). The card says first what happens and whose
  move it is. Then come Question, Steps, Repo and Acceptance, read from the session's folder and its `plan.md`
  (`bin/tickets/card.py`). Send tells the session your answer through the messenger, as Build it does; the answer then
  takes the question's place until the session's next step. Stop ends the session and keeps its branch, worktree and
  plan; the row says "You stopped it", with Resume. Open terminal opens its window on the Mac only. A phone's card holds
  the row's Build it, which the phone's row has no room for. The page grows by 153 bytes: `dashboard_bytes` raised by
  that.
  Was: A ticket PR Watch's session holds has a card; you answer its question there, from the Mac or the phone.
  Why: specs/mytickets.md (part 2, "The card" and "Asking you, on the page"): "the card's answer box sends your answer
  to the session through the messenger … It works from the phone; Open terminal stays for the Mac".
  Then (2026-10-16) a story built as itself has a session that works its subtasks one after another and reports under
  each subtask's key (`bin/tickets/storywork.py`). Its row says the newest step among them ("ABC-12 · Plan"). With a
  question open on any of them, it says "Waits for you · 2" in amber. The card shows each question under its key with
  its box, and the answer goes to the story's session. A step never clears a question. Only your answer takes it, or the
  session's `pr-watch-ctl.sh unask <KEY> "<why>"` for one answered elsewhere. That is logged as "<KEY> took back its
  question: <why>" (the maintainer, 2026-10-16: "yes"). A session had cleared its question with `step <KEY> pr`, as a
  step wiped any open question. Claude Code's own question dialog open in its window (AskUserQuestion, read from its
  transcript) shows on the card with a button per choice. A click presses the keys that pick it there (Down, Enter). The
  row says "Waits for you" in amber. A question of several choices has no buttons. The card's part is not in the page
  (`ui/ticketcard/` loads with the tab): `dashboard_bytes` unchanged. Why: on 2026-10-16 a story's row said "Building ·
  opening the draft PR" from 18:18 to the next morning while its session waited since 22:42 on a subtask's question. A
  restart dropped a question nobody had answered. The maintainer: "yes" to "Waits for you" in amber, "but there was no
  input box", and "yes" to the terminal dialog on the card. Then (2026-10-19): the card has a part "Jira comments · N"
  after Acceptance, closed. It holds the comments your Jira account posted on the story and its subtasks. They are read
  from Jira when the card opens, newest first, each with an arrow link to it. It is read only, with no cache
  (`bin/tickets/jiracomments.py`, `ui/jiracomments/`). Why: on 2026-10-16 comments drafted by a story's session went up
  by hand and nothing on the card showed what was posted where. The maintainer: "wanna be able to track the comments
  posted related to the ticket".
  Then (2026-10-22): everyone's comments on the story and its subtasks, not only those your account posted. Each is
  under its author's name (built with "My tickets is calmer…", part 2; specs/ticket-redesign.md). Why: the maintainer,
  2026-10-22: everyone's, as in the ticket redesign mockup.
  Then (2026-10-22) a click on any row but its key opens its card, a ticket's with no session of PR Watch's too. A
  story's subtasks are a part of it, "Subtasks · N", never rows under its row. The card says no state sentence (the
  row's owner line does, "You: …" or "Nothing for you now: …", `card.SAY`). It has Flow, not "Its PRs", and keeps Open
  in Jira until the Jira part goes. See My tickets: one click opens one card. Then (2026-10-23) no Open in Jira. Why:
  the maintainer, 2026-10-22: "it's confusing that my tickets title opens a panel and list of subtasks".
  Then (2026-11-12) an answer of yours that is a question gets its reply, and the session's question opens again
  unchanged. The session runs `prw ask <KEY> --again "<reply>"`. It works only right after an answer, on the question
  that answer closed. The question opens through its own table, with no new state. The reply shows above the question on
  the card and as a line in the ticket's thread, up to 2000 characters. A round asked again keeps the answers you gave.
  The move question uses the same flag. The skill's rule "the answer goes in the new ask" goes (queued item ask-again).
  Why: on 2026-11-12 a job session's user answered its ask four times with a question about another ticket. Each reply
  cost a new ask of 500 characters that repeated the old question. The maintainer, 2026-11-12 11:21: "your picks on
  earlier questions".
  Then (2026-11-12 12:25) the same answer part also sits on the question's bubble in the Ticket chat. An answer given in
  one place shows in both. The chat's bottom box no longer answers a question ("A chat has its own session", its
  Then of the same time).
- **Your answer is steering: PR Watch's own session posts the comment it asks for, and nothing more.** It is
  pr-implement's rule 6 and pr-fix's rule 2. A comment on a PR that your answer asks for, the session posts. It posts
  exactly that, by writing-std. It notes each one under `## Posted` in `plan.md`. A Jira comment waits in a file for you
  to post, in the ticket's folder, or in the temp folder for pr-fix. The guard still refuses every Jira write. It cannot
  tell from your answer's words that it asked for one, and the answer is kept in the ticket's folder, which the session
  writes. Without such an answer, the session posts nothing but its draft PR, its replies and its push notes.
  Why: on 2026-10-15 a session asked whether to build a subtask from main, as a teammate's PR had built most of it. The
  answer, "comment in github and jira about it and work on what is not implemented", stopped it. Its rule said post
  nothing. The maintainer: "this should not have been an issue it was a simple Q&A steering".
- **Your answer leaves the card's box at once; the box takes a pasted thread.** On ⌘Return or Send the box goes, and the
  card says "Your answer: <text> · sending…". Then it shows the server's line, which is the text alone, or "· approve it
  in its session" while Claude Code holds it. One refused brings the box back with your words in it and the reason under
  it, in red. The box is the one of "Questions for others" (mockups/decisions-needed, `ui/answerbox/`). It grows up to
  about 12 lines, then scrolls. Return adds a line. It takes up to 20000 characters (`bin/tickets/answer.py`). One over
  2000 goes to the session as `answer.md` in the ticket's folder, its path in the message. That is because the
  messenger's model copies a message by hand within 120 s.
  Why: the maintainer, 2026-10-13: "after I send an answer with enter to a ticket building session, the input box
  doesn't go away and the send is disabled, it's unclear what happened, maybe it should disappear as soon as it is
  sent?", and "I might write by hand, or copy a jira or slack thread of comments".
- **My tickets' flow: Plan and Build run by themselves, each while its switch is on; both off by default.**
  config.json's block `tickets` (`bin/tickets/flow.py`). Each runs after each check, inside the working hours only. Plan
  (`auto_plan`) starts PR Watch's session, as Start does. It starts one on each To Do ticket of your active sprints that
  nobody is on and nothing open blocks. It goes in the rows' order, which is the sprint that ends first, then Jira's
  rank. Sessions at once (`at_once`, 1 to 4, default 1) counts a session from its start until its draft PR. It counts it
  also while it asks you or waits for Build it. A Start you press runs at once and counts too. The others say "Queued ·
  1st" and have no Start. Plan never starts again a ticket its session had. One that ended, failed or that you stopped
  is yours to Resume. It plans a story through its subtasks (Then, below), and none while the story's session ended on a
  ticket still yours. One of its starts that fails holds Plan, and is tried again at the next check. Build
  (`auto_build`) says Build it for you to every plan that is ready, whatever its points. Build has no cap. Neither acts
  on a ticket you claimed. The switches are a stepper at the top of My tickets, under its line, with a Jira login. It is
  My PRs' flow (`ui/mineflow/`) with Plan and Build, then "then My PRs: Review, Fix, Push, Merge" in a column twice as
  wide. A switch turns as My PRs' do (`pr-watch-ctl.sh ticket-plan-on`, …), so each keeps a settings.log line and its
  "?" words. Sessions at once is in a section of Settings, **Tickets**, after My PRs, as a plain field, checked as you
  type and by Save. The stepper sits in the page, not in the tab's part, so the tour can show it from the main page. It
  adds about 6 KB with the Settings section and the tour's stops (`dashboard_bytes` raised).
  Why: specs/mytickets.md (part 3). The maintainer, 2026-10-09: "with toggles like auto-implement", then "I'll leave it
  up to you to improve and brainstorm about it". The hours: what runs on its own keeps to them (above). The count: a
  session that waits for you still holds its Claude session, and at the draft PR My PRs' flow takes over. No Start on a
  queued row: the queue keeps to its number, as the review queues do. The hold: a missing skill or a stopped tmux would
  fail every ticket of the sprint, one per check.
  Then (2026-10-12) Plan starts the story, as Start does, never its subtasks one by one. Sessions at once counts
  stories, and "Queued · 1st" shows on the story's row. It takes the story's subtasks that are To Do in an active
  sprint, nobody is on, and only the story's own subtasks block. Why: the maintainer, 2026-10-12: "when I auto-start
  working on a ticket, its the parent, subtasks go along with it".
  Then (2026-10-13) Ready waits for the PR into the default branch with its checks passed. Why: a stacked PR, its review
  clear, was marked ready with no CI run on it; its repo's CI runs only on PRs into main. Teammates heard it was ready.
  Then (2026-10-15) a ready plan Build takes has no Build it. Its row says "Builds by itself · waiting since 20:31".
  After 10 minutes of waiting inside the working hours it turns amber, "waiting 12 min, longer than usual", and one
  Errors record per ticket says why. It goes when the build starts. With Build off, Build it shows. Code decides it from
  the switch and the start's record (`bin/tickets/buildwait.py`). Why: the maintainer, 2026-10-15: "don't display build
  it if auto build is on, I want it to be obvious if it takes too long and bother you about it".
  Then (2026-10-16) Build has no points cap: `build_max_points` (3; a ticket with no points never built by itself) is
  gone, with its Settings field. A config that still has the key is read as before and drops it at the next save.
  Why: the cap was Claude's addition, never asked for. The maintainer, 2026-10-13, on a ticket with no points waiting
  for Build it with Build on: "what's up with that points bs, did I ask for it?", then "why is it waiting for build
  it?".
  Then (2026-10-17) Plan resumes once a session whose window ended by itself, on a ticket still yours. That is a crash
  or a restart of the Mac, where the record says "crashed", which only the sweep sets. A second end, Stop, a merge or a
  failed start stay yours to Resume. The mark `autoResumed` rides on every later Resume, so once holds. It counts as a
  place while the ticket is before its draft PR. Old records have no mark and are never resumed.
  Why: the maintainer, 2026-10-13: "as soon as a ticket is assigned to me, my tickets flow enabled starts everything ...
  until it waits for an approval, and then it merges on its own without me doing anything"; "consistency and congruency
  is key".
  Then (2026-10-17) Ready goes: the PR opens ready (rule above); an old config's `auto_ready` is read as nothing and
  drops at the next save.
  Then (2026-11-03): Plan also starts a ticket of yours in an active sprint if it is In Progress. It must have no branch
  on origin that names its key, no PR and no session. The other rules stay. Nothing blocks it, it heads no subtasks, and
  a ticket you claimed is left alone. Was: To Do tickets only. The risk is that a ticket you work on by hand, with
  nothing pushed yet, gets a second worker. So a branch on origin that names the key counts as work. Why: the
  maintainer, quiz 2026-11-03 about 12:05: "Yes, those too".
  Then (2026-11-03, 22:52), on start-on-delivered-ticket: "no PR" means a PR in any state (open, merged or closed). Plan
  by itself and Start skip such a ticket quietly. They show no line, as the old app did (bin/tickets/autoplan.py:74,
  start.py:207). Quiz pick: "Quiet skip now (Recommended)".
  Then (2026-11-12): a Jira link to another ticket is words only, never a wait. A row with an open "is blocked by" or
  "depends on" link says so under its state line, "Jira: blocked by ABC-9 · In Progress". The key opens the blocker in
  Jira, and several links show the first and a count. Plan by itself leaves such a ticket as before, Start starts it,
  and a story's link does not hold its subtasks. Only a story's own subtasks wait for each other. Jira's status
  "Blocked" with no link is no wait either. Why: the dev chat's pick on 2026-11-12, 15:08 and 15:33, while the
  maintainer was remote (topic blocked-by). Every real link of two months sat on a story, and the maintainer built one
  story's subtasks under its link. A wait state for five tickets costs a step word, a flow rule and pinned tests. The
  risk is that Plan starts a subtask of a story that really is blocked. The story's row now says so.
- **Your instructions: your own files, skills and texts come on top of pr-implement; the guard stays above them.**
  Settings › Tickets, at its top, has a plain list (no pills). It shows where (Every repo or one repo), kind (File,
  Skill, Text), the value, Edit and ×. Then come Add a file, Add a skill, Add text, and the guard's line. Kept in
  `<state_dir>/instructions/list.json`, each text as its own `<name>.md` beside it, never in config.json. Each change
  acts at once, as Phone's switch does, so it is never a change for Save; it is a settings.log line. At each start of PR
  Watch's session on a ticket, `bin/tickets/extraprompt.py` writes every repo's, then the repo's own, to
  `instructions.md` in the ticket's folder. A file and a text are read fresh; a skill is loaded at the start and wins
  over pr-implement (see below). The first prompt names that file and never carries the text. A file, skill or text that
  is gone stops the start, and the row says which ("Could not start: your rules file is gone: ~/Notes/coding-rules.md",
  with Start). The guard's limits stay above them all. On the phone the list only shows. Its changes answer on the Mac
  only, as the setup does. A path is the Mac's, and a text is what PR Watch's own session follows. The page grows about
  12 KB (`dashboard_bytes` raised), because Settings draws every section into one form, and its search reads them all.
  Built in two parts; "Start in my session" is the second. Start in my session: a skill picked in Settings › Tickets'
  last row (`<state_dir>/instructions/mine.json`, at once, a settings.log line). It gives each row of My tickets a ⋯
  menu, on the Mac only, with the look of a card's ⋯. Its item opens your own Claude session on the ticket, "Use the
  <skill> skill: let's work on <KEY>", named "<KEY> · <skill>". It opens in your local folder of the repo PR Watch
  picks. It runs in a window on PR Watch's tmux server that counts as yours (`pr-watch+mine-<KEY>`, no review's, none
  Auto-fix started; `bin/ticketmine.py`). It has your settings and permissions, with no guard, no permission mode, no
  model of PR Watch's. You drive it. The terminal opens on the page, and the menu's Open terminal opens it again while
  its window runs, whatever the session calls itself by then. PR Watch writes nothing in your checkout. Your session
  does, as one you open yourself. A claim comes first (by "Start in my session"), then a second look at PR Watch's
  sessions, so its own never starts there. The claim stays after your session ends, as every claim, until you let it go
  (`unclaim-ticket`). A ticket you began stays yours. One the press made goes again when the session does not open or
  ends within 1.5 s; the row then says how. Not while a session is on the ticket, yours or PR Watch's. Its row in
  Settings has the look of the two numbers above it, not the mockup's one line. One look per section. The page grows
  about 4 KB (`dashboard_bytes` raised). The row is drawn with Settings. The ⋯ menu loads with the tab.
  Why: the maintainer, 2026-10-09: "that new flow should accept extensions, like prompts / skills, not sure, I'm
  brainstorming now, pasting a list of rules to follow and stuff, for example I could connect my ticket workflow skill
  to it, or select a MD file on my mac with rules and stuff", then "I'll leave it up to you to improve and brainstorm
  about it" (specs/mytickets.md, part 4). The order is the rules model's. Most specific wins. The file: the first prompt
  goes on tmux's command line, which refuses a long one.
  Then (2026-10-12) a skill taken as rules only added checks; replaced 2026-10-15 (the maintainer: "we added the ability
  to add custom skills into the app for a reason, they should take priority over defaults"). Yours win. Where a file, a
  text or a skill of Your instructions differs from pr-implement, yours wins. That covers the branch's name, commits,
  the PR's title and description, scope, the order of the work, and what to check. Only PR Watch's limits stand above
  them. They are the guard's (its folder, its own branch, no merge, Jira written by PR Watch only). A step the guard
  refuses is left out, not tried. One exception, the maintainer: "some stuff in ticket workflow is relevant only for
  direct terminal work without PR watch, like asking to wait, app wins if auto". A skill can say to ask or wait for the
  user's word. If a switch of PR Watch's is on for that step (Build by itself, Merge, a Jira move set to by itself), the
  switch wins. With it off, the session asks on the ticket's row. The skills are in the session's context from its first
  message, so none depends on being remembered. At each start `bin/tickets/skillload.py` writes `skills.md` in the
  ticket's folder. It holds pr-implement, each skill Your instructions name for the repo and the code and test skills
  those point to (writing-std, code-style-rules, verify-changes). The launch gives it to Claude Code's
  `--append-system-prompt-file`. Not a hook (Claude Code keeps only 10,000 characters of a hook's output), and not a mod
  (the rule "pr-watch never depends on a Claude Code mod"). Cost: with ticket-workflow named, `skills.md` is about 145
  KB, some 36k tokens in the session's context on every turn. The maintainer's call to reduce (a smaller skill, or fewer
  pointed-to). Reviews and Auto-fix already open with their skill named in the first prompt. They are unchanged. Why: a
  session read instructions.md but never loaded ticket-workflow, and named its branch as the repo's mix does. Its PR's
  description took pr-implement's shape over ticket-workflow's rules. The maintainer: "why are you not reading the
  skills beforehand?". Earlier cause: ticket-workflow, taken for every repo, clashed with pr-implement three times. Its
  "never commit or push" stops the draft PR, its "the ticket wins over the architecture" drops the question, and its
  Jira moves meet the guard. The guard and the switch rule now settle those.
  Then (2026-10-16) a decision record that differs from the ticket is no longer asked. The ticket wins, and the session
  flags it in plan.md and the PR and goes on, as ticket-workflow says ("PR Watch's sessions settle by rule what a rule
  answers").
- **PR Watch's sessions settle by rule what a rule answers, and ask only what blocks.** pr-implement and pr-fix hold one
  list of rules, word for word, in "What a rule settles, and the one thing you ask". It covers the repo, the base, an
  unclear criterion, a decision record against the ticket and Phase 2 items. It also covers scope, work blocked on
  another ticket, comments outside the ticket and style asks. It also covers optional comments on an approved PR,
  behaviour disputes and a third round with the review. The ticket wins over a decision record or a contract, in
  ticket-workflow's words: "The ticket wins when it contradicts an ADR or the OpenAPI — flag the conflict, do not
  stall." A question (`ask`, or "your call" in a fix) is only for what blocks and no rule answers. A wrong guess there
  would change an API, data or money. The repo is the one exception. Start's pick stands, but a ticket that points
  elsewhere, or a pick with no clue, is still asked. A session that moved itself would show "you named <repo>"
  (bin/tickets/repomove.py). Each choice goes, with its reason, into plan.md, the reply or the PR's description. The
  rules are words in the skills. The 3-round count that makes a finding "your call" (bin/settle/) is unchanged. Before
  the third round, the session's answer names the rule; the review weighs it as evidence. `tests/test_settlebyrule.py`
  holds both skills to the list and to ticket-workflow's words. An optional comment on an approved PR ("nit",
  "optional", "could", "consider"; 2026-10-16) is done when it is small and inside the ticket. It is folded into the one
  commit and pushed, so the approval goes, Ask again asks the reviewer again and Merge waits for it. Otherwise the
  session answers why not (outside the ticket, or too big, with the follow-up named), and the approval stands. Never
  skipped without a reply. An open comment already holds Merge (`tests/test_mergestep.py` Facts). The maintainer,
  2026-10-16: "sometimes devs approve and leave comments at the same time, first address the comments then the approve,
  some optional fixes might be worth implementing and asking for a re-approve".
  Then (2026-11-06) the maintainer said: "I prefer addressing comments, and if even a nit is a valid suggestion, to be
  implemented rather than ignored". The rule above already says it. It now sits in the shared rules file
  (`skills/pr-implement/references/rules.md`, and `skills-prw/` beside it) that a fix session reads through pr-fix's
  "The shared rules" line. The Rust test `the_shared_rules_file_holds_the_optional_comment_rule`
  (`crates/prw/tests/testsuite/skills.rs`) holds that file to the rule's words in both trees; the Python test
  `tests/test_settlebyrule.py` is not kept up.
  Why: the maintainer, 2026-10-13, a thought experiment of a ticket going from assigned to merged with nobody touching
  it: "consistency and congruency is key, take from ticket workflow the inspiration and make it automated", then "if
  session has to ask me something, it should be rare, because most of the cases it asks can be robust good practice
  rules".
- **A card names items in words, never an id alone.** What a session fixes and what a push fixed are counted by kind in
  the card's order and name who: "is fixing 6 comments from Lena ›", "pushed 4a1b2c3 · fixed “Rename the amount field”
  and 1 handed change ›". The first kind with one item says its first words. The › lists each item's first line, the
  whole on hover and in its own fold. One helper turns ids into these words (`dashboard/ui/itemwords/`); the owner's
  button says "Send these 2 there". An id shows only as a small muted suffix of a row the card no longer has. What the
  session is sent, Copy as prompt and actions.log keep ids: the session replies by them. The page's always-loaded size
  was raised for the helper (`tests/architecture.json`). Why: the maintainer, 2026-10-22, on a line that read "is fixing
  c15190, c15191, …": "those hashes don't tell me anything".
  Then (2026-10-27) what a push fixed lives in the Push step, not a loose line. "pushed 468f9df · fixed 3 ⌄" opens a
  small panel hanging from the step ("Last push <sha> · fixed N"). It has one row per fixed thing, a handed conflict and
  another PR's comments included. On the phone the Push word is the button ("pushed ⌄"). Why: the maintainer, "what is
  this pushed 468... line, where does it belong"; picked look B of `dev/mockups/pushed-in-push-step/`.
- **Cards are calm: each thing shows once, no label column, one click opens one thing.** No repeat across a sentence, a
  checklist and folds. Part names are small headings over full-width content. A status line never suggests one item is
  all that's left. Green points go into one grey line; optional failures are grey. No link that repeats one already
  there. PR Watch never hands the user a puzzle it can solve itself (Jira status paths). Every new card or screen
  element is checked against this before its mockup.
  Why: on 2026-10-22 a colleague who saw PR Watch for the first time said the cards feel "crowded". The maintainer:
  "that's a lot of unused space", "this column eats up a lot of horizontal space", "it becomes confusing", "why does it
  put it on me to figure out how statuses work". Also, from the #90 card (2026-10-08, "invisible spoilers, a lot of
  information, no structure"), nothing grey is clickable. The control that fixes PR Watch's wrong guess (the wrong
  session picked) is always shown, never hidden. A card mockup shows several cards, opened and closed, not one card
  alone. On the opened card (2026-10-09): "it is unclear where what starts, a bit of a jumble".
  Then (2026-10-22): a My PRs card has no sentence any more. It has the title, the step bar, then one "Not ready · N
  left before merge" fold of what is not green, each with who acts (specs/card-redesign.md). A My tickets card: the
  row's owner line first, one click one card, part names as headings, one rounded surface (specs/ticket-redesign.md).
- **The app's look has one page of rules, read before any mockup or build; a button's look follows its weight
  (2026-11-12).** The page is `dev/specs/design-system.md`. It is an index of the look entries here, one line a rule,
  and the mockup agent, ux-check and the runner's prompts read it first. A test holds each rule that code can check. It
  adds four rules. One: an action sits at the end of the thing it acts on. For a PR that is the opened card's bar, and a
  folded PR row carries none. A press that undoes another takes its slot, so Resume sits where Stop sat. Two: a card
  that waits for you opens by itself, and a fold you press stays folded. Three: a button's look follows its weight, on
  every screen. A view has one main action as a filled box. The lesser ones are plain blue words, danger is red, and a
  dialog's foot uses boxes with the main one at the right. Four: for a case with no rule, GitHub Primer decides for PR
  rows and cards. Jira decides for a ticket's status colours. The Mac's guidelines decide for the window, the keys and a
  dialog. The page rules the app. The devboard keeps its own sizes and colours and follows only the behaviour rules. A
  parts catalogue comes second, on the `/gallery` page, with every part in each of its states.
  Why: the place of Resume on a stopped PR was argued three ways in one hour. It happened because about 25 look entries
  sat apart and none said where an action goes or when it is a word or a box. The maintainer, 2026-11-12 13:15: "Jakob's
  law, we need to agree on a design system". One complete system written before any more UI was weighed and dropped for
  two steps; the maintainer, 14:14: "ok". The split by screen, words on PR cards and boxes on My tickets, was dropped
  for the rule by weight; the maintainer, 14:31: "your pick". Primer's code was not taken, because it needs React and a
  build. Built by the items `look-guards-rust`, `design-system-page` and the catalogue's item.
- **Sizes, colours and spacing come only from shared tokens.** In the dashboard and the dev board, the tokens are CSS
  variables per theme and one type scale. The scale is `--size-title` 14, `--size-body` 13, `--size-small` 12.5, and the
  named sizes tiny, heading, sheet, page, big, hero and dot. A component never sets its own font size or grey. Mockups
  and queued items name the tokens they use or add. `crates/prw/tests/testsuite/pages.rs`, block `page_rules`, refuses a
  raw font size or a raw text colour anywhere on the page (not `dashboard/vendor/`).
  Why: the maintainer, 2026-10-22, after the ticket card's font sizes differed from the rest of the app and its grey
  text was low contrast: "I like shared tokens and variables in design, easy to manage consistent changes". Spacing too
  (2026-10-27, "Freeze now, clean later"): the same test counts the raw px in padding, margin and gap per style sheet
  (`raw_spacing`). More fails and names the lines, and fewer lowers the kept number. The full clean waits for the
  ux-sweep.
  Then (2026-10-30): the ux-sweep is dropped, so the full clean no longer waits for it. Looks are fixed live on the real
  page after the switch ("The Rust move is ripped off like a bandaid"). Why: the maintainer, 2026-10-30, quiz: "Drop it
  (Recommended)".
  Then (2026-10-25) corners, tints and row states too. They get tokens by role (--radius-l/m/s, --tint-hover,
  --tint-picked, --tint-lit). Every list uses one shared row-state style for hover, picked, lit and open. There is one
  small-button size. The same test refuses a raw border-radius or tint outside tokens.css and a row :hover / .lit /
  picked rule outside the shared style. Today's 226 raw values sit on an allow-list that only shrinks. Why: the
  maintainer, after a night of hover, corner and button mismatches between lists: "how can we achieve consistency
  robustly with a shared source of truth?", picked "Queue it".
  Then (2026-10-25) every button is one shared component, ui/button/, whose variants (plain, primary, danger, link) and
  sizes (small, normal) are set there from tokens. A part only picks a variant and a size, and a new look is a new
  variant there. The same test refuses button styling anywhere else. Primary is its fill only, with no outline and no
  glow. The fill stops 1 px inside, so it reads the same size as an outlined button. Why: the maintainer, after Move's
  outline went through five drawings: "make sure that button is a common shared component with different styles
  configurable".
  Then (2026-10-26) one size per text role, and the ticket card on the PR card's parts. The ticket card showed 18, 15.5,
  14, 13 and 12.5 px where the PR card shows 14, 13 and 12.5 ("wtf is this, I thought we have discussed consistency in
  fonts and sizes"). So the ticket card is drawn with the PR card's title, steps and button row (mstrip, cardbar,
  byline), picked "Use the PR card's parts" (`dev/mockups/card-type-roles/fixed.png`). There are role tokens in
  tokens.css (--type-card-title, --type-meta, --type-state, --type-step, --type-step-fact, --type-section, --type-body)
  that card CSS reads instead of --size-*. `tests/test_architecture.py` refuses --size-* in card CSS (groupcard,
  ticketgroups, ticketcard, minestrip, cardbar, prrow, minerow, minecard) except a small named allow-list, picked "One
  size per text role". Why: any --size-* token passed the old test, so one role used different tokens on different
  cards.
  Then (2026-11-12): where a thing sits and what a button looks like is on the page of rules,
  `dev/specs/design-system.md` ("The app's look has one page of rules"). The tokens stay the source of every value.
- **Every row of a list is shown, never "and N more".** A fold or a scroll holds the length, in mockups, specs, the
  dashboard and the GitHub lock comment. A cut only where a hard limit forces it (GitHub's comment size), and the list
  says so.
  Why: the maintainer, 2026-10-09, on the What it did panel: "I wanna be able to see all the steps if I need to, no
  more and N ... more"; then on the GitHub lock comment: "plus there are those 'and more ...'".
- **A Jira comment about a subtask goes on its story, the subtask's key first.** It starts "API-4819 (the writer role):
  …". For every Jira comment Claude writes or posts for the maintainer, and for PR Watch's sessions. Exception: a
  subtask another team owns, with repo work and gitops work, stays assigned to its infra owner. The comment on what our
  PR covers and what is left in gitops goes on the subtask itself, as its owner reads it.
  Why: the maintainer, 2026-10-15: "comments should be posted in main ticket, not subtasks, nobody reads subtasks except
  devs". The exception (2026-10-16, API-4819): "yes".
- **PR Watch's app icon stays: the pull-request glyph on the blue-to-teal tile.** No new app icons are proposed unless
  the maintainer asks. The clash with the GitHub theme's glyph is solved on the theme button instead (sun or moon by
  mode).
  Why: the maintainer, 2026-10-19, after two rounds of icon mockups (eye, owl, radar, stopwatch, lighthouse): "leave
  pr watch app icon as is".
- **A story is ours by its repo's folder or by its own Team, never by its epic's Team (2026-11-03).**
  `prw jira sync` files a story under its service folder when the service is on the team's list, which is the repo
  folder names that `prw config services` prints. It does the same when the story's own Team is the team in
  `jira_team`. Any other story goes under `_external/<service>/`. The epic's Team never decides, because an epic can
  hold several teams. The story is the work root, which is the ticket itself for a story, bug or task, and the parent
  of a subtask. The sync writes into the story folder that exists, under any service folder, and prefers one that
  has a `WORK.md`. It never writes to Jira or to an epic. The old script and the first Rust port read the epic's
  Team. For a service off the list, a story with no Team of its own now goes to `_external`, even when its epic reads
  our team. Why: on 2026-11-03 the maintainer saw a story of their own team filed as external. They said the parent
  ticket of the subtasks is what counts, because an epic can hold several teams. Item
  `rust-jira-sync-files-by-the-story`.
- **Every dangerous action asks first (2026-11-06).** A button that cannot be taken back asks before it acts. So does a
  switch that makes PR Watch send to GitHub on its own from then on. The question is the dashboard's `ask()`, Settings'
  `sheetdlg` or the devboard's `egui::Modal`. Cancel is focused and the button is red. One plain line says what goes, and
  whether it can be undone. Seven were added. End it on the Sessions sheet. Stop on a My tickets row, with the words of the
  My PRs card's Stop. Auto-merge and Auto-rebase when turned on; turned off they ask nothing. × on Your instructions, where
  a text one says its file is deleted. Uninstall PR Watch, one press and the dialog. Delete a preset, in Settings' own
  dialog in place of the system's confirm. The devboard's Stop now, which names the sessions it ends. These stay without a
  question. Approve, Approve again, Post and Create it each show the exact text right above the button, and the head is
  pinned. End session on a done review, Review now and Go first lose nothing, as decided before. Clear, Acknowledge and the
  devboard's Park, Pause and Clear done lose only a mark or a finished record. Throw away becomes Set aside, with its own
  dialog, in its own item. A test holds the rule. Every `danger` button in `dashboard/ui` is bound to an ask. The reason
  is the maintainer's words on 2026-11-06 at 10:13, "all dangerous actions should have a confirmation dialog". The seven
  were picked in the dev chat at 10:27, from the table in `dev/topics/confirm-dangerous.md`.
  Then (2026-11-12 12:25) a chat asks in a bubble, a fourth form of the question. It asks before a merge, a forced
  push that names no lease and a change on another card. The bubble has the acting button and Cancel, 32 px apart. The
  acting button is green, as the mockup draws it, and not red. Then (12:46) a move you tell a chat to make is not
  asked again, but for those three. Your typed order is the yes. The page's buttons keep their own questions, such as
  Rebase now and Stop. Why: the maintainer, 11:45: "a guard only if it prompts a decision in chat with buttons and
  stuff, never block the user from something, it's bad".

## How we build

- **A fold is several queued items in one item, built one part per session (2026-10-31; parts since 2026-11-14).** Its
  content lists each part's own text file, unchanged; its needs are the parts' needs; items that needed a part need
  the fold. Its size stays L (the queue knows S, M, L). Only a single item's XL is split into parts.
  Why: the maintainer, 2026-10-31: "not parallel, but in the same building session", "content is an array, you can
  add multiple sources to a queue item", "allow xl".
  Then (2026-11-14 12:33, commit 8f46791a5). A fold's build does the next unbuilt part only, one commit per part. Why:
  the maintainer, 2026-11-14 12:05, "fold them and have them shipped in parts".
- **pr-watch is built from its own session** (opened in this folder), never from a session in a service repo.
- **The tour follows the page: an item that adds, removes or changes a part changes its stop in the same commit.**
  It runs in chapters, in this order. They are Main page, My PRs, Panels and menus, Settings, Menu-bar panel
  (`dashboard/ui/tourchapters/`). Inside a chapter the stops follow the page's reading order. Each one is below the one
  before, or on its row to its right. A stop in a panel or a menu the tour opened counts in that one. Each card is a
  tooltip, not a manual. It has a title of up to 4 words and one line of up to 15, written to the writing-std skill
  (screen text). A stop whose part is empty shows an Example, never a bare heading. Chapter 1 walks the header left to
  right, the tabs and the links (on the tabs' row, so after them, not last). Then it walks Your turn, one card and its
  buttons, each band and Merged today, then the side column. On a phone it is the same order. Each band has its stop. A
  band with no PR shows an example band in its place (ui/tourexample/, bandFold.sample). dashboard_bytes raised.
  Reviewing now's example has liveLock, like a lock read from GitHub, so its card draws the stages' bar (141 bytes:
  `dashboard_bytes` raised). Chapter 2 opens the My PRs tab (ui/tourtab/) and walks the tab, Auto-rebase and the flow.
  Then it walks one PR of yours from top to bottom. It takes its row and sentence, a required check that runs, its
  findings with their owners, its steps, Auto-fix and Review now. Then it walks your merged PRs. They all light the
  first opened card, and a part it lacks has no stop. With none opened, an Example row with findings stands after your
  PRs (dashboard_bytes raised). Leaving the chapter gives your tab back. An example goes when the tour moves on, so what
  follows may take its place. Chapter 3 opens each panel and menu (ui/tourpanel/), in the header's order and then the
  link row's. They are the interval menu, What's new, Themes, Logs, Activity, Sessions and Errors, with one stop per
  part. It closes each before the next. Notifications, Power and Check for updates are shown, never pressed. It sends
  only reads, and what it opened is inert under it. An empty list (events, Activity, Sessions, Errors) shows an Example
  row (dashboard_bytes raised). The first setup starts chapter 1; Settings' Take the tour and the app's menu open the
  menu of chapters (rows, no pills). A part only in Settings is named in the stop of what it serves. Chapter 4
  (ui/toursettings/) starts at the gear, then walks each section in the sidebar's order. In each, it walks its heading,
  then every setting in the order on screen. For the rules, that is their heading, each group, Add rule, Effective
  settings, Groups. Then Search, the sidebar's foot and the Save bar, in reading order. On a phone: the list of sections
  first, the frame's stops on the list. The tour opens and closes Settings and saves nothing. Every setting has its
  stop. A new one without fails the tour's test (dashboard_bytes raised, about 8 KB). Chapter 5 (ui/tourmenubar/) is
  walked in the menu-bar panel only, in the desktop app. It walks Power, the picker, Check now and the state. It walks
  each tile picked with its list (an empty one shows an example row), then the switches, the menu's rows and Quit. The
  tile you had picked comes back, closing the panel ends it. The app window's menu of chapters offers it (a browser's
  never). Picked, the app opens its panel at #tour/panel (ui/tourplace/). The panel walks it once by itself at its first
  open with tiles. #tour/main, the first setup's way in, makes it walk it again (dashboard_bytes raised, about 9 KB).
  The panel is as tall as its page. So a stop with no room above or below for the whole card (the switches) makes the
  page as tall as the card needs. It stays so until the next stop or the tour's end (tourMenuBarChapter.room(),
  dashboard_bytes raised, about 1.6 KB). An example keeps its parts' names (data-part). The stops of chapter 2 light
  them by name.
  Why: the maintainer: "don't forget to update the tour while adding/removing features"; parts shipped without a stop.
  Then: "the walkthrough guide needs to do the same" (cover the settings). Then (2026-10-09): "it jumps around", "those
  are explanation tooltips not manuals", and "go, queue them" to the five chapters and the word limits. Then
  (2026-10-09): "doesn't show Your turn example item, should go over the whole main page", and "go, queue them" to "My
  PRs: a row, its steps, its findings, Review now, Auto-rebase and Fix". Then (2026-10-09): "doesn't cover the whole
  app", and "go, queue them" to "the tour opens each one, walks it, then closes it". Then (2026-10-09): "the settings
  tour doesn't cover everything", and "go, queue them" to "every setting gets a stop, in the order shown on screen".
  Then (2026-10-09): "go, queue them" to "Menu-bar panel: its own short walk, shown only in the desktop app".
  Why, the words (2026-10-09), after builds grew the stops to 15-143 words: "what are you writing romances? did you even
  use writing-std? ... those are explanation tooltips not manuals". The build prompt had sent only release notes through
  writing-std; the tour also jumped around and skipped most of Settings.
  Then (2026-10-31, the switch): Settings and the setup are pages of their own (prw serve: `/settings`, `/setup`), not a
  dialog of this page. So the tour cannot light their parts. The Settings chapter is two stops at the gear
  (`ui/toursettings/`). The dashboard only links to the new pages (the gear, `#settings/<section>`, Re-run setup and My
  tickets' Connect Jira, with the token).
- **A test waits for what it checks, never for a time, and holds on a busy Mac.** `box.wait_for` and `page.wait` give up
  only after 60 s. `box.within` is the one way to say "nothing happens in that time". Files a running dashboard or
  watcher reads are written whole. A test that sets the page's state drops a read on its way. A failed suite names each
  failed test and its first error line in queue.log.
  Why: 39 suite runs in two days needed a rerun of about 10 min each. All were for tests that passed alone (the
  maintainer agreed to fix them, 2026-10-03).
- **No test shows a notification on the Mac's screen.** Each test job writes its notifications to a log of its own
  (tests/parallel.py; tests/sandbox.py for a module run alone). `tests/noscreen`, first on the job's PATH, refuses
  osascript and terminal-notifier and fails the job, naming what it would have shown.
  Why: the maintainer (2026-10-04): "why do I see these notifications with no jobs/workers running, no PRs being
  reviewed", "why does clicking on the notification opens an empty script editor". A test's error went to the real
  osascript at the start of every suite run.
- **Words and logic are tested as plain functions; a server, tmux and Chrome only for what needs them.** For what a
  card, a line or a question says, an order or a decision, the test calls the function that makes it. It needs no
  install, server, browser or tmux (milliseconds). A browser test only for what only a browser shows (layout, a click, a
  colour, a theme), and one wiring test per part. Existing tests move down as their part moves out (the move-outs).
  Why: the maintainer: "gotta fix the flakiness and the speed, there should be some philosophies around app development
  and testing that focus on that", then "ok" to the test pyramid and "functional core, imperative shell". On 2026-10-04,
  993 tests took 8 s each on average, a page test 19 s. Nearly every test installed the app and started a server.
- **The suite has a budget, held by counts, not by the clock.** A full run counts its installs, server starts and Chrome
  starts; a ratchet in `tests/architecture.json` lets them only go down. Its time goes into queue.log for each run; the
  goal is 10 min at 4 jobs. tests/run.sh prints the counts ("== budget", `tests/budget.py`) and after a full run holds
  them to `"suite"`. More fails, and fewer says the `--lower` line to commit. A Chrome started again after one stopped
  answering is said, not held. So are the waits that gave up (`box.wait_for`, 60 s each). The job's output names each
  one's line. So are the ten slowest tests (`tests/slowest.py` times each test of every job). The next cut of the run's
  time starts from them.
  Why: the same "ok". A limit on the clock fails on a busy Mac, a flake of its own. The counts are the same on any Mac.
  On the slowest tests and the waits, a test of test_update waited 60 s for nothing in every run. A stopped child of the
  test still counted as running. It was found only by timing its class's tests one by one by hand.
- **A test run compiles Python once: every process of the run reads one bytecode cache.** tests/run.sh compiles the
  standard library and bin/, dashboard/ and tests/ into a folder of the run (`tests/bytecode.py`, PYTHONPYCACHEPREFIX).
  The sandboxes and the fake launchd pass it on, and nothing writes into it afterwards. The fake gh's and the fake
  tmux's code are modules (tests/fake-gh/fakegh.py, faketmux.py) that their commands start with -S. They import only
  what a call uses. A part holds 6 tests, 12 for a class with its own setUpClass (it runs once per part). A part's
  Chrome is killed at its end. "== budget" says the tests' minutes, never held.
  Why: the maintainer: "man tests take long...", then "yeah but 44 min for the full suite? even our services run under
  15 min". Apple's python3 keeps its cache in HOME and each sandbox has a fresh one. So every process (each fake gh
  call, each watcher cycle) compiled again all it imported. A fake gh call took 145 ms (54 with the cache), a background
  review test 7.5 s (3.0).
- **A test part sets up from copies: install.sh runs once per starting state for the whole run, and a part starts one
  Chrome with a private window per test.** With `box.install()` (tests/installs.py), the first sandbox that starts a
  given way installs. Every later one gets a copy with every path moved to its own folder. A copy that names another
  folder, or a link out of its folder and the repo, fails the install. A sandbox with something running in it, a failed
  install and one that leaves a job running install for real; test_install installs from scratch. The git repos a test
  starts from are made the same way (tests/repocopies.py, test_update's Copies). They are made once per run, packed, and
  copied with their paths moved. A copy that names the sandbox that made them fails. Each page is a browser context (its
  own cookies, storage and cache, as a new Chrome) and closes with its sandbox. A test still never relies on what an
  earlier test changed, and keeps its assertions.
  Why: the maintainer: "why are the fixes and tests so slow", then "ok" to this, after "how it won't compromise the
  quality of the product". Each part ran install.sh (about 6 s) and each page test started a Chrome of its own (about
  140). Also, "Chrome did not answer in time" at load 50 to 70 failed the last five full runs on 2026-10-04. The repos
  (2026-10-06, "44 min for the full suite? even our services run under 15 min"): test_update made them for each of its
  70 tests, about 2.5 s; a copy takes about 0.3.
- **A test class whose tests only read shares one sandbox and one dashboard; a test that writes gets its own.** A
  `ReadOnly` class (tests/readonly.py) makes its sandbox and starts its dashboard once in setUpClass. tests/parallel.py
  runs it as one part, so once per class, started before the other parts so it never ends the run last. Each test still
  opens its own page (a browser context). After each test, its pages closed, the sandbox's files must be as they were.
  So must the changes the fakes were asked for (the fake GitHub's mutations.log, launchctl, tmux and brew calls that
  change something). A test that writes fails, naming what it changed, and moves to a class with a sandbox per test.
  What a read writes by itself is no change. That is a lock file, gh's kept answers (gh-etags), a fake's working folder,
  and a fake's record of a call that only reads. Cleanup stays per test. A test that writes gets a fresh sandbox,
  deleted after it.
  Why: the maintainer (2026-10-13): "can't we reuse stuff, move cleanup to the end of the test job instead of cleaning
  up after each test?", then "yes" to one server per test class for tests that only read. Cleanup stays per test, as
  deleting a folder takes milliseconds and leftovers make tests flaky. A shared class's part of 12 tests started its
  dashboard again for every part (test_components, 8 starts for 87 tests). Its tests could leave a change for the next
  one unnoticed (test_server.Dashboard, an error acknowledged, the setup's brew install).
- **A flaky test is a bug: queued the same day, then fixed or deleted.** A test that fails in the full run and passes 3
  of 3 alone does not block the release. The runner ships and names it in flaky.log. It becomes an S · bug queue item at
  once. A test flaky a second time is rewritten or deleted, never retried around.
  Why: the same "ok" (Martin Fowler, "Eradicating Non-Determinism in Tests"). The last five full runs on 2026-10-04
  failed, mostly on tests that passed alone, and the same tests kept failing. From 2026-10-05 until "Tests never write a
  file a running app reads in place" and "The test suite sets up once per class" are both on main, a new flaky test is
  only named in flaky.log and not queued. The runner's queue-add.py parks it. After that, it is queued as before. Fixed
  by family, not one test at a time. A clock file, the fake gh's flaky.json and its fixtures are written only through
  tests/sandbox.py (`set_clock()`, `box.flaky()`, `box.change_fixture()`). They are written whole, under the fake gh's
  lock where it reads them. A guard (tests/inplace.py, in test_architecture) names any other write of them, file and
  line.
  Why: the maintainer (2026-10-05): "are the flaky tests actually fixed or do they always spawn new bugs that starve the
  queue? ... if it is a perpetual loop of spawning bugs, what's the point", then "yes do all three". Three of that day's
  fixes had one cause, a file rewritten in place while the app's loop read it.
- **Shipping never waits for the full suite: builds run their changed files' tests; a tests job runs the rest after each
  release; failures come back as bug items.** Builders write the tests and run those of their changed files (see Tests).
  The tests job takes the newest release tag, one run at a time. It reruns failed tests alone, names flakes in flaky.log
  and queues each real failure as an S · bug item ("<test> fails on vX.Y.Z").
  Was: Shipping never waits for tests. Each item is released once its scripts parse. A tests job runs the full suite on
  each release beside the builds, and what fails comes back as a bug item.
  Why: the maintainer (2026-10-05/06): "how come we were developing the app so fast at the beginning, 80% done, and now
  it's so fricking slow, do we overtest?", "can we build first and test later? I wanna see progress", "can you write the
  tests for the features, don't run them, deliver the features, improve the test performance to be much faster, and then
  run all the tests?", then "tests can be a separate parallel job on the release tag or something, and you can add
  bugfixes to the queue later". The full run grew from 13 min (500 tests) to 44 min (1,160) and set the runner's pace.
  The cost, accepted: a release can carry a bug until the tests job's run on it, and its fix item.
  Then (2026-10-25) before a build's commit is pushed and released, it runs its changed files' tests (`tests/run.sh
  --changed`, leaving out parked page tests). The full suite stays on the tests job after each release. Why: measured
  across 130 Tests queue items and 86 builder commits, `tests/run.sh --changed` catches 72 % of all queued test failures
  (94 % of the last 50). The median cost is 0 s across all commits and 12 s on code-changing commits (2.9 min average).
  The maintainer picked "Run all changed files' tests (`tests/run.sh --changed`) before push".
  Then (2026-10-26) no feature build ships without tests. A feature (lane app, the feature runner) ships fully covered
  by its own tests. The maintainer: "need a new rule, that will probably also save us some token rate usage, no feature
  build goes untested (fully)", then "it may be slow to deliver, but this will make the building queue go slow, and
  probably save us some usage rate", then, correcting a first reading (a full-suite run before every feature ship,
  dropped): "I meant fully covered with tests the feature". The build writes a test for every behaviour and every
  visible part its item names. Each "What you'll see" and "Expected" line has a test that fails without the change. It
  runs them, and ships only when they pass. The ship check refuses a feature commit whose changed Python lines in bin/
  and dashboard/ no test runs. On 2026-11-07, in the dev chat, with the Python app gone, a test file is a Rust test
  (under crates/*/tests/ or dev/board-window/tests/). The Python line measurement is dropped. A changed dashboard/ui/
  component must still be named by a changed test. No full-suite gate. Bug and tools builds stay as they are. Why: a
  feature without tests breaks later and costs a separate fix session; slower builds are accepted.
  Then (2026-10-13): the tests job on GitHub was dropped ("forget then"). Actions is off on the company host (0 runs;
  release-dmg.yml never ran, releases are built and uploaded from this Mac). That host has no GitHub-run machines. A
  github.com copy gives about two Linux runs a day and moves code off the company host. And 24 of 133 test files need a
  Mac. Do not propose it again unless the host or a company runner changes. Also, "should we use TDD" got "yes, queue
  both". Builders write each test first and run it alone, red then green. pr-implement goes test-first per criterion.
  And (2026-10-08), asked whether builders should test again now that the suite takes 13 min (it took 44): "keep testing
  later".
  Then (2026-10-27): see Tests.
  Then (2026-11-10): the tests job runs once an hour on the newest release, not after every release, and the night run
  stays. A break may then sit in a release up to an hour. Why: it ran 35 times on 2026-11-09 for 375 minutes. The
  maintainer picked "Hourly" at 00:33 (topic too-many-tests).
  Then (2026-11-13 03:13, test-before-release): a release waits for the full suite. The runner runs it on the commit
  before it tags and publishes. A red run releases nothing, and its failures come back as bug items as before. The
  hourly run and the night's run after a release go. Was: ship first, then the tests job on the newest release once an
  hour, and the full suite at night. Why: the full suite now takes 14 min (v1.374.29, 02:11-02:25). It is not the 44 min
  of the Python and headless Chrome days this rule was made for. A changed-files run takes 6-10 min. The maintainer,
  03:08: "a test job should just run before the release and release should wait for it, this is a rudiment from before
  python to rust migration", then 03:13 picked "Full suite every release".
  Then (2026-11-13 03:20): the release is a chain on the release mark (bug-freeze-line, 2026-11-09). When a release is
  due, the bugs above the mark finish; bugs queued after it wait for the next release. Then the full suite runs on
  main's head. Its failures go to the tests lane and are fixed. The suite runs again, and green releases. One run covers
  every lane's commits since the last release. A test still red after its fix item failed twice is parked. The runner
  writes a waiting topic for it in `dev/topics/` (the test, both failed fixes, their logs). The dev chat reminds the
  maintainer of it with the other open topics, so the chain never stops unseen (the maintainer, 03:20). Why: the
  maintainer, 03:16: "features release waits for tests run, tests run waits for bugs to finish", then 03:18: "existing
  bugs finish, tests run, failed tests are fixed, tests green, release is a go".
  Then (2026-11-13): built as that chain (`dev/board-window/src/ship/suite.rs`). A push keeps its bump in
  `state/.release-kind` and releases nothing. The hourly cut is the one release, with one suite for every lane's
  commits. The changed-files pick of the tests job is gone, so every run is the whole workspace. The suite's 14 min is
  over the 10 min goal of "The suite has a budget", and the goal stays. Each release now waits about 14 min, and the
  ship lock is held through it.
  Then (2026-11-15 15:03). No hourly cut. A cut is due when a feature waits on main unreleased. With no feature, it is
  due when the oldest unreleased fix of a shipped file is 24 h old. The newest tag must still be 1 h old. The watchdog starts
  the chain only when nothing it waits for is left, so no "release waits" line each hour. Why: on 2026-11-14 the
  hourly line started 17 cuts and 4 released. Topic cron-settings, the maintainer, "your picks".
- **Bugs have their own queue and their own runner, and run before features.** WORK.md's "Bugs (in order)" holds every
  item tagged bug. These are the maintainer's bug reports and the errors triage's defects. The tests job's failures no
  longer are, because they have their own queue, below. A second runner works it beside the feature runner, in its own
  folders, and the two take turns to push and release. An empty Bugs list waits for the next bug.
  Was: Bugs have their own list and their own runner.
  Why: the maintainer (2026-10-06): "I want a separate queue for the bugs, given that we have a separate runner for
  them". The maintainer then picked a second runner over one runner taking bugs first. Features never wait for bug
  fixes. Builders run no tests, so two builds at once are light on the Mac. Usage burns faster, and the gate still holds
  both.
  Then (2026-10-26) bugs come before features. While the Bugs queue (origin/queue `bugs/`) has an item, the feature
  runner starts no item and no build session, and ships and releases nothing. It waits and says why once ("waits: 8
  bugs queued"), and goes on by itself when Bugs is empty. The bug, tests and tools runners go on as before; bug fixes
  still release. This reverses "features never wait for bug fixes". Why: the maintainer (2026-10-26): "bugs are more
  important than new features btw", then "no release and new feature until bug queue is empty"; asked whether the one
  feature in its last tests (the tinted Stages button, 4e87457) may still ship: "Let Stages ship, rule from now".
  Then (2026-11-09 19:41) the feature runner waits only for the bugs above the release mark, not for bugs queued
  after it. Why: the maintainer said yes at 19:41, since new bugs kept the feature lane shut (topic bug-freeze-line).
- **The tests job's failures have their own queue and runner.** Each test that fails in a release and again in its
  rerun, and each flaky test, is queued in `dev/tests-work.md` (`queue-add.py --lane tests`, `inbox/tests/`). It does
  not go in the Bugs. A fourth runner, the tests runner (tmux pr-watch-testfix, LANE=testfix), works it with the bug
  runner's loop, in its own folders. The items stay "S · bug". Four builds run at once (feature, bug,
  tests, tools) and one full suite. The tests runner runs the failing test's file at most, never the full
  suite. It starts an item only while the load average is under its limit (setting `testfix.load`, default
  20). The items already in the Bugs move once (`runner/tests-move.py`).
  Why: the maintainer (2026-10-21): "I basically want to take the tests from the bug runner queue and put them in a
  separate runner to run in parallel, and not pile up" (47 failing-test items sat among the bugs), yes to the mockup of
  the Tests lane (dev/mockups/tests-lane/).
- **(Retired 2026-10-29) The move-outs of the code the ticket state machine rewrites wait until its step 6, then are
  planned again whole.** Replaced by "PR Watch moves to Rust one piece at a time, in a lane of its own".
  The dev session, tickets' rest, and Auto-push, waits and the terminal (which import the dev session's code) are not in
  the queue. Steps 4 to 6 of the ticket state machine (dev/specs/state-machine.md) rewrite that code. Moving it first is
  work thrown away. After step 6 ships they are planned again from the new code, as one complete pass with
  ARCHITECTURE.md's map. Their old texts (kept in dev/parked/move-outs/after-state-machine/) are never used as they are.
  A groom never puts them back.
  Why: the maintainer, 2026-10-20, "yes" to dropping them, then "note it somewhere, don't wanna half-ass
  the plugin/move-out work"; a groom had re-added them at 16:49 the same day for their imports.
  Then (2026-10-27): the parked texts now live in dev/queue/parked/app/, not
  dev/parked/move-outs/after-state-machine/.
  Then (2026-10-29): dropped. The Rust plan rewrites that code, and the plugin layout lives in the Rust workspace (one
  crate per part, the layers checked by Cargo). The five move-out waves, session-launcher and session-view are deleted
  from the queue. The setup checklist of session-launcher and the look A of session-view are folded into the Rust
  session pieces (the maintainer: "go, delete and fold").
  Then (2026-10-29, later): the last two went too. One was Move-out bin/sessionlive.py (its live line comes back in the
  Rust session pieces 17 to 27). The other was reporttell, threadsender and skilltalk into their plugins (they become
  `prw send` and the reply pieces 45 to 47). The maintainer: "yes, all three".
- **Move-outs come last in the queue, and their builders run the tests of the code they move.** A move-out changes no
  visible thing. So its builder runs every test module that covers the moved code after the move, big ones too. It runs
  each test that fails alone on its base commit. One that fails there too was broken before (runner/prompt.md
  step 3). runner/groom.py ranks a move-out after every other item. First came the map. It named each loose file in bin/
  and dashboard/ core or its plugin (ARCHITECTURE.md). That map also says which parked move-outs (dev/parked/move-outs/)
  go back in. New features ship as plugins.
  Why: the maintainer (2026-10-13): "how about we finish with the plugin architecture, the moveouts, and then features
  will continue to be shipped as plugins", "we have A LOT of .py in bin without packages", then "yes" to the map, the
  move-outs first and their tests. Then (2026-10-15) no run before the move. Part 4 of the reviews' move-out spent
  18 of its 87 minutes on it. The maintainer said "yes" to running only the failures again on the base. Then
  (2026-10-15) last again: "move the moveouts to the bottom they eat too much usage, I want actual useful
  features and stuff".
  Before (2026-10-06): move-outs last ("to get the polished product to colleagues
  fast") and parked while builders ran no tests.
- **Nothing posted on GitHub names the app.** A comment, review or status that PR Watch posts reads as yours. It has no
  "pr-watch" or "PR Watch" line and no footer (the conflict comment's "_pr-watch, for head … on main …._" went). Hidden
  markers (`<!-- pr-watch:… -->`) stay. They find the app's own comments again and never show.
  Why: the maintainer (2026-10-09), on that footer: "don't mention pr-watch", "get rid of this line".
- **(Retired 2026-10-29) The tests job's bugs come after every other bug.** Replaced by "Bugs have their own queue and
  their own runner, and run before features". An item "<test> fails on vX.Y.Z." sorts after the bugs people
  see, whatever its size (runner/groom.py rank()), so a bug report never waits behind a batch of failed tests.
  Why: the maintainer (2026-10-09), with 18 bugs ahead of a fresh report: "move test bugs to the bottom plz".
- **Full test runs happen in a frozen copy (`../pr-watch-work/test`); building goes on in `../pr-watch-work/dev`.**
  Why: the full run takes minutes; the build should not wait for it, and edits must not change the files under test.
- **One feature per commit, pushed as soon as its tests pass; releases are tags.** Installs update per release.
  Why: a batch holds every finished feature back until the slowest passes; one 20-item round took over 3 hours.
  Then (2026-10-23): each Queue or Bugs item is released right after its push; see "PR Watch is a pet project".
- **Every release carries the app's DMG: `bin/release.sh` builds it on the maintainer's Mac and attaches it (with
  its `.sha256`) before it publishes the release; the GitHub Actions workflow builds it again on a macOS runner and
  replaces it, signed when the Developer ID secrets are set. An app install sees a release only once both files are
  there.**
  Why: the repo's Enterprise host may have no GitHub-hosted macOS runners, and a release without a DMG leaves every
  app install without its update.
- **Changes wait under "## Unreleased" in CHANGELOG.md, one "### <title>" each; `bin/release.sh vX.Y.Z` cuts
  the release from them.** The release section is the GitHub release notes and what the update dialog shows.
  Sections from before releases stay as they are.
  Why: installs update per release, so people read what changed per release, not per commit.
- **Releases follow the lanes: a bug fix bumps the patch number, a feature the minor; test fixes and dev tools get no
  release of their own.** The bugs queue is the patch version, the features queue the minor. Test fixes and dev tools
  (`dev/`, `tests/`) get no CHANGELOG line, never cut a release by themselves, and go out with the next real release.
  The tests queue just fixes tests until then, and nothing of it shows in the update card. The hourly cut skips when no
  file the app ships has changed since the last tag (`bin/updates/releasefiles.py` has the app's paths).
  Why: the maintainer, on What's new for v1.259.14 showing only "Queues migrated to item files on queue branch · Nothing
  changes for you, only development tooling": "I'm not sure everything should go into release messages ... this
  should've waited for the next actual app changes, bugs queue are for the patch version, feature queue is for the
  minor version, tests queue just fixes tests as many as possible until the next release, but shouldn't be visible for
  the user popup card"; then chose "Lane rule + cut check" (2026-10-26).
  Then (2026-11-09 19:41) a release waits for the bugs queued at the last release, not for newer ones. At each
  release PR Watch notes the bugs queued then. The next release waits until those are done, and then the note moves
  to everything queued at that moment. A release mark sits on the first Bugs row that is not in the release. That row
  and all under it wait, as the pause mark marks the row where the pause starts. When the usage gate holds the
  builds, a release goes out anyway 3 hours after the last one. Why: the maintainer, 19:15, wanted releases to wait
  for the bugs already queued, but not for new bugs. At 19:41 the maintainer said yes to all three questions. The mark
  moves by itself, a release goes out after 3 hours, and features wait as below. Both marks mark a row, not a line.
  Then (2026-11-13 03:42) a release waits for the refactor items queued at the last release too, with their own
  mark. Why: the maintainer, 03:42, wanted the release to wait for the refactor queue the same as for bugs.
  Then (2026-11-09 19:45) when the usage gate holds the builds for more than 3 hours, the release goes out at once.
  Why: the maintainer, 19:45, "if waits for limit is more than 3 hours, doesn't make sense to wait".
  The 3 hours after the last release stays too, for short holds one after another. Why: the maintainer, 20:01, "ok".
  Then (2026-11-15 15:03). A feature on main starts the release, and bugs, docs and refactor changes ride with it. With
  no feature, one patch release goes out once the oldest unreleased fix is 24 h old, with one suite run for the batch.
  `prw-dev run release` by hand still starts it at once. Why: the maintainer, 01:09, "we release on features no? +
  bugs, docs, and refactoring that wait for tests for the feature release", and 01:15, to batch bugs and refactorings
  into "one test sweep" and "one release". Batching by time since the first fix is bors-ng's and GitHub's merge queue
  pattern with nobody pressing. Topic cron-settings, "your picks" at 15:03.
  Then (2026-11-16 13:17). A feature is on main when its last part is. A part before the last starts no release. It
  waits like a fix and goes out with the next release, which may be another change's. Parts still reach main one by
  one, each with its own check. Why: the maintainer, 12:59, asked to build all parts, test them and release them
  together. One branch per item would hold every part on one late clash, so the last part starts the release. "ok" at
  13:16 to both picks. Topic fold-one-release. Built by part 2 of tools item "Cron settings".
- **One folder per doc: `docs/<doc>/README.md`, with its pictures beside it; `docs/README.md` lists them.** The
  picture scripts live in `docs/development/`. Settings has a folder per section (`docs/configuration/<section>/`). The
  dashboard has one per part (`docs/using/<part>/`, with what it is for first, then each control). An item that adds or
  changes a part or a control updates its page and picture in the same commit, as with the tour.
  Why: the maintainer: "organize docs better a dir with a readme and required images if any, so that it's displayed
  already when opened"; GitHub shows a folder's README.md as soon as it opens.
  Then: "everything needs to be documented and explained with screenshots, well structured docs ... walkthrough is
  one thing, good documentation is another".
- **The README fits on one screen, under 400 words; a task goes on How do I… (`docs/using/how-do-i/`).** The README
  has the title and one line, and the main page in Spring Night as its picture. It says what PR Watch is in two
  sentences, and what it does in five short groups (Watch, Review, My PRs, My tickets, Everywhere). It has Install in 3
  steps, the first run, a part for developers, the docs list and the coffee line. The themes picture lives on
  docs/using/themes. A task is one or two lines on How do I…, under its heading, with a link to the page
  that tells the rest. Its details go on that page, never in the README.
  Why: the maintainer, 2026-10-12, on the README's table: "readme doesn't look friendly at all so much text". Then,
  2026-10-19: "more informative about what this app actually is but in an eloquent compact form", the themes grid
  "should live somewhere in docs, not on the main screen", "a nice theme there like spring night just showcasing the
  main page of the app, like a first glance".
- **README pictures are retaken at every release, by `bin/release.sh`** (`docs/development/make-theme-preview.sh`
  and `docs/development/make-screenshots.sh`, from the test fixtures, with the version being released in the header).
  The ones that changed go into the release commit, each in the folder of the doc that shows it. Not per
  commit. The nine with the header are the whole dashboard, a repo's tab, the header and its check menu, the tour and
  the phone. The other three are the update dialog, What's new and the themes. These nine change every release (about 2
  MB). The Settings sections, Errors and Activity hide the page behind their sheet, and the other parts are taken alone.
  So they change only with their part.
  Why: the maintainer: "every release should have updates, no need to do it every commit". The pictures taken by hand
  fell behind the UI (old controls row, "Settings" as a word, a commit hash in the header).
- **Every failure goes through one error model: `prwatch.report()`.** One record per distinct error in
  `<state_dir>/errors.log` (count, first and last seen, severity, fix hint, link), shown in the dashboard's Errors
  panel. The chip, the banners and actions.log keep working beside it. A new failure path reports there too.
  Why: failures were handled in several places, and some left no trace the user could find.
- **Error records can be listed and acknowledged from pr-watch-ctl.sh.** `errors [--all] [--json]` lists the open
  ones (`--all`: every one), newest first; `errors-ack <id>… | --all` acknowledges them as the Errors panel's
  Acknowledge does and prints how many. Both go through the errors feature's read_errors / acknowledge (their
  lock), in `bin/errors/ctl.py` (its command line `bin/errorsctl.py`). `--json` keeps a stable shape. A field is
  added, never renamed or removed. They are PR Watch's own commands, for a terminal and scripts; nothing in PR Watch
  names who calls them. `prwatch.py errors` stays until the maintainer says otherwise.
  Why: the maintainer (2026-10-06): "so pr-watch-ctl.sh then? for the error ack", then "yes"; and "it's important
  that PR Watch doesn't depend on" other tools.
- **A session reports a PR Watch problem with one command, and asks nobody.** `pr-watch-ctl.sh report "<what went
  wrong>" [--pr <repo> <number>] [--detail <text>]` (`bin/errors/ctl.py`) writes one warning record through
  the host's report(), source "reported by <caller>". The caller is a session pr-watch started (its tmux session), a
  Claude Code session (its name in Claude Code's list), else "a terminal". The record is never a notification by itself.
  The same text again counts up. --pr names and links the PR. It prints the record's id. A general command: nothing in
  PR Watch names who calls it. The review sessions may run only that one of pr-watch-ctl.sh's commands
  (their allowed lists, `jobfiles.report_tools`), as both review prompts spell its path. The private review's
  prompt and the pr-review and jira-ticket skills say to report this way, with no question to anyone.
  Why: the maintainer (2026-10-07), after a dev session asked "should I tell the pr-watch session…?" and a review
  asked "Send it to <the session> and mark f1?" in windows nobody reads: "how do I avoid session insecurity?", then "ok"
  to: sessions bring the content, PR Watch owns how it travels.
- **A private review's report goes to its story's session only.** A report a private review files (its window's record
  says private; a reopened one too) goes in one line. The line comes from a fixed template (`devtell.reported()`) and
  goes to the PR's story's session (`ticketsession.above()`): "<KEY> review of #<n> reported: <its text> (record <id>)".
  In the automatic flow that is the story's implementing session, not the PR's fix session. The messenger
  sends it in a process of its own (`bin/reporttell.py`, on the host's report.filed point), so the review's
  command does not wait. Any other report, and one on a PR whose story has no session, stays a record
  only. Nothing further up gets it. The story's session passes on what is PR Watch's, by the way your
  instructions say.
  Why: the maintainer (2026-10-16): "issues can arise in review, so if implementation is leader, review sessions
  should communicate it the issues", "and it in return communicates issues to you", "what can be automated should be
  automated, AI only where strictly necessary". Then 2026-10-19, through API-4664: "it's a hierarchy", "each level in
  the hierarchy should know about the rules up to the top level they answer to", "you know only down to who you can
  reach ... review is out of your reach on hierarchy". The report no longer also went to pr-watch-dev.
- **Each session knows one level up and one down, from its skill and its first prompt.** The skill holds the rule
  ("Who you work with" in pr-implement, pr-fix and pr-review), the first prompt the names ("You answer to ABC-8 ·
  Implementing, your story's session", the line self-start prints for a private review). A fix session and a review
  name no level above the story's session, and the shipped app never names pr-watch-dev. A text of Your instructions
  may be for the story's session alone (`"reach": "story"`). The private reviews read `instructions-shared.md`, the
  page without such texts. Never a session's memory: it is tied to the worktree folder and goes with it.
  Why: the maintainer, 2026-10-19: "you should've delegated, it's not pr-watch-dev domain of responsibility to decide
  how you do your work here". Where the rules live: "yes, queue it", to the skill holding the rule, the first prompt
  the names, Your instructions the link to pr-watch-dev. The dashboard's size baseline (`dashboard_bytes`) was
  raised for the reach choice in a text's editor; it was already over by 992 bytes before.
- **The public copy keeps the presets out of it, not changed.** The presets in this repo stay as they are.
- **Small words-only items first, then each queue is ordered by turns over size: S S S M M L, round and round; within
  a size, bug > behaviour > feature > docs > polish, then the oldest; the move-outs last in their size; an item queued
  over 72 hours ago goes right after the pinned ones.** Then (2026-11-03): an S item of kind docs (words only, a
  skill's text included) goes right after the pinned and VIP ones (item small-docs-items-first). Was: it waited for
  S's turn, last inside it. Why: the maintainer, 2026-11-03: "small change, no tests, should be quick, those kind of
  items should be prioritized". A size with no item passes its turn to the next; XL takes L's turn. Each item carries
  its size and kind after its title and a "Queued:" line. A new item goes in by the rule, not on top (runner/groom.py).
  The turn of each list (queue, bugs, tools, testfix) is kept in state/queue-turns.json and moves on when
  a runner starts an item. The maintainer's "not important" makes it polish. Bugs follow the same turns.
  Why: the maintainer, 2026-10-21: "I want a weighted round robin on the queues, to avoid item starvation", then "yes,
  build it". History: before, "ORDER (queue) BY size, importance", then "size asc, importance desc"; then
  (2026-10-15) "behavior feature and polish first, ordered by size S first, then everything else", with the move-outs
  at the bottom because "they eat too much usage, I want actual useful features".
  Also (2026-10-22): no pins to the bottom of any queue. The maintainer: "I'd rather you not pin stuff to the bottom
  of the queue (any queue) but just move it there, so that if it stays too long our priority algo saves it from
  starvation". A low item (polish the maintainer wants last) carries "Placed: last". That is the bottom of the list,
  where the 72 h jump still lifts it (shipped 2026-10-23; an old "Pinned: last" reads the same). Move-outs
  go after every visible item (2026-10-06, "yes reorder the queue, move-outs last", for colleagues to
  get the polished product fast).
- **The queues are folders of item files on the queue branch.** Each lane (`app`, `bugs`, `tests`, `tools`) holds one
  `<name>.item` file per queued item in `dev/queue/<lane>/`. They are on the orphan branch `queue` (`dev/queue/` is its
  worktree, ignored by `main`). The folder `dev/queue/done/<lane>/` holds shipped items with `Shipped: <sha>`, and
  `dev/queue/parked/<lane>/` holds parked or cut items with `Parked: <time> · <why>`. Adding, dropping,
  parking or finishing an item commits and pushes on `queue` only (`run-queue.sh queue-add`, `queuedir`).
  So `main` never moves for a queue change and two runners or sessions never clash on `WORK.md`.
  Why: the maintainer (2026-10-21): "queue as a folder, ok"; then (2026-10-26): "why are you using work.md queue
  instead of folder queues?", "yes" to finishing the migration of all four lanes to `dev/queue/<lane>/`.
- **A foundation item may go ahead of its size**, when the items after it would otherwise be built the old way and
  moved again.
  Why: the components foundation (2026-10-03), an L ahead of S and M items: "just do your best to keep a neat
  codebase".
- **A cut queue item goes to later if valuable, else it is deleted (git keeps it); nothing is archived.** A dropped or
  merged-away item of any lane (WORK.md's lists, the tools', the tests') moves with its full text to
  `dev/queue/archive/<lane>/`. That is on the `queue` branch. Its last line is "Dropped: <time> · <why>". Every drop
  path archives first: the inbox's remove-*.txt (its second line "Why: <why>"), the groom's drop, `queuedir
  drop` and `queue-remove`. It comes back as a re-add of that file without its last line. A parked item
  stays under Waiting.
  Was: A queue item is never deleted, only archived with its date and why.
  Why: the maintainer, 2026-10-23: "never fully drop items, make sure they're archived or something", after that
  morning's tools groom dropped "A day on the week chart lights up on hover" and its text was in no queue.
  Then (2026-10-24), once every lane has its Parked part on the dev board, a cut item is parked, never archived. It
  goes to its lane's Parked with its why ("cut in the groom of 10-23: board polish") and comes back with Unpark. A
  merged item or an item's replaced version leaves the queue folder outright. The item it went into holds its text,
  and git keeps the old file. The word "archive" goes from the code, the docs and this file. The 128 archived items are
  sorted once by a script (a title still queued or done is a replaced version; else cut, so parked).
  Why: the maintainer: "move all items that we cut to parked queue when it's there, I wanna see what we cut", "should
  we call parked everywhere instead of archived/archive"; picked "Parked for cut, git for rest".
  Then (2026-10-27): "never deleted, only archived" is superseded by "Queued, parked, later, deleted". A cut item goes
  to later if it is valuable, else it is deleted outright (git keeps it). Its 2026-10-24 "parked, never archived" Then
  is superseded the same way.
- **What repeats becomes code.** A step done by hand twice becomes a script in the tools or a pr-watch command (as
  start-pass and end-pass did).
  Why: the maintainer: "if your doing something multiple times, the same thing with configurable variables, then it
  can be code instead of ai, saving the tokens".
- **The dashboard is built from components: Preact with htm, vendored, no build step.** One file,
  `dashboard/vendor/preact-htm.js` (htm's standalone build with Preact and its hooks, about 5 KB gzip). It is inlined by
  `dashboard/pages.py` as the page's own code (the policy stays `script-src 'unsafe-inline'`, with no other script and
  no eval). No Node, no npm. A component is `dashboard/ui/<part>/<part>.js` with its `<part>.css` beside it. `ui/api.js`
  is the only way to the server, `ui/store.js` holds each component's slice, and `ui/tokens.css` every colour, space and
  radius. Preact's `render()` is synchronous, so a test reads the new DOM in the call that changed it. The terminal's
  `xterm.js` and `addon-fit.js` (about 490 KB) load only when a terminal opens. A new library needs a line here saying
  why.
  Why: the maintainer: "it should have a solid foundation of a well written code base, robust, modular, easy to
  read", "I wish we used a framework, it would allow us to use components". The framework debate scored Preact+htm
  790, modules + lit-html 783, Lit 766, Vue 591, React 590 (Vue out on the page's policy, React on Node and a build).
- **The page's fonts are shipped and served without the token; nothing else is.** Ubuntu Sans for titles, Noto Sans
  for the rest (the maintainer, 2026-10-08: "go with Ubuntu Sans", "noto it is"), in `dashboard/fonts/` with their
  licences, Latin and Cyrillic. `GET /fonts/<file>` (`dashboard/fontfiles.py`) answers the four files without the
  token, after the host and phone checks; the page's policy allows `font-src 'self'`. Each file is named at 400,
  500, 600 and 700 (`dashboard/fonts.css`), as in the accepted picture (`mockups/fontpairs/b6-noto`). A weight between
  two takes the heavier one (550 shows as 600). The menu-bar panel keeps the system font.
  Why: the app works offline, so the fonts cannot come from the web. An `@font-face` cannot add the token. The files are
  public and say nothing about the Mac. One face per file with a weight range drew every 550 and 650 lighter
  than the picture the maintainer chose.
  Also (2026-10-08): the maintainer chose mockup A over mockup B (lifted cards, light and shadow: "3d is too
  oldschool"). A CSS tweak of the old page was "barely changed" and disliked for its panels, cards and headings. Look
  mockups are built from scratch, not as overrides of the old CSS, and show the other themes too ("there are also
  other themes"). Flat surfaces, no shadows, no lifted cards, no top lights or bevels; colour only for state.
- **Settings and the dialogs are look A's surface: flat, a section's corners, titles in Ubuntu Sans.** Settings, the
  other sheets (presets, Errors, the terminal) and every dialog have one flat surface with no shadow. It has 14 px
  corners (`--r-surface`) and an inner edge of 18 px (`--pad`). Their titles and a Settings section's heading are in the
  title font and colour. A section's heading is 15.5 px at 650, as on the page. Settings' rows and a dialog's
  foot are split by the faint line (`--hair`). The sidebar, the fields and the buttons keep their places
  and words.
  Why: the spec of "One look across the app" (`specs/applook-rows.md`, point 10): "Settings, dialogs and the other
  panels take the same surfaces, headings, switches and spacing"; the maintainer (2026-10-08): "3d is too oldschool".
- **The other panels and the menus are look A too; every list pages with ‹ 1 2 ›.** The Logs sheet's tabs and link are
  the page's (`ui/tabbar/`), and its days are headings in the title font. Every log row (Recent, Activity, each Logs
  tab) is one look (`ui/logrow/logrow.css`, with a plain 16 px icon, no tinted box and the faint line). Errors' Health
  and a release's version are headings; Logs, Errors, Sessions and What's new split rows by the faint
  line. The menus, the tour's card, the toast and the "?" tip have no shadow, only their edge. Recent,
  Activity and Sessions page with one part (`ui/pager/`); after a press the keyboard stays on that button,
  else on the page shown. The page grows about 2.2 KB (the pager, the row look): `dashboard_bytes` raised.
  Why: the spec of "One look across the app" (`specs/applook-rows.md`, point 10: "the other panels take the same
  surfaces, headings, switches and spacing"), and Activity's and Sessions' pages still said Previous / Next.
- **CSS: plain modern CSS, no Sass.** `@layer base, components, themes` (the pages' own CSS in base until
  it moves, each component's in components, the tokens in themes). A component uses the tokens only, never a
  colour value. Native nesting waits until the app's lowest macOS has it (13.0 has not, before Safari 16.5): flat
  selectors until then. A class that a rule styles alone (`.name { … }`) belongs to one part. `pages.rs` block
  `page_rules` refuses a second part that styles it (on 2026-11-14 the New ticket draft took My tickets' `.tkl2` and
  split into two columns). `ui/button/button.css` sits in base, served right after the tokens and before
  the pages' own CSS. So their button rules keep winning, until the button allow-list (the `buttons` rows
  of `KEPT` in `pages.rs` block `page_rules`) is empty.
  Why: the maintainer asked "how about using css, scss, sass"; today's CSS does layers and custom properties
  without a build.
- **SOLID, in this app's terms; the maintainer leaves keeping it to the builder.** S: one job per module or
  component. O: a new state or kind is a row in a table, not another branch of an if-chain. L: parts that look alike
  take the same shape of data. I: a component gets only the props it uses, never the whole state. D: GitHub, the
  clock, files and the network are reached through one module each, which a test can swap.
  Why: the maintainer: "it would be your responsibility to keep everything modular and clean, and SOLID".
- **The boy-scout rule: each change leaves the code it touches a bit cleaner** (PR Watch, the dev board and the
  tools). Near the change, in the files the item touches, a wrong or stale comment is fixed. Dead code is removed, a
  name is made clear, a second copy is turned into one shared function, and a long function is split. Behaviour stays
  the same, the tests near it stay green, and it goes in the item's own commit. Small only. A cleanup
  past about one function becomes its own queue item. So does one that reaches files the item does not
  touch (a move-out, a rename across files). The skills that write code in the team's repos follow it
  too (ticket-workflow, code-style-rules, pr-implement, pr-fix), the cleanup named in the PR's description.
  But pr-review does not raise such a cleanup unless it changes behaviour or reaches far past the change.
  Why: the maintainer, 2026-10-19: "let's adopt the boy-scout rule of coding for PR Watch and devboard/tools", then
  "update the skills, including ticket workflow, to follow the boy-scout rule".
- **Guard tests hold the code to it, as ratchets that only go down** (`tests/test_architecture.py`, baseline in
  `tests/architecture.json`). They cover the lines of the big files, `gh` started outside `core/github.py`'s `gh_run`,
  and the time read outside the clock. They cover colour values outside the tokens, the dashboard's always-loaded code,
  and a repo's language or a team's ticket key named in shipped files (`tests/agnostic.py`). A new source file stays
  within 400 lines; components reach the server only through `ui/api.js`, one per file, no shadow DOM, htm's `${…}`
  only. The big files (index.html, server.py, prwatch.py, background.py) only shrink. What an item touches moves out
  when that is reasonable. The move-outs are queue items, one component or module each, parents first. The `gh` and
  clock counts read only the app's code. A plugin's own tests (`bin/<name>/tests/`) are left out, as `tests/` is.
  Their expected words, such as `["gh", "pr", "merge", "1"]` in the guard's tests, start no `gh`.
  Why: the same; a rule that no test holds drifts.
- **PR Watch has a plugin architecture: a small core, its hook points, features as plugins; tests by feature**
  (ARCHITECTURE.md). Three layers, calls go down only. Core (`bin/core/`) is the only part that touches the outside
  world, one adapter each with a stand-in for tests (ports and adapters). It imports only core. A feature
  (`bin/<name>/`: `api.py`, `README.md`, `tests/`) imports core, its own modules and other features' `api` only. It
  plugs into the host's hook points with `register(host)` (check.start, check, pr.changed, card.parts, routes,
  settings, errors). Turning it off is not registering it. The top (the watcher, the dashboard, the app shell) only
  wires, and reaches a feature only through its `api`. `tests/test_layers.py` fails an import that goes
  up, into a feature's insides, or round in a circle. A feature's tests run on the test kit (`tests/kit.py`,
  the host with core's fakes) in seconds; `tests/run.sh --changed <path>…` runs the tests that cover a
  change. prwatch.py keeps every moved name until its callers move, and wires the app's host (`HOST`,
  `FEATURES`). The errors feature is the first plugin.
  Why: the maintainer (2026-10-06): "my goal is to improve development speed, remove coupling, independent
  components can be tested and developed independently and in parallel, like legos, and decrease testing time",
  "and make the code readable, with a beautifully simple and clear topology", "you see that we don't have to
  retest the whole terminal code to test the dashboard?"; "yes" to the foundation. The name: "is there a better
  terminology than lego? a more professional one?", then "yes" to "plugin architecture" (the textbook name; the
  shipped v1.90.0 "Lego foundation" keeps its name in the changelog).
  Then (2026-10-13): Rust/WASM was asked and is parked, not for speed; "stays Python" reopens only on the maintainer's
  word. If it comes, the stack is agreed ("y") as Rust core, Tauri, the page in Preact TSX built by Vite, checked by
  tsgo. Tests (the maintainer: "we can't put a limit on e2e tests, ask uncle bob if 99% coverage is enough"). Never a
  cap or a share target for any kind of test, never fewer checks. A move-out moves a check of plain logic down a level
  (Humble Object: a thin screen). Screen checks stay end-to-end. Coverage aims at 100 %. Then (2026-10-15, "yes"):
  add-ons: a plugin may offer its own hook points. An add-on is a flat plugin with `NEEDS`, off when what it needs is
  off, two levels at most. The plugin reviews splits into reviews, reviewlock and reviewcard, and sessions becomes its
  own plugin. Then (2026-10-29): the maintainer's word came. The backend moves to Rust, one piece at a time ("PR Watch
  moves to Rust one piece at a time"). Windows and Linux too, the window in Tauri. The page in htmx, not Preact TSX.
- **A feature's api is typed, and its own tests check the types.** Each move-out types its feature's api as it
  moves: types on each function's arguments and answer, for the Mac's Python 3.9. Its tests fail a function without
  types and run pyright, a fast Python type checker, on its modules (`tests/typecheck.py`; ARCHITECTURE.md, "Typed
  contracts"). pyright runs on this Mac only and is never shipped. The app still needs nothing installed.
  Why: the maintainer (2026-10-06) said "yes to all" to the plugin architecture's spec. Its typed contracts set up
  pyright with the first move-out, on this Mac only, never shipped. Health was the first (`bin/health/`).
- **Speed and weight are budgets, measured by tests.** Third-party code only vendored, each library ≤ 10 KB gzip and
  ≤ 15 KB together of what always loads. A bigger one loads only when it is used. The store tells a component only
  about its own slice, and it renders again only when that changed. The dashboard's render of its data ≤ 150 ms, a
  change to one component ≤ 16 ms, the panel's render ≤ 80 ms (`tests/test_components.py`). The page as served, its
  always-loaded JS, CSS and markup (today about 490 KB, the goal 120 KB), may only shrink. A build that makes a budget
  worse needs a line here, then `python3 tests/test_architecture.py --raise <count>`.
  Raised once by about 3 KB for the Mac app's feel (`native.js` and `native.css`, on every page, also the logs and the
  setup). That is what that item is. And by about 5 KB for the Update dialog that names the running jobs
  (`ui/updatejobs/`). A component is always served (the gallery shows it), and the dialog must open at
  once. And by about 8 KB for Rebase now (`ui/rebase/`, its question, Rebase all, the panel's row), the
  same reasons. And by about 4 KB for the start guard (`startguard.js`). It must run before every other
  script, so it cannot load later. And by about 5 KB for What's new's Earlier releases (`ui/whatsnew/`,
  with the release notes it took out of index.html). A component is always served, and the update dialog
  shows its notes at once. And by about 10 KB for the panel's picker menu (`ui/pickmenu/`, `ui/duration/`).
  A component is always served, and the menu opens at once. And by about 1 KB for a channel's leave, no
  answer and closed note (`ui/channel/`, its gallery states) and a finding's why. The card shows them as they come.
  And by about 3 KB for the channel box (`ui/channel/`, each side busy, idle or gone). It moved out of index.html as a
  component, and a component's gallery states are always served.
  And by about 0.3 KB for review before the push. The card's Ready to push, its "fixed locally" mark and count, and
  "reviewed before the push" are words of the My PRs card. That card is always served until it moves out (its own item).
  And by about 6 KB for Reduce animations (`ui/motionfield/`, `theme.js`, the still spinner and the sweep's second copy
  of the words). The switch is in Settings, but the motion rules run on every page before it paints.
  And by about 0.5 KB for two of the page's own races that flaky tests showed. A read that comes back older than a
  reviewing card's step reads again. The tour lifts what it lights when its card has no room beside it (a phone). Both
  live where the page reads and where the tour places its card, always served until the tour moves out.
  And by about 2 KB for Send to channel (`ui/channel/`, its buttons and the press that copies a join line at once). The
  buttons are on every My PRs card, and the clipboard must be written inside the click.
  And by about 3 KB for the Auto-fix switch (`ui/autofix/`, its gallery states) and Settings' "Open a channel for
  findings by itself". The switch sits on the My PRs title and must flip at once.
  And by about 0.8 KB for a My PRs card behind another PR's branch (`ui/rebase/`). It has its base by name on the first
  line, cut to fit, and "1 commit of feature/x (#72) is not in this branch". They are the words of every card behind its
  base.
  And by about 7 KB for one look across the app's first part (`fonts.css`, the switch, tab and heading rules, the look's
  shades in `ui/tokens.css`). Every page paints in it from the start. The font files are not in it. Each loads on its
  own, only when the page shows a character of its range.
  And by about 20 KB for its second part. They are the rows (`ui/prrow/`), Reviewing now's bar (`ui/reviewrail/`) and
  the line between rows (`ui/hairline/`). The rest are Recent (`ui/recent/`), the header row and the side column
  (`ui/shell/`, the stepper in `ui/workers/`). The main page paints in them from the start; index.html
  lost the card CSS they replace.
  And by about 8 KB for its third part. It has My PRs' rows (`ui/minerow/`), each finding on one line with its fold
  (`ui/findings/`) and the header's look (`ui/mineflow/`). My PRs paints in them from the start; index.html lost the
  card and findings CSS they replace.
  And by about 4 KB for its fourth part. It shows what a PR of yours waits for and on whom, under its row's words and as
  the opened row's first sentence (`ui/minesay/`). The tour's words for them are counted too. The stage line lost its My
  PRs parts no row draws (the Next check countdown, the result's count of teammates' comments).
  And by about 0.04 KB for "no ticket" on a My PRs card whose PR names no ticket. It is a word of that card, always
  served until it moves out (its own item).
  And by about 0.4 KB for a review's join that was never sent (`ui/channel/`, "the review was not told to join: Open
  terminal and press Enter", "idle, not watching", its gallery state). The channel box must never say joined for it.
  And by about 0.15 KB for a finding already in the channel (`ui/channel/`, "in api-199 since 20:58" and Send all gone
  when nothing is left to send). They are the words of every My PRs finding.
  And by about 0.4 KB for an update whose jobs all ended (`ui/updatejobs/`, the hover's "Nothing it waited for runs now"
  and Update installing at once). The Update button and its dialog must say it at once.
  And by about 1 KB for the PRs that follow a rebase (`ui/rebase/`). It has the question's Follows row and Base label,
  Rebase now on the card of a PR left behind, and their gallery states. The question must name them before the push, and
  the card must offer the move at once.
  And by about 5 KB for telling your session (`ui/channel/`). It has who pr-watch tells, the picker of the sessions on
  the branch, Stop telling and Tell again, and their gallery states. Every channel box shows them as they change.
  And by about 1.3 KB for cards that stay sharp when the page shows again (`ui/cover/`). It has the cover's facts as
  plain functions of the state and the clock. The cover's facts moved out of index.html with them, and the cover must
  say why the moment the page shows.
  And by about 7 KB for Settings' rows checked as you type (`ui/rowcheck/`). It covers each repo, rule and group by the
  rule Save applies, and its mark on its own row. Save's problem is kept there until the row changes. One mistake must
  mark one row the moment it is made, and clear the moment it is fixed.
  And by about 4.5 KB for a rule's repo that follows a rename (`ui/rulerepo/`). The dropdown keeps the repo the rule
  means. A repo no longer watched shows in red. Each rule's repo is kept when the form is drawn again unsaved. A new
  short name must show in every rule as it is typed.
  And by about 2.7 KB for each PR's own Auto-fix (`ui/autofix/`, the card's switch and what it sent, its gallery
  states). The switch sits on every My PRs card and must flip at once.
  And by about 0.8 KB for Beta updates. They are the Updates switch in Settings and its help, and the tour's words. They
  are also "beta" next to a pre-release's version in Update, its dialog and What's new, and the component's gallery
  state. Settings is always served, and the word must show wherever the version does.
  And by about 4.3 KB for the ticket's criteria on a My PRs card (`ui/criteria/`, "AC 6 of 7 met · 1 partly" and its
  rows; `ui/findings/`: critical first, its word, "2 findings · 1 critical"). The card shows them as each review ends;
  the findings list moved out of index.html with them.
  And by about 0.17 KB for the recheck of your own PRs: "recheck since 3b57126" on a My PRs card and the tour's words
  for it. These are always served until the card moves out (its own item).
  And by about 0.55 KB for a queued PR a free worker takes (`ui/queuestart/`, no Go first, the panel's "starting", the
  tour's words). Every card and the panel's queued row must say it the moment the queue changes.
  And by about 6.4 KB for a reviewing card's steps (`ui/cardsteps/`, the six steps, What the review did, the finished
  fold, the tour's words). Every reviewing card shows them the moment the pass moves, and a finished card at once.
  And by about 0.5 KB for every band newest first (`ui/recency/`). It has the sort by each PR's last activity, shared by
  the bands and My PRs' groups, and the tour's words. The bands are drawn in that order at once.
  And by about 13 KB for Sessions (`ui/sessions/`). It has the sheet beside Activity, its rows and their words, and End
  it. It also has the count on its link and the panel's row, Export moved out of index.html, and its gallery states. The
  count shows on every page, and a rogue session must show the moment the sheet opens.
  And by about 10 KB for Model per review (`ui/reviewmodels/`, Settings' row per kind, its help and the trial's line).
  And for Activity's Models this week (`ui/modelweek/`), each with its gallery states. Settings and Activity draw them
  the moment they open, from what their answer already holds.
  And by about 7 KB for the "?" after each switch's name (`ui/switchhelp/`, its gallery states, and every switch's words
  from `bin/settings/switchhelp.py` in the page). The switches are always shown and their words must show at once; the
  switches' old hover titles, which said the same in other words, went.
  And by about 0.15 KB for two cuts the gallery found. Model per review's rows take one column by their own width (a
  container query), not the window's. The panel's Working hours row gets back its switch's empty sides.
  And by about 0.7 KB for Base moved on a My PRs card built on another open PR (`ui/rebase/`). It has its grey word and
  muted line, red again on a skipped rebase, the band's count, and the tour's words. They are the words of every card
  behind its base.
  And by about 2 KB for My PRs' Auto review (`ui/mineswitches/`). It has its switch next to the title and the panel's
  row, which Auto-rebase's now shares, its Settings field and its "?" words. It is a switch the maintainer asked for by
  name.
  And by about 1.3 KB for the question before more workers (`ui/workers/`, with the ring and its CSS it took out of
  index.html). The question reads "Add another PR-review worker?", past 4 what each review took on this Mac. ▲ must ask
  at once.
  And by about 1.8 KB for the tour's card on a short window (`ui/tourspot/`). It has where the card goes, and its words
  cut to scroll when no side of what it lights holds it whole. A card over what it lights hides the stop it explains,
  and the tour is always served until it moves out.
  And by about 0.3 KB for the Stale main link (`ui/stalemain/`). It has the PR's page and the status's words, shared by
  others' pill and your cards' Behind main, and the tour's words. The run on main it opened said nothing of the PR.
  And by about 2.4 KB for settling each finding (`ui/findings/`). It has its state line, both positions and the two
  picks of "your call", Left as is in its box, and a fallback beside the fix. It also has the card's first line and the
  tour's words. They are the words of every My PRs finding, always served until the card moves out (its own item).
  And by about 4.9 KB for a reply that reads as written (`ui/thread/`). It has its parts, lines, lists, code, a diff's
  one line and its gallery states. `ui/fold/` holds the fold moved out of index.html, also a diff's Show. Every
  finding's thread shows at once, and one reply had pasted a staged diff several screens long.
  And by about 6 KB for what waits for your call and Auto-push (`ui/needsyou/`). It has the header's Needs you · 2, the
  card's amber needs your call, and its gallery states. `ui/autofix/` has the switch beside Auto-fix and the line under
  the findings. The tour's words are counted too. The header's link shows at once on every page and in the panel. A
  component is always served until the card moves out (its own item).
  And by about 1.5 KB for the note next to Auto-fix of what waits for a session on the PR's branch (`ui/telling/`). It
  has its words and the sessions on other branches, the card's empty line moved out of index.html, and the tour's words.
  "No Claude session on <branch>" read as if nothing went on.
  And by about 4 KB for Health's Check again (`ui/health/`, "Checking…", the line of what came of it, the changed lines
  lit). Health's code moved out of index.html with it: "I press check, get no visual feedback".
  And by about 1.3 KB for Enable Auto-push (`ui/autofix/`, the title's switch beside Enable Auto-fix and its gallery
  state, its "?" words; the tour's words): "Push by itself should be Auto-push with a global toggle as well".
  And by about 3 KB for the header's words (`ui/headerfit/`). It has Buy me a coffee's and Update's words measured
  against the header's one row, the fixed widths gone from index.html: "why is buy me a coffee button small? doesn't it
  have enough space?".
  The count took the JS and CSS alone until the page shell (`ui/shell/`) moved the page's markup into its component.
  Since then it takes the whole page, so markup a component takes over moves and never adds. It rose once by the 14 KB
  of markup it had left out. It rose by about 4 KB for the shell itself (its gallery states, the tabs' slice).
  And by about 5 KB for the failing-check pass on My PRs (`ui/ci/`). It has its reading folded under a check's line,
  Copy as prompt and its gallery state. It also has its setting, its rules' box, its queue rows and the tour's words.
  The card shows it as it comes.
  And by about 8 KB for Settings' foot and Undo last save's list (`ui/configundo/`, `ui/settingsfoot/`, the Uninstall
  dialog's words, the tour's stop). Undo is a destructive action whose dialog must say at once what it changes
  back.
  And by about 10 KB for My PRs' flow and Merge (`ui/mineflow/`, `ui/mergeline/`, Merge's help words). It also has
  Settings' My PRs section, the tour's words and its two stops. The switches are the header's, drawn with the page.
  And by about 10 KB for our own dropdown (`ui/dropdown/`, its list, keys, placing and typing, its gallery states).
  `ui/textwidth/` stays for the Groups' names column. The app's WebKit drew the system's list as wide as its field, and
  the maintainer: "dropdowns for the rules cut off names", then "don't rely on macos". And by about 6 KB when the page's
  other lists moved onto it (its box, menu and filter, their gallery states). And by about 1.4 KB when the time fields
  moved onto it (`ui/timefield/`, its gallery states). And by about 10 KB for Your scroll stays yours (`ui/inplace/`,
  `ui/scrollhold/`). The maintainer, 2026-10-22: "I want my scroll to be mine and nothing else to affect it."; every
  redraw runs through them.
  Then (2026-10-25) the page serves JS without its comment lines, as CSS without comments; the baseline went down to
  the new count (1107396). Why: the page grew 25 KB over about 70 items, each below notice.
  Then the page serves CSS without its line indents too; the baseline went down to 1103448.
  Why: the maintainer: "performance is important, quick updates, callbacks, no heavy libraries and bloat".
  Then (2026-10-29) a page's own style and script follow the same rules, and Settings › Usage's chart loads the first
  time it shows. The baseline went down to 1100822.
- **Push, not poll: the pages and the app hear each change from one event stream.** `GET /api/stream` (Server-Sent
  Events, stdlib, the token as every API call) sends one small event per change the server sees. It stats the files the
  pages show every 0.25 s while someone listens (`dashboard/watched.py` names them; nothing while nobody does). It adds
  its own (a press). An event of a kind with a slice (a review's steps, the Errors badge) patches only that. Any other
  makes one read of the page. The polls are gone, except a read after a reconnect and one safety read every 60 s. The
  app reads its summary every 30 s only while the stream is down. A file a read of the page writes is
  never watched (each read would announce the next). The server never reads GitHub for the cards. The
  check writes them (one reader, above), so every listener (a page, the panel, a phone, the app's icon)
  costs the same. A hidden panel stops listening, and a phone's stream ends when phone access does.
  Why: the maintainer: "performance is important, quick updates, callbacks, no heavy libraries and bloat"; most of
  the page's reads every 3, 5 and 10 s found nothing new.
- **A component gallery: `/gallery` shows every component in each of its states**, side by side, in the theme of
  `?theme=`; `?only=<part>` shows one. Only on the Mac. Each component gives its named states (fixture props). A test
  renders the gallery in every theme and fails on an error, a cut text or a colour too faint to read. A new
  component is not done without its states there; mockups and docs pictures can come from it.
  Why: the maintainer: "you're fluent in HTML/CSS so previews, mockups, features, are a strong forte here".
  Then (2026-11-13, the maintainer): `dashboard/ui/` stays the library of parts, and `/gallery` is the page that
  shows them. On `/gallery` each state gets a box with the part's settings (its fixture). The part redraws
  as you type, and a template part redraws through the server. Was: the gallery only drew each state.
  Why: the maintainer, 01:24, asked for the UI kit as a library folder plus a web page "I can click, tinker
  with, see how each element acts"; 01:32, "Keep dashboard/ui" to [ui-kit-page-1]. It folds into the tools
  item design-system-catalogue, not a second page.
  Then (2026-11-13). The maintainer, 14:14, said "ok" to the catalogue, and at 14:45 "yes to your picks" for
  [design-system-11] and [design-system-7]. `/gallery` is now the parts catalogue. It has an index at the left, a group
  per kind (button, row, card, bar, dialog, menu, fold, other) and a row per part. Each part names its kind and a note
  in `part(...)`. A control draws five states. A control is a button, row, menu, fold, switch or field. The five are
  normal, hover, disabled, busy and error. A state it cannot have is a reason in `lacks`, written "None. <why>". Where
  nobody has looked, it says "None. Not checked.", but never for a hover where the part's own CSS has a `:hover` rule.
  That is drawn with the `.hovered` class. A state is never guessed. The catalogue draws today's truth and
  changes no look. A part drawn by a Rust template (`my_prs`, in `crates/features/pages/gallery/`) is drawn from the
  real template by the server. A box's change asks `POST /gallery/part` for it. Three tests hold the rule.
  Every part folder gives states or sits on a list with a reason. Every control gives its five. Every
  template is in the catalogue or has a reason. A tour reads only states a part has. A template part is
  drawn through the page's own render, with its names (token, theme, docs). The render test comes back
  as a page test of the tests lane, not in a tools commit. A bug or tools commit has no page test. It
  opens `/gallery` in the Mac's headless shell, once per theme, and fails on an error, a cut text or a
  faint colour. A second holds the fixture box (it draws what is typed and nothing else). A tests item
  adds both with the tests job's step that runs them. It queues the faults the first run finds, so no release ends red
  on them. Where no shell is found they print one line and skip.
  Why: a mockup redrew parts by hand, and they drifted from the real ones.
  Then (2026-11-15). `prw gallery` opens `/gallery` of the running serve in the browser, as `prw setup` opens
  `/setup`. `prw gallery --json` prints the address with its token and opens nothing. The devboard's top bar gets an
  icon-only button, Lucide `swatch-book`, left of Status, with a hover text. It runs the word, so it shows the
  installed release, not main. At 1100 pt "follows changes" drops out of the bar. Why: nothing opened the page; its
  address needs a token only PR Watch knows. The maintainer, 01:03, "gallery should open with a button in
  devboard, maybe a small icon in status bar"; 12:34, icon only and the installed gallery; 13:02, "B1 swatch-book".
- **The queue runner builds the queue, one fresh session per item** (`dev/run-queue.sh`, in tmux). A session builds and
  commits. The script checks that its scripts parse, pushes and releases. A tests job beside it runs the full suite (4
  jobs) on each release, without tokens. The next item builds while the one before is tested. A lost network waits and
  retries. Every session and helper runs on Opus. A usage gate pauses builds while the week's use runs
  15 % ahead of the calendar. Other Claude sessions' edits to the installed skills are brought into the
  repo first, made neutral.
  Why: the maintainer wanted work "done" while away, usage kept down ("more conservative on the token usage"), no
  Sonnet ("I don't trust sonnet"), and edits from other sessions kept ("pay attention to that in the process").
  4 jobs, not 6, since 2026-10-04 (the maintainer: "yes"). At 6 the load reached 70 and Chrome timed out.
  Then (2026-10-27): "every session and helper runs on Opus" and the "15 % usage gate" are history. Models and efforts
  come from the model tree (dev/specs/model-effort-tree.md). The gate is a mode with its points in dev/state/gate.json.
  Also (2026-10-07): the tools have their own queue and runner; finished items go live at once, not when
  a batch ends. The maintainer: "so it's like a queue, let's add a card for it and an in flight at the
  bottom", "I hoped it would be automated", then "I thought the queue would be the first thing to go, the visibility
  for me of what is happening".
  Then (2026-11-10): the runs that were Opus at max or xhigh run on Fable 5.2 at high. Those are XL and L plans and
  max-effort digs. Builds stay on Sonnet, and the groom and reviews stay on Opus. First the runner, the
  Antigravity runner and the meter learn Fable. They read its limit line, keep it from turning into Sonnet,
  and count its price. Why: Anthropic puts Fable at high level with Opus at max for about half the cost.
  Nothing picked Fable, and an XL plan at Opus max cost 2.10 M units. The maintainer picked Fable at high
  at 02:00, over xhigh, as a sure saving rather than a gain no test can show.
  Then (2026-11-10 02:25). An M, L or XL item's review is a runner step between build and merge. It is not a
  line in the build prompt, and it cannot be skipped. Its model and effort are a Settings row, by size. M reviews on
  Opus at high, L and XL on Fable 5.2 at high. The queue log counts what each review finds.
  Why: the prompt line ran in 8 of 99 such builds since 2026-10-28, as Sonnet skipped it "to save cost".
  It found 3 real problems in 8 runs. The maintainer picked all of it at 02:24, for quality, not saving.
  Then (2026-11-12 12:25). The Review row by size of 2026-11-10 stays. M reviews on Opus at high, L and XL on Fable
  5.2 at high. Two things join it. The In flight card's "Runs on" row names the review's model and effort, and an S
  item names none. The fixed `model: "opus"` and `effort: "high"` lines leave the runner's three prompts. The floor is
  the rule of 2026-10-15 only. A review never runs on Sonnet or Haiku. There is no floor "never below the build's
  model". Why: the fixed line put an Opus review under every Fable build, and the devboard did not show it. A Review
  cell per runner was picked first and queued at 11:38. Its picture (dev/mockups/runner-review-model/sheet.png) showed
  three faults. All five runners build on Fable, and on a Fable build the cell's model list had one live row. The cell
  did not fit the narrow view, where it needed 653 pt and the card has 576. One cell per runner cannot split by size, so
  M could not get a cheaper review than L and XL. The row by size fits the narrow view and keeps that
  split. The maintainer said "ok" at 11:35 to the cell, then "your picks" at 12:25 to the row, after the
  mockup. Tools item review-step builds it. The queued runner-review-model went, with its cell.
  Then (2026-11-12, the dev chat, the maintainer remote): in auto (daily) an overrun is spread over the rest of the
  week. A look that finds the builds over their line starts the line again at their use. Its slope is the room left
  over the time to the reset. Was: the gate held every build until the old line caught up, 14 hours on 2026-11-10.
  Why: a switch of mode, a VIP build and a build over its estimate all leave the same debt. One rule in the pieces
  covers the three with no new number. The gap between two builds stays one build's cost at the slope, about 2.4 h
  for 0.4 %. A smoother pace would borrow from the later days, which auto (daily) exists to prevent. Tools item
  overrun-spread. The maintainer may undo it with a word.
  Then (2026-11-12 23:58, the maintainer): rate mode gets a toggle, from Monday or from now. From now, the builds'
  line starts at their use when the rate is set and climbs by the rate to the reset. A new rate starts a new piece.
  From Monday stays as it was. Why: on Thursday night "starts at" said nothing useful, and the maintainer asked for a
  line from now at a chosen angle. At 23:32 the gate went from auto (daily) to rate on the maintainer's word, until
  auto (daily) is fixed (topic daily-pace-front). Tools item rate-from-now.
  Then (2026-11-13 01:32, the maintainer): auto (daily) sets the builds' pace from now on every look. The pace is 100
  less the week's use less the share kept for the maintainer to the reset. It is spread over the time
  left and smoothed over a few hours. The kept share counts Saturday and Sunday too, learned like the
  work day. A first piece takes its slope from the look, never from the day's start.
  Was: the kept share counted work days only, and a piece kept the slope of the day's start. So builds
  got 15.3 % a day on Thursday night, while the week stood 37 % under the calendar. Why: the maintainer,
  00:03, "a smart algorithm adapting to the rate of change quickly smoothing out and slowing down so that
  it would be enough usage until the end of the week"; 01:32, yes to [daily-pace-front-1]. The gate runs on
  rate, 20 % a day, by hand since 01:33 until this lands. It folds into the tools item overrun-spread, first in
  tools.
- **The Mac stays cool: one full suite at a time, `TEST_JOBS=4`, four runners, `nice -n 10`, ticket sessions first
  (2026-09-26; numbers read 2026-10-27; Rust 2026-11-02).** At most one full `tests/run.sh` at a time, which is the
  tests job. A release is tested on its changed files, and the full suite runs nightly. Four runners build side by side.
  They are app, bugs, tools and tests (the lanes in dev/state/sessions.json), and there is no fifth. Builders run only
  the test they wrote (features) or none (bug and tools builds). The tests runner runs one test file at most,
  `TEST_JOBS=4 nice -n 10 tests/run.sh <module>`. Its load guard held it idle and was deleted 2026-10-22, and `load:
  200` in sessions.json keeps it off. Full runs and module runs use `TEST_JOBS=4`, never the CPU-minus-one default of 9
  jobs. The runners start under `nice -n 10` (dev/runner/ts/control.ts). Ticket sessions go first. The dev runners hold,
  and the tests job stops its suite, while a ticket session waits for the Mac (`prw mac-waits`). Tell build and merge
  agents the same. Check `uptime` before another heavy job. Why: 2026-09-26 four builds and two merge agents each ran
  the full suite (9 jobs). The load reached about 290 on 10 cores, and the maintainer asked why the MacBook's fan was
  running. 2026-09-29 the maintainer chose 6 ("faster suite"). 2026-10-04 at 6 jobs the load was 50-70, Chrome timed
  out, every full run failed and the night shipped nothing. Then "yes" to 4. `nice -n 10` since 2026-10-03 because a
  suite at full load made the installed dashboard's 20 s GitHub read take 5 min ("I get this often"). 2026-10-21, a
  fourth runner for the tests job's failing tests ("to run in parallel, and not pile up") and "ticket flow never waits
  on the dev pipeline".
  Rust (2026-11-02): the same rule for cargo. One full Rust test run at a time on this Mac, prw's and the devboard's
  alike. The checks take one lock for their test steps and wait for it. Builders run only the tests they wrote, and a
  fix session only the failing test, never the full suite (cargo-tests-one-at-a-time). Why: on 2026-11-02, 7 of 9 Rust
  checks failed, each on a different test. Meanwhile the Rust builder, the Rust check and the devboard builder ran cargo
  test at once. A green run took 2.5 min, failed ones up to 11 min. The maintainer, quiz 2026-11-02: "One suite at a
  time".
  Then (2026-11-03, 23:21): the Rust lane gets a second builder, a fifth runner. Checks still take the one test lock in
  turn, and every other lane keeps one builder (tools item rust-lane-two-builders). Why: a Rust build takes a median 31
  min. Its check takes 19 min, of which about 6 min is work and the rest the wait for the lock. 67 Rust items waited
  (dev/topics/parallel-in-lane.md). Two builders ship about 1.6 times the items. The maintainer, on running checks at
  once too: "go with A". One check at a time first. Two checks at once with half the test threads each is for later,
  after a day of the Mac's load.
  Then (2026-11-14 22:04, add-builder-button). Any build lane runs any count of builders. The maintainer sets the
  count with Add builder and Remove builder on the lane's row, which shows the count between them. Tools stays at one
  builder. Its row draws the pair greyed, and the hover says "The Tools lane builds one item at a time." A Later item
  asks whether Tools should run more. Why: the maintainer picked any lane, any count on 2026-11-08, but the build left
  Tools out and the row gave no reason. Tools runs its own loop in one worktree, and the load was 149 on 10 cores at
  21:43.
- **Claude Code is logged out only when it says so.** `claude auth status` with `"loggedIn": false`, or a failed check
  with no answer in it, is "not logged in" and its fix. A check that does not answer in 30 s is "did not answer its
  login check". There is no login fix, and the PRs wait for the next check. A good answer is kept 10 min
  (bin/health/login.py).
  Why: on the maintainer's Mac the check takes about 24 s even when logged in, more while builds run. Reviews said "not
  logged in" twice in a day (2026-10-06) while Claude Code was logged in all day.
  Then (2026-11-07, 22:40). The login fix shows only when Claude says it is logged out. A failed check with no answer in
  it shows its own words and Open Logs. Was: such a check was "not logged in", with the login fix. On 2026-11-07 a
  server left in a deleted app folder failed the check. The row said to log in, though Claude Code was logged in. The
  maintainer picked C (topic health-red-rows).
- **Every tab of the Logs sheet shows the newest on top.** Events and Errors as Activity, the days newest first, in a
  day the newest row first, Show older at the list's bottom. No Follow new lines. A new line comes in on top. While you
  have scrolled down the view holds still, and a "3 new" line at the top takes you up. Every tab's foot says "newest
  first". It replaces "new lines followed" (newest at the bottom) in "The logs are one sheet of the dashboard".
  Why: the maintainer (2026-10-07): "in logs view everything should be newest on top", then "queue it, consistency and
  predictability".
- **Main's own CI is one read per repo at each check: a dot before each repo, and a notification when main goes red.**
  The cards' read asks for the check runs on the default branch's newest commit (bin/mainred/mainci.py), with the ETag
  of the last answer. So an unchanged main costs no rate. The cards keep it as "mainCi" (green, red, running), the
  failing check and its page, and "red since" kept across checks until main is green. On the Repos list a dot before
  each name shows it (specs/main-ci-dot-accepted.png, ui/cidot/). Dim green means passed, red with a halo failed, blue
  running, a grey ring not read yet or no checks. Its hover (a tap on a phone) says what it means. A click on a red dot
  opens the failing check. On a green or blue dot it opens the checks page of the commit main was read on (mainci keeps
  its full sha). Two notifications, by the Notifications switch (bin/mainred/): "trading: main went red" (the check, the
  time) and "trading: main is green again" (how long it was red). Only a settled state counts. There is none for
  running, grey, a read that failed, main's first sight or a run again that fails again.
  Why: the maintainer chose main's CI (2026-10-08: "B, I want main's CI"), then dropped the second-screen page that
  showed it and kept only main's build state (2026-10-09: "drop, seems useless, we have recent on the main page,
  activity log, and stuff except the main build status"). That page, its log of what moved and its visits went with it.
  A green or blue dot opens its commit's checks. The maintainer, 2026-10-12, on a blue dot: "I wanna be able to click on
  it and see the checks running".
- **One dropdown of our own, never the system's list.** Every choice list on the page is `ui/dropdown/`. It is a Preact
  list in one box over the page, on `ui/floatmenu/`'s placing, keys and outside press. It is as wide as its widest
  choice, never past the window. It opens upward when there is no room below, and scrolls past about 10 rows. The up and
  down arrows, Enter and Esc pick, typing narrows it, and the control keeps the focus. So a screen reader reads a
  combobox and its listbox. A word to pick is a button. Its value is the choice in force, and its choices sit in
  `data-choices`. A field to type in names its list (`dropdown.list()`). There Enter picks only a row lit with the down
  or up arrow. A pick sends input, change and pick from the control. Every other choice is a box (`dropdown.box()`). It
  is a button with the choice in force and a drawn chevron. Its size is set per place (a field, a filter, a card's
  moves, a finding's mark). A menu (`data-dd-menu`: a session's name on a card) keeps its words, and each pick acts, the
  same one again too. A row that is `off` reads muted and is never picked. An open list closes when its control is drawn
  again, and follows it when the page moves it. A filter fills by `dropdown.filter()` ("All" first, the choice in force
  kept while it is there). A time field is `ui/timefield/`. Its presets and its unit are boxes, and Other is in its list
  only while it is in force. The setup page loads the dropdown and the time field (`dashboard/pages.py` `SETUP_UI_JS`,
  `SETUP_UI_CSS`). It keeps its own CSS in `@layer base`, as the page does, so a component's style wins. No select or
  datalist is left in `dashboard/` (tests/test_architecture). The menu-bar panel's native menu rows stay, because the
  panel is frozen.
  Why: the maintainer, 2026-10-09, when a rule's author list showed as narrow as its field ("bayv", "Dani"): "how about
  we create a plugin or component whatever for the dropdown ... this way we have more control and don't rely on macos",
  then "makes it a feature, and removes the bug fix".

- **A session is live while its process runs, is the one its file names, and is not on its way out; two of one name show
  their folder.** Live: kill -0 answers, ps's start matches the file's, and ps's state has no E and does not start with
  Z. All are read in one `ps -o pid=,lstart=,stat=` call. One row per session id, the one updated last. Where two live
  sessions share a name, every list and line that names them adds the folder's last part ("API-12 · api-2"). In the same
  folder, it adds when each opened too ("opened 02:17"). Stored records keep the plain name. A kept "started" (a fix
  session's start, a chat) is only what was true at the start. A reader asks `health.live(record)`
  (`bin/health/running.py`). It gets True, False, or None (unknown if ps failed, there is no session list, or the record
  is under 2 min old). A reader that waits on a session holds on unknown. A screen's line for a session keeps its
  "started" on unknown (a flicker on one failed ps is worse). Its own word for unknown is still to come. A ticket's
  start (starts.json) stays with its state machine.
  Why: on 2026-10-10 cards named one session three times "on this ticket too", from closed IntelliJ tabs whose Claude
  stayed exiting, never reaped. The maintainer: "how do I know which session to choose? there are duplicates and old
  session names, why?". The rule was agreed with the ticket board's session that day. The readers: the order audit,
  entry 1 (a dead fix session read as running, so takeover and the push waited on it). The maintainer, 2026-10-27:
  "split as you proposed".
- **A running review's large step has a light sweeping across its words.** A pale blue band (`--blue` 70 % with white)
  crosses the words in the title colour every 2.6 s, without stopping. A redraw of the card goes on with the pass. Slow,
  paused or stuck: still, as the bar. Reduce motion, or a Safari without `color-mix` (macOS 13.0): still. The page grows
  about 1.3 KB: `dashboard_bytes` raised. The light is a copy of the words laid out in the same grid cell as the words,
  by the same rules. It is never placed on its own (absolute, inherited padding), so every browser puts it on the words.
  It still moves by transform, no repaint.
  Why: the maintainer, 2026-10-12, on a reviewing card's step line: "this can be animated or highlighted somehow", then
  "A" of three (mockups/bigstep-motion). They were a light sweep, a blue breath, a slide-in with dots. The same cell.
  The maintainer, 2026-10-24, on the copy sitting 4 px off in the app's view (WebKit) only: "should be a solid solution
  for any browser". He picked it over lighting the words themselves, which repaints every frame (the lag of 2026-10-22).
- **The dev tools are part of the repo, as `dev/`, with every commit kept.** pr-watch-tools moved in as `dev/` by one
  commit that moved every file, merged with its whole history; the ticket board likewise as `plugins/ticketboard/`.
  Every folder the tools use comes from where the clone is. `dev/` is the tools root, and the work folders sit together
  in `../pr-watch-work/` (dev, bugs, fix, test, tools ...). `dev/setup.sh` makes a new Mac ready. It sets up the work
  folders, the runner's state from `dev/defaults/`, its LaunchAgent, the dev board and Claude's memory notes in
  `dev/memory/`. The app never ships `dev/` or `plugins/`. A tools item builds in `../pr-watch-work/tools`, lands on
  main and is pushed; a change only under `dev/` makes no release. History is not rewritten, because the host is the
  company's own. A public copy is a later filtered export ("Later" in WORK.md). Only the current files are kept free of
  company and personal names. It replaces 2026-10-05's "pr watch tools has no repo, only local, let's keep it that way".
  Why: the maintainer, 2026-10-13: "I want to be able to continue development from any github host or machine, so
  pr-watch-tools has to become part of the repo", then "Keep every commit"; "yes group them" (the work folders); "what
  if I clone the main repo, how do I continue work" (setup.sh); "Into pr-watch" (the ticket board); "In the repo" (the
  memory notes).

- **Every session PR Watch starts runs with Claude Code's attribution off.** Its `--settings` holds `attribution:
  {commit: "", pr: "", sessionUrl: false}` (core/claudesettings.py, through the review hook's settings and the guard's).
  So no commit gets a Claude trailer and no PR a "Generated with Claude Code" line. pr-implement and pr-fix say it too,
  at their commit and PR steps, since a skill's words win over Claude Code's default. The session you open yourself
  (Start in my session) is not PR Watch's, so your own settings apply.
  Why: 2026-10-15, a service repo's PR #107 was opened with "🤖 Generated with Claude Code" as its last line. The
  maintainer: "this is unacceptable".
- **A session PR Watch starts shows no suggested prompt.** Its `--settings` holds `promptSuggestionEnabled: false`
  (core/claudesettings.py). Your own sessions keep your setting.
  Why: a faint suggested prompt, such as "check CI on team-repo 120" in #120's fix session, reads as a line someone
  typed or an order. The maintainer, 2026-10-22: "yes turn off suggested prompts in pr watch sessions".
- **A session PR Watch starts on an Enterprise repo has `GH_HOST` set to that repo's host; one on github.com has none.**
  Every bare `gh api repos/…` of a skill then reaches the PR's own host (core/sessionenv.py `pairs()`).
  Why: 2026-10-15, a pass's reply on an Enterprise PR failed with 404 because gh went to github.com, its default.
- **PR Watch's Opus sessions that run alone end their first prompt with Anthropic's paragraph; the watch tells any idle session its open items (2026-11-12).** The sessions are a full
  review, a recheck, your private review and its recheck, and PR Watch's own session on a ticket. They run on Opus
  (named, or Claude Code's own when that is Opus). Each ends its first prompt with Anthropic's standing paragraph, word
  for word, never added later (a resumed window gets nothing more). One idle two minutes while its steps say work is
  open gets the text below, typed into its window, at most twice a task. A second one comes only once it worked again
  since the first (bin/reviews/keepgoing.py, bin/ticketgoon.py). A review's step short of end-pass and a ticket's read,
  plan, build or test step count as open work. The text is "Your task still has open items: <items>. Continue with them.
  If one is blocked, say what is blocking it." It gets none while it waits on a prompt or on your answer. Your answer
  here means a review that may be waiting, a ticket's question or a review status that says it waits. It gets none while
  it waits on a background task of its latest turn. It gets none once a ticket's plan is written (Build it is yours) or
  on its draft PR's step. Sonnet and the short passes are unchanged.
  Why: the maintainer, 2026-10-15, "queue the rest", after Anthropic's Opus 5.5 page. Opus 5.5 may end a turn with a
  report while work is owed, and with nobody there the session sits idle.
  Then (2026-11-16): the message "Your task still has open items" is no longer sent by the reviews' and the tickets'
  own checks, and no longer only on Opus. The two senders and their Opus test are gone; the watch sends it to any idle
  session with work open, on any model. See "Code watches long sessions; a model looks only on a sign of trouble".
- **Solve on a conflict starts a conflict session that rebases, solves and stages; PR Watch pushes**: "PR <n> conflicts
  with main after <what merged>: rebase on main, fix the conflicts, run the tests, push with a lease". It carries the
  files and the conflict pass's notes, once per (main, PR head) (bin/solveconflict.py). With no session of yours on the
  ticket, the PR's Auto-fix goes on and PR Watch's own session starts at once. A handed change not done counts as work
  that starts it. The row then says who is on it.
  Was: Solve on a conflict hands it to the PR's session as a change, or to PR Watch's own.
  Why: the maintainer, 2026-10-13: "I think your picks are reasonable" (Solve sends it to your session to rebase and
  fix). The page grows 720 bytes (the button, the row's words): `dashboard_bytes` raised by that much.
  Then (2026-10-17) Solve conflicts by itself (`solve_conflicts.on`, Settings › Automation, on by default). At each
  check, Solve is pressed for each PR of yours in conflict with main, once per (main, PR head). That holds even after
  its change is done (bin/minesteps.py). Auto-rebase's skip for a conflict with main then tells the session no rebase
  line, as Solve's message says it (the gate in bin/rebasetell.py). A dirty checkout or a conflict under another PR is
  still told.
  Off: a conflict waits for your Solve. Why: the maintainer, 2026-10-13: "as soon as a ticket is assigned to me ...
  fixed so the issues and comments it encounters until it waits for an approval, and then it merges on its own". The
  page grows 920 bytes (the setting, its tour stop): `dashboard_bytes` raised by that much.
  Then (2026-10-27), in state machine step 5 Solve hands nothing into a running session. It starts a conflict session
  (`conflict-<ticket>-<repo>-<pr>`) that rebases, solves, stages and reports. PR Watch pushes. The maintainer: "A
  conflict session replaces both".
  Then (2026-10-28), state machine step 5 part 3 is built (bin/conflictsession/, skill pr-conflict). PR Watch rebases
  the PR in its own worktree with `git rerere` on. A resolution seen before is replayed and pushed, with no session. Any
  other starts the conflict session, which stages its files and runs `pr-watch-ctl.sh conflicts-solved`. PR Watch then
  continues the rebase and pushes with a lease. `conflicts-call` gives it back as a call. A rebase skip for a conflict
  with main is told to no session, the switch on or off (bin/rebasetell.py). `bin/solverebase.py` is gone.
  Then (2026-10-29), state machine step 5 part 5 is built (bin/tickets/reminders.py). Each state that waits for you
  (Plan ready, Stopped, Asks you, Not yours, Waits for GitHub, Your call, Held, Merge refused) reminds once. It does so
  at a check, after `tickets.remind_hours` (4, Settings › Tickets). It sends one notification by the app's rule, and the
  stay (its last move's time) is kept as `reminded` in its entry. A notice the rule held back comes at the next check. A
  stay left sooner never reminds. No timer. The stamps are the clock. Part 2 is open. Stopped and Asks you show no
  "reminded" on a card yet.
- **A PR's number sits at the right end of a My PRs card's title line, and in the grey line under the title on others'
  PRs**. A one-line row is the caret, the title, "#97 ↗" (62 px, tabular figures, the same in every band so the numbers
  line up). Then come the repo's name (84 px, cut only past it), the state and the time. A two-line row and an opened
  card put "#97 ↗" on the title's line, in the same 62 px. The line under the title has no number ("ledger · 332
  lines"). A narrow band keeps the title, then the number, and leaves the repo out. A ticket's key link takes the PR
  link's look, with the key muted and the arrow 11 px in blue.
  Was: A PR's number sits in a column of its own right after the title, on every PR row and card.
  Why: the maintainer, 2026-10-13: "would be nice PR links to be in a column" (mockups/pr-number-column, panel C, the
  number first), then 2026-10-17: "the column should be after the title", "I want a separate column after the title here
  too", "and in this view", "the same style for arrow links as for github, blue, in tickets". The page grew 243 bytes,
  then 454 more: `dashboard_bytes` raised by that much.
  Then (2026-10-24): others' PRs have no number column: "#97" sits in the grey line under the title (see "Others' PRs
  are two-line rows like GitHub's"). My PRs' cards keep the column.
  Then (2026-10-26) My PRs cards (PR and ticket) drop the state and time columns beside the title. The title has its own
  line, two at most, then "…". The state is under it at the same left edge. Then comes the meta line. "#162 ↗" sits at
  the right end of the title line, over the time. The card is about 40 px taller. The 62 px number column goes, and
  numbers now line up at the right edge. Why: the maintainer, 2026-10-26, asked "How much room should a card's title
  get?": "3: title on its own line" (mockups/card-type-roles/title-room.png, row 3).

- **A session PR Watch starts in tmux gets its own Docker config, `<state_dir>/docker`, never Docker Desktop's helper**.
  It is yours without `credsStore` and `currentContext`, `DOCKER_HOST` from your current context (unless you set it),
  your `cli-plugins` still found. With saved logins (an `auths` entry or a `credHelpers`) it uses `osxkeychain`, which
  reads the same keychain items without Docker Desktop's app data. No `~/.docker`: nothing changes. `~/.docker` is never
  changed. Jib reads `~/.docker/config.json` whatever `DOCKER_CONFIG` says, so sessions also get a stand-in helper on
  PATH (`<state_dir>/docker-bin`) that forwards to `osxkeychain`. What a session spawns or opens gets your Docker config
  back (`PR_WATCH_DOCKER_FROM` names it; `sessionenv.outside()` and the stand-in `open` undo the swap). So Docker
  Desktop and a tmux server it starts never keep a state folder. Code: `bin/core/dockerenv.py`.
  Why: the maintainer, 2026-10-13: "I don't want to see that", "I am thinking big picture for app users", and "I'm
  fucking tired of pressing allow every few seconds" (Allow does not stick for tmux). 2026-10-22: "yes, swap it" (the
  stand-in helper), after the popups came back from Jib. 2026-10-26: "why do we still have tickets/.pr-watch?" (Docker
  Desktop, opened from a session, kept the old folder as its Docker config). The Errors panel names an old folder still
  in use, then the line that removes it (`bin/oldstate/`).

- **After its PR merges, PR Watch's session on the ticket finishes the delivery: the PR's description made true and the
  QA note in the story's one status comment; PR Watch moves the ticket in Jira.** PR Watch tells the session "merged" as
  it tells a finding (`bin/tickets/finish.py`); a session that ended is started again once for it. The pr-implement
  skill's "After the merge" does the rest, then `step <KEY> done`; the row says "Closed in Jira · nothing for QA" or
  "Ready to Test in Jira". The session keeps one status comment per story (Summary, Pull requests, Differs from the
  ticket, Not changed, Waiting on, For QA). It is posted at the first PR and edited in place, never a second. Each
  session edits only its PR's row, and the one whose merge is the story's last writes For QA and moves the story. The
  guard already lets it comment and move on its ticket's family, nothing else. The next subtask still starts when the PR
  opens; it waits for `done` only when it would start at the merge. The session stays open until `done`, for two hours
  at most: after that, one record in Errors, and it ends as before. A merge older than a day is left alone. Switch
  Finish in Jira (Settings › Automation, `tickets.finish_in_jira`, on by default): off, the session writes nothing to
  Jira after the merge and no status comment. Then (2026-10-19): the session moves nothing. The moves are PR Watch's, by
  Settings › Tickets › Jira moves (see "Jira moves map each point of a ticket's work to a status"), and the merge is
  looked for whatever the switch says.
  Was: After its PR merges, PR Watch's session on the ticket finishes the delivery. It makes the PR's description true,
  writes the QA note in the story's one status comment, and moves the ticket in Jira.
  Then (2026-10-31, `prw`): the QA note is posted by PR Watch, not the session. The session writes the note to a file
  and runs `prw jira qa <KEY> <file>`. That is one edit of the story's status comment, under its For QA heading, every
  other part kept. There is no edit when the story has no status comment. The two hours are PR Watch's too (`late.rs`).
  It logs one error per stay at finishing, then the session ends.
  Then (2026-11-12 14:45, story-after-merge): a story has one QA note, and only the session whose merge is the story's
  last writes it. PR Watch's message to that session carries every merged subtask of the story, with its key, title and
  PR, so the note covers them all. `prw jira qa` refuses a note while another subtask of the story is not merged or
  done, and says who writes it and when. A note from before stays until then. A session of an earlier merge edits only
  its row. A story whose sessions all said done, with main's run green and For QA still empty, never moves by itself.
  Its row asks, in Fully automatic too, with two answers, write the note or "it needs none", which moves it. One block
  per subtask under For QA was dropped.
  Then (2026-11-16, qa-last-merge): only the maintainer's own subtasks hold the note. A subtask of someone else, like a
  DevOps subtask made from a ticket-needed ask, never does. Why: API-5739 on API-5673 has no PR and never merges, so
  the note could never be written.
  Why: on API-5082 the last subtask's note, for a change with tests only, replaced the whole For QA part. The line about
  an earlier subtask's two new columns was gone. The same story had moved to Ready to Test with no note at all. The
  maintainer, 2026-11-12 14:38, to one block per subtask: "No, one note"; and on a story with no note: "why does the
  story have no QA note?"; 14:45, to the two picks (ask on the row, and only the last session writes): "yes to your
  picks".
  Why: the maintainer, 2026-10-13, after a test-code-only PR merged and its ticket sat In Progress: "is there anything
  for qa? shouldn't the automatic flow decide that?", "ticket workflow handles this type of stuff, shouldn't app's
  sibling skill do the same", then "yes" to the session doing it under the guard; and "consistency and congruency is
  key, take from ticket workflow the inspiration and make it automated".
- **(Retired 2026-10-29) The architecture counts follow what shipped (2026-10-19).** Replaced by "The architecture check
  is never raised". Features built since the last baseline grew `bin/watch-prs.py` (1143), `dashboard/server.py` (2925)
  and the page (`dashboard_bytes` 1090451). Three new files, `bin/cardread.py` (409), `bin/checkpass.py` (402) and
  `bin/threadcarry.py` (412), were over 400 lines. All are in tests/architecture.json at their size, so they can only
  shrink. Three story files got rows in ARCHITECTURE.md. Again on 2026-10-22: `bin/prwatch.py` (1836),
  `bin/background.py` (921), `bin/setup.py` (1391), `bin/threadcarry.py` (425) and `dashboard/index.html` (3750) had
  grown. Five new files were over 400 lines: `bin/devstart.py` (419), `bin/localreview.py` (413), `bin/selfreview.py`
  (406), `bin/tickets/api.py` (445) and `bin/ticketstart.py` (425). Thirteen loose files got rows in ARCHITECTURE.md.
  Why: the tests job found `test_architecture` failing on v1.180.0; the growth had shipped without a raise. It found the
  same on v1.203.2.
  Then (2026-10-22) reversed: the counts are never raised to what shipped; see "The architecture check is never raised".
- **A hand lends the commands it names; a release lends its new words (2026-10-19).** A handed change that names `git
  rebase --onto A B` or `git cherry-pick S` lets the PR's running sessions run exactly that, with `--continue` and
  `--abort`, in the PR's worktree (`bin/handgrants.py`). A word a release adds to the sessions' list reaches running
  sessions the same way. The guard's hook says a plain command allowed (`bin/guard/lent.py`), as a launch's permission
  list never grows.
  Why: Fixing #108 was refused a handed rebase and sat idle an hour; Fixing #108 and #109 were refused `pr-watch-ctl.sh
  now`.
- **PR Watch's commands in Rust are subcommands of one binary, `prw` (2026-10-19; the trial ended in Rust's favour,
  2026-10-29).** The source is `crates/` (one cargo workspace; it was `rust/` until 2026-11-06, crate `prw`); `prw
  libfile <path> [<entry>]` is the first and replaced `bin/jarentry.py`. The binary is `bin/prw` (built, never tracked).
  The app's build puts one signed file for both CPUs in it. A checkout builds it with cargo, or downloads the release's
  `prw-<tag>` (SHA-256 checked) in `./install.sh`. `libfile` reads a file only inside six caches (Maven's and Gradle's
  jars, this checkout's `node_modules` and `.venv/lib`, Go's and Cargo's). It goes by real path, so no link or `..`
  leaves them. "This checkout" is the nearest folder up from the working directory that holds `.git`. This does not
  reopen "PR Watch stays Python". The trial measures, the maintainer decides.
  Was: PR Watch's commands in Rust are subcommands of one binary, `prw` (trial, 2026-10-19).
  Why: the maintainer, 2026-10-19, "trial", after asking for PR Watch to assume only Git, GitHub, Jira and the tools it
  runs on. A Maven-only jar reader gave a Gradle, npm, Go or Python repo nothing.
  Then (2026-10-29): the trial ends in Rust's favour. Every piece PR Watch moves out of Python becomes a `prw`
  subcommand ("PR Watch moves to Rust one piece at a time").
- **Jira moves map each point of a ticket's work to a status, by itself or asked first (2026-10-19).** Settings ›
  Tickets › Jira moves (`tickets.jira_moves`, `bin/tickets/jiramoves.py`) has four rows. The first is Work starts (the
  subtask, and its story while it is in To Do). The others are Its PR opens, Its PR merges and A story's last subtask
  merges. Each is a Jira status of the project (read from `/rest/api/3/project/<key>/statuses`, kept a day; "—" is no
  move). Each also has a How, which is By itself or Ask me. The defaults are only for a new install (In Progress,
  Pending, Closed by itself; Ready to Test asked). A team with no Pending picks its own. PR Watch's code makes every
  move, along the shortest path of Jira transitions. The path passes no done, Won't Do, Blocked, Closed or Reopened
  status but its target. Each step is read fresh from Jira (`bin/tickets/move.py`, `bin/tickets/jirapath.py`). A session
  never makes a move, because the guard keeps Jira writes out of them. Ask me puts a question on the ticket's row in My
  tickets, with Move and Not now. A status no such path reaches moves nothing, and the row's owner line says "You: Jira
  has no way from Pending to Ready to Test." Its hover shows what Jira offers. Then, 2026-10-23, in My tickets one click
  opens one card. That is final for that point. Nothing leaves Jira's done category, and a start moves only from To Do.
  A failed call is one line in Errors and is tried again at the next check, never kept as done. A ticket with no parent
  takes the story row when its PR merges. The old switch In Progress when it starts is gone; a config with it off and no
  rows reads as no move at the start.
  Why: the maintainer, 2026-10-15, on which statuses PR Watch should move a ticket to: "it should be either
  configurable, do we have defined app states? can we map them to jira states in settings?", "some stuff in ticket
  workflow is relevant only for direct terminal work without PR watch, like asking to wait, app wins if auto", then
  "queue it" to the mockup. The path: the maintainer, 2026-10-22, "queue the fix" (API-4664 sat in Pending, which offers
  no move to Ready to Test, only to Deployed on DEV, which does).
  Then (2026-10-27): a ticket whose status comment says QA cannot test it ("Can QA test it: No") is moved to Closed when
  its PR merges. It never goes to Ready to Test, whatever the merge row says. The maintainer, of API-5151 (test code
  only, sent to Ready to Test): "a ticket that QA can't test should not go in ready for test", then "closed".
  Then (2026-10-30): the status comment's State column is filled by prw from GitHub, never typed by a session. Each
  row's PR is read again at every post or `--update` of that comment, as "Open", "Merged (`<merge sha>`)" or "Closed"
  (closed unmerged). This covers every row and not only the subtask that edits it. It is "Unknown" when GitHub does not
  answer. The maintainer, of API-5127's comment showing platform #369 and orders #167 "Open" a day after both merged,
  said "isn't \"Open\" incorrect". Then "yes" to prw filling it. Built in `prw jira comment`
  (crates/features/jira/src/states.rs).
  Then (2026-10-09 23:40): the one Jira move that exists first (To Do to In Progress when Build it starts, v1.145.0) is
  confirmed. The maintainer: "it's good to update jira status". Also "ok when ships then we'll integrate", and
  ticket-workflow joined Your instructions when part 4 shipped (v1.150.0, v1.151.0). A skill taken as rules only adds
  checks ("add extra checks only ok"). There is no "replace pr-implement" option, because Start in my session is the
  full-workflow path.
  Then (2026-11-09 11:08) a move never goes back. Before it asks, and at each check of an open question, the ticket's
  status is compared with the target by the board's column order. At or past the target, or in Jira's done category,
  there is no question and no line, and an open question is withdrawn. A status on no column asks as before. Why:
  API-4668 sat at Verified on Dev and the app asked to move it to Ready to Test. The maintainer: "it was already tested,
  and there should't have been a move there, app's gotta read the jira status lifecycle and adapt", then "Queue it" and
  "Nothing" for what such a row says.
  Then (2026-11-09 13:59) Fully automatic carries the Jira moves. With it on, the move after a merge is made with no
  ask, whatever each move's own How says. Before any move, the ticket's QA note is read again. So a ticket QA cannot
  test goes to Closed and not to Ready to Test. An asked move whose QA note changes asks again with the new target. Why:
  API-5380 only changes tests, and with Fully automatic on, My tickets asked "Move it to Ready to Test?" 1 to 2 minutes
  after its merge, before any QA note. The maintainer, 13:42: "why am I being asked this in full auto", then "Fully
  automatic moves too", "Re-read it" and "Closed" for API-5380 (topic auto-move-ask).
  Then (2026-11-11 16:49): a fifth row, "A part by hand is left", Pending by itself for a new install. The plan session
  writes `By hand: <what>` when a part of the ticket cannot be done in code. A merged ticket with that line goes to
  Pending, not Closed, and becomes your own task. `prw own` on a ticket with no code moves it there too. Pending is the
  Jira status, no new step in the app. "Close it" from the ticket's chat comes with the card chat's steps; until then
  you close it in Jira. Why: API-5110 has a walk in staging no session can run, and its session asked and waited over an
  hour. The maintainer, 14:23: "put it in pending after code is merged, and I'll resolve it in chats, some tickets may
  not be code related", then "yes to both" on [pending-after-merge-1] and [pending-after-merge-2].
  Then (2026-11-12 14:38) the story's move waits. A story, or a ticket with no parent, moves only once two things hold.
  No merged ticket of it stands at Finishing, and the run on main of its last merge commit is green. While the run goes,
  nothing moves and nothing is asked. A red run leaves the story where it is, and its row names the run. Then the QA
  note is read. A query in For QA that the session could not run in dev is posted with the mark "Not run in dev". The
  session names it in its last message. The mark holds nothing, and the guard stays as it is. Why: API-5082 moved to
  Ready to Test at the first check after its last merge. Main's run for the merge commit was still in its test job. Its
  session could not run the query for two new columns, since the guard refuses `python3`, and wrote no step for them.
  The maintainer, 14:38: "Yes, wait for main" to [story-after-merge-2] and "Post with the mark" to [story-after-merge-4]
  (topic story-after-merge). Built by the items `story-move-waits-main` and `qa-query-not-run-in-dev`.
  Then (2026-11-16 14:53) the Jira move is a step of the ticket, and Jira and the card follow that step. The step table
  gets a Jira column, the Settings row each step wants. A new app-owned step, "Moving in Jira", sits between Finishing
  and Done. It holds while the move waits for a sibling, for main's run, for your answer or after a failed call, and the
  card says which. Each check reads Jira and moves it only when it is behind the column's status (or asks, for Ask me),
  never back past a hand move. It goes to Done once Jira is at or past the target, the row says no move, or you press
  Not now. The card's words, PR count and buttons come from the step alone (`next_from`), never from live sessions.
  The per-point records and their sweeps go. The rules kept: Ask me, Fully automatic, the story, subtask, lone and hand
  rows by `story_in`, Closed when QA cannot test, the waits for siblings and main's run, "Jira has no way", no move out
  of done or back. Why: API-5717 stood at Done for 22 minutes while its Jira move waited in a note the card and the chat
  did not read. The card said "No PR yet" and offered a Stop that Done refuses. This entry had seven Thens, one per
  ticket. The design is the reconcile loop of Kubernetes controllers. The maintainer, 14:31: "I wonder if we are trying
  to hardcode each possible case or there is a way to have a simple and robust algorithm", then "Both parts" to
  [jira-state-1] at 14:53 (topic jira-state). Built by the item `jira-move-step`.
- **PR Watch logs the time worked on each subtask in Jira by itself (2026-11-04).** Every session on a subtask (plan,
  build, fix, check, conflict) logs its time on the subtask's key when it ends, never on the story's. The time is the
  session's span minus each stretch of over 15 minutes with no turn. So a night waiting for Build it or days waiting for
  a reviewer count nothing. A session that pushed to several PRs splits its time evenly across their subtasks. The time
  so far is logged before the move to Pending. `prw jira worklog <KEY> <time> [--comment] [--started] [--dry-run]` stays
  for corrections, and a move Jira refuses with a 400 prints the fields that move needs.
  Why: Jira refuses the move to Pending on a subtask with no time logged (API-4843 to 4847, 2026-11-04). The maintainer,
  from the API-4668 session: "in reality it should log the real time from plan start until it is approved, and if there
  are changes comments addressed in-between, fix sessions, etc, that time should be added to the ticket time ... to be
  automated". Then picked session time without waits, and splitting a fix session's time by the PRs it pushed
  (2026-11-04 00:20).
- **PR Watch reads your plan's usage only after you turn the read on (2026-10-19).** The maintainer, 2026-10-13: "I want
  a usage tab, with gate and stuff, useful, to control own usage, especially on lower subscriptions". Settings › Usage
  (`bin/planusage/`) has the switch "Read my plan's usage from Anthropic" (`usage.read`), off on a new install. The
  setup's Options and the tab ask in one plain line before the first read. The line says what is read and that it is
  read only. It says nothing is sent anywhere else, and that only the numbers are kept on this Mac. Only then does
  `bin/core/planread.py` read the keychain entry "Claude Code-credentials" and call
  `https://api.anthropic.com/api/oauth/usage` (the address Claude Code itself calls). It is not published, so a changed
  answer is a failed read, never a crash. The token stays in a local of that function. It is never written, never
  refreshed. A reading is kept 5 minutes in `<state_dir>/usage/plan.json` (the numbers and when, nothing else). A failed
  read is not tried again for 5 minutes (`usage/failed.json` keeps since when and why). A failed read (not logged in,
  401, 429, a changed answer, no network) counts the last reading plus PR Watch's units since. It does so for up to an
  hour, marked estimated. After that the tab says "Can't read your plan since 14:20: <why>" and one record goes to
  Errors until a read works. PR Watch's share is its sessions' units (each reply once, `core/sessionfile.py`) since the
  plan's last reset. It is counted over the units one % costs on this Mac, learned from every reading of 10 % or more
  (`usage/perpoint.json`). With the read off, the tab shows PR Watch's passes and units of the last 7 days only. The
  switch's help is one sentence, so its consent line is never behind More. The page grows about 3.7 KB (the component,
  the tour's stop): `dashboard_bytes` raised.
- **PR Watch's own passes start only within the limits of Settings › Usage (2026-10-21).** The maintainer, 2026-10-13:
  "I want my fellow users to be able to control how much they want to spend on PR Watch of their usage", "how about
  configuring % of the session and % of the week separately?" then "yes", "yes, a user might want to continue the work
  manually in their own session", and "disable that fit check when resume is on". The grid "PR Watch may use" has the
  5-hour window and week (No limit, 5, 10, 20, 30, 50 %). The grid "Stop PR Watch when I'm at" has the window and week
  (Off, 70, 80, 90 %). They are in `config.json` as `usage.window`, `week`, `stop_window`, `stop_week`. The page saves
  them as text, and `bin/planusage/limits.py` settings() reads numbers. They are greyed until the read is on. Turning
  the read on with no limit set picks week 20 %, no 5 h cap, both stops 90 %. The page fills them, and `save.done` does
  it for any other writer. The week's share is a line from 0 at twice the calendar's pace into one day's head start,
  with a rounded corner. It is `limits.budget_at()`, the 2026-10-20 curve of the dev board's gate. The window's is a
  plain cap. The stops count the whole plan (your sessions, the web, the phone), and they hold also in the week's last
  12 hours. The shares do not. A pass of any kind starts only if three amounts stay under the limit. Passes are reviews,
  private reviews, short passes, Auto-fix, ticket sessions and the review answering your session, never your own
  sessions. The first amount is PR Watch's use so far. The second is what the running passes still cost (their kind's
  average less their units so far). The third is one average pass of its kind (the last 7 days; a kind with no pass
  takes the average of all). The limit is checked in `bin/planusage/hold.py`, at the host's `pass.start` point. The
  first that holds wins (week stop, 5 h stop, week budget, 5 h window). The resume row under the budget ("resume 18 % ·
  gap [switch] 1 %", `usage.resume`, `usage.gap`) picks the mode. The default gap is what the line climbs in about 8
  hours. On, passes stop at the line and go on once PR Watch's use is under the line less the gap. No pass cost is
  counted (`usage/held.json`). Off, it is the room check alone. Before the units a % costs are learned, or with the read
  failed, nothing is held. A held PR stays in line (its `usage` hold in `background/held.json`). Its card says "Waits:
  week budget · Tue 23:30". Build it and a ticket's start say the same and wait. Auto-fix retries at the next check. One
  notification a day says PR Watch waits (`usage/told.json`). `usage/waits.json` keeps what holds each kind for the
  tab's head, and `usage/series.json` PR Watch's week use every 15 minutes for its chart.
- **A review pass has one held record: why it waits and until when (2026-10-29).** `background/held.json` keeps, per PR
  (or for every pass), each reason (`limit`, `usage`; `network`, `hours`, `pause` follow) with its since and until. It
  is written only by `bin/reviews/held.py`'s `hold()` and `end()`. Every reader asks `in_force()`: the hold that ends
  last wins, so a pass waits for the last one and its card names that one. `usageheld.json` and `planlimit.json` are
  folded in once and gone. Why: five files each kept a reason and an end. Two holds that ended at different times
  started a pass early or named the wrong reason (the maintainer, 2026-10-27, "Park until the state machine's pause
  rule"). Built in parts: the plan limit and the Usage tab's limits first.
- **The check's interval is the only timer for remote state.** Every check reads GitHub and Jira fresh from its own
  round's data. A read or a retry that failed goes again at the next check, never on a timer of its own. In
  `bin/core/checkround.py`, something kept before the last check started is due. Reads are batched into GraphQL. Your
  PRs' teammates' comments are one query per 10 PRs (`bin/teamcomments/read.py`), beside the cards' query, at every
  check. Before, a PR was read only when its updated time moved, or every 10 min with something open. So a resolve or a
  retry came a round or ten minutes late. They join the cards' `CHECKS` query only once a feature can add to it through
  a hook point (its own item). The retries that wait for the next check are a failed Auto-fix start (`bin/devstart.py`)
  and the worktree it could not make (`bin/devcheckouts.py`). The others are Plan's failed start
  (`bin/tickets/autoplan.py`) and the Jira ask for a ticket's story (`bin/tickets/ticketroot.py`). The last is the one
  more try of a lock an end-pass left (`bin/locksleft.py`). A guard test (`tests/test_architecture.py`,
  `NoHiddenTimers`) fails on a new module-level `timedelta(...)` that is not in this list. It fails the same way on a
  number under a name with AGAIN or RETRY. Kept, as no read of GitHub or Jira, or one inside a single check:
  - `bin/answerclock.py` NUDGE, STUCK: a session's unanswered question, a reminder and a red mark.
  - `bin/cards/authors.py` NAME_RETRY, NAME_DAYS: a display name. A failed read waits an hour, a good one a week. A
    candidate for the next check, but it is only a name on a card, and the plan kept it.
  - `bin/chat/session.py` IDLE, NO_ANSWER, AGAIN: a chat's session ends after 30 idle minutes. "no answer" shows after
    10 min. A send that may have arrived waits 10 min before it goes again.
  - `bin/devsession/claimwait.py` WAIT, GAP: the wait for a session of yours before PR Watch's own starts.
  - `bin/devsession/stale.py` IDLE: a session no record knows ends only after an hour idle (Claude Code's list).
  - `bin/health/running.py` COMING_UP and `bin/tickets/settle.py` COMING_UP. A record or start under 2 min old may have
    no session yet, so it is not ended.
  - `bin/takeover.py` AGAIN_WITHIN: a fix session started again and ended within 30 min, and the ticket asks.
  - `bin/ticketsession.py` RESTART_WAIT: a restarted session is listed again within 5 min, else it ended.
  - `bin/devend.py` QUICK, WAIT: how a session PR Watch started ends.
  - `bin/devstart.py` STARTING and `bin/tickets/start.py` STARTING. A start whose process died is over.
  - `bin/conflictsession/api.py` STARTING, LEAVES: a conflict session's start whose process died is over; a session that
    is done is closed a minute after.
  - `bin/checksession/record.py` STARTING and `bin/checksession/api.py` LEAVES. The same for a check session.
  - `bin/errors/announcing.py` SAME_CAUSE, STAYS_FIXED and `bin/errors/model.py` REOPEN_AFTER. Errors' notices.
  - `bin/health/login.py` KEPT: Claude Code's login check, not GitHub's.
  - `bin/limitsaid.py` NO_TIME, LONGEST and `bin/planlimit.py` DAY_AWAY. Claude's plan limit.
  - `bin/myprs/behind.py` RETRY: a failed count skipped for the rest of one check's process.
  - `bin/netpasses.py` AFTER and `bin/netpause/api.py` DROP_BEFORE. The network pause.
  - `bin/prwatch.py` CLAIM_TTL, OWNER_SILENCE: review claims and the watch owner, local locks.
  - `bin/refs/refs.py` OLD: a note that the last fetch is old, no wait.
  - `bin/reviewowes.py` AGAIN and `bin/thread/record.py` AGAIN. A dead session or run, not restarted every minute.
  - `bin/reviews/keepgoing.py` IDLE and `bin/reviews/rogue.py` GRACE. A review session's idle time.
  - `bin/reviews/reviewfacts.py` CLAIM: how long before its run's kept start a review session may claim its PR, on
    "Where it is"; local records only.
  - `bin/tickets/ticketroot.py` LOOK_AGAIN: the local tickets folder's walk.
  - `bin/tickets/buildwait.py` LATE and `dashboard/threadcard.py` LATE. Words for a long wait.
  - `bin/tickets/finish.py` LIMIT, STALE: a session's time to say done; a merge from before the switch.
  - `bin/tickets/prs.py` LEEWAY: the Mac's clock against GitHub's.
  - `bin/reviews/tell.py` CHECK_AFTER: the wait before a session's log is read for a message that got no answer.
  - `bin/updates/state.py` RETRY: PR Watch's own update check, on its own settled interval.
  - `dashboard/stream.py` RETRY_MS: the page connecting to the dashboard again.

  Why: the maintainer, 2026-10-20, on the bar's "every 1m": "I assume every remote state is updated using this check, I
  don't want hidden timers"; then "combine what you can in graphql calls to reduce number of calls".

- **A ticket's states have one table per part; step 1 only logs what it would refuse.** The story's session and each
  ticket's step have a table of moves (from, to, who may send it: `bin/core/statemachine.py`, `bin/tickets/states.py`).
  Every move goes through one door that keeps a version and logs one line in `state-machine.log`. In step 1 the door
  only logs: a move with no row is written as `would refuse` and kept anyway. Two parts that disagree about who owns a
  PR's next step are one error in Errors (source `state machine`, `bin/ownerclash.py`), once per clash. The diagram in
  `docs/how-it-works/ticket-states/` is an SVG like the spec's page, drawn from the tables and a table of places
  (`bin/tickets/statelayout.py`). A test fails when it is not the one the tables draw. It also fails when a move has no
  arrow, a state no place, or an arrow or words cross a box. No counts and no waiting week. What the log shows is read
  as we go. In step 2 the table decides the session's step words and asks (`bin/tickets/door.py`). One with no row is
  refused with one line (`<KEY> is in build: plan is not a step from there`), logged `refused` and kept nowhere. Start,
  Build it, Stop, Resume and the answer carry the version of the ticket's states the page showed; an old one gets "This
  ticket changed: reload". Every other move stays log-only.

  Why: the maintainer, 2026-10-20: "I want a robust state machine", "I want this diagram in repo by the end with a
  readme ... somewhere in docs"; then "a week is too long dude, this is not production code it's a pet project", "we can
  analyze it as we use it"; and on the first drawing (Mermaid): "the mermaid diagram is ugly, but the diagram in
  artifact is pretty, I want that one"; and for step 2, "step 2 right behind it: the table starts deciding".
  Then (2026-10-27) a change asked in a chat is the event "change asked", sender "you via chat", through this door. The
  app resumes the build session for Reworking ("A chat has its own session; it reads its card's sessions and messages
  them only through PR Watch", 2026-10-27).
  Then (2026-10-27): what shipped above as "Step 2" is the spec's step 3's first half; the spec's step 2 is dropped.
  Step 3 is now only "the table decides the clicks". Start, Resume, Stop and Build it are each one move by you with the
  page's version. They are written before they act, and refused with one line when the table has no row. Build it moves
  Plan ready to Building; the answer is a message, checked for its version only. A ticket's session is kept under its
  own key, a subtask's too. Reworking and "change asked" are step 5. The message door (`bin/reviews/tell.py`) is a
  separate door, not tied to these steps. The maintainer: "step 3 = the table decides the clicks", "the subtask's own
  key", "Build it moves the state; the answer doesn't", "step 5, as the spec says".

- **A PR's state is kept and owned; facts are events; every move with no row is refused (2026-10-28).** Like ownership
  in Rust, a PR is in one state at a time, and that state owns it. Only the owner moves it, to one of the few next
  states its table lists. When the owner's session ends, it reports done with its outcome. The table picks the next
  state, whose owner the app starts, until an end state (Merged, Closed). The state is kept, not worked out again at
  each check. What the check reads on GitHub and Jira is an event sent to the state that owns the PR. It can be merged,
  closed, a new comment, behind main, a red check or a Jira status. The state takes it or keeps it for after its own
  job. A rebase or a push is a job the owner asks for, never a takeover by another part. This replaces the spec's "the
  PR itself ... worked out at each check, never kept" (dev/specs/state-machine.md, The parts, 1) and turns its step 4
  (the check's repair) into "the check sends facts as events". The door refuses every move with no row, not only your
  clicks, once the flow watch has gone 3 days with no "would refuse" line. A refused move parks the key with one line
  and never skips ahead.

  Why: the maintainer, 2026-10-28: "a PR can have only one state at a time, and that state/session holds the ownership
  of the PR, after it finishes, it knows who to pass the ownership onto, next state that will start the next session, it
  is a flow, not a random set of states ... the state machine should drive the process, it should be in code, it spawns
  sessions, and when a session is finished, it should call a (something) part of code that will start the next state,
  until we reach one of the final states"; then "A and A" to "the PR's state kept and owned, facts as events" and
  "refused for every move once 3 days pass with no would-refuse". The same evening showed the cost of the old way.
  orders#167's agreed fixes went Pushing, then Behind main, then Fixing as each check worked the state out again. The
  push was lost when PR Watch's own rebase carried the review over without its staged part. API-4664's "done" from PR
  open was refused and dropped. The ticket stayed in PR open for a week while Jira said Closed.
  Then (2026-10-28, "all yes"): refusal for every move is switched on by a release, never by itself. It comes after the
  flow watch reports 3 clean days and the maintainer says yes. The fixed branch order (bin/branchhold/record.py ORDER,
  rebase before fixes) goes. The owner asks for each job. Draft, Held and Your call stay owned by the maintainer. But
  the check moves Draft out once GitHub says ready (2026-11-05, as the old app followed isDraft, the copy rule). A check
  sends only Merged and Closed as moves otherwise. Every other fact is an event to the owner (today any row,
  bin/core/statemachine.py allowed()). The spec's new step 4 has seven parts, riskiest first
  (dev/specs/state-machine.md).
  Then (2026-10-29): when an owner is done and the picture holds several things to do, a fixed priority picks one, the
  highest. (1) Merged or closed, which ends it. (2) A conflict with main, solved first. (3) Staged fixes, pushed. (4)
  Behind main, rebased (seconds, so fixes and tests then run once on today's main). (5) A failing check, run again, then
  fixed. (6) Review findings and teammates' comments, fixed. (7) A head not reviewed, reviewed. (8) Approved and green,
  merged. A step that runs is never interrupted. What else is due waits for its done, then the priority picks again.
  Why: orders #170, 2026-10-29 (Lena's comments and "behind main" came at once). PR Watch started the fix session at
  16:34 and rebased the branch under it at 16:38. The maintainer: "there should be a priority to states, if from one
  state you can get to multiple states, like rebasing, or fixing, then there should be a priority", then "yes" to this
  order.
  Then (2026-10-30, built in prw, `crates/features/pr`): a change you asked for in a chat sits in the priority between
  behind main and a failing check. So the rework runs on a rebased head, and a merge never goes ahead of it. The job
  that ends says what it leaves. A push or a rebase leaves a head that is not reviewed yet, and a rebase leaves the PR
  level with main. The next state is picked on the picture as it is then. When the pick is the state the job just ended,
  the PR waits for GitHub, so a fix that found nothing is not started again. A job's id is `<kind>-<key>-<version>` and
  is kept on the row. An item's id belongs to one PR, and another PR's id is refused.

- **Everything PR Watch writes on the user's Mac has one owner and a lifetime; logs hold today, archives a week
  (2026-10-28).** Whoever creates a file or folder under the state folder removes it when its PR, ticket, session or
  update ends. A ticket's checkout goes once its PRs merged or closed and no session runs in it (its branch kept). A
  review's background folder goes once its PR is merged or closed. An update's `.update-*` download goes once the update
  ended. A log (actions.log, errors.log, errors-history.log, events.log, sessions.log, state-machine.log, the rest)
  holds only today. Once a day each log moves to `archive/<name>-YYYY-MM-DD.log.gz`, and the days past "Keep logs for N
  days" go (a setting, 7 by default). A session's own logs go with its folder N days after it ended (the shape is in
  "Reuse what time has tested", 2026-10-29). The dev side's logs (dev/state/*.log, dev/sessions/) follow the same rule
  in dev/state/archive/. One test lists every path PR Watch writes with its owner and lifetime, and fails on a path that
  has none. The health check names the state folder's size and says so when it passes a limit. This replaces "kept 4
  weeks" for the Sessions sheet's history, the same N days. Docker is one more place (2026-11-11). A session's service
  build leaves its old image without a name. So the session's end (`prw-sessions`, `images::prune`) runs `docker image
  prune -f` against the session's `DOCKER_HOST`, never `-a`, never `docker system prune`. Docker missing, down, failing
  or slow changes nothing and shows nothing. The maintainer's own builds in the IDE stay theirs.

  Why: the maintainer, 2026-10-28, after the Mac froze (fseventsd at 70 GB on 32 GB, swap 68.5 of 69.6 GB, load 28 on 10
  cores). He said "worktrees should be removed when PR is merged", "this is sort of a 'memory leak' that will impact the
  users machine whoever uses my app, no bueno", "logs should be archived after the day passes and only today's logs
  should be in actions.log and should exist for a week max", "archived -> compressed", "sessions list a week as well",
  "I'm considering packaging all logs within dirs in the archive for a given day", "the lifetime of the archive should
  be configurable in settings, default 1 week", "yes, same rule for dev logs". Found that night, 13 ticket checkouts
  never removed (1.2 GB, some 5 days after their PRs merged). Also 18 `.update-*` folders since 2026-10-06 (50 MB),
  review folders of merged PRs (220 MB) and logs with no limit.

- **Reuse what time has tested: state in SQLite, each check sends the whole picture, logs rotated the logrotate way
  (2026-10-29).** State: PR Watch's state moves from JSON files with lock files into one SQLite database (`pr-watch.db`
  in the state folder, WAL). Since 2026-10-29 only prw opens it ("The Rust plan's choices"). Every move is one
  transaction, an update names the fields it changes and leaves the rest. Cleanup is a delete, the health check a query.
  New state goes there from now on, first the state machine's tables (step 4's part 0). The other JSON state files move
  after step 6, planned whole like the move-outs. Logs stay text files for people. State machine: each check sends the
  whole current picture of a PR or ticket (every fact, not only what changed). The state acts now on what its row lets
  it. When its owner's job ends, the owner reads the picture as it is then. No list of past facts is kept, so one lost
  message cannot strand a key (statecharts and Kubernetes controllers work this way). This replaces "kept events wait in
  order". Logs: every writer writes through Python's logging (WatchedFileHandler, which follows a moved file; the dev
  side the same in its own code). Once a day one step renames each log to `archive/<name>-YYYY-MM-DD.log.gz` and deletes
  the days past "Keep logs for N days". This is the logrotate way, because many processes write the same log, and
  Python's own midnight rotation is for one process only. A session's own logs are not rotated. They go with the
  session's folder N days after it ended. This replaces the daily tar.gz. Not an option: GitHub's auto-merge, update
  branch, merge queue or any repo setting; PR Watch keeps its own rebase and merge.

  Why: the maintainer, 2026-10-29: "seems like I'm reinventing the bicycle architecture/design-wise ... is there
  something we can reuse, that is tested with time, that we can apply, this is not something extremely unusual we are
  developing after all", then "yes to 1, 2 and 3" (SQLite for state, the whole picture each check, Python's logging); on
  GitHub: "we can't change github settings, repo admins are non existent for all intents and purposes, we can't even
  enable the delete merged branch option, we hand to make an workaround with a github action". Found: 37 JSON state
  files and 29 lock files in ~/.pr-watch, 170 code files that read log text, and no use of Python's logging. 69 code
  files write actions.log from many processes. API-4664 stayed a week in PR open over one lost "done".
  Then (2026-11-09 16:35) the maintainer picked "Yes, no outbox (Recommended)". The door is the outbox. A write that
  waits is a state of its owner's machine. There is no second table of writes and no relay beside the check's act step.
  See "No outbox: the door is the outbox, and a write that waits is a state of its owner's machine".

- **The state machines get typed edges first, then a PR type and a ticket type (2026-11-07).** First the edges. Each
  machine's messages become enums, its door is the only way to write a state, and a test ties every row to a sender.
  Then a `Pr` and a `Ticket` type hold their data and state, with their actions as methods. Two traits are shared, the
  machine and the job. There is no trait per action, since a trait with one user is extra code. A rule such as "no plan
  session while someone is on the ticket" sits on the state it guards. The door checks it on every move in and parks a
  move that fails it. Typestate and state machine crates are out. The state lives in SQLite and comes back as text, and
  the table plus the door is the tested pattern here. Why: the misses came from the edges. A row had no sender, and
  Fixing sat over an hour. A sender had no guard, twice, on 11-03 and 11-05. The maintainer, 2026-11-07 23:35, "B then
  C, A" (topic structs-and-traits). Built 2026-11-09: `Call::send` is the one way in, and a state keeps its rule in
  `TableDef::rule`. A check that keeps a ticket or a PR out of a state goes there, never on one sender.
  Then (2026-11-09 15:41) the maintainer picked "Yes, enum + links() (Recommended)". The state is an enum whose
  `links(self)` is an exhaustive match, held in a `Machine` struct, and the door's table is built from it. `Machine` is
  a struct, not a trait, and the four text tables (`item`, `question`, `sessions`, `pass`) get typed events. See "The
  code is one tree of types under `App`; each job has one owner".
  Then (2026-11-12 11:39): one function says a key is late, on the awake clock. The check and Health's Late rule both
  call it. Health's own skip for In review, its own Auto-fix rule and its wall clock go. So does the second copy of
  Finishing's 2 hours. A session's Starting and Idle count awake time too, since they call the table's `overdue`. The
  awake clock stays in the memory of `prw serve`, so a `prw health` typed in a terminal knows no sleep. Why: Health and
  the check could disagree about one key. After the Mac slept, Health counted the sleep and the check did not. The
  maintainer, 11:39: "workflow-duplications - your picks", on [workflow-duplications-2]. Built by part 2 of
  `state-limits-watch` (topic workflow-duplications).
  Then (2026-11-12 11:39): Held is a wait with the reason "you set it aside", and it never reminds. The page says one
  word for it, Quiet. The button says "Move to Quiet" and the card says "Quiet by you". The state's id stays `held`. The
  7 Hold rows that no press can send go. Why: the only way into Held is Move to Quiet on a teammate's PR, and such a PR
  is In review or Waits for GitHub. So the rows from the 7 states of your own PR were dead. No real PR could show Held's
  reminder, and the test for it could not pass. The maintainer, 11:39: "workflow-duplications - your picks", on
  [workflow-duplications-4], where the pick was the word Quiet. Built by part 1 of `state-limits-watch` (topic
  workflow-duplications).

- **Code watches long sessions; a model looks only on a sign of trouble (2026-11-08).** Each minute, code reads every
  long session's beats, the tool calls the PostToolUse hook stamps. Every 10 minutes it writes a progress line to the
  session's capped watch log. On a sign, such as silence over 15 minutes, a refusal loop or a state past its limit,
  code nudges the session once. With no progress 10 minutes later, a fresh Sonnet session reads the watch log. It
  picks leave, tell, close and resume, or Your call. The app makes the move, at most 3 times a session in
  12 hours. A PR's clocks count from the owner's last beat. Why: in two weeks every stuck case left a sign code can
  read, and none needed a model to see it. A timer costs about 0.5 % of the week a weekday, a sign under 0.02 %. The
  maintainer picked "Only on a sign" (topic session-watch).
  Then (2026-11-11): built as one change with two fixes. The silence limit is 15 awake minutes. The five signs are
  these. Silence. A refusal then a Stop with work open (and three refusals in a row). A question nobody answers. A loop
  (the same call and result 4 times, the same error 3, two calls in turn 6). A review still running 10 minutes after its
  pass. The words are `prw watch log|note|tell|close|resume`, in a guard kind of their own, `watch`.
  A close sends the PR or the ticket's step to Your call, and so does a resume of a session already restarted. A
  keep-going message of the last 10 minutes counts as the one message. The watch sends a session two messages a start,
  and a sign gets one look. A review on Opus is told to keep going like a ticket's session. It is no longer ended
  while a message may come (the idle notice sets `idle`, which the nudge now counts as a stop). A park counts awake
  time, never sleep or pause.
  Then (2026-11-11 21:35): the app cannot foresee every case, so it is built in two layers. The state tables are
  proven complete by a test. In it every state has an owner, a time limit and a way out. Everything not foreseen falls
  to one catch-all, which is this watch made wider, not a second orchestrator. A state past its limit is first read
  again from the world (the folder, GitHub, the sessions) and corrected. If it still does not move, the model picks
  one move from a short list the app makes. Else the card goes to Your call with the true reason. Why: on
  2026-11-11 seven bugs kept orders #195 and #196 from moving. None was a missing state; each time the kept state
  and the world disagreed, and nothing acted on it. The maintainer: "state machine always moves towards something,
  if it doesn't, something is wrong and has to be fixed", then "Yes, widen the watch (Recommended)" on [doctor-1]
  and [doctor-2]. Layer 1 is built by part 1 of `state-limits-watch`: `TableDef::check` fails a state with no limit, no
  owner or a limit that sends no move. Layer 2 is built by parts 3 to 6 of `state-limits-watch`; the idle sign is
  part 7 (topic doctor).
  Then (2026-11-12): a session leaves the state it owns in two ways only. It reports a result, and the table picks
  the next state with no model. Or it goes idle with no result. That is a result too, and the watch's Sonnet session
  picks the next move. So idle with no result is a sixth sign. "Your task still has open items" goes after 2 idle
  minutes, to a session of any kind on any model. The watch looks 10 awake minutes later if nothing moved. An idle
  session with no result is no longer closed at 30 minutes with nobody looking. A session never sits idle waiting
  for the app. It reports and ends its turn. Why: on 2026-11-11 at 17:16 the fix session of orders #195 sat idle
  and said it waits for PR Watch. The app waited for the folder that session held. The maintainer, 03:42: "a
  state machine starts a state/session like review, fix or conflict, the session always notifies the state machine
  step about any results, if it is idle for some time, that's a result as well, it then gets analyzed by a session
  of some sort and the next appropriate step/state stars working", and "if the state machine session sent a
  notification about it's result, then the next appropriate step/stage starts automatically, without analyzing the
  result of the previous one". At 11:21, "your picks on earlier questions" on [doctor-6] and [doctor-7], the times.
  Built 2026-11-16, part 7 of the app item `state-limits-watch`: the sixth sign is `idle-open`, and an idle session
  with work open is held (not closed, its pass not ended) until the watch told it and looked.
  Then (2026-11-12 11:39): the watch is the one sender of "Your task still has open items". Both `goon.rs` files
  go, and the notes `reviewgoon` and `ticketgoon` go with them. The watch's list of what is open takes the review's
  step names. It keeps every case where no message is owed today. The check that ends an idle pass asks the watch
  whether a message may still come. One note counts the 2 messages a start. Why: three senders each had their own
  list and their own count. With the Opus test gone they would hold one rule at the same 2 idle minutes. The
  maintainer, 11:39: "workflow-duplications - your picks", on [workflow-duplications-3]. Built 2026-11-16, part 7 of
  the app item `state-limits-watch` (topic workflow-duplications): the one list is `owed.rs` in the sessions crate.

- **PR Watch's backend is rebuilt in Rust beside the old app and switched in one go; every part becomes a `prw`
  subcommand (2026-10-29; one piece at a time until that evening).** The maintainer's word reopens "PR Watch stays
  Python" (2026-10-13) and ends the `prw` trial (2026-10-19). The backend moves to Rust. A lane of its own moves one
  piece per item. The lane is `rust`, with its queue folder, runner and dev board card, and a quarter of each week. A
  piece is one of the 33 `pr-watch-ctl.sh` commands, one of about 60 dashboard routes, a step of the check, or the state
  machine. The piece becomes a subcommand of the one binary `prw` (`crates/`). Its Python caller switches to it, and the
  Python code goes in the same item, so the app works after every item. Each item first writes a test that drives the
  piece from outside and passes on the Python. The Rust must then pass it. Its spec is its DECISIONS entries and docs,
  with the Python as reference. The Rust keeps ARCHITECTURE.md's layers (core adapters with stand-ins for tests,
  features, the top that wires). It keeps the test rules too (no cap, coverage aims at 100 %). States and events are
  enums the compiler checks case by case. New big parts are written in Rust from the start. First comes the state
  machine and its SQLite store (the spec's step 4, moved out of Bugs into the lane). Fixes users need now stay in Python
  while their piece is Python. The window (Swift) and the page (dashboard JS) stay. The stack agreed on 2026-10-13 for
  them (Tauri, the page in Preact TSX built by Vite) is decided when the backend is done.
  Then (2026-10-29, later that night): decided now, Windows and Linux too, so the window moves to Tauri ("PR Watch runs
  on Windows, Linux and macOS").
  Cargo is called by its path (`$HOME/.cargo/bin/cargo`, as bin/build-app.sh does), never through PATH.

  Why: the maintainer, 2026-10-29: "I imagine migrating the backend to rust will consume all the usage in the
  world... I love rust though". Next, "consider a plain rewrite, given that many decisions re already recorded, and also
  another queue in QUEUES that gradually migrates the app, working with binaries instead of python", then "yes to all
  four" (a migration lane instead of a plain rewrite; step 4 written in Rust; a quarter of each week; Rust installed).
  And "rust has channels and cool enums, and Arc<Mutex<T> and shit, all that can be useful for our state machine and
  overall stability". A plain rewrite was set aside because 364 of the 374 test files import the Python code. So no
  test could check a new program, and nothing would ship until the switch. Measured, builds cost about 8 M units per
  1,000 lines. The move is roughly 1 to 2 weeks of a whole week's usage, 4 to 8 weeks at a quarter.
  Then (2026-10-29, evening): the fastest way, with the history of the old app not kept. (1) A Rust item ships when
  cargo fmt, clippy and its tests pass on this Mac. Windows and Linux run once a day on main's head. A red system is a
  log line and a dev board notification. It becomes a fix item only once `QUEUE_FIX_ITEMS` is on (the maintainer: "mac
  first"). A silent one is a line. This replaces "The Rust plan's choices" 7 and 8 for each item. (2)
  Python gets only the fixes you need now. A feature waits for its part in Rust. The queued features are folded
  into Rust items or wait for the switch. The builds' share Python no longer uses goes to the Rust lane. (3) `prw` is
  built beside the old app, not inside it. No Python caller switches to it. It has no Python fallback (`prw serve`
  passing an address to Python, `prw ctl` passing a word to a script). It does not match the old words, log lines,
  exit codes or JSON beyond what the page reads. It has its own empty `pr-watch.db`, and nothing is imported (the old
  JSON state, logs and records stay behind). The plan shrinks from 73 items to about 30 (dev/specs/rust-migration.md).
  (4) The switch is one step, with no run beside the old app first. When the Rust items are done and their tests pass
  on this Mac, one install switches and the old app's LaunchAgent goes. What breaks after it is fixed forward (the
  maintainer, 2026-10-30: "no 3 day side by side run, this is not production code, we are taking risks and moving fast
  and forward as cheap as possible"). (5) The page and the Swift app stay for now. `prw serve`
  serves the page and the JSON its addresses give. The htmx cards and the Tauri window come after the switch, for
  Windows and Linux. The dev board ships first as round 3's mockup on the live read and its buttons. Its Rust chart
  math, dragged panels and formatted Markdown are a second item (tools/board-window-2). The plain rewrite's cost named
  above stays true. The Python tests cannot check `prw`, so each Rust item writes its own outside tests from the spec.
  Nothing checks the whole before the switch. Why: the Rust lane had shipped nothing. Its one item parked on
  "no answer from windows, linux, macos". The maintainer: "historical consistency is not important, what is the fastest
  way to migrate to the new devboard and the new rust backend", then "yes to all five and the split".
  Then (2026-10-30): the test rules' "coverage aims at 100 %" is measured, with no target. It is one end-to-end test per
  item and unit tests only for the state machine and the time math ("The Rust move is ripped off like a bandaid",
  badade290).
  And (5)'s page stays except the setup screens and Settings. The setup item builds them as HTML and CSS with htmx
  before the switch ("The first run is one screen, two when something blocks, and Settings holds the rest").
  Was: one piece per item, with its Python caller switched to `prw` in the same item so the app works after every item.
  The Python was the reference, with the same words and log lines. Every item was green on three systems before it
  shipped. And until 2026-10-30 first `prw` ran read-only beside the old app for a few days, compared with what the
  old app did (GitHub's Scientist). The switch waited for them to agree.

- **The Rust move is ripped off like a bandaid (2026-10-30).** No Python spending until the switch. The tests runner,
  the tests job and the bug runner are paused (Python tests and fixes for code that goes at the switch). A bug the
  maintainer hits is built on their word. The Rust lane builds straight from the spec, with no plan session and no
  review session. It has one end-to-end test per item, which runs `prw` as a program with the fake gh. Unit tests are
  only for the state machine and the time math. Its items push to main with no release and no wait on the other lanes.
  Only the switch releases. The plan's items merge into about 12. Was: about 3 weeks, each Rust item with an Opus plan,
  a review, its own outside tests and a full release. Why: this week's builds cost about 235 M units. Python test fixes
  cost 34 M, Python bug fixes 92 M, plan sessions 60 M. The maintainer, 2026-10-30: "3 weeks is too long, I believe you
  can do better with less usage, what are you testing everything?", then quiz, all four cuts, and "make it quick and
  painless like ripping off a bandaid".
  Then (2026-10-30): one more kind of test. Every irreversible act prw does gets its own outside test, on top of the one
  end-to-end test per item. The acts are a git push with a lease, a rebase's force push, a merge, a GitHub comment or
  review post and a Jira write. The unit tests stay for the state machine and the time math only ("Every irreversible
  act has its own test, and the page's controls are listed before the switch"). The app's own UI after the switch stays
  HTML and CSS (htmx cards in a Tauri window), not native egui. With hot reloading, its changes are made live on the
  real page, with no mockups first. The dev board stays an egui window.
  Why: the maintainer, 2026-10-30: "I like native, and I feel icky about desktop apps being web apps", then quiz
  "Keep htmx + Tauri", "I also like hot reloading, no need for mockups", "egui is too limited, after all CSS and HTML
  are very documented and evolved style-wise".
  Then (2026-11-06): a Rust lane push whose commit changes a file the app ships is released right away, like an app or
  bugs push. It needs no "rust-switch" word. The Rust app is the one people run now (v1.304.0), so "no release, only
  the switch releases" no longer holds for releases. Kept: the cut skips when no shipped file changed, and the
  watchdog's cut 3 h after the newest tag as the backstop. The maintainer picked it on 2026-11-06 (topic
  release-not-cut). Why: a Rust fix sat unreleased until the 3 h cut, though nothing in a release step spends Claude
  usage.
  Then (2026-11-07, 22:37). The watchdog cuts 1 h after the newest tag, not 3 h, so a hand push goes out within
  about an hour. The Settings commits of 02:22 to 03:33 that night went out only with the 03:52 app push. A fix
  session inside a ship runs while the usage gate is shut, and only the start of a new build waits on the gate. A held
  fix would leave a paid build unshipped for hours, and one fix costs under 0.02 % of the week. The maintainer, "yes
  both" (topic release-not-cut).

- **Rust for everything but UI (2026-10-30).** PR Watch's backend and its dev tools are Rust. JavaScript or
  TypeScript stays only for UI, the page and the Claude Code plugin behind /devboard (Claude Code loads only
  JavaScript plugins). No Python after the switch. No shell scripts, because they do not run on Windows. Each becomes a
  `prw` command, or a command of the dev tools. Order: the app first. Its Rust items take the shell scripts that ship
  with it (install, uninstall, bin/, the skills' scripts) as `prw` commands. The dev tools (the runner, run-queue.sh,
  setup, the git hooks) move right after the switch, in a plan of their own. The board's reader goes to Rust now, as
  decided the day before (tools/board-reader-rust). Sizes that day: Python 77,000 lines and 107,000 lines of tests.
  The dev tools' TypeScript is about 73,000 lines with its tests. There are 30 shell scripts, 3,300 lines. Why: the
  maintainer, 2026-10-30: "no JS/typescript except UI, no python, just rust for backend, btw shell scripts are not
  cross-platform,
  gotta use rust there I think as well", then quiz "App first, then dev tools".
  Then (2026-11-05): the /devboard plugin is gone. The one TypeScript allowed outside the page is the settle mod.
  Its 20 or so lines run /clear and "resume" inside Claude Code, which loads only JavaScript mods. Rust decides
  when, and the mod only calls Claude Code. Why: quiz "Now, in tools", on the cut message ("Chats settle by
  topic, not by size").
  Then (2026-11-06, 12:55): the ticket board plugin moves its logic (reading Jira, syncing, sorting) to `prw` commands.
  Its pane and the hooks Claude Code must load stay JavaScript. See "The empty Rust lane first clears the way for the
  Python's end".
  Then (2026-11-06, 13:16): a second TypeScript exception, the mode band. A local mod outside the repo, in
  `~/Workspace/mods/mode-indicator`, shows the dev mode as buttons above the prompt. It adds the no-turn commands
  mode-off, mode-remote, mode-night and mode-backpack. It reads `~/.pr-watch/dev-mode.json` and calls `mode.sh set`.
  The mode skill stays the way to set it from the phone. The mod is local only, like `mode.sh`, and ships with
  nothing. Why: the maintainer said yes at 13:16 to option 3 of the topic "mode-indicator". Claude Code loads only
  JavaScript or TypeScript mods.
  Then (2026-11-07): Off in the pr-watch chat also runs "/mode off" from remote, night or backpack, as the settle
  mod runs /clear. So the chat reads the notes of the ended mode back. The other three buttons stay no-turn. The
  resume after a clear also names the mode, its notes file and that no quiz is asked. Why: the maintainer turned
  night mode off at 11:44 and no recap came. They said: "worth adding hooks for messages from the mod, when off -
  recap" and "you already know how to send commands and messages from the mod".

- **The Rust plan's last calls (2026-10-30).** (1) Four new crates are reqwest with rustls (Jira and the usage read over
  HTTPS). The other three are chrono (local time, for the working hours and the reminders), qrcode (the phone's code)
  and sha2 (an update's SHA-256). On crates.io that day: reqwest 853 M downloads, rustls 1.06 B, chrono 928 M, sha2 1.14
  B. qrcode has 24 M, with no release since July 2024 (a finished crate, because QR codes do not change). jiff was set
  aside because it is younger, still 0.2. (2) At the switch, your open PRs' heads count as reviewed. prw starts with its
  empty db and does not review them again. The maintainer reviews one by hand if needed. (3) Setup's Import is not
  ported. It copied, at the first setup, the config.json of another copy running from a git checkout on the same Mac.
  prw reads the same config.json in the same folder, and a new user has no other copy. Why: the maintainer, 2026-10-30:
  "looks good on crates", on the heads, "ok, I can manually review if needed", and "drop import".

- **The first run is one screen, two when something blocks, and Settings holds the rest; the Rust setup item builds both
  (2026-10-30).** Today's 5-step setup (Check, You & repos, Options, Extras, Install, with 7 clicks, 18 settings and
  about 1,020 words before the first check) is never ported. Screen 1 appears only when something blocks. It shows what
  is missing, with its fix. The rows are git, the GitHub CLI and GitHub's sign-in (by a device code PR Watch shows).
  Claude Code and Docker are optional rows. Screen 2 is for everyone. It has your repos, ticked where you opened or
  reviewed a PR in the last 90 days. When there are none, nothing is ticked, with the search. It also has a search over
  all your repos, Add owner/name, the Automatic review switch and Start watching. The end says the first check passed
  and has "Later, when you want them" links that open Settings at Jira, Usage, Claude Code and Updates. Every other
  setting keeps its default. Settings keeps its 14 sections, and 38 settings show first (49 once Jira is connected).
  The rest sit under each section's Advanced, one click (Reviews have 3 shown and 28 under Advanced). Today, 99 settings
  show, a section at a time. Search, a link to a setting, a field that fails its check and the tour open the fold. The
  Jira work email and token move into Settings › Jira, with Test. The review skills, the ticket-workflow skill, the
  waiting-PRs hook and the ticket board move into Settings › Claude Code. It is built in the Rust setup item
  (rust-install) as HTML and CSS with htmx. It follows the pictures in dev/mockups/setup-lighter (branch
  mockup/setup-lighter, ce87e96c4). There are no new mockups. The two bugs of the old setup wait for it, with no fix in
  Python. Its Extras said "change later in Settings" about the skills, the ticket board and the Jira token. Settings
  did not have these. And My tickets' "Connect Jira" landed on a Settings › Jira with no token field. For these pages
  it changes "htmx cards and the Tauri window come after the switch" and "its Preact part goes in the same item". These
  words are in the Rust entry and "The page moves to htmx". The old setup page and the old Settings dialog go at the
  switch, because the old app still reads them. Why: the maintainer, 2026-10-29: "also need to reduce friction in setup
  process and settings, for new users, some of it may be overwhelming"; 2026-10-30, on where to build it, quiz: "Rust
  setup item" (not a Python change first). Was: the 5-step setup page and Settings with all 99 settings shown, a section
  at a time.
  Then (2026-11-02): the Rust Settings item builds Your instructions in Claude Code and the grey lines behind a "?"
  (the Thens of 2026-10-27 and 2026-10-29), not as the pictures draw them. Why: the maintainer, quiz 2026-11-02: "Fold
  both".

- **Every script that ships with the app becomes a `prw` command, the skills' Python helpers too; `watch-events.sh` goes
  (2026-10-30).** Each shell script of the app becomes a `prw` command. These are install.sh and uninstall.sh. The rest
  are Install PR Watch.command, the words of bin/pr-watch-ctl.sh, bin/session-start.sh and the skills' config.sh. The
  skills' refs.sh and jira-*.sh are the last two. Each Python helper of the skills (the seven jira-*.py,
  writing-std's check.py and the five scripts of its references/) becomes one too. Each is built in the Rust
  item that owns its work, by the table in dev/specs/rust-migration.md ("The shell scripts"). A skill that called a
  script calls the command, and the shipped skills hold no `.sh` and no `.py` file (rust-install's test checks it).
  `bin/watch-events.sh` goes with no replacement. prw starts every review session itself, in a host. So a session you
  opened has no use for the fallback that followed the events and armed a Monitor. The dev tools' scripts are the next
  plan's. Why: "Rust for everything but UI" (4b132707e) rules out shell and Python, and Windows has neither by default.
  Then (2026-10-30): writing-std's reference fetcher (the five scripts of its references/) is a dev tool, not a `prw`
  command. Only the maintainer runs it, so it moves with the dev tools (devtools-rust). `prw writing check` stays. Was:
  the five scripts were `prw writing fetch` in rust-install.

- **`prw serve` takes its saved port again after a restart, a Quit or an update (2026-10-30).** The page keeps its own
  small state in the browser's localStorage (the open tab, folded bands, unsent chat text, the theme's copy, the tour's
  place). The browser files that per address, port included, so a new port would lose it. So `prw serve` binds the port
  it saved, waiting up to 10 s for the old process to let it go. The first start picks a free port and saves it. A saved
  port still taken after the wait stops it with one line naming the port. Today's app does the same (dashboard/server.py
  `bind()`: "a page's theme and storage belong to its port"). The app's data stays in pr-watch.db, not in the browser.
  Why: the maintainer, 2026-10-30: "how should we store app state between restarts".
  Then (2026-10-30): the page's small memory moves into pr-watch.db ("The page's small memory lives in pr-watch.db, not
  in the browser"). So the port is kept for the phone's address instead (same Wi-Fi, at that port), and a new port
  would break it. The old page, until its cards move to htmx, still files its localStorage per port. Was: the port
  protected the page's localStorage.

- **The pages' templates are minijinja's, read from files while developing and packed into the binary in a release
  (2026-10-30).** The setup screens, Settings and, after the switch, every htmx card are minijinja templates (Jinja
  syntax, `.html` files, every value escaped). A debug build reads the files at run time through minijinja-autoreload
  and builds the environment again when one changes. tower-livereload reloads the open page by itself, so an HTML change
  shows on the real page with no rebuild and no restart. A release packs the same files into the binary
  (minijinja-embed) and watches nothing. Undefined names fail (strict undefined), so the end-to-end test that renders
  every page catches a typo. That is the check askama made when the code compiled, moved to a test. The crates, from
  crates.io that day, are minijinja, minijinja-autoreload and minijinja-embed 2.24.0 (the 2.x line since 2024-04-28).
  3.0 is three weeks old, and its autoreload crate is still an alpha. Also tower-livereload 0.10.3
  (dev/specs/rust-migration.md, "Crates"). It replaces askama 0.16.1 ("The page moves to htmx, card by card"). askama
  compiles the templates into prw, so each HTML change needs a rebuild and a restart. So "with hot reloading, its
  changes are made live on the real page" ("The Rust move is ripped off like a bandaid", badade290) would not hold.
  minijinja reads them at run time, like Thymeleaf.
  Why: the maintainer, 2026-10-30, quiz on the templates: "minijinja (Recommended)", after "I also like hot reloading,
  no need for mockups".

- **The page's small memory lives in pr-watch.db, not in the browser (2026-10-30).** Which sections are folded
  (Settings' Advanced folds included), the open tab and unsent chat text are rows of one small table, `memory`, in
  pr-watch.db. They are not in the browser's localStorage. An htmx request sets a row (a fold's toggle sends one). prw
  renders each section already folded or open, so the page paints right on load. Remembering needs no script of ours.
  htmx is the only JavaScript file that touches it. Known trade-off: the phone and the Mac share the same folds.
  "`prw serve`
  takes its saved port again" stays, now for the phone's address (same Wi-Fi, at that port) and no longer for
  localStorage. The old page, until its cards move to htmx, keeps its own state in localStorage. It is built in
  rust-install (dev/specs/rust-migration.md, "The store").
  Why: the maintainer, 2026-10-30, quiz: "In pr-watch.db (Recommended)"; no JavaScript of ours for it and no flicker on
  load.

- **Every irreversible act has its own test, and the page's controls are listed before the switch (2026-10-30).** Two
  cheap safety nets for the Rust move. (1) Every irreversible act prw does gets its own outside test, on top of the
  one end-to-end test per item. The acts, one by one. A git push with a lease (it refuses when a teammate's commit is on
  the branch). A rebase's force push. A merge (refused while a required check is red or a review asks for changes). A
  GitHub comment or review post (never an approval where the rules say comments only). A Jira write (a comment, a
  move). Each test sits in the item that does the act (rust-pr-actions, rust-reviews, rust-tickets, and rust-chat for
  the New ticket chat's Create). It runs `prw` as a program, with real git on temp bare remotes and the fake gh and fake
  Jira. See dev/specs/rust-migration.md, rule 4 and "Tests". (2) Before the switch, one agent pass lists every control
  of today's page, card by card. These are buttons, switches, inputs, menus and links, from dashboard/ and its routes.
  It checks each one in prw. A control prw lacks becomes a line in rust-switch's checklist and is built before the
  switch. It is a list read against the code, not a run beside the old app (rust-switch; the spec's "The switch").
  Why: the maintainer, 2026-10-30, after asking for "good and questionable decisions", answered a quiz, "Which cheap
  safety nets go into the Rust plan?", with "Test each irreversible act (Recommended)" and "Controls list before switch
  (Recommended)". The list answers a loss found by chance that day. The board's move to the egui window (25eb5cbb0)
  silently lost the usage number boxes.
  Skipped: a third proposal, "switch with the writes off, one turned on per day" (Auto-push, Auto-merge and automatic
  reviews off at the switch), got "Skip it". So did a smaller version, three switches off for one day. Why: "the one
  switch per day on is going to impact my work, if the auto-review is off or something, do I have to do it manually? how
  many switches and how many days?" The rule stays "The Rust move is ripped off like a bandaid": cheap, fast, fixed
  forward.

- **The old app's files stay until the first update after the switch, and prw's history starts empty (2026-10-30).**
  The switch release deletes nothing of the old app. Its LaunchAgent goes. Its JSON state, logs, records and leftovers
  stay where they are. The first update after the switch deletes them, once. It runs on the first start of a prw newer
  than the one that did the switch. So it works whichever release first carries the code. That is the rust-old-files
  item, in the rust lane after rust-switch; its list holds 93 names. Until that update, going back to the previous
  release works: its Install writes its LaunchAgent again and finds its old state where prw left it.
  After it there is nothing to go back to. prw's history starts empty: a fresh `pr-watch.db`, and nothing is read
  from the old JSON state. Then (2026-10-30): the switch carries over what you set per PR, once, into `pr-watch.db`.
  That is wait marks, each PR's Auto-fix and Auto-push, and final marks on findings (quiz "Carry them over"). Only
  history starts empty. prw reads presets, looks, the phone setting and Your instructions in place, and keeps the
  clones at `<state folder>/checkouts/<repo>`. rust-old-files deletes the old files only after that copy. The switch
  release's What's new says that older history stays in the old app's logs until that update. Never deleted:
  `config.json` and its `.bak`, `pr-watch.db`, the Jira token, your skills and their edits, and a worktree that holds
  work.
  Why: the maintainer, 2026-10-30, quiz "a new update with no perceivable change": "At the next update" and "Start
  empty". The first keeps the way back open while the switch is new, and the switch itself takes nothing away. The
  second needs no import to write and test. It follows "historical consistency is not important" (2026-10-29, in
  "PR Watch's backend is rebuilt in Rust beside the old app and switched in one go", whose evening Then says the old
  JSON state, logs and records stay behind).

- **prw updates itself from a zip of the app, installs at once also while sessions work, and merges the skills with git (2026-10-31).**
  The release check reads `gh api repos/<owner>/<name>/releases` with gh's login (the repos are private). A release is
  an update once a `*.zip` of the app and its `<name>.zip.sha256` are attached. The old app's DMG is not read. It needs
  `hdiutil`, which only the Mac has. A zip unpacks the same everywhere, and a test can build one. Update downloads both
  with `gh release download`, checks the SHA-256, and unpacks the zip beside the app. It verifies the signature on macOS
  (`codesign --verify --deep --strict`, by the same team when this app has a Developer ID) and compares the VERSION
  inside. Then it swaps the two folders between two checks (it waits up to 5 minutes for a running check, else changes
  nothing). After that the skills merge, the old app goes and one line is written in actions.log. A git checkout
  fast-forwards to the newest wanted tag; local changes or local commits that are not in the tag refuse it. A failed
  step changes nothing and goes to Errors with what to do. Was: every release changes the `prw` that sessions call, so
  a session that starts or works is a job an update waits for. Update asks first (`ask`). The automatic update waits
  (`wait`, said in `autoWait`). Or Update installs while the sessions go on with the new prw (`finish`) or ends them
  first (`stop`) (replaced on 2026-11-05, see Then). This replaces "An update waits only when it changes what a
  running job uses" at the switch (no job files, no kept copy of the old one).
  The automatic update tries a release once. A try that may pass by itself (a download, a check of the archive) comes
  again after 30 minutes. `prw serve` takes a turn every minute (the look when `update_check_interval` is due and at
  its start, then the automatic update between checks). The notification stays quiet outside the working hours. The
  installed skills merge with `git merge-file` against `skills-base/`. A file you did not touch takes the release's
  text. One both changed on different lines is merged. One both changed on the same lines keeps yours active, with the
  release's next to it as `<file>.new`. It is said once per file and release in Errors. Not ported: the 5-minute quick
  look with the release list's ETag and the kept copy of the old files for running jobs. Also not ported: a checkout's
  edited skill files.
  Open: the release tooling must attach the zip and its `.sha256` (a tools item at the switch).
  Why: item rust-first-run-settings-and-install, part 7 ("the app must bring its own next release"; spec "What differs
  per system", the updater), with the maintainer's "No releases, bigger items" and "One end-to-end test each".
  Then (2026-11-05): the automatic update and Update now both install at once, as `finish` did, also while sessions
  start or work. The sessions go on and call the new `prw`. The ask, the wait for sessions, `autoWait`'s job list,
  `stop` and the `--jobs` flag go. Kept: the wait of up to 5 minutes for a running check, and the refusals for local
  changes and own commits. A session keeps its commands because the new version still understands them. A test
  (`crates/prw/tests/testsuite/sessions.rs`, block `session_surface`, its fixture `shapes/session_surface.txt`) holds
  every word and flag `prw guard words <kind>` lists. It also holds every `prw` form the shipped prompts and skills
  name. It fails a release that removes or renames one. Taking one away is a conscious edit of the fixture. Why: the
  maintainer, 2026-11-05: "why do running sessions prevent app update? can't the app pick up sessions after update?
  don't sessions run in another process?", then the quiz pick "A: update anyway (Recommended)".
  Then (2026-11-05): the skill merge never skips a skill silently. A skill the release renamed (the table `RENAMED` in
  `skills.rs`, now ticket-workflow to prw-ticket-workflow) carries its base along. `skills-base/<old>` becomes
  `skills-base/<new>` when the release ships the new name and not the old, then the usual three-way merge runs. A skill
  with an installed copy and no base is kept as yours, counted in "kept as yours" and named in actions.log. Why:
  v1.293.0 renamed the folder; the base stayed under the old name, so two updates merged nothing and said
  "0 kept as yours". `prw update skills` runs the same step on its own (the update that carries a fix still merges with
  the old code). A `~/.claude/skills/ticket-workflow` of your own is never touched.

- **PR Watch runs on Windows, Linux and macOS; the move to Rust makes it so (2026-10-29).** The maintainer's main
  machine is Windows. From now on every Rust piece builds and passes its tests on all three systems, and no new
  macOS-only code is written. What differs per system sits behind one core adapter each, with a stand-in for tests.
  That is a session's terminal, starting at login, notifications, the state folder's place, the updater and watching
  files. The window moves to Tauri (the stack agreed on 2026-10-13). It uses the system's own web view, with the menu
  bar on the Mac and the tray on Windows and Linux. The page is in Preact TSX built by Vite. Tauri replaces the Swift
  app. Then (2026-10-29): the page moves to htmx instead, card by card ("The page moves to htmx, card by card").
  Windows and Linux work once the backend's Python and the Swift app are gone; the order is in
  dev/specs/rust-migration.md.
  Then (2026-10-30): the order after the switch is first the Rust done right (the best code, fast, no leaks). Then comes
  Windows (the Windows PC runner included). Neither starts now; the Rust lane keeps its bandaid pace until the switch.
  On the Rust done right's list is how prw reads its words. Until the switch it stays the hand-written parser
  (`core/src/wire.rs`, 145 lines on 2026-10-30, about 80 flags; the spec's "Not taken: clap"). Then: past about 300
  lines, or with no `--help`, it moves to clap's derive. That gives help, errors and completions, a longer build and
  about 0.5 to 1 MB more. Else it uses lexopt under our own parser (one small crate, no others; it handles `--x=y`,
  `-abc`, `--`). The maintainer, 2026-10-30: "I was about to suggest using clap, but it seems like a heavy library",
  then "yes, add it". Between the Rust done right and Windows, PR Watch runs more than one AI coding provider, each by
  its subscription or an API key. It uses ACP (Agent Client Protocol, the open standard T3 Code and Zed use). Claude
  goes through claude-agent-acp, Antigravity through Google's own ACP agent, and Codex, Gemini CLI or others from the
  ACP Registry. prw becomes the ACP client. Sessions run headless, so `prw attach` and the session's screen show its
  messages instead of a terminal. The guard answers each tool's permission request by the job's rules, the same for
  every provider. The skills go with the task as text or through AGENTS.md. Each provider has its own usage limit, in a
  fallback order (Claude, then Antigravity, then an API key with a spending cap). It replaces the session layer
  rust-sessions built (prw host and attach on a terminal). Nothing of it starts before the switch. The maintainer,
  2026-10-30: "would be nice to have pr watch support multiple ai coding providers subscription and api", then
  "agreed" to after the Rust done right and before Windows.
  Then (2026-11-12, the dev chat, the maintainer remote): Claude stays on its own `claude` binary when ACP comes.
  Only the other providers go through ACP. Was: Claude through claude-agent-acp. Why: Anthropic's page, read
  2026-11-10, allows a subscription only in the unmodified Claude Code binary, and tells Agent SDK users to use an API
  key. The adapter wraps the SDK. This changes back once Anthropic allows the SDK path for a subscription in writing.
  The cost is two session layers side by side until then. Nothing of it starts before the switch, so the maintainer
  may undo it with a word.
  Why: the maintainer, 2026-10-30: "let's not rush here with too many goals at once, I want a good rust backend, we
  still need to make sure it's best possible code, most performant and optimized, and leak free", "it was meant for
  later and to be done right", "the rust done right is later as well as windows, but before windows".

  Why: the maintainer, 2026-10-29: "no not macos only, I want it to work on windows and linux as well, my main machine
  is windows, and rust is cross-platform, so I want to take advantage of that". It replaces "pr-watch is macOS-only"
  (the desktop app's entry) and the window part of "PR Watch moves to Rust one piece at a time".

- **The page moves to htmx, card by card: Rust renders each card's HTML and the page swaps it in (2026-10-29).** As a
  route moves to Rust (`prw`, axum), it returns the HTML of its card or part. It is rendered from the same state and
  enums the state machine keeps. The templates are minijinja's (read from files while developing, packed into the
  binary in a release). The page asks for it and swaps it in with htmx (one file, vendored as Preact is today, so no
  build step). The Preact part it replaces goes in the same item. Small islands stay JavaScript: the session terminals
  (xterm.js), charts, drag and drop. Then (2026-10-29): no terminal island. The page only watches sessions, as HTML
  ("Sessions run in `prw host` and open in your own terminal"). The page stays a web page, so Tauri shows it on all
  three systems and the phone keeps working. This replaces "the page in Preact TSX built by Vite" (2026-10-13, and "PR
  Watch runs on Windows, Linux and macOS").

  Why: the maintainer, 2026-10-29, after Tauri, Dioxus and Slint were compared: "also there's HTMLX in rust I think",
  then "htmx, card by card". No display logic written twice (the repo already moved the "ready" lines server-side for
  that, bin/myprs/ready.py). The page moves with its routes instead of in a second project. No build step.
  Then (2026-10-30): the first pages are the setup screens and Settings, built in rust-install before the switch. Their
  old parts (setup.html, the Settings dialog) go at the switch, not in the same item, because the old app still reads
  them. See "The first run is one screen, two when something blocks, and Settings holds the rest".
  Then (2026-10-30): the templates are minijinja's, read from files while developing, not askama's, which compiles them
  into prw ("The pages' templates are minijinja's, read from files while developing and packed into the binary in a
  release"). Was: templates checked when the code compiles (askama).
  Then (2026-11-07): the card moves start after the session screen, the My PRs card first, since five waiting look
  items belong to it. The fifteen later items marked for their card's htmx move come back with their card. Why: quiz
  pick, 2026-11-07 02:11, "Yes, My PRs first (Recommended)".
  Then (2026-11-12): the My PRs card moves in six parts, its state first. `prw` works out each card's state
  (`myPrs[].mineState` in `/api/status`), and the page only reads it. Then come the band and the closed row by htmx,
  and the opened card's parts. Last come the ticket groups, the merged list and the tour's sample. Why: about 25 page
  parts draw the card and seven chained page functions work out its state, more than one build can move.
  Then (2026-11-12): until a card's last page part goes, the page puts the HTML `prw` answers in place itself. It asks
  with `api.html` and draws with `inPlace.put`, and no htmx attribute asks for the card yet. The part that moves the
  card's last page part gives htmx the swap, which for My PRs is part 9. A card's fold is a row of the `memory` table
  from the first part that draws its row (`fold.mine.<repo>#<number>`). Why: page parts still sit in the opened card.
  An htmx swap makes every node new, so their scroll and typed text would reset (`dashboard/ui/inplace/inplace.js`).
  Then (2026-11-14): nine parts. Part 4 is cut in four. They are the fold's rows, what a finding and a comment open to,
  what the other rows open to, and the Review row. The fold's own folds are kept in `memory` too, as
  `fold.mine.<repo>#<n> <part>`. A finding's fix fold is kept the same way, as `fix <head> <id>`. A fix closed on one
  review's head does not close the next review's. Why: the fold's rows alone take the ready check, the items, their
  owners and their clocks over from the page.

- **Sessions run in `prw host` and open in your own terminal with `prw attach`; tmux goes; the page only watches
  (2026-10-29).** Each Claude session PR Watch starts runs in a small `prw host <id>` process that holds its hidden
  terminal (the portable-pty library from the WezTerm project). It is ConPTY on Windows and a pseudo-terminal on macOS
  and Linux. It keeps running with no window open and through PR Watch's updates. It ends when its job is done and comes
  back with its memory (`claude --resume`) when needed. There is one Claude process per session. `prw attach <id>`
  connects any terminal to it, live, mid-step and typing included. Closing the window detaches, and the session goes
  on. `prw sessions` lists them. Open terminal (on the computer, not the phone) starts the terminal named in Settings ›
  Terminal, running `prw attach <id>`. The default is Windows Terminal on Windows, Terminal on macOS and the system's
  default on Linux. Or use any terminal by its command (PowerShell, Ghostty, WezTerm, kitty ...). The page only watches.
  Rust renders a session's screen as HTML and htmx refreshes it every 2 s, on the computer and the phone. xterm.js, the
  page's terminal (bin/terminal/, POST /api/terminal/open) and keys sent through the page go. The token and Origin rules
  for typing in the page go with them. Claude Code's hooks report to prw (Stop, Notification, SessionEnd, the PreToolUse
  guard), and a state's time limit catches a session that stalls. This is the app's sessions; the dev tools' runners are
  decided apart.

  Why: the maintainer, 2026-10-29: "what if we drop the idea of in app terminals? when opening a terminal open the
  native terminal (or the terminal by choice in settings) window with the session", "and I could open a terminal in
  let's say powershell on windows?", then "go, replace tmux with prw host and attach". tmux has no Windows build, and
  the maintainer's main machine is Windows; one way on all three systems instead of two.

- **What people see is named PR Watch and PR Watch Session; `prw` stays the command you type (2026-10-29).** The app's
  process is "PR Watch" (Tauri names it after the product). Each session host runs as "PR Watch Session" (on Linux
  `pr-watch-session`, by its naming rules). So Task Manager and Activity Monitor show one entry per working session.
  Each entry reads as part of PR Watch, the way browsers show "<name> Helper". On Windows every binary carries the
  description "PR Watch" or "PR Watch Session", which Task Manager's main list shows instead of the file name. `prw` is
  the short command (`prw attach`, `prw sessions`), like `gh` for GitHub. The host is the same code under its second
  name (a copy or a small binary of its own; the Rust spec says which). The phrase "one binary `prw`" holds for the
  commands.

  Why: the maintainer, 2026-10-29: "prw - is that a good name for a polished product, I imagine it would be a process
  name somewhere in task manager or activity, what would it communicate?", then "go, name them PR Watch and PR Watch
  Session". Several unexplained `prw` entries, each with Claude under it, would look suspicious rather than polished.

- **PR Watch is free and open source; its installers are not signed with paid certificates (2026-10-29).** No Windows
  code-signing certificate and no paid Apple developer membership. The Windows installer is unsigned, and the Mac app
  is signed ad hoc, as bin/build-app.sh does without an identity. Trust comes from the code being open. Each release
  lists a SHA-256 checksum per file. Updates are still signed, with PR Watch's own free updater key (Tauri's updater
  checks it), so an update cannot be swapped on the way. The README and each release say how to open it the first
  time. On Windows, it is "More info", then "Run anyway". On the Mac, it is System Settings › Privacy & Security ›
  "Open Anyway". On Linux, nothing. A free signing service for open source (such as the SignPath Foundation's) may come
  later, never a paid one.

  Why: the maintainer, 2026-10-29: "yeah, it's an open source free app, I'm not paying for a certificate, if someone
  doesn't trust my app, they can read my code".

- **PR Watch is licensed MIT OR Apache-2.0, at the user's choice (2026-10-29).** `LICENSE-MIT` and `LICENSE-APACHE` sit
  at the repo's root (the Rust way, as Tauri does). The Rust crates say `license = "MIT OR Apache-2.0"`. The public
  copy and every installer carry both files. The MIT file's copyright line names the maintainer by the public handle
  `st4s1k` and "the PR Watch contributors". This is because the strings check keeps the maintainer's name out of the
  repo. Third-party code keeps its own license beside it (dashboard/vendor/LICENSE-*).

  Why: the maintainer, 2026-10-29, "double license yeah? if so - ok", to MIT OR Apache-2.0, the Rust ecosystem's
  usual pair (Apache-2.0 adds a patent grant). The repo had no license file, so its code was "all rights reserved".

- **PR Watch's public interface is `prw <word> --json`; outside tools use only it, and PR Watch never names a tool
  (2026-10-29).** Any tool outside PR Watch, the dev tools included, reads and acts on PR Watch only through `prw`
  commands with `--json`. It never goes through its files, logs or folders. This is the tested way, as in `gh --json`,
  `kubectl -o json` and `docker events`. PR Watch never names a tool that uses it. Each command's JSON carries a version
  and a test pins its shape; a change to the shape is a new version. The commands are `prw health`, `prw cards`,
  `prw errors`, `prw state moves --since`, `prw tables`, `prw sessions` and `prw events --follow`. Each is added with
  its piece of the Rust plan. The last one streams moves, errors and session events as they happen. `prw` runs on
  Windows, Linux and macOS, so whatever is built on them does too. Until a command exists, a dev tool keeps today's
  read; the piece that adds the command moves the tool onto it.

  Why: the maintainer, 2026-10-29: "pr watch app shouldn't know about dev tools, vice-versa, pr watch app should
  expose 'something' for dev tools to use, this way, many things can be cross platform", then "go, record both and
  queue the board". Found: the dev code reads six of PR Watch's own files. They are state-machine.log in 8 places,
  actions.log in 9, dashboard-cards.json in 10, health.json, session-now.json and the dashboard's address. PR Watch
  names the dev tools only in two code comments.

- **The dev board is a window of its own, drawn with egui, not a Claude Code plugin (2026-10-29).** A small Rust app
  under `dev/` (never shipped) shows the board in a native window, on any of the three systems. It reads the dev
  side's own data through `progress.mjs --json` (the read stays TypeScript) and PR Watch's through its public
  interface. Its buttons run `run-queue.sh` commands. Its charts are egui_plot's, so no picture is left behind in a
  terminal. `/progress` becomes a skill that runs a command and prints its text. This session's name, `pr-watch-dev`,
  comes from the smallest thing that can set it. The Claude Code plugin (dev/devboard's panes and its terminal
  pictures) goes. The window's layout is drawn and shown before its panes are built. The board's terminal-layout rules
  (about 80 columns, box-drawn lanes) give way to the window's own layout.

  Why: the maintainer, 2026-10-29: "how about, making a tauri app for dev tools? seems like claude plugin doesn't give
  much except a side panel interface for an app that could be external?", "you can even use some fancy rust UI library
  that is high performance like egui", "progress can be a skill/command, that calls a binary returning the progress
  data", then "go, record both and queue the board". The terminal cost the board charts drawn as pictures Claude Code
  places and deletes itself (the leftover chart lines). It also cost CPU and memory inside the Claude session's own
  process (17 to 90 % and about 1 GB with the board open). It also cost an 80-column layout.

  The plugin keeps only `/devboard`. It names this session `pr-watch-dev` and opens the window, with no Claude turn.
  Its pane, the line under the prompt, its toasts and its read loop go (the window's header and Notifications say the
  same). So nothing of the board runs in Claude Code's process.
  Why: the maintainer, 2026-10-29: "can't wait to get rid of this laggy devboard plugin/mod, btw /devboard command
  could stay, just cut out the sidebar UI from it, what else remains?", then quiz "Only /devboard".

  A click on a list's row expands it in place, its whole text under its title, one row open at a time. No window opens
  over the board. Why: the maintainer, 2026-10-29, on round 3's live window, where a row opened a floating window over
  the rows around it: "why not expand the row on click?", then quiz "Expand in place".

  The window's top is two columns. On the left are Runners, the builds' callout and Stuck, only as wide as Runners needs
  (about 450 pt). On the right is Usage, which takes the rest, so both end at about the same height. Notifications,
  Errors and everything after them run full width under both. The whole board stops growing at about 1,400 pt,
  centred in a wider window, so the week chart tops out near 850 pt. Below about 1,000 pt it is one column again.
  Each runner's Pause and Session are icon buttons at the row's start, 24 × 24 pt, named on hover. Session is always
  there, greyed while nothing builds, its reason on hover. Why: the maintainer, 2026-10-29, on round 3's live window:
  "this card has a lot of space, if we remove text from pause/session buttons, and move those buttons to the start of
  the row, with some disabled depending on the case ... we can fit the usage card in the right side", then quiz "Two
  columns", then "maybe adaptive?". The cost, said to the maintainer, is that at 1,100 pt wide the week chart is about
  half as wide as now (about 500 pt). Then, on the built window, about 1,700 pt wide, its chart was about 1,135 pt. The
  space under Usage was empty with Notifications and Errors open. The reply: "I thought chart would not be that wide
  also all that empty space", then quiz "Rest below, width cap".
  Was: the left column also held Notifications and Errors, and Usage took all the width they left.
  Then (2026-11-03): Session is greyed while no Claude session runs, not only while nothing builds. This holds on
  the Runners rows and on In flight. The hover names the step ("No session runs in Check."), or gives the read error
  when the session list cannot be read. Clean up is greyed while nothing is idle ("No idle session to clean up.").
  Was: In flight's Session and the Tools row stayed on through Check, Push, Merge and Release, and each press only
  added a red note. Why: on 2026-11-03 a press of Session during a Check gave only red notes; the maintainer's quiz
  took dev/mockups/board-window/session-greyed.png as drawn. Item: devboard-session-greyed.
  Then (2026-11-04): the content is at most 1,100 pt wide, centered (was 1,400). Why: the maintainer, 2026-11-04
  02:11, in full screen: "can the content be less wide in full screen?", then "ok" to 1,100 pt.
  Usage keeps its four figures two by two at that width (the maintainer, 02:32: "2 two by two").
  To fit in its 604 pt card, each figure's note goes under its value (the maintainer, 02:53: "1, note under the value").
  Then (2026-11-08). The top is one column, Usage first, then Runners and the builds' callout; no drag. It was two
  columns from 1,000 pt. Why: the maintainer, 11:39, "I hate the vertical split in two columns, both barely fit, move
  the usage on top".
  Then (2026-11-08). The figures sit in one row of equal cells (5-hour window if any, This week, Calendar, Runs out). A
  card under 700 pt and the top bar's popup put them in one column. Each note stays under its value. Why: the
  maintainer, 11:41, "these could be stacked vertically, instead of a L shape This week > Calendar > Runs out" and
  "after we get rid of the split, these could be horizontal, no Runs out on a second row".
  Then (2026-11-08). The plan name is the login's `subscriptionType` plus the multiplier of its `rateLimitTier`
  ("Max 20x"). Why: the maintainer, 11:57, "Max 20x, from tier".

  A runner's state word on the Runners card puts a pause by you first: "Paused by you · 17:48", amber. This holds even
  when the runner is also set to stop after its item (the Pause stops its session now). One colour per meaning: green
  is building, amber is paused or stopping, grey is waiting (the gate's "Waits for room" too). The header's buttons say
  what they act on: "Pause all", "Resume all" (once every runner is paused by you), "Stop all", "Start all". Why: the
  maintainer, 2026-10-30, on the live window where a runner paused since 17:48 read "Waiting for an item" and two
  paused runners read "Stopping" in green. The quiz pick was "Queue all three (Recommended)".

  The window is built from round 3's mockup (branch tools/board-window-round-3; dev/board-window and the pictures in
  dev/mockups/board-window). When builds go on again is said once, in the builds' callout ("Room about 07:30"). The
  lanes' queues, Usage's text and the chart's ring no longer give that time. The window computes the chart's numbers
  (where builds stop, the builds' line, when the week runs out) in Rust, from the read's usage figures. They are not
  taken from the terminal board's TypeScript model. The cost, said to the maintainer, is that the runner's gate keeps
  its TypeScript model, so the same model exists in two languages. Why: the maintainer, 2026-10-29, on the live window,
  quiz: "Yes, build it", "Once, in the callout", "Rewrite in Rust".
  Then (2026-10-30): the go-on time is also said where the pause shows. A lane the usage gate pauses reads "Paused for
  usage · goes on 18:12". Its next item is amber with the hover "Builds go on about 18:12", and the Usage card says
  "Next build about 18:12". The callout keeps it too (the tools item devboard-goes-on). Why: the maintainer, with both
  lanes paused: "still unclear from devboard when builds resume, cause they're paused rn", then "yes" to the item,
  and, asked about the clash with "Once, in the callout": "Keep it, update 10-29".
  Then (2026-11-09): both Usage charts draw the limits of the mode picked in "Builds may use", and each of the eight
  modes has its own. Pick another mode and the charts show its lines and marks. Each line's name, value and setting
  show on hover. The green go-on ring is back on the Week chart, its time on hover only. Why: the maintainer,
  2026-11-09 14:42, on the chart-limits dig: "picked mode but for every mode, I pick another, I see different stuff
  in the chart", and "ok" to the ring.
  Then (2026-11-14). The usage gate's hold has one word, "Waits for room · <time>", in grey on every card. Those are
  Runners, the lane header, the queue row, In flight, the band and Usage. "Paused" is only for the maintainer's own
  pause. This replaces the amber "Paused for usage · goes on 18:12" of 2026-10-30 and the "builds held" pill. The
  gate's wait is grey everywhere, which ends its amber exception. Every card reads the hold from one source, the gate's
  own file `state/gate-held.json`, not from runners' log lines. Why: the maintainer, 2026-11-14 04:12, "yes on ux1",
  after 04:08, "1. what names list them". The dev chat took the Recommended pick, "Waits for room · <time>" in grey
  everywhere, while the maintainer was away. Tools item `waits-for-room`.
  Then (2026-11-14). The devboard gets a parts picture and a rule test. The picture is in
  `dev/board-window/tests/look.rs` and shows every shared part in normal, hover, disabled, busy and error. The test
  refuses raw colours, raw sizes and `TableBuilder::new` outside `theme.rs` and `tables.rs`, and its allow-list only
  shrinks. Why, the maintainer, 2026-11-14 04:08, "3. yes". Tools item `devboard-parts-rules`.

- **The dev board reads the state in Rust, inside the window (2026-10-29).** The window reads dev/state, the queue
  folder and the logs itself (serde_json). It keeps the read in memory and reads a file again only when it changes.
  `git fetch` and the usage call run on their own timers and never hold a read or a button. Was: the window ran
  `node dev/devboard/progress.mjs --json` every 2 s, about 8.5 s a read, most of it `git fetch` (10 s) and the usage
  call (2.7 s). The cost, said to the maintainer, is about 5,700 lines to port, roughly 5 % of a week. The runner uses
  30 of the board's TypeScript files and keeps them until it moves, so the same reading exists in two languages for
  now. The board-only TypeScript goes when the maintainer says so. Why: the maintainer, 2026-10-29: "can we get rid of
  typescript then? use serde_json and rust?", then quiz "Rust reader now".
  The window looks like a technical instrument, as Blender and IntelliJ do. It has dense rows, small flat buttons, a
  small corner radius and figures at text size. Its sizes come with the mockup's yes. Why: the maintainer, 2026-10-29:
  "this devboard is not web UI where we need big buttons and very round corners, it is a technical instrument".
  Then (2026-10-30), its sizes, from the mock (branch tools/board-window-tighter-mock, commit 670f4fa42). One type
  size, 13 pt. Titles semibold. No display figures (Usage's figures are label and value rows in a striped grid).
  Controls and table rows 22 pt. Buttons 7 pt side padding. Corners 3 pt. Icon buttons 16 pt in a 22 pt square. Pills
  17 pt high. A card's body 8 pt padding, 6 pt between cards. Notifications is not drawn with nothing new. The runners'
  share bar fills its card. Settings is one row for each runner when its card is wide enough (measured), two when it
  is not. Three fixes. (1) No framed box inside a card's body. Usage's figures, chart and "Builds may use" lines sit
  straight in it, split by hairlines. So do the Runners card's Watchdog row, Waiting on the side, In flight and
  Settings' credit rows. (2) The title row is 26 pt, so the 22 pt Pause and Stop get 2 pt above and below. (3) Flat
  sections. The board is one surface, the window taking the card body's graphite (no darker window colour). A card is
  a section whose title row has the same fill as its rows, with no title-bar fill and no frame. There is a hairline
  between sections. The header bar has no outline. Side-by-side columns are parted by a 24 pt gap with one hairline in
  it (with the gap alone, Stop and "Usage" ran together). Two leftovers, fixed in the build. The amber "Builds wait for
  room" callout loses its box and is a flat amber line. A lane's title row gets a little space above its In flight row.
  Why: the maintainer, 2026-10-30, quiz on the mock's pictures: "Yes, with two fixes"; then, as the cards "look like
  windows inside some environment": "Flat sections"; then "New picture first"; then, on the redrawn sheets
  (670f4fa42): "Yes, fix the two leftovers".
  Then (2026-11-13, 16:28). A press stays on screen until its command answers, and 1.5 s after: a read that began
  before it never paints the old state back. After about 200 ms a running press greys its button, and its answer wakes
  the reader. The read gets fast: fewer `git` calls, the slow ones off the reader. The app keeps its own press guard,
  and the htmx cards bring it along. Why: presses looked lost or reverted, as reads took 2 s or more and replaced the
  press (topic slow-press). The maintainer, 2026-11-13: "why don't buttons react instantly sometimes", then quiz:
  A and B now, C too; a greyed button; no change in the app.

- **The board window's lanes read as a tree with an icon each, pinned titles and "after <item>" (2026-10-30).** Each
  lane's sections sit one step in under its header. A thin guide line runs from the header's chevron to the lane's end.
  There are 10 pt more between lanes. A 16 pt Lucide icon starts each lane's name (Tools a wrench, Rust a cog, Bugs a
  bug, Features an app window, Tests a flask). No colour per lane. Colour is for state only. While you scroll, the stack
  stays pinned. The stack is the lane header, then its section (In flight, Queue, Parked, Later), then a table's column
  row. Each is pushed up by its own end. The pinned column names line up exactly with their columns. A row whose needs
  are not done shows "after <the last item it waits for>" in place of its place number. It sorts after that item.
  Changed 2026-11-02: each row shows its place 1 to N in the order shown (1 builds next). "after <item>" is a small
  grey note after the title. The building item sits under In flight. VIP is one divider "VIP · N" instead of a pill per
  row. Kind shows only when it is not "bug" (the maintainer, on the Rust Queue table: "yes, place 1 to
  40"; queued as `devboard-queue-table-reads-plainly`). Then (2026-11-03): Kind stays as it is while nearly every row
  is "bug". It fills once the kind parity marks the Rust copy work, so only real bugs stay blank (items-kind-parity).
  The maintainer: "yes". Then (2026-11-04): Kind shows for every kind, a bug too (8b60e6a14). Confirmed: the
  maintainer, 2026-11-04 01:58: "should always display value, not blank for a bug". Why: the maintainer, 2026-10-30:
  "hard to distinguish which queue is which quickly visually, I'm wondering with
  my eyes trying to find the title, maybe the title is not the only thing that can be helpful for visual navigation";
  on the mockup: "I also like the chevrons and lines creates a clear separation and direction to follow", "how about
  pinning every title up to the visible content?"; then quiz "Queue C2". Queued as `board-lanes-look`.
  Then (2026-11-03): a VIP waits for the items it needs. Those items count as VIP too, all the way down and in any
  lane, while it is queued (tools item vip-waits-for-needs-and-lifts-them). Was: no rule said what a VIP does with its
  needs, and the Rust runner built it first. Why: on 2026-11-03 the Rust lane was about to build parity check part 3
  before part 2.
  Then (2026-11-04): a VIP row gets a 2 px violet bar at its left and a faint violet tint, also when sorted. No label
  or blank rows; the Queue head says "5 VIP" (tools item devboard-vip-bar-and-tint). Was: the divider "VIP · N" and a
  blank row per group. Why: the maintainer, on the Rust Queue: "are those multiple stacked tables?"; quiz on
  dev/mockups/board-window/vip-looks.png, "1 Bar and tint (Recommended)".
  Then (2026-11-05): In flight shows a VIP item with a VIP pill right of its title and a violet progress bar. The
  "Building" line shows them too. The item is found by its id (dev/mockups/board-window/vip-in-flight.png). The "no
  label" rule is about queue rows only. Why: the maintainer asked to see at once that a VIP item is building; by hand,
  the comfort pause lifted for this one change.
  Then (2026-11-05): In flight finds a VIP item by its id, so a part title and builder 2's item show the pill too
  (04904ef42). Was: found by title, and no item being built ever matched. Why: the maintainer saw no pill on part 7
  of 8 of a VIP item.
  Then (2026-11-08 04:04). A VIP builds past a shut usage gate, and the first item that is not VIP shows the pause. It
  gets the amber mark and "goes on HH:MM". The VIP rows above it stay unfaded. Why: the maintainer saw no pause line
  at all while a
  VIP built, and said "first in line non VIP should be paused if runners are paused by usage". Built in 754accd6d and
  5891c020a. Was: the VIP start ended the pause on the devboard, and the mark went on row 0 only.
  Then (2026-11-08, the dev chat added it): the pause also stays when the runner's wait ended on a gate change. The
  runner
  now says `VIP "<title>" builds past the shut usage gate` (pass.ts vipPastGate), and the devboard keeps the mark from
  that line until a line that ends the pause. Was: "gate changed: going on" ended the pause, so the mark went away at
  the
  groom and the VIP build while the gate was still shut. A lane's pill says "Grooming" (green, busy) while its runner
  runs a groom session. Why: the 12:03 screen, Tools lane "Idle" during the groom and no pause mark.
  Then (2026-11-16 23:43): a VIP no longer builds past a shut usage gate. It waits like every item and keeps its place
  first. Why: on 16 Nov the week ran 12.9 points ahead of the calendar and was set to run out on Thursday. The gate held
  the other lanes, but two VIP items kept building past it, and the refactor one alone took about 6 % of the week a day
  (topic usage-smooth). The maintainer, 23:43: "your pick" on [usage-smooth-4], where the pick was that VIP items wait.
  Was: a VIP built past the gate (2026-11-08), and its parts did not wait for usage (2026-11-16 14:58).
  Then (2026-11-11 11:50): an idle lane's header names the item that really blocks. The read follows the needs down
  the chain. A parked blocker that waits for the maintainer reads "Idle · waits for your answer on <item>", and the
  row note reads "after <item> (parked)". Why: the refactor lane stood since 03:45 on parked machine-shape, and its
  header named app-root. The maintainer had to ask "what does this wait for". "rest ok" to [refactor-wait-2] to
  [refactor-wait-4].
  Then (2026-11-14 11:55): a topic can be VIP. Its State line holds the word VIP and names the block. A VIP topic comes
  first in the start list, /topics, the hand-over and the devboard's Topics section, after a job blocker. Every item
  that names it in a Topic line is VIP. A topic is VIP on the maintainer's word. It is also VIP when it names a block.
  The blocks are a parked item no runner brings back, a lane that cannot build, and a red main or waiting release. The
  dev chat
  marks it without asking. The release chain marks its fix for a red suite VIP, so the fix starts at once. The tools
  check runs the code-shape test when the devboard's code changes. Why: a tools clash stayed parked 90 minutes on
  2026-11-14, and main stayed red 55 minutes, 46 of them at the usage gate. The maintainer, 09:30: "the topic
  should've been VIP". "yes to all" to [vip-topics-1] to [vip-topics-5]. Items vip-topics-from-dev-topics and the
  tools check item.

- **The board window's long text stays inside its card (2026-10-30).** (1) A session row on the Sessions card reads
  `>_` first, then the dot, the name, the state, the path. Only the other Claude sessions have one. End is last, at
  the column's right end, a filled red square that asks first. Was: Session, then End, after a name and a path that
  never gave way. (2) Nothing leaves the card at any width. The path is cut first, in the middle with "…" (the whole
  path on hover), down to nothing. Then the name is cut, with "…" (whole on hover). The state, `>_` and End never
  leave. (3) An opened row, in Queue, Done, Parked and Later, shows its whole title wrapped, and so does the In flight
  item. A closed row's cut title still ends in "…". Why: the maintainer, 2026-10-30, on a live window where long paths
  pushed the state and both buttons out of the card. Quiz ">_ first, End last (Recommended)". On an opened Done row,
  "not really adaptive, text doesn't wrap", "in an open item". Not reproduced in the test window. The opened Done row
  wrapped at every width. The one live-only suspect, a height change dropped when no pass is left, now asks for a
  repaint. Built as `board-text-in-card`.
  Then (2026-10-31): a time or a date is never cut; the words before it give way first, or the line wraps (tools item
  times-never-cut). Why: the maintainer's screenshots, "Resets Mon 07:…" on the Usage card and "Sat / 11: / 20" in the
  week hover.
  Then (2026-11-14 01:42): an opened row wraps its title in its own Title cell. It no longer repeats it as a first
  line below, in every table. The Later table drops its Kept because column. The valuable field stays in the file and
  shows in the opened row. Each lane header adds a grey "N later" after parked. Why: the maintainer said the repeated
  title "looks duplicate", and Kept because cut titles to about 22 characters. "Yes, one item" to [later-titles-4].

- **The Rust plan's choices (2026-10-29).** dev/specs/rust-migration.md holds the order of every piece and its
  "Decided" list. Only prw opens pr-watch.db. prw is required. Logs go through tracing (not tracing-appender). The bugs
  lane first builds its four items that change the state tables, and session-owner-one-record moves to the Rust lane.
  Windows and Linux build and test on the private github.com copy. The maintainer's Windows PC is a self-hosted
  runner. Linux runs in Docker on this Mac. The maintainer's ask that "no workflows unless the maintainer asks" needs
  this. macOS installers come at every release, Windows and Linux once a day and on the maintainer's word. The dev
  tools stay on this Mac. There is an early Windows and Linux preview. The weight budget is raised for htmx. Live
  sessions are capped by a setting, 4 by default. The state folder is `%USERPROFILE%\.pr-watch` on Windows.

  Why: the maintainer, 2026-10-29, "all your picks", to the plan's thirteen questions.
  Then (2026-11-03): no limit on live sessions. The workers of each review queue are the only limit, as "Each review
  queue has its own number of workers" says. Was: live sessions capped by a setting, 4 by default.

- **The header's status opens the check's steps.** A click on the chip (it has a ▾) opens a panel of the check's four
  steps in the order the check runs them. They are Read GitHub, Write the cards, Act on each PR, Read Jira. The
  mockup's order would make "step 2 of 4" untrue. The cards are written before the acts, which read them, and Jira is
  read last, in a process of its own. Each step has its seconds and its lines, and amber is what needs a look. "› each
  PR" lists every PR with what changed since the last check, or "no change". The "read fresh or reused" rows are
  dropped because every check reads every PR fresh. One state file, `check-steps.json`, is written by the watcher as it
  goes (`bin/checksteps/`). The page's existing poll reads it, with no timer of its own. A Jira row still running two
  minutes after the check's end
  reads "kept the last read". The page grows about 12 KB (the component, its gallery states, the tour's stop):
  `dashboard_bytes` raised.

  Why: the maintainer, 2026-10-20: "what does checking... do? is it possible to click it and see a popup of checks, to
  see how it progresses"; "lgtm" to the mockup `check-round`; and "ok" to dropping the fresh-or-reused rows.

- **You talk to a part of the app through its chat; the app gives that chat's session tools to do what you ask there.
  Every chat is the one chat part, with a spec per use (2026-10-21).** One chat feature (`bin/chat/`,
  `dashboard/ui/chat/`) does what every chat needs. That is the thread, its own session started on open and ended on
  close or after 30 idle minutes. The session is kept under `<state_dir>/chats/<id>/`, so a restart or the phone shows
  the same chat. It also covers the usage hold and the box. A use gives only its `Spec` in code (its skill and model
  row, its context, its tools, its view, its buttons, its first message). It is never a setting. The session shows
  messages only through a fixed list of tools. These are `say`, `ask`, `changed`, `working` in every chat, and the
  kinds the spec adds. Any other kind is refused (`pr-watch-ctl.sh chat`, exit 2). It may run no other word of the
  command. Later chats (a PR's card, Settings, Questions for others)
  are new specs, not new chats. The maintainer, 2026-10-17: "it's basically user communicating with parts of the app
  and the app should provide tools for the sessions to act upon user's wishes"; and "chat will be a popular feature in
  our app and it should be a configurable and reusable component … should accept args or something to adjust for a
  specific usecase in the app, not configurable by me, like a template design pattern". 2026-10-20, of the look in
  `mockups/chat-part2`: "it all happens in the chat", "a deterministic list of tools the session can use to display
  the message", then "lgtm for now".
  Then (2026-10-27) a session a chat asked may post `say` in that chat while its ask is open. Every chat's session
  runs on the new "Chat" model row ("A chat has its own session; it reads its card's sessions and messages them only
  through PR Watch", 2026-10-27).
  Then (2026-11-11 11:50): an opened "Questions for others" row has a Chat button. It opens the ticket's chat with
  the question named. The chat tells the session that asked, and that session asks again with
  `prw question --replaces <id>`. The new question takes the old row's place and the old one stays kept. With the
  session gone the chat rewrites nothing. Why: the maintainer typed a format wish into "Their answer", then asked
  "there is no way to chat about the message?" and "need a way to do similar things in the app". "rest ok" to
  [question-chat-1] to [question-chat-3].
  Then (2026-11-11 12:50): the button names the question by a quote above the chat box, as Ask does, and no `about`
  argument is used. After a rewrite the row keeps its age and place, stays open, and shows one quiet line, "Asked
  again today at 12:14." A question with an unread answer is not replaced. When the new words ask something else,
  the chat says to send the message again. Why: an open chat never reads `about`, no screen shows the first
  wording, and the old age alone would hide that the words changed. The maintainer, 12:47: "Idk, you decide think
  well with one of our fable workers"; decided by the dev chat after a second read, [question-chat-9] to
  [question-chat-11].
  Then (2026-11-12): the one chat part also owns attachments, and the answer boxes share them. Pasted text becomes a
  row when it has a line break or is over 200 characters. Was: over 500, a number that lived only in code. A pasted
  clipboard picture and a dropped file become rows, as a picked file does. A picture shows as a thumbnail, in the box
  and in the sent message; a click opens it as a full-screen popup over the page. A message sent while a session's
  question is open keeps its texts and files. The answer boxes (the card's answer, "Questions for others", the answer
  round) take a picture and a file by the same shared code, never a second copy. Why: the maintainer, 2026-11-12:
  "chat attachments in PR Watch app don't work correctly, by default pasted text should be an attachment, also a
  clipboard image should be able to be pasted and preview as an attachment before sending"; of the three breaks: "all
  of it"; of the large view: "opened preview should be a fullscreen popup"; of the answer boxes:
  "chat-attachments-4 - yes".
  Then (2026-11-12 12:25) a chat's session is no longer held to a list. It may run any command and any tool that your
  own settings allow. The app's tools for a chat stay, as advice in its context. The thread still draws only the kinds
  it knows, which are `say`, `ask`, `changed`, `working` and the spec's own. A chat's session starts with your first
  message, not on open. The New ticket chat still starts with its opening press, which asks for a draft. Two older
  Thens read on as they are. A message sent while a question is open keeps its texts and files, since the box no
  longer answers a question. By itself a chat rewrites no question for others, and that is now advice. Was: "it may
  run no other word of the command", and a session started on open. Why: the maintainer, 2026-11-12 11:24: "it is not
  guarded or filtered in any way, just like we do here" ("A chat has its own session", its Then of the same time).
  Then (2026-11-14): every chat's first message says again that you read only the chat, and that text in the session's
  window is not seen. A chat's turn that ends while your message is the thread's last is sent back once, and the
  session is told to answer with `prw chat <id> say`. Any message of the session after yours counts as an answer,
  including `changed` and a draft. The app never copies the window's text into the thread. Why: a New ticket chat
  answered in its window at 03:41 and the panel showed nothing. The old app had these words and the Rust port dropped
  them. The dev chat took the Recommended pick of [chat-reply-missing-1] at 03:57 in night mode, and you did not
  answer it.
- **A part of the app with a chat gives its session the app's tools for that part; the session changes values with
  them, never the screen's controls alone (2026-10-21).** New ticket's session builds its draft with
  `pr-watch-ctl.sh ticket-draft <chat> set | body | edit | needs | show` (`bin/newticket/`): any field of Jira's create
  screen, the links, the body. A call that changes the draft is one "Changed: …" line in the chat, with Undo; the
  preview shows it at once. The word is in that chat's list only, and only that chat's session runs it. The preview has
  no field controls. The session fills them from the newest ticket of the epic (`like`). A field Jira requires that
  nothing fills is asked in the chat as a question, never guessed. The maintainer, 2026-10-17: "too many controls, check
  write-ticket skill, it handles many parts, it should be used to autofill values", and "there should always be a chat
  and the app should have tools to affect the configurations for the given part of the app, that the session can use".
  Then (2026-11-14) `set assignee=<name>` looks the person up with Jira's people search, the one mentions use. One
  match keeps the account id and shows the name. No match or several refuse the `set`, list names, and the session
  asks you in the chat. `set` says "Changed" when the kept value changes even if the shown words stay, and `show`
  prints the whole draft. A `show` of a version that has a row adds no row, and the newest row alone has Create in
  Jira…. Was: `set` kept any text as the assignee, Jira refused it at your press, and `show` printed only "kept
  draft". Why: on 2026-11-14 at 03:47 a draft with a Jira display name as the assignee failed with "Please select a
  valid user.". Item draft-assignee-lookup.
  Confirmed: "dev chat, 2026-11-14 04:03, night mode, Recommended pick of [jira-assignee-name-1]".
- **PR Watch creates or edits a Jira ticket only on your press, after its preview (2026-10-21).** The New ticket session
  drafts; it never writes to Jira (the guard refuses `jira-create.py` and `jira-description.py` to it). Create in Jira…
  on the draft's card opens the preview above the reply box. Only **Create it** (or **Update**) makes PR Watch's server
  write, from the create screen Jira gives for that project and type. A ticket that may be the same asks "Create
  anyway?" first. A Jira that refuses or fails leaves the draft and says why; Errors gets the status and the key, never
  the text or a name. An update reads the ticket again first. One changed since it was read is shown again, and
  nothing is
  overwritten unseen. A ticket made here is never started by My tickets' flow (`created.json`). Start is yours. Pasted
  secrets are cut before the session or the thread has them, and the chat says what was cut.
  Then (2026-10-26): the draft opens in the main view area, beside the chat, and the card is one row. The card in the
  chat is one compact row ("Create in Jira · Task under API-4657 · title…", Open › and Create it). Open › shows the
  draft in the main view below the top bar (no sheet, no dimming); the chat stays visible and usable. Fields on the
  left (title editable). The body is in the middle at reading width, rendered as Jira will show it (headings, bold,
  italic, code, lists, tables). Close ×, Esc and Close close it. A change the session makes while it is open redraws
  the body at once and shows "Updated <time> · <what> · Undo"; Undo works from the view and the chat. Nothing goes
  to Jira before Create it. One markdown renderer, the one that matches what `bin/newticket/adf.py` sends. Why: "this
  is unreadable, I would prefer it open as a popup, like the state diagram, over the whole page that I can inspect",
  "but can I chat about it if I want changes?", "let it use the main view area, and leave chat visible"; to the
  mockup (`dev/mockups/ticket-popup/a.png`, `b.png`), "Yes, as drawn".
- **Only the New ticket session drafts a ticket; a ticket's session only says one is needed (2026-10-21).** pr-implement
  and pr-fix never draft, create or edit a Jira ticket. They run
  `pr-watch-ctl.sh ticket-needed <KEY> --what "<line>" --why "<line>"` and go on. My tickets shows "A ticket is needed"
  under the story's row. It has Open a ticket… (the chat drafts at once), Chat about it (it talks first) and Not
  needed. The draft starts as a subtask of the story, assigned to you, so the story's one status comment covers it. A
  change
  in a repo PR Watch does not watch is such a ticket too; one in a watched repo is the plan's `Also in:` (below). The
  new key reaches the
  asking session in one line. The maintainer, 2026-10-17: "the session should never handle ticket opening, ticket
  opening is for the ticket opening functionality in a separate session"; 2026-10-21: "all we need to do is to create
  a ticket and assign it to me, from there in my tickets we can start its implementation". When the work goes into a
  PR of the same
  ticket instead, the story's session closes the ask with `ticket-needed-done <KEY> <id> --why "<line>"` (state
  withdrawn). An ask of another story is refused (2026-10-29).
  Then (2026-11-14) a Task under an epic is a lone ticket. Its draft is a subtask of the Task and never of the epic.
  `ticket-needed` uses the one story rule of `crates/core/src/claimed.rs`. When the session that asked has ended, the
  new key goes to the story's running session. A failed tell is tried again at each check and sent once. Was: the epic
  became the story, and only the asking session was told. The old app did both (`bin/neededtell.py`). Item
  port-chat-losses.
  Confirmed: "dev chat, 2026-11-14 04:03, night mode, Recommended pick of [jira-assignee-name-2]".
- **A teammate's comment that comes after your PR merged, inside its ticket: the session asks you first, a new PR
  on the same ticket or a new ticket (2026-10-29).** Before your answer, the session that gets it (the PR's fix
  session, or the story's once that one ended) changes nothing. It asks for no ticket and replies in no thread. It runs
  `pr-watch-ctl.sh question <KEY>` on the ticket's card, naming the comments, with two choices. "New PR on <KEY>": a
  branch of its own (`<the merged branch>-review`), one reply in each thread linking the new PR, and `step done`
  waits for that PR's merge. "New ticket": `ticket-needed`, as above. A comment outside the ticket keeps the rule
  above, `ticket-needed` with no question. Why: the maintainer, 2026-10-29, on API-5121; orders #169 merged at
  12:45Z before 8 comments of two teammates. Its fix session asked for a ticket and replied "goes into a follow-up
  ticket" on GitHub. The maintainer asked the story's session "why not open just another PR same subtask?",
  which opened #172; the ask stayed on My tickets ("I don't understand what's happening", "is that a bug?"). Quiz:
  "Ask you first".
- **A ticket that needs a second watched repo gets PR Watch's own session there; its PRs keep their order by
  themselves (2026-10-22).** The plan names each other watched repo the criteria need, `Also in: <repo>: <change>`,
  and `Merges first: <repo>` when the order matters. At its step planned PR Watch starts a session there, same ticket.
  It has its record `<STORY>@<repo>` in starts.json beside the story's, its worktree `<repo>-<STORY>`, and its name
  "<STORY> · Implementing · <repo>". It takes the story's Fully automatic and Build it. Stop and Resume act on both.
  It ends with the story's session, or when that session moves to another ticket or into its repo. It also ends when
  the ticket stops before the push, or once its own PR merged. One that crashed starts again once per run of the
  story's. It reads the plan, never writes it, never runs `step`. With `Merges first:`, the other PR waits in
  `after.json` (not a wait mark) from when it opens, "web's PR" until web has one. Point 4 says "Waits for web #45 to
  merge", and Merge says "held:
  waits for web #45 to merge". It goes at the check that sees #45 merged. #45 closed unmerged is yours, with Clear.
  pr-implement never hands work to your own sessions nor sets a wait mark on a PR Watch session's work. Why: the
  maintainer, 2026-10-22, on a ticket whose second repo's change went to their own
  session and waited for a go relayed by hand: "it should've been a ticket subtask or something auto flow".
- **My PRs groups PRs by ticket; a started ticket with no PR yet lives on My tickets, which keeps the switches
  (2026-10-16).** My PRs shows one group per ticket, in the cards' order (what needs you first). A group has a title
  line, "[ABC-12] Void a market", the Jira link "ABC-12 ↗", and the count of its PRs at the right. Then come its state
  sentence and whose move it is. A story groups its subtasks' PRs, each subtask a muted line; PRs that name no ticket
  are the last group, "No
  ticket". A ticket whose PR Watch session runs has its group from Start on, before any PR ("No PR yet"). The server
  gives the groups (`GET /api/tickets/groups?keys=…`, `bin/tickets/groups.py`). This is the tab's kept read, never a
  Jira call of its own. A PR's ticket is the first key of its branch, else its title (`ticket` on the card,
  `dashboard/mine.py`). The part (`ui/ticketgroups/`) sits in My tickets' lazy bundle and is fetched when there is a
  group to show. So the page's always-loaded code grew only by the loader (`dashboard_bytes` raised). The maintainer,
  2026-10-16: "My PRs
  should be grouped by ticket, and if a ticket is in progress, the controls that we have now in My Tickets should be in
  My PRs page, at the ticket level, leave the toggles in my tickets, but all the stuff that comes after automatic flow
  is enabled should be done in one page, instead of jumping around from my PRs (to enable auto fix) and my tickets";
  "don't ask me, just queue it, make it good and user friendly UX/UI-wise"; 2026-10-20: "picking from two choices is
  risky, I want to be able to chat with the ticket card". Built in four parts: the groups, the ticket's chat, the card,
  My tickets' switches. Then part 2 (2026-10-21): the ticket's chat borrows its PR Watch session (`Spec.borrow`), never
  starts or closes it. An answer typed there goes as the card's answer. `dashboard_bytes` rose by the tour's
  new stop and one line in My tickets' tab code; the chat's own code loads with My tickets.
  Part 4 (2026-10-21): a running ticket's My tickets row keeps its words, has no button and says **On My PRs ›**
  (`#my-prs/ticket/<KEY>`, which lights its group). Its short card keeps Fully automatic, the Jira comments and Open in
  Jira. Resume and Start stay on My tickets.
  Was: My PRs groups PRs by ticket; a ticket in progress is a card there; My tickets keeps the switches (2026-10-16).
  Then (2026-10-22) My tickets' short card has Subtasks (a story), Flow and Jira comments. "On My PRs ›" heads it (a
  ticket without subtasks) or sits in the Subtasks head line. My PRs' group says the same owner line, "You: …" or
  "Nothing for you now: …" (on My tickets, one click opens one card). Then (2026-10-23) no Open in Jira on My tickets'
  card.
  Then (2026-10-23) a ticket with one PR is that PR's card (`ui/minecard/`). It has its title, the key's link, Built
  first on its step bar and the ticket's chat as a heading. Open terminal and Stop are in its ⋯ menu. It has no "PRs"
  row and no Open in Jira (a story keeps its subtasks' cards, full width). Stop asks first.
  Then (2026-10-23) a ticket with no PR yet keeps its full card, open by default, and folds like a PR card. It has a
  chevron on its title row. Folded, it shows its title row and its state sentence. The maintainer: "allow folding but
  default unfolded".
  Then (2026-10-23) a ticket's own card (no PR yet, or a story's card) has a soft wash in its theme's own colours. It is
  one token per theme (`--surface-ticket`, from that theme's tokens only). It is strongest at the top-left, and a third
  of that at the right edge. Every text on it is 4.5:1 or more. A PR card keeps the plain surface. The maintainer: "a
  special tint for
  stories that are not pure prs", "no teal", "theme dependent colors", then "yes" to dev/mockups/ticket-wash/.
  Then (2026-10-26) a started ticket with no PR yet lives on My tickets, not My PRs. Its row opens (a caret) to the step
  bar and the plan under its text. The bottom line has the key at the left and Stop · Open terminal · Chat at the
  right. Chat is at the edge (the main one). Stop is furthest in, red, and it asks first. The row's "working" line goes
  while it is open (each thing once). My PRs shows the ticket from its first PR on. Until then its row has no "My PRs"
  button and My PRs has no card for it (no "My tickets ›" jump). The chat opens in the side column beside the open row.
  Why: the maintainer, 2026-10-26: "I think this doesn't belong in my prs after all", yes to "My tickets until its
  first PR", "will I be able to chat with it and ask about how the process is going?", then "B, inside the row" (A was
  the top of the side column). That column hides on a phone, and the chat would cover it. Mockup
  `dev/mockups/preprs-ticket-card/b.png`, `narrow.png`.
  Then (2026-10-27) the Ticket chat has its own session, no borrow (`Spec.borrow` goes). It still never starts or
  closes the ticket's session, and what you type while its question is open goes as the card's answer ("A chat has its
  own session; it reads its card's sessions and messages them only through PR Watch", 2026-10-27).
  Then (2026-11-15 01:25, story-header, the dev chat, the maintainer away): a story's cards are as wide as a plain
  card now. My tickets' `.tgroup` heading rule leaked 18 px of side padding into My PRs' group section, a bug. Later
  every group with a title line (a story, a ticket with several PRs, "No ticket") is the shared fold piece, the 2x2
  grid: chevron, title, line under the chevron, content. Its cards start after the line and end at a plain card's
  right edge. It is open at first and `prw` keeps its fold in `memory`. It is built once `prw` draws the groups (part
  9 of the My PRs htmx item), never first in the page, and only after a mockup gets a yes. Why: the maintainer,
  2026-11-14 23:43, "their widths differ visually, which is not clear why right away, how about adding a chevron to
  the story header, with a vertical line, the 2x2 concept we discussed for devboard?".

- **A check reads 4 repos at once, each repo's PRs in one query, and times every call.** The watcher reads
  `REPOS_AT_ONCE` = 4 repos side by side (a constant, no setting; `bin/reporead.py`). Each repo's look and cards run on
  one thread. Its events, health and cards' file run on the main thread in the repos' order. A repo's PRs' reviews,
  conversation and checks are one GraphQL query for ten PRs (`bin/prbatch.py`), in the shape the REST reads gave. The
  cards take the look's reviews and checks. Not in it are the review threads (asked where a mark needs them) and each
  review's inline comments. A connection under each of 100 reviews or threads makes a query cost a hundred times more
  of the GraphQL limit, which every check spends. A query GitHub refuses (its own rate limit) falls back to the
  PR-by-PR reads. One that cannot reach the host fails the look, as any network failure. Every gh call is named and
  timed (`core/callnames.py`, `core/github.py`) into the check's steps. The panel's Read GitHub step draws a row per
  repo on one time scale, each opening to its calls and PRs. It replaces the "each PR" fold. `dashboard_bytes` rose by
  9.8 KB for it. A repo is slow when it took twice the others' median and 3 s more; a retried call is slow.
  Why: the maintainer, 2026-10-20: "can it be parallel calls to save time?" then "yes, queue it". The check read 9
  repos one after another in 81 s with about 110 calls; "why not make each repo a potential spoiler instead of adding
  a new
  spoiler under it", "show inline and the open spoiler view, to analyze each segment" and "yes" to the full-panel
  picture.

- **A step whose session works breathes; one that waits on a person is still (2026-10-22).** On a My PRs card's step
  bar (`ui/minestrip/`) the step whose session is busy is "active". Its dot breathes, the line after it drifts, and
  one muted line under its fact says what the session does ("running tests · 2 min"). Busy is Claude Code saying
  working, or a run of its log going (`bin/sessionlive.py`). The words are read by code from the session's open tool
  call and runs (`bin/devsession/sessiondoing.py`, a table, no tool named), never asked of the model. A step that
  waits on a
  teammate (an approval, changes asked) is a still hollow blue dot; yours stays the filled amber dot. Reduced motion.
  Nothing moves, the clocks still tick. The "on it" clocks tick from the page's one 1 s loop (`ownerUi.tick()`),
  never by a redraw. `dashboard_bytes` raised. Why: the maintainer, 2026-10-21: "I don't see anything moving, is it
  doing anything?".
  Then (2026-10-26): under the stepper one live line at the title column shows what the working step's session does
  now (pictures `dev/mockups/step-opens-terminal/live.png`, `live-hover.png`, `open.png`). The line has a blue dot that
  breathes as the step does (no spinner; still under reduced motion). It shows the newest action's own words and how
  long ago ("Running the orders tests · 40 s", the newest tool call's `description` from the session's log, else
  `bin/devsession/sessiondoing.py`'s words). Under it, faint, is the session's newest sentence cut at one line
  with "…", shown only when it adds something to the first row. Read by code from the log, never asked of the model.
  The line and the step's blue words both open that session's terminal in the page (the `openTerminal` sheet;
  tooltips "Open its terminal" and "Watch it work; closing leaves it running"). This works only on the Mac's own page.
  On the phone they are plain words. No session working, or a step waiting on a person, gets no line and no link.
  Why: the maintainer, on orders #162's card: "is it possible to click on the blue text for example and open the tmux
  window session that's working on it", then "the only thing that moves now is the time; would be nice to see that
  this card is doing anything right now like under the stepper the last thoughts or actions that the session is
  doing"; picked "Action + last sentence" and "Line and step words".
- **The light themes set their own shades; the dark ones keep the mixes.** Light, GitHub Light, Ocean Breeze and
  Spring give each surface (bands, My PRs, Merged, side sections) a 1 px inset edge in the theme's `--edge`. The edge is
  flat, with no shadow. The opened card's well takes it too (`--well-edge`). The switch is on solid green with a white
  knob, off an outlined track with a grey knob (`--knob-off`). No glows. The lit flow line is solid green. The running
  step is a crisp ring (2 px panel, then a blue ring). A running dot is a ring without blur. Reviewing now has a 3 px
  blue top edge instead of the wash. The step's sweep is the theme's blue. Titles are darker than the text, faint and
  muted grey reach 4.5:1 on the surface and the opened card, controls 3:1. The dark themes render as before, because
  their tokens are the shared defaults. `dashboard_bytes` raised. Why: the maintainer, 2026-10-21: "how light themes
  suck for some reason, maybe
  because we started with dark theme and made them light".
- **A card's Map opens "Where it is": a state waits in amber and runs in blue, by one function.** "Map ›" sits at the
  top right of an opened My PRs card's steps and opens a popup from `GET /api/map` (`dashboard/ui/statemap/`). The popup
  has the ticket · repo head (a plain menu for a ticket's other PRs) and one line (done · now · to go). Then come Done,
  Now and To go. A tap on a row opens its when, by and why. `#my-prs/<repo>/<n>/map` opens it once. It opens over the
  page in the What it did frame (the page's `.modal` and `.sheet`, one layer, the page under it inert and still). Now
  and the card's Merge step take their colour from `mineStrip.tone()`. They are amber while it waits (on you, on
  GitHub, on a teammate, on an Auto switch that is off). They are blue only while a session or the app works on it.
  Blue is otherwise for links and folds. The map says a state runs only when its owner is a session or the app and its
  Auto switch is on. `dashboard_bytes` raised. Why: the maintainer, 2026-10-21: yes to `mockups/statemap/statemap.png`,
  with a waiting "now" and the Merge step amber (amber = Not ready), never blue.
  Then (2026-10-22) a teammate's PR you review gets its own map, with Map › on its opened card and on its one-line row
  in Quiet. The list is by state, each state once with its count, its rounds under it. Queued (the app moves it) and
  Your turn (you move it) are two boxes in one frame, "Waits for a review". A Comments-only review with nothing open has
  its own box in Quiet. The states and moves are `dev/specs/review-states.md`'s table, drawn by `core/statedraw.py`,
  checked by `core/statecheck.py`; the history comes from the logs and GitHub, nothing new kept. Every map's popup
  fills the window with the same gap on all four sides (40 px), no fixed width or height. The diagram fills its pane
  and zooms (2026-10-24, "Stages: the diagram fills its pane and zooms"). Why: the maintainer, 2026-10-23: "how about
  leaving left and right same gaps as below and above"; the mockups
  `dev/mockups/review-map/` (review-map.png, width-ab.png). The maintainer: "by state", "two boxes", "B but adaptive,
  not hard set", "Map › on Quiet rows: yes". The table is `bin/reviews/reviewstates.py` (`REVIEWED`), its history
  `reviewfacts.py` and `reviewmap.py` (`GET /api/map/review`, `/api/map/review/diagram`); Now is always the card's band.
- **"Where it is" lights the PR's own diagram, with no second drawing.** `statedraw.svg(style=False)` gives the
  picture without its own colours. `GET /api/map/diagram?part=pr` returns the PR's own part (`statelayout.VIEWS`, its
  own part, scaled to fill the pane) with its class rules scoped under `.smap svg`
  (`statedraw.scoped_rules`). `ui/statemap/maplit.js` only adds classes. Done boxes and taken arrows are green. The now
  box is amber while it waits (blue while it runs). To-go is grey and dashed, and the rest is faint. `mapdiagram.css`
  maps them to the theme's tokens. Under 560 px the picture sits in a fold. `dashboard_bytes` raised. Why: the
  maintainer,
  2026-10-21: yes to `mockups/statemap/statemap.png`, amber instead of blue for a waiting now.
  Then (2026-10-22) a PR's map shows the PR's states only, with its own small diagram and list, no story's session and
  no ticket's steps. It fits the popup without scrolling. Done also counts the steps the card shows
  done before the kept states (one function, `mapRows.withCard`, read by the list and the diagram). A merged PR's Now is
  Merged. The ticket has its own map, Map › on its My tickets card, with
  the ticket's states only (Reading to Done). A story's map lists its subtasks, each with its state. Still one drawing.
  Each map draws one table of the same picture code. Why: the whole picture opened scrolled into its middle, the PR's
  way out of view. The maintainer: "why not show only PR states? also a ticket map can be with states for the
  ticket, this way it is compact and not overwhelming", then "yes, fold and queue it". Built: `statemap.ticket` (GET
  `/api/map?ticket=`), `statelayout.TICKET` and `ALONE` (its own place set, `?part=step`). Also built:
  `ui/statemap/mapticket.js` (the ticket's and the story's panel), `maplist.js` (the list both maps share) and
  `mapLit.place` (a story's keys on the boxes).
  Then (2026-11-03): Rust draws the maps the old way. It ports the hand-placed table (`statelayout.py`), the
  drawer and its checks to Rust. It keeps the same boxes, OPEN frame, bends and theme rules, and no label on a label.
  A new
  state is one line with its place. The grid in `crates/features/cards/src/diagram.rs` goes. A teammate's PR shows
  the review pass's 4 states for now; the 10 state table waits until Rust keeps it. Why: the Rust switch drew a
  grid with 129 arrows and a light style. Every box was faint and the labels piled up (topic stages-style). The
  maintainer, 2026-11-03: "old way was really neat", "can we achieve it in rust? same style modern look", then
  "yes, record C and queue it" (rust item rust-maps-old-look).
  Then (2026-11-11): Rust draws a teammate's ten states again, and Now is the card's band. The table is
  `crates/features/cards/src/reviewed.rs` (Draft, Queued, Your turn, Reviewing now, Ready for your approval, Author's
  turn, Approved, Reviewed nothing open, Not reviewed, Merged, Closed). Its places are `picture/review_layout.rs`. Its
  Now is `turn::stage`, the same function as the page's bands. Nothing new is kept. Done is walked from the kept pass
  moves, the rounds are `rounds.rs`'s, under Reviewing now. The review's six steps stay on the card's stepper, not on
  the map.
  The frame "After a review" holds Ready, Author's turn, Approved and the box "Reviewed, nothing open"; both stay.
  Why: the maintainer, 2026-11-11 00:45: "stages for other's reviews should be more detailed don't you think?", 00:47
  "yes" to the three-line plan, 01:07 "an in review block like in my prs is enough", 01:43 "Yes, build it" to
  `dev/mockups/review-map-ten/review-map-ten.png`. Also "Keep both" to the frame and the box.
- **A story's Stages map keeps every box readable and highlights the boxes that hold a subtask (2026-10-30).** In the
  htmx move, a story's map shows every box readable, with nothing faint. The boxes that hold a subtask are highlighted,
  with their keys under them. The story map's legend drops "✓ done" and "faint: not on its way", which do not apply
  there. It says that a key under a box means that subtask is there now. A PR's map keeps its done, now and to-go
  marks. Today's page is not changed. The old page goes at the switch. So this look is built in the htmx card after the
  switch ("The page moves to htmx, card by card"). It is fixed live on the real page ("The Rust move is ripped off like
  a bandaid"). Today `mapLit.place` (`dashboard/ui/statemap/maplit.js`) lights nothing on a story's map and fades every
  box without a subtask. Why: the maintainer, 2026-10-30: "we could highlight one stage but not fade out the others, so
  that the user can clearly read what the steps are", then quiz "In the htmx move (Recommended)".
- **A teammate's PR is in one band by who moves it on: Queued is the app's, Your turn is yours, and you can move one to Quiet by hand.** Queued is its own
  band. The PR has an entry in the review queue (Auto review took it, or a Review now waits for a worker), from any
  band. Your turn holds what only you move on (Review now, or Auto review back on). A Comments-only review that leaves
  nothing open, with no approval, goes to Quiet ("Reviewed · comments only · nothing open"), not Author's turn. The
  author owes nothing. Auto review comes back on for a PR (its switch, a rule, the daily limit lifted). Then the PRs it
  now takes that wait in Your turn are queued at once, not at their next push or comment. What a teammate writes
  while a pass runs (a reply, a resolve, a comment, a change request) gets a recheck, never lost. The table of every
  state and event is `dev/specs/review-states.md`. Why: the state table found Queued shown under Your turn, and a
  Comments-only card in Author's turn with nothing owed. It also found a PR held by the daily limit still waiting the
  next morning, and comments lost during a pass (a teammate's PR, 2026-10-22). The maintainer, 2026-10-22: "yes" to
  each of its
  three questions.
  Then (2026-10-22) the Queued band sits after Reviewing now and before Author's turn. Reviewing now, the band that
  can need your answer, stays in one place whatever the queue's length. The queue reads top-down (running, next,
  2nd). Why: in flow order (Queued first) Reviewing now slid 383 px down with 2 queued and 520 px with 6
  (`dev/mockups/review-bands/queued-place.png`). The maintainer, 2026-10-22: "ok" to B.
   Then (2026-11-09) a teammate's PR in Your turn, Ready or Author's turn can be moved to Quiet by hand. A link "Move to
   Quiet" beside Review now (`quiet-move` on `/api/action`) holds it (Held by you). It stays there until you bring it
   back or it is merged or closed. You bring it back with "Back to Your turn" in the ⋯ menu of its Quiet row, drawn with
   no session (`quiet-back`, which releases it). A push or a comment does not bring it back, it gets no review and no
  reminder. Your own PR
   gets neither control. Why: the maintainer, 2026-11-09: "wanna be able to move this to quiet"; asked whether a push
   or comment brings it back: "No, only by hand".
  Then (2026-11-12 11:39): the card of a PR you moved to Quiet says "Quiet by you", where it said "Held by you".
  The rule is in "The state machines get typed edges first, then a PR type and a ticket type (2026-11-07)", its
  Then of the same time.
  Then (2026-11-17 00:21): there is no moving to Quiet by hand. Move to Quiet, Back to Your turn, "Quiet by you", the
  `quiet-move` and `quiet-back` presses and the `held` state are removed. A PR held now goes back to the band it would
  have without the hold. Quiet keeps what lands there by itself. That is a Comments-only review with nothing open, and
  your PR whose base PR moved ("Base moved"). Why: on 2026-11-17 the maintainer said new PRs in repos with no auto
  review already go to Not reviewed. So the button is not needed, and Quiet is for other things. Then: "ok then,
  remove manual quiet".
  This also ends the Held rule of 2026-11-12 11:39 in "The state machines get typed edges first".
- **Two optional extras: ticket-workflow (one source, a local TEAM.md updates never touch) and the ticket board (code in
  plugins/ticketboard, a Claude Code plugin; PR Watch never depends on it) (2026-10-22).** Setup › Extras has two
  switches, off by default, between the review skills and "Show waiting PRs". The skill is `skills/ticket-workflow`, the
  installed one taken in at build time and made neutral, with no company or person name, host, key or repo. The team's
  part is `TEAM.md` beside it in the user's installed copy. That part is the Jira site and projects, teams, repos and
  services, people and roles, and the dev environment. It is shipped only as `TEAM.example.md`. The skill reads it and
  says which part is missing. It is `skillsync.OPTIONAL`. An install makes it only when asked. The switch is the
  consent. So a folder of your own is moved aside without `--force-skills`, and its other files, TEAM.md first, are
  carried into the copy. An update never installs or adopts it, and syncs it like the others once it is there. The
  board is installed with `claude plugin marketplace add <this copy>` and `claude plugin install ticketboard@pr-watch
  --scope user` (`bin/skills/ticketboard.py`, the marketplace `.claude-plugin/marketplace.json`). Off uninstalls it. A
  `~/.claude/skills/ticketboard` link is a developer's live copy, shown on as "Linked from your copy", never touched.
  The board's switch turns the skill's on. Every skill row has "How it works ›". It is a panel over the page
  (`ui/skillhow/`) with the numbered steps and their gists, then the other sections as "Throughout". It is read by
  `bin/skills/skillsteps.py` from the installed copy, else the release's (the board's from its README). So each numbered
  `## N.` section of a shipped skill opens with a one-line gist (`tests/test_extras.py`). The board's row shows its
  pane on made-up data (`tools/preview.mjs`, taken by
  `docs/development/make-screenshots.sh`). Why: the maintainer, 2026-10-13: "add ticket-workflow and ticket-board,
  sanitized, as optional skills plugins to enable/install in PR Watch"; "I hope there is also a way to display in
  detail what it does, the algorithm of the skill"; "and a preview of the ticketboard somewhere there as well, and in
  docs".
  Then (2026-10-30): the switches are in Settings › Claude Code, not in the setup, which has no Extras step any more
  ("The first run is one screen, two when something blocks, and Settings holds the rest"). Was: "Setup › Extras has two
  switches, off by default, between the review skills and "Show waiting PRs"."
  Then (2026-11-11): the Ticket-workflow switch writes the small `ticket-workflow` at `~/.claude/skills/ticket-workflow`
  when you have none, from `THIN-SKILL.example.md`; a folder of yours there is never touched.
- **A question for someone else is kept in parts, listed at the top of My tickets, and answered with a link.** A
  session asks with `pr-watch-ctl.sh question <KEY> --for <role> --blocks <what|none> --file <json>` (pr-fix adds
  `--pr <repo>#<PR>`). It gives the title, why, case, each rule with its link, today, the choices, its pick and why, and
  what it checked. Each sentence is 25 words at most, else refused with why (`bin/tickets/questions.py`). "Questions for
  others" shows them with Copy and Copy for Jira (rich text and plain) and the answer box with "Link to where it was
  decided", which is needed. A decision is cited by its link. Only one that blocks stops its ticket. Its row "Waits for
  a decision · <role>", My PRs' Ready point 5; one with `--blocks none` is built as the ticket says. The session never
  writes Jira
  for it. `dashboard_bytes` raised by the tour's stop. Why: the maintainer, 2026-10-13: "there may be discrepancies
  found, inconsistencies, or missed stuff, clarifications for implementation, those allow the flow to stop and need a
  place to easily view them and copy them for people who make the architectural or design decisions to decide".
  Then (2026-11-11): Copy marks code names (a column, a table, a variable, a type) with backticks, so Slack shows
  them as code. Copy for Jira stays as it is. Why: the maintainer typed "format code parts line var names with tilde
  plz for slack" into the answer box, and at 11:09 picked "Yes, an item of its own" over the same for Jira too.
  Queued app "Copy on a question for others marks code names for Slack" (queue baea83ea1).
  Then (2026-11-11 11:24): the session that asks also writes one short message for the decider. It has at most 70
  words, it is in the user's voice, and it ends in one yes or no ask on the pick. Copy copies that message, and the
  row shows it as it will be sent. Copy for Jira keeps the full parts. A question without the message copies as
  before. Why: the maintainer on the short Copy of a real question, "I can't send this to sam, it's too much text,
  too much to get into, a bit more concise would be nice and less robotic/AI", then "make it a lesson for the
  future", and "Yes, as proposed". Code can join the parts, and it cannot make them short or human.
  Then (2026-11-11 11:28): the row shows one message in two lengths, Short and Long, picked by a switch on the box.
  One Copy copies the formatted text that is shown. Long is the full parts as rich text. "Copy for Jira" and its wiki
  form go, and the row names no Jira. This replaces "Copy for Jira keeps the full parts" above. Why: the maintainer on
  the mockup, "short is not another alternative for jira, forget slack jira, just copy the formatted text, short/long
  variants, there's no jira in this concept". Before that, 11:21: "I'd rather not see them at all honestly, I wanna
  see the message formatted as it will be sent", so the row has no part labels (Why, Case, Rule 1).
  Then (2026-11-11 11:43): the user can turn a blocking question into a note on its row. The session then goes on
  with its pick. The decision is the user's own and needs no link. The message stays to copy as an FYI. A session
  raises a note, not a blocking question, when the code already does what the ticket asks. An answered row's head
  says "Answered", not "Blocks the build". Why: on API-5443 the two columns existed since V20260914, and the
  maintainer had to pass their own decision as "their answer" with a Slack link: "if it's already there, should there
  even be a question?", "need a way to do similar things in the app", "cause it currently blocks the build". Yes to
  [question-chat-4], [question-chat-5] and [answer-box-look-10] at 11:43.
- **A story keeps its decisions, and the review reads them: the newest wins.** Each answer to a question for others
  is kept on the story (`bin/tickets/decisions.py`). So is each agreement added on My tickets with its link (Add a
  decision). The private review reads them as it reads the ticket. Their print rides with the
  ticket's, so a new one marks the review out of date and queues a recheck. Its findings file gives each a verdict.
  `agree` means nothing to do. `doc lag` (the decision is newer than the architecture) means ready with a heads-up
  "architecture not yet updated for X". `against` (the architecture changed after it and says otherwise) means not
  ready at point 5, and a question for the architect on My tickets. Its answer settles it. `dashboard_bytes` raised by
  the heads-up line. Why: the maintainer, 2026-10-19: "merge Decisions into item 10", then "yes, queue it with that
  rule".
  Then (2026-11-12, a bug): the decisions' print names its story, and a check compares only prints of the same story.
  A ticket whose story the kept read no longer names marks nothing. A change of the decisions alone keeps the head
  reviewed. Its pass is "a recheck at 5d58aba, the head reviewed before", with the criteria table and the earlier
  findings, never a first review. A read of Jira with no tickets, after one that had some, is a failed read and keeps
  the tickets. Why: one empty answer from Jira made each subtask its own story, so two reviewed PRs each got two full
  reviews of the same head.
- **The dev side is TypeScript, except the dev board's window (Rust, egui); PR Watch moves to Rust. New dev work is
  TypeScript from the start.** Everything under `dev/` (the runner, the dev board, its readers and tools) is TypeScript.
  PR Watch itself (`bin/`, `dashboard/`, `skills/`) stays Python and plain JS (ships with nothing to install). A queued
  tools item names TypeScript modules, never a Python file to extend. A build that changes a Python file under `dev/`
  ports it in the same build when it is small, else queues its port next. The Python copies of a job that has a
  TypeScript twin go. Why: the long-run plan ("yes to all", 2026-10-06; the runner's port began 2026-10-07, d873d18a8)
  lived only in a memory note. So no groom checked items against it. New Python kept landing beside its TypeScript
  twins (groom, queuedir). The queue as a folder, part 2, took 138 min and 35 files for one lane. The maintainer,
  2026-10-22: "let's finish the migrations it's giving me a headache", "when I added new items to queues I expected them
  to follow the latest decision".
  Was: The dev side is TypeScript; PR Watch stays Python. New dev work is TypeScript from the start.
  Then (2026-10-23): ported in one go, not file by file (overrides rule 3 of "PR Watch is a pet project"). Every .py
  under `dev/` is TypeScript but the 9 of `dev/specs/ts-kept.txt` (the pictures that drive PR Watch's own Python, and
  their tests). `devboard/check.sh readers` fails on any other. A tool is `runner/ts/tools/<name>.mjs`, run as
  `run-queue.sh <name>`. The maintainer, 2026-10-23: "fast changes, efficient, then check what breaks, fix, go next".
  Dev board rules (2026-10-06; the maintainer: "I want best practices, best fitting programming language, components,
  so that it is easy to read and navigate and improve, even for you", "for short - clean code", "go"). They are TSX
  components
  on the engine's own elements, one file per part of the board, and shared pieces written once (`hooks/`, `ui/`). The
  data
  is typed once (`hooks/model.ts`). No file is over 300 lines (ended 2026-11-13 for Rust: "The code is types with
  methods").
  Then (2026-10-29): PR Watch moves to Rust ("PR Watch moves to Rust one piece at a time"), and the dev board's
  window is Rust (egui); the board's read and the runners stay TypeScript ("The dev board is a window of its own").
  Then (2026-11-12): the dev side is Rust. Every command is `prw-dev run <name>`. Only the settle mod and the plugin
  folder keep TypeScript.
- **New PR Watch work goes into its plugin from the start; a build that touches a loose file moves it.** A feature is
  built in `bin/<feature>/` (its `api.py`, `README.md`, `tests/`) the day it is written. It is never a new loose file in
  `bin/` or a new block in `bin/watch-prs.py`, `bin/prwatch.py` or `dashboard/server.py` to be moved out later. A build
  that changes a loose file under 200 lines moves it into its plugin in the same build (ARCHITECTURE.md names the
  plugin). A bigger one gets its move-out queued next. Queued items name the plugin, never a loose file to extend.
  Why: "New features ship as plugins" sat inside the move-outs entry. So items kept adding loose files (197 in `bin/`
  against 30 plugins on 2026-10-22; 13 new ones that day). The maintainer, 2026-10-22: "same goes for PR Watch", then
  "yes to both".
- **The architecture check is never raised.** `tests/architecture.json` holds every count (loose files, file sizes,
  `dashboard_bytes`) as a ceiling that only goes down. When `test_architecture` fails, the tests job queues a bug for
  the release that grew the code ("<file> grew past its limit in vX.Y.Z"). That bug moves or splits the code;
  nobody raises the number. Reverses "The architecture counts follow what shipped" (2026-10-19). Why: the counts were
  raised twice (2026-10-19, 2026-10-22) after the growth had shipped, so the check never held. The maintainer,
  2026-10-22: "yes to both".
- **The dev board shows only the development pipeline.** The runners, builds, tests, the queue, releases, usage and
  Claude sessions in the pr-watch development folders. The installed PR Watch's own sessions (reviews, private
  reviews, channels, its timer) and the maintainer's own work (service-repo sessions, the ticket board) stay off it.
  At most one count line is allowed. One board only: the /devboard pane, never a web board too.
  Why: the maintainer, 2026-10-05 and 2026-10-06: "why do we track PR Watch (the app) sessions? it is not related to
  the development pipeline", "devdashboard is only about PR watch"; one board, because two means drawing every change
  twice.
  Then (2026-11-15). A link out to a development page fits, such as the parts catalogue's button in the top bar.
- **PR Watch never depends on the dev board; the board depends on PR Watch (2026-10-06).** The board and the tools
  call PR Watch through its public command `pr-watch-ctl.sh` (`errors --json`, `errors-ack` since v1.89.0). Such
  commands are general, worded for a terminal and scripts, and PR Watch's code, docs and commands never name the
  board. A board feature that needs PR Watch data or an action calls the command. When it lacks one, a general command
  is queued in PR Watch. The board never imports PR Watch's modules, which a refactor could break silently. Why: the
  maintainer, 2026-10-06: "I hope we don't need to hard couple PR Watch and devboard", then "you can access the code,
  it's important that PR Watch doesn't depend on devboard, devboard is for development only", then "so pr-watch-ctl.sh
  then? for the error ack", "yes".
  Then (2026-10-29): the board and every dev tool depend only on PR Watch's public interface ("PR Watch's public
  interface is `prw <word> --json`").
- **Each visible item names its docs page and pictures; a docs sweep in each release catches drift.** A queued item
  that adds something visible says in Expected where it goes in the docs (docs/using/…, README) and which pictures change. The
  same holds for the dev board (its README, preview.txt) and plugins. Once a day a short docs sweep queues one S ·
  docs item
  per drifted page; it changes nothing itself.
  Why: builders fix only their own item's docs, so pages, pictures and skill gists drift between items. The
  maintainer, 2026-10-13: "and in docs, don't forget a docs sweep periodically to keep everything up to date, images
  docs etc".
  Then (2026-11-07, 03:10). The watchdog starts the docs sweep in a tmux session of its own. It has its own model,
  effort and source ("Background Claude jobs are jobs, not runners").
  Then (2026-11-15 15:03). The docs sweep is a step of the release cut, after the suite is green and before the tag. It
  reads the pages the release touched, and every page once 7 days passed. Drift queues one docs item, and the release
  waits for it, at most 3 h. A sweep that fails or may not start lets the release go. Run now stays.
  Was: the heading said "a daily docs sweep", and the watchdog started it at a cron time. Why: the maintainer, 01:08,
  "same docs sweep", "before release, after tests are green". Topic cron-settings, "your picks" at 15:03.
- **Automated runs use only headless Chrome; no cloud builds and no workflows unless the maintainer asks.** Every
  automated Chrome run (the runners, the tests job, release pictures, mockups) uses $CHROME, Chrome for Testing's
  headless shell, never the branded Google Chrome. Every runner's cloud switch stays off; the cloud code stays for
  others. Workflows stay off for the runners.
  Why: the branded Chrome, started and killed dozens of times an hour, broke its own updater; the maintainer,
  2026-10-07: "this popup appears multiple times in a row, there's no question, fix it". The $250 cloud credit was
  one-time, all used 2026-10-17; the maintainer, not paying for extra usage, keeps the code ("maybe someone will be
  willing to spend cloud credits"). Workflows cost about twice as much and were not faster; the maintainer,
  2026-10-07: "ok" to turning them off.
  Chrome details (2026-10-07). The wrapper is ~/.cache/chrome-headless-shell/current, installed with `npx
  @puppeteer/browsers install chrome-headless-shell@stable --path ~/.cache/chrome-headless-shell`. To update, install
  again and point the wrapper's exec line at the new folder. run-queue.sh exports CHROME to it; tests/browser.py and
  bin/release.sh honour it. Do not symlink the binary, because it finds icudtl.dat next to its real path. Why: the
  branded
  Chrome, started and killed dozens of times an hour, cut its own GoogleUpdater install short and left an empty
  GoogleUpdater.app. Google's hourly launchd job kept starting it and macOS showed "GoogleUpdater Not Opened" again
  and again (the maintainer: "this popup appears multiple times in a row, there's no question, fix it"). If the popup
  returns, first check that ~/Library/Application
  Support/Google/GoogleUpdater/Current/GoogleUpdater.app/Contents/MacOS is not empty.
  Then (2026-10-25): a Sonnet agent wrote its own wk.swift (a visible WKWebView window). It popped over the
  maintainer's screen again and again. So every agent brief that drives a page says headless Chrome only, real input
  through CDP, never a visible window or app.
  Why cloud is off (2026-10-10 to 2026-10-17). Cloud sessions reach the company's GitHub Enterprise host only on
  Team/Enterprise plans, and the account is a personal one. A session started from an upload cannot push back (a
  depth-1 copy is 29 MB, the full repo 812 MB, the limit 100 MB). Self-hosted environments are Team/Enterprise only
  and bill plan usage. Cloud builds ran from 2026-10-15 against the private github.com copy only; the one-time $250
  cloud credit was all used on 2026-10-17. The maintainer is not paying for extra usage, but keeps the cloud code
  ("maybe someone will be willing to spend cloud credits, we would have controls for that in devboard"). Do not
  propose cloud
  builds again unless the plan or the git host changes.
- **On the dev board, "compact" means narrow.** The board is a sidebar that scrolls, so lines stay within about 80
  columns, and values stack under column heads rather than widen a line. A saved row is never a plus; a separator or a
  row of its own that reads better wins.
  Why: the maintainer, 2026-10-16: "I was thinking about horizontal space, cause in a sidebar it's limited, and we
  have scroll"; 2026-10-20: "it's not about cramming stuff vertically, it's about readability, tight is needed only
  for horizontal space saving".
- **My tickets: one click opens one card, the story's, with its subtasks inside (2026-10-22).** A row is
  the key link, the title, then two quiet lines. The owner line is "You: …" amber when it is yours, else "Nothing for
  you now: …" ("Its move." and "Yours to answer." are gone). The muted status line is "<its own status> in Jira ·
  points · priority", the story's own status, never a subtask's. The owner line is written once, `card.SAY` by
  `situation.py`'s name (`card.line()`). The row (`own.py`), the card and My PRs' story groups read it. `own.WORDS`
  keeps only the kind, the hover, the link and the button. A click on any row but its key opens its card. The card is
  one rounded surface whose top is the row (the well's background, 12 px at the corners). The parts sit under small
  muted headings, with no label column. The parts are Subtasks · N (one line each, a click opens its detail on one
  small surface). Then come Flow (Fully automatic and its ?, one line) and Comments. No subtask rows in the list. The
  chevrons of the row, the card and a subtask line keep their place when a fold opens. Part 2 built 2026-10-23 adds
  Comments · N, a spoiler. It holds everyone's comments as a thread drawn from Jira's format, newest last. Each subtask
  has its own. Part 3 built 2026-10-23 has no Open in Jira on the card (the key opens Jira). A move Jira has no
  path for is the row's owner line, "You: Jira has no way from Pending to Ready to Test.", what Jira offers in its
  hover. Every text of the tab passes 4.5:1 in every theme. Why: the maintainer, 2026-10-22: "it's confusing that my
  tickets title opens a panel and list of
  subtasks", "this column eats up a lot of horizontal space", "I hate this connection between title and content: the
  content is rounded, the title is a rectangle", "do we need this whole section?", "why does it put it on me to figure
  out how statuses work", then "yes" (specs/ticket-redesign-accepted.png).
  Then (2026-10-24) Comments leave the card and the status line leaves the row. Both are in the side column (The tab
  row is split…). Comments · N open at its end, the opened ticket's own, newest last.
  Then (2026-10-25) nothing opens that has nothing in it. Subtasks never open. A click on a subtask picks it for the
  side column (a blue tint on its row, 8 %, no side line). Its row is two lines (the key with its link arrow, title,
  status; then its session's sentence, else its owner words). A Jira move asked of you shows as Move · Not now right
  after the ask on that line. The gap between them is 14 px. "My PRs"
  and "Stages" sit beside the key at the side column's top. A ticket row opens its card only when the card holds
  something (subtasks, or PR Watch's session working it before handover). Otherwise it has no chevron (its column
  kept, so keys line up) and a click picks it. One hover look, the 5 % wash, one 8 px gap. Why: the maintainer,
  "API-4815
  is hovered, this is strange", "hard to distinguish expanded and hovered", "do we need expandable subtasks? what could
  be their content?", "and if a ticket has no subtasks, does it need to be expandable?", picked "No expand" on
  dev/mockups/subtask-rows/noexpand-springnight.png, then "buttons should be next to the ask with a space between",
  "I don't like the selected line on the side, how about a tint", "stronger tint" (noexpand2-springnight.png at 6 %).
  Then (2026-10-26) a My tickets row's buttons go below all its text, like a dialog's [OK] [Cancel]. The title, the
  state
  line and the meta line ("Implementing · idle") start at the row's left edge (the key column is gone). The bottom line
  holds the key link at its left and the buttons right-aligned, Stages · My PRs › · Start. Start is the green primary
  (the "New ticket" button's style). A row shows only the buttons it has. ⋯ stays at the title's right end. An opened
  row's bottom line comes after its subtasks. Each subtask's key is at its own bottom left. The rule for any row is that
  the main button sits at the right edge, with the less important ones further in. Buttons go below the text. Why: the
  maintainer, "start should be green and also on the
  second line like other buttons", "the order is Stages My PRs > Start", "those closest to the edge are easier to access
  quickly, those deeper like Stages, are less important", "can we move the buttons even lower? below all the text,
  those are
  controls, reminds me of a dialog with buttons [OK] [CANCEL]", "I like b.png B2", "first column consumes a lot of
  space,
  what if we put it on the same row as the buttons but left most?", then "C, key on the buttons row"
  (dev/mockups/mytickets-start-button/c.png). Finding a ticket by its key is slower. There is no column of keys to scan.
  Then (2026-11-12 14:31, design-system): the look of a button follows its weight on every screen. Start stays the
  green box. The lesser buttons of a My tickets row, Stages and My PRs, become plain blue words, after their picture.
  Their place and order stay. The rule is "The app's look has one page of rules".
- **PR Watch is a pet project: keep the process light.** Three rules (2026-10-22). (1) Builds land on main one
  by one, and each Queue or Bugs item is released right after its push. Tests never decide a release. No suite runs
  before a cut. The tests job tests each release beside the builds and queues what fails as test bugs. A tests-runner
  fix is not released by itself. It goes out with the next release, or with the watchdog's cut once the newest tag is 3
  h old. Tools items are never released. The maintainer, 2026-10-23: "I want things released as soon as main queue or
  bugs get done, not tests, tests go along but don't decide the release". Before (2026-10-22/23): a release at most
  every 3 h, and a suite before each cut that held it for new failures. On 2026-10-23 that suite held every push about 2
  h under the ship lock. (2) An item is short, about 10 lines, with what you'll see and then the smallest build that
  does it. No spec essays, no XL (split it). Tests are written where a break would hurt the user (PR Watch's pushes,
  merges, replies, state). They are not for the dev board or the runner's own looks. (3) Of the dev side's move to
  TypeScript, only the queue code is ported now. The rest moves file by file as builds touch it (the ratchet and the
  boy-scout port in "The dev side is TypeScript"). Why: one queue-folder part took 3.5 hours and 35 files. The README
  pictures blocked releases for 40 minutes. The full port was planned at 27-53 runner hours. The maintainer, 2026-10-22:
  "is our development too 'right', this is a pet project after all, what can be done quick and painless?", then "all
  three".
  Then (2026-10-26): rule (2)'s "tests only where a break would hurt" no longer holds for features. A feature ships
  fully covered by its own tests ("Shipping never waits for tests", its Then of 2026-10-26). Bug and tools builds keep
  it. Also (2026-10-23): short horizons: no week-long plans or trials; compare after a handful of builds or the next
  day. The maintainer: "a week after? how long do you think I'm planning into the future? please don't make such big
  plans". Before proposing a process, a check or a guard, ask whether a pet project needs it.
  Then (2026-10-27): see Tests.
  Then (2026-11-12 14:34, slices-in-ui): an item has one level of cut, the part. A part too big for one build is cut
  into more parts, and the item's "Built in N parts" is written again. No slice. The devboard's Parts row then always
  has a total. A fold-out under it lists each part as done, in hand or to come, on the app lane's card too. Why: the
  plan session cut parts into slices by itself from 2026-11-10 on, and no file held their total. On "The dev tools move
  to Rust" the row said "4th slice" while the plan said 5 were the total, then 6. The maintainer, 13:07: "unclear how
  many slices in total", and 14:34: "yes to all slices-in-ui".
- **Page tests are parked until the app is in maintenance, but a feature's own tests and the tests queue's fixes of old
  ones go on (see Tests).** They come back when the maintainer is mostly satisfied with the app, the queues are small
  and the changes small. Tests never draw the dashboard or the panel in a browser to check its elements, words or looks.
  This covers test_pages, test_components, test_carets and their kind. The maintainer looks at the running app and sends
  screenshots, and that is the page's test. The existing page tests stay where they are, untouched. Their queued test
  bugs are parked (out of the tests queue, kept for later). The tests job queues no new bug for a page test's failure.
  No build, test fix or prompt writes a new page test. Tests stay for what a break would hurt (pushes, merges, replies,
  state) and the size limits ("The architecture check is never raised"). The README pictures stay as docs, not tests.
  Why: the maintainer, 2026-10-23: "I don't want page tests, I am looking at the app and giving you feedback no?
  screenshots and stuff", then "park page tests", "leave those that exists", "park page tests as a hole, only after i'm
  satisfied mostly with the app, and queues are small, changes are small, development becomes maintenance, then we can
  add them"; 30+ of the 53 queued test bugs were page tests broken by planned layout changes.
  Was: Page tests are parked as a whole until the app is in maintenance; until then the maintainer checks the page by
  looking at it.
  Then (2026-10-26): the tests queue now fixes the old parked page tests like any failing test (the maintainer: "Yes,
  the tests queue fixes them"). It follows his words of 2026-10-26, "old failing tests should be cleaned up by the test
  queue, but my hope is that it will empty with time and all features will be green tested and well covered", and the
  rule "a feature ships fully covered by its own tests". The tests job still queues no new bug for a page test's
  failure. A batch item with no commit, or whose fix cannot leave the batch, is built again alone first ("Retry alone"); a
  second miss parks it (2026-10-26).
  Then (2026-10-27): see Tests.
- **Tests: one rule, a table per lane (2026-10-27).** The builder's copy is WORK.md's "Tests" section; the runner pastes
  it into the app and bugs build prompts from the base commit (`dev/runner/ts/testrules.ts`). The app and bugs build
  prompts hold no other copy.

  | Lane | Rule |
  | --- | --- |
  | app (features) | Fully covered: each behaviour, each "What you'll see" and "Expected" line gets a test, written first and seen failing. A look line gets its component or page test too. |
  | bugs and tools | A test that fails without the change, only where a break hurts (pushes, merges, replies, state, a runner, the queue); none for looks. |
  | page tests | Parked until maintenance, apart from the feature exception above and the tests queue fixing old ones. |
  | tests job | The release runs the full suite on main's head before it tags; a failure goes to the tests queue. The tests job only scans each new release (SonarQube, bundled files). |

  Why: the item's own words, the maintainer, 2026-10-27: "no, drop test-later, queue it". The rule sat in eight places, so
  the 2026-10-26 "features fully covered" change reached builders by a side note. The `.test-later` switch (builders write
  tests and run none) is gone. Builders always run the tests they write.
  Then (2026-11-10): no test for words, markup or CSS, and a page test only where a control is pressed. The runner
  refuses a browser test in a bug or tools commit. The 35 page tests that press nothing go, with the other dead tests
  (a 122 s wait, duplicate parity tests, two timing tests). Why: on 2026-11-09 tests ran 588 of 1,020 minutes from
  07:00 to 24:00 and caught 2 real failures in 60 runs. The maintainer picked "No page test" at 00:33 (topic
  too-many-tests).
- **A My PRs card says "Not ready · N left before merge" and lists only what is not green (2026-10-22).** Closed,
  the card is its title row and that one line. Opened, it is the title, the step bar (Built, Review, Fix, Push, Merge),
  then the fold. Its rows are the points not green, one each. Who acts is in one right column (a session's name is its
  menu; GitHub; a teammate; You). After them, one muted line naming the green points, then a fold of the optional checks
  that failed. Each thing appears once. When no row is left: "Ready to merge · all clear", green, nothing to open. A
  ticket with one PR is one card, no "PRs" column; a story with several subtask PRs stays grouped. A finding shows its
  severity by its shape, the word in its tooltip. A handed change that rides with a finding shows only in that finding's
  details. Under the fold: the Review row ("Review", the count "AC 8 of 10 met · 1 out of scope" as the dropdown that
  opens the review, "What it did ›" at the right; "Settled · N" its last fold). After it, the bar (Auto-fix, Auto-push,
  Chat, Review now, ⋯). The chat opens beside the card, never in it (round 12). The count names only met and out of
  scope. A partly or missed criterion is already a row. Why: a colleague who saw the app for the first time said the
  cards feel crowded. The maintainer saw a wide unused left gutter. The maintainer said "Not ready" followed by one
  thing it waits for wrongly suggests it'll be ready after that one thing, and "yes, queue it"
  (specs/card-redesign-accepted.png). For the Review row, "I like it btw, compare.png 3"
  (specs/review-row-accepted-*.png).
- **Start on a ticket of a future sprint moves it into the active sprint; its card says when Plan would take it
  (2026-10-23).** Plan takes only To Do tickets of an active sprint (`bin/tickets/autoplan.py:75`); a To Do ticket of a
  future sprint says so on its card: "Starts by itself when Sprint 22 begins, Oct 28." Your Start on such a ticket first
  moves it into the active sprint of the same board. PR Watch's own code does it, as for the other Jira moves. It then
  starts as before. A subtask's story is what moves (Jira keeps a subtask in its story's sprint). A failed move is one
  line in Errors and is tried again at the next check; the start goes on. Why: the maintainer asked why API-4934 (Sprint
  22, future) was not started, said "ok" to the card saying why, then: "when I hit Start I want sprint to change in
  ticket to current". Replaced on 2026-11-10: the sprint is no longer moved (see "One Start on the story row").
- **One Start on the story row starts the story and its subtasks, and leaves the sprint as it is (2026-11-10).**
  Start sits on the story row only. Subtask rows lose it and show their place in the order ("1st", "2nd", "next"), then
  their session words once running. The press moves the story to In Progress. Its subtasks then start one at a time as
  "Start on a ticket" says. Blockers go first, then rank, and the next starts when the previous PR opens. The sprint is
  never moved. The story card gets Stop, which halts the chain. Why: the maintainer, "I want a story level start, that
  moves the ticket in progress and starts implementing subtasks", then "without moving into sprint". API-5082 is in a
  future sprint, and its subtask Start did nothing (dev/topics/images/subtask-start-mockup-1.png).
- **My PRs and My tickets jump to each other with a button, and the card you land on lights up (2026-10-23).** On
  My tickets, a row whose ticket runs on My PRs holds "My PRs" in its button slot, closed or open. That slot is where
  Start, Resume and Build it sit. The row has "Steps" (the ticket's map, until now "Map ›") beside it. At phone width
  (620 px and under) Steps goes into the row's ⋯ menu. On My PRs, a ticket's card has "My tickets" right after its key
  ("API-4934 ↗"), and "PR Watch works" goes, because "Nothing for you now" already says it. "Waits for you" stays. The
  buttons are the row's small button, with no verb, and use the tabs' own words. A jump to the other tab ends in a small
  SVG chevron. Steps (it opens in place) has none. `↗` stays for what leaves the app. The card you land on, either way,
  scrolls to the middle and lights a moment as a notification's card does. With the jumps out of it, an opened My
  tickets card of a running ticket is two lines. They are the Fully automatic switch, Open terminal and Stop (plain),
  then Comments. No heading over a near-empty line. Why: the maintainer, "I want to go to the ticket somehow from here",
  "that blue outline as in other features, highlighting exactly where to look", "too many links, On My PRs and Map could
  be nice buttons", "what if we put the buttons in the title like start resume", "c1 but c2 if it's too narrow", "let's
  ditch the verb", "svg chevron" (dev/mockups/tab-jumps/tab-jumps-abc.png, tab-jumps-arrows.png).

- **A story built as itself is done when GitHub and Jira say so, and its card reads that one state (2026-10-23).**
  Every subtask Done in Jira and its PR merged or closed (or none) makes the check move the story to `done`. It goes in
  `states.json` with its PR numbers (`delivered`). Its session ends then. Its card's sentence, steps and count read that
  state, never the newest subtask's `session.json` or the merge list. A ticket that left you or is Done in Jira is
  looked at once for its PR (a read back), never told. Why: API-4664 stayed at "pr" with its 6 PRs merged, because one
  subtask left and one closed with no PR; the maintainer's screenshot, 2026-10-23.
- **A PR with only others left to act says "Ready for review" (2026-10-23).** When every row of a My PRs card's
  fold is a teammate's approval, its line says "Ready for review · waits for a teammate's approval" ("… for 2
  approvals"; with checks still running, "waits for checks and a teammate's approval"). It is blue, not amber. The Merge
  step's "an approval" is quiet too. "Not ready · N left before merge" stays for any row of yours or PR Watch's; "Ready
  to merge · all clear" stays. Changes the "Not ready" decision of 2026-10-22 for this case only. GitHub's own word
  for a PR open to review. Why: the maintainer, "I wouldn't call waiting for an approval "Not ready", if we don't have
  anything else to review or fix, we are ready to be reviewed by a person"; "ok".
- **The state map's button is called "Stages" everywhere (2026-10-23).** The button that opens a PR's or a ticket's
  state map says "Stages". It is a small button with no chevron (it opens in place), on My tickets' rows and on My PRs
  cards. The popup's title says "Stages" too. It replaces "Map ›" and the "Steps" of the jump buttons' decision. Why:
  the maintainer, "it's not only steps it's a whole state diagram", "how about simply Stage, instead of Map, like what
  stage is this PR", "or stages", "ok".
  Then (2026-10-25) on a teammate's PR row, in every band, Stages sits at the right end of the title line. All rows
  share one right edge, and Stages is never inside the card. A row whose card would hold nothing but Stages has no
  chevron and never opens, as on My tickets. Its chevron column is kept, so titles line up. Why: the maintainer, on a
  Quiet card holding only Stages: "should stages be hidden in quiet? or in title", picked "Title line, no chevron", then
  "Queue as drawn" on dev/mockups/others-stages/others-stages-*.png.
  Then (2026-10-26): the Stages button is a tinted word everywhere it shows (a PR card's control bar, a teammate's row's
  line two, a ticket's). It is "Stages" in blue on a soft blue fill with a blue edge, the same height as the other
  buttons, no glow, no symbol. A new `ui/button` variant `stages` is built from new tokens. They are `--btn-stages-ink`
  (= `--blue`), `--btn-stages-bg` (blue 14 % on panel), `--btn-stages-edge` (blue 38 % on panel) and
  `--btn-stages-hover` (blue 22 % on panel). Pictures: `dev/mockups/stages-button/tint/tint.png`,
  `dev/mockups/stages-button/symbols/inplace/ inplace.png` (top block, "Word-only, tinted"). Why: the maintainer: "I
  want a special tint or even symbol for stages button", then "tint - yes, but either text or symbol"; after nine drawn
  symbols (`dev/mockups/stages-button/symbols/sheet/sheet.png`) picked "Tinted word". An icon alone is found only by
  hovering it.
- **My tickets starts the work, My PRs runs it (2026-10-23).** Starting controls live on My tickets. They are Start, Resume,
  Build it and Start in my session (a ticket nobody started has no My PRs card). Once a session runs, its controls live
  only on its My PRs card. A running ticket's card on My tickets has no switch, Open terminal or Stop, only Comments
  and the jump buttons. A ticket whose delivery is done sits in its sprint's Done fold, as a Jira-done one does,
  with no ⋯. The row's buttons keep fixed columns; a count says the rows it shows. Why: the maintainer, "it seems like
  the only session control in my tickets, all the other controls are in My PRs", "but isn't that ticket done"; then
  "you're the boss" while away; the dev session settled it (dev/mockups/tab-jumps/mytickets-cleanup.png).
  Then (2026-11-10): the story card on My tickets has Stop while a subtask of it runs (see "One Start on the story row").
  Then (2026-11-14 12:01): a running ticket's question is answered on its My PRs card, in a box with Send. The My tickets
  row says "You: answer its question · My PRs ›". Why: the question showed on no tab, so API-101's session waited for
  an answer nobody saw. The maintainer, "your picks" to [app-ux-1].
- **The side chat stands one column gap from the cards and always fits the window (2026-10-23, gap 2026-10-24).** One gap, 16 px
  (--cols-gap, --space-l), at every width, around it. It is from the cards, above it when stuck, below it at the
  window's bottom. At the page's top it starts where it does; scrolled, it sticks one gap from the top. Its thread
  scrolls inside; the message field never leaves the window. The side column, whatever it shows, has a resize handle in
  that gap (2026-10-24). It is 12 px wide, centred, its line hidden until hovered, focused or dragged, then a 2 px
  focus-tone line. A drag sets the width from 320 px to half the page, and a double-click goes back to 400 px. The width
  is kept on this Mac (ui.json). Why: the maintainer, "we need some space between chat and main view", "chat should
  always be in the viewport, I don't want to scroll to find the chat text input box", "yes"
  (dev/mockups/chat-compact/chat-compact.png panels 1 and 4), "28 px"; "the ability to resize the sidebar, given that we
  have chat there now, but a general handle to resize would suffice, no matter what's in the sidebar", "Yes" (panel 6).
  2026-10-24: "gap is a kinda big", then "16 px, line on hover" (dev/mockups/column-gap/column-gap.png), replacing 28 px
  (20 px at 1100 px).
  Then (2026-11-03) below it, at the window's bottom, the page's own end padding (28 px), not 16 px, and the height
  follows the scroll. Why: 16 px under it grew the page 12 px on every scroll. So its height was frozen at the top, and
  an empty band showed once scrolled (dev/topics/images/341.png). The maintainer, 23:36: "yes to both, build it now".
- **The chat is bubbles, Telegram style; a work session's bubble has its name (2026-10-23, bubbles 2026-10-24, name 2026-11-12).** No avatar column, no name line. Yours are at
  the right, the session's at the left, at most 80 % wide. 6 px corners, line height 1.4, the text's size kept. The time
  sits inside the bubble at its bottom right, on the last line when it fits; nothing under a bubble. 4 px between one
  sender's messages, 14 px between senders. Copy · Quote show on hover at the bubble's top right. They also show in a
  right-click menu (Copy message, Quote message, Select message; on selected words, Copy and Quote of the selection). A
  long press on a phone does the same. Why: the maintainer, "there's too much empty space in chat, can it be more
  compact style?", "yes" (panel 2); "I'd like left-right alignment", "also time can be inside the message like in
  telegram, bottom right corner", "B4" (dev/mockups/chat-compact/panel5-spacing.png).
  Then (2026-11-12 12:25) a bubble that a work session wrote has that session's name as its first line. Such bubbles are
  a question, a plan, a PR, a ticket needed and a told session's reply. The name is amber while its question waits, and
  muted otherwise. Your own bubbles and those of the chat's own session have no name. A question's bubble also holds its
  answer row and the fold of each draft it names. "Waits for you" stays on it until the question has its answer. Was: no
  name line on any bubble. Why: one thread shows several sessions, and the head names only the chat's own. On 2026-11-12
  an order typed for the chat went to a plan session. The maintainer, 12:25: "your picks", on the mockup
  (`dev/mockups/chat-unguarded/sheet.png`, panels 1 and 5 to 7).
- **Every close mark is one SVG X: 14 px, 2 px stroke, round caps, in a 28 px button (2026-10-23).** A shared piece
  like the fold caret; no text × closes anything. Why: the maintainer, "those x symbols are always so small, can't
  you use a nice thick big X svg?", "3 close mark B 14px" (panel 3).
- **The maintainer checks the look; builds take no screenshots (2026-10-23).** A look build copies its mockup's
  values and shoots nothing: no side-by-side picture, no shot in an item's Test line; ship-docs asks for none. A UI
  change is still shown as a mockup before it is queued, every time. The docs pictures stay. Why: the maintainer, "I'm
  your headless chrome remember? we decided to reduce tests in favor of speed and economy, especially headless chrome
  tests", "yes"; "when I ask for UI changes I ALWAYS want to preview the changes before queueing them".
  Then (2026-10-26): a feature's look is now covered by its own tests too (each "What you'll see" line has a test). The
  line "a look's Test line says none" no longer holds for features ("Shipping never waits for tests", its Then of
  2026-10-26).
- **A fold's content starts after its chevron, with a thin line under the chevron (2026-10-24).** One shared fold
  piece: the caret's column, then the title. The content is in the same columns, with a 1 px line down the caret
  column's middle to the content's end. A fold inside a fold steps in one column with its own line. The same piece opens
  and closes every fold. The chevron and the whole title bar toggle it, links and buttons on the bar do not. My tickets'
  story and subtask rows use it too (2026-10-24; subtask rows leave it 2026-10-25 because they never open). Why: the
  maintainer, "content should be after chevron, indentation, can be achieved by having a general component" (their
  scenario-rs expandable), "I like fold indent B with the line, makes it easy to find with my eyes what belongs to what"
  (dev/mockups/fold-indent/fold-indent.png). On My tickets' subtasks: "subtask chevrons don't work, but also chevrons
  usually have titlebars as well that close it, like the story itself, it works, do you have a common component for
  collapsible element?", "One fold component". Built in ui/foldpiece/ (the bar and body; <details> and open bands by
  CSS). A body that is a surface of its own (a check step's open block, a question's card) keeps it and has no line.
  Then (2026-10-24) the line sits under the chevron's centre by layout, never by numbers. An opened fold is a 2-column
  grid, a column exactly the chevron's width holding the line, then the content (as scenario-rs's expandable). A fold
  inside a fold gets a half-width column. Every fold kind alike (the fold piece, <details>, an open band); no title bar
  carries its own left padding. Why: the maintainer, "it is not centered under the chevron" (measured 17.5 px off on
  four of five folds). The cause was the bars' own 16 px padding against a line painted at the edge + 9 px. The
  maintainer also said "look how this resolves the issue of line under chevron" (scenario-rs). The answer was "Queue as
  a bug" to dev/mockups/fold-grid-column/ (0.5 px off on every fold, 18 px more width at the deepest).
  Then (2026-10-24) the half-width column is only for a fold whose content is only folds. Every other fold, wherever it
  sits, gets the chevron-wide column, so its content starts after its chevron. Why: the maintainer, "why does the
  content cross into the chevron + line column?" (an optional checks fold inside Not ready), "only nested chevron
  spoilers get half, but if the content is not a spoiler it gets full" (scenario-rs sets nested only on On-Fail Steps
  and the sub-steps stepper, both lists of folds), "Queue it".
- **Corners come in three sizes, 8 / 6 / 4 px, or round (2026-10-24).** --radius-l 8 px for surfaces (cards, the
  side chat, dialogs, popups, a menu's box). --radius-m 6 px for controls and boxes inside a surface. --radius-s 4 px
  for small marks in text. No other value. Round stays for avatars, dots, switches and every progress or step bar
  (the review's rail, the check steps): their ends fully round. Why: the maintainer, "can you also reduce the radius
  used in the app? and make it consistent", "I like A your pick in radius.png, but I don't like that it affects
  this: those should be round and pretty" (the review's step rail; dev/mockups/radius/radius.png).
- **The chat's message box is the chat's bottom section (2026-10-24).** Docked edge to edge, no margin, no border or
  corners of its own. It is a darker area (--well) with a 1 px --edge line on top, 14 px inside, its bottom corners the
  chat's. Inside, Slack's order: the quote, the text across the full width, then a row. The row has a plus at the left
  (Attach, its menu as today) and a paper plane at the right (Send). Each is a 32 px icon button with a tooltip. The
  plane is faint while there is nothing to send, the primary ink when there is. "⌘Return sends" moves into the
  plane's tooltip. Why: the maintainer, "too much wasted space here in chat that can be used for the message",
  "attach can be a big plus svg with a background on hover, and send could be a plane svg, not a big button", "why
  not put the + and send at the bottom row, and above the text input, like in slack?", "make the bottom part of the
  chat designated purely for message input, without unused space, padding can be inside the darker area",
  "agreed on 8a" (dev/mockups/chat-composer/chat-composer.png row 8).
- **Stages: the diagram fills its pane and zooms (2026-10-24).** Fit to the pane's width and height, centred, larger
  than its own size when the pane is larger. The legend is one line at the pane's bottom. The controls −, the
  percent, + and Fit sit at the pane's top right. A pinch or ⌘ + scroll zooms smoothly, following the fingers as macOS
  does (100 % is the fitted size, up to 400 %). Zoomed in, a two-finger scroll, the mouse wheel or a drag pans. Fit
  goes back. Each opening starts at Fit. The same for a PR's, a ticket's and a reviewed PR's map; the phone's fold stays.
  Before, it was drawn at its own size, smaller only to fit. Why: the maintainer, "a lot of unused space, no way to
  zoom, the legend could be at the bottom, or top", "A" (dev/mockups/stages-space/stages-space.png); scroll pans when
  zoomed, "Yes", "touchpad smoothly, like mac does".
- **Planning and building sessions find a place with a cheap search agent; only a place (2026-10-24).** To find where
  something is in the repo, beyond a named file or a plain string, a session spawns a search agent. It asks for
  file:line places; it opens the places that matter itself; "found nothing" proves nothing. A plain name or string is a
  grep, no agent. Every caller or user of a name is a grep or find-usages, never the agent (it cannot prove it found
  all). How things relate across repos or services is the session's own work on its own model. The agent never edits,
  judges, reviews or builds. The dev runners' plans, builds and tools builds use the Agent tool with model "haiku" and
  subagent_type Explore. Claude Code's built-in Explore agent runs on the session's own model, not Haiku (checked
  2026-10-24). PR Watch's ticket sessions get no search agent, because naming Haiku in a shipped skill would make the
  maintainer's choice everyone's default. A setting for it is not worth 0.1-0.25 % of a week. The bug-runner build trial
  on Haiku is dropped. Why: the maintainer, "Plan: Opus + Haiku (Search) / Execution: Sonnet", "Yes, builds too", "Drop
  it", "Find a place only", "Drop it" (ticket planning), "I have a feeling that there are different kinds of search. For
  example searching through multiple repos to determine the relationships between services and their features". Numbers:
  search and reading is 17 % of the runner's cost, 26 % of it led nowhere; a saving of about 1-3 % of a week. Measured
  2026-10-24 on the week of 2026-10-19 (Haiku sorting error records into bug or noise agreed 68 %). Haiku telling a
  flaky test from a real failure by its log agreed 54 %. So no judging jobs go to Haiku. The bug-runner Haiku build
  trial (agreed 2026-10-15, never started) is dropped: "Drop it".
- **The header's interval picker fits its value; "between checks" is readable on a coloured header (2026-10-24).** The
  picker is as wide as its current value plus its padding and chevron, so it and "between checks" shift when the value
  changes. On Ocean's blue header the words take the header's own text colour (--on-band), as the title and version.
  The other themes keep --muted. The header's icon buttons (theme, notifications, settings) hover with a translucent
  --on-band wash on Ocean, the icon white, not the page's wash. Why: the maintainer, "between checks text contrast",
  the picker should adjust its width to its content, "Fit the value exactly", "Queue it"
  (dev/mockups/header-interval/header-interval.png). Also "ocean breeze header button hover problem", "Yes, fold it in"
  (dev/mockups/header-hover/header-hover.png).
- **A chat's × hides it; its chat button continues it; "End chat session" is a small button (2026-10-24).** × only
  hides the chat. The part's chat button brings back the same chat with its thread, even after its session ended
  (30 idle minutes or End chat session). The next message resumes the same Claude conversation (a new one with
  the thread only when the resume fails). "End chat session", the app's small button left of ×, stops the session now;
  once it is stopped the head shows × only. My tickets' New ticket chat keeps its own rule. End chat session closes
  it. Why: the maintainer, "I want X to hide the chat, when I press chat button again I want to continue, end chat
  should say End chat session to be more precise, and should be more than just a hyperlink I think", "Queue both"
  (dev/mockups/chat-session-end/chat-session-end.png).
- **My tickets: every subtask row stands 8 px apart from the next (2026-10-24).** Each opened subtask's surface
  has --space-s under it, so two opened subtasks never touch; closed rows keep their spacing.
  Was: for My tickets, an opened subtask stands 8 px apart from the next row (2026-10-24).
  Then (2026-10-25) subtasks never open. (My tickets: one click opens one card…, Then 2026-10-25) Every subtask row
  has the 8 px under it. Why: the maintainer,
  "there's no spacing between expanded tickets", "Queue it" (dev/mockups/mytickets-subtask-gap/mytickets-subtask-gap.png).
- **The tab row is split over the side column on every tab, and My tickets gets a side column too (2026-10-24).**
  My PRs · My tickets over the cards. Logs, Check for updates, Activity, Sessions and Errors together at the side
  column's left edge, their normal gap, never spread over its width. My tickets has its own side column, as wide as My
  PRs'. It shows the opened ticket like Jira. It has the key `↗`, title, the attributes (status, priority, assignee,
  type, sprint, points, parent), the description, then its comments, newest last. Labels and attachments stay out.
  Opening a row (the fold's one toggle, chevron or title bar) shows it, a subtask too. (2026-10-25: a subtask, or a
  ticket with nothing to open, is chosen by a click instead. My tickets: one click opens one card…, Then 2026-10-25)
  Closing leaves the column. The chosen row has a 2 px blue line. (2026-10-25: a blue tint instead, 8 %, no line. My
  tickets: one click opens one card…, Then 2026-10-25) Nothing opened shows the hint "Choose a ticket to see it here."
  The New ticket chat takes the column; its × or End chat session returns the ticket. The card loses its Comments fold
  and the row its status · points · priority line; the column sticks and fits the window like the side chat. Picture:
  dev/mockups/mytickets-side/mytickets-side.png. Why: the maintainer, "this layout looks weird", "can't decide without
  visual example", "C but I have other plans for the side column on tickets, like showing the ticket and the comments
  could move there, below the ticket with it's attributes, title, description, like in jira"
  (dev/mockups/tab-row/tab-row-options.png); "(a) Opening it", "A short hint", "Yes" (a subtask shows too).
- **My tickets' heading shows the read time in its own line; Add a decision lives in the side column (2026-10-24).**
  "My tickets 7 · read from Jira 02:26": muted, on the heading's line; no bare note line under it (a failed read says
  "Jira did not answer 02:31" there). "Add a decision" is a part of the story in the side column, "Decisions · N" under
  the attributes with its Add. It is not in the row's ⋯ menu (each thing once). Questions for others shows only when it
  holds a question, with no heading and no lone link. "New ticket" stays where it is. Picture:
  dev/mockups/mytickets-head/mytickets-head.png (panel C). Why: the maintainer, "this is confusing" (two bare lines
  under the heading); "C".
- **Releases ship with no SonarQube issues: clean as you code; the after-release scan is the net (2026-10-24).**
  First one item fixes every open issue, so main is at zero. Then each build (feature, bug and tools runners) scans its
  own changes before handover and fixes the issues it added, in the same session. If Docker or the server is down or the
  check takes over 3 minutes, the build goes on and says "skipped", never parks. The after-release scan below stays as
  the safety net. Why: the maintainer, "could we fix them all before releasing on each pre-release?"; "Clean as you code".
- **Each release is scanned by SonarQube after it ships; new reliability and security issues become bug items (2026-10-24).**
  The tests job scans origin/main (dev/sonar-rescan.sh) after its suite, one scan at a time, only the newest release
  when they come faster. It never holds a release. A new reliability or security issue is queued once as a bug item
  (rule, file:line, message). The first scan is the baseline and old issues are never queued. Maintainability is only a
  number on the Tests job card. Docker or the server down is skipped, with one log line shown on the card, never a
  failure. Why: the maintainer, "run sonar before every release"; "Scan each release, queue findings".
- **Each runner picks one source: subscription, API credit, cloud or Antigravity; a master switch each for API credit,
  cloud and Antigravity (2026-10-25).** On the dev board's SETTINGS card the switch is the first line in each runner's
  box, above plan and build. It sits there since it covers all that runner's sessions. A runner uses the API key only
  while its own switch is on. The credit is one pool. The card's foot says only "$X spent · Billing ↗", and when it is
  used up every runner's switch goes off. Cloud stays a switch per runner, off. Why: the maintainer, "should we move api
  credit into each runner, or move cloud out of each runner to common settings?", picked "API credit into each runner",
  then "Queue as drawn" on dev/mockups/settings-api-credit/after-80.txt.
  Was: Each runner has its own API credit switch; the credit's spend is one line for all (2026-10-25).
  Then (2026-10-25) each runner picks one source, subscription, API credit or cloud, as a radio group (the cloud switch
  per runner goes into it). The foot holds a master switch for API credit and one for cloud. Off means no runner uses
  that source. Each keeps its pick (shown dim) and runs on the subscription meanwhile. Why: the maintainer, "both global
  and granular control over usage sources", picked "Global is a master gate" and "Separate switches", "make sure it
  works like a radio button", then "lgtm" on dev/mockups/settings-api-credit/settings-api-credit.png. And its narrow
  layout keeps the boxes. Under BOX columns each runner stays in its box, model and effort on two lines, lines wrap
  inside, never cut. Why: the maintainer, "narrow layout is bad", then "lgtm" on narrow.png there.
  Then (2026-10-25): the 2026-10-22 "API credit used up" line in queue.log was false. The sessions got "Credit balance
  is too low" because the $200 credit (granted 2026-10-22, expires 2026-11-25) was not granted yet. When it really runs
  out, the runners fall back to the subscription by themselves. Never state a balance that was not read this turn (the
  maintainer, after "$196.60 left of $200", with the Console showing $132.51: "never assume the credit total balance if
  you don't know").
  Then (2026-10-30): a fourth source, Antigravity, the maintainer's Google AI Pro plan, and every runner picks it. The
  runner starts `agy -p` (Antigravity's command line, already signed in on this Mac, run like `claude -p`) with the same
  model the session would get. That is Claude Sonnet 5.5 or Opus 5.5 at its effort. It runs with no approval prompts, in
  the item's worktree. When Google's quota refuses a session, it goes on at once on the subscription. The runner tries
  Antigravity again after the refill (the time the refusal names, else 5 h). A master switch sits beside the other two.
  Antigravity's sessions never count against the Claude week. The subscription is kept for what needs Claude Code. That
  is the maintainer's job (PR Watch's reviews, their tickets), their own sessions and the dev chat. A newly granted API
  credit is spent first, since it expires. The dev chat's helpers move to Antigravity as T3 Code threads, each in its
  own worktree. This happens once T3's default permissions are Full access (auto mode refuses to set it). No allow rule
  for `agy` (the maintainer: "why do you need direct access to agy if you have t3 chat"). The runners start `agy`
  themselves: they run at night and never wait on a window being open. Antigravity never blocks work (the maintainer:
  "make sure antigravity usage doesn't block work, if exhausted, switch"). A runner's session that is refused, ends with
  no result or goes silent goes on at once as a Claude session. A helper's T3 thread that does the same is switched at
  once to Claude in the same thread, its context kept. Antigravity is tried again after the refill. Built in the
  TypeScript runner, although tools are Rust now, because it is small, needed now, and carried over in the tools' move
  to Rust. Why: the maintainer, 2026-10-30: "analyze on max how to best delegate and spend usage between existing
  subscriptions", "I don't want any approvals blocking work", "I also don't want to participate in the process of
  connection", then quiz: "Queue it, all runners", "I'll add the rule", and T3 "Keep it". That week, the runners took 30
  % of the Claude week, the dev chat about 20 %, PR Watch 13.5 %. Antigravity offers Claude Sonnet 5.5 and Opus 5.5
  beside Gemini, each family with its own 5-hour refill and weekly cap, numbers unpublished.
  Then (2026-10-30, 23:20): Cloud leaves the sources. Cloud credit cannot be bought. The one-time launch credit ran out
  on 2026-10-17, and cloud sessions now spend the same Claude week as the subscription. Paid extra usage is billed at
  API prices for local sessions too, which API credit already covers. Source offers Subscription, API credit and
  Antigravity; the cloud switch and the runner's cloud path go (tools item drop-cloud-source). The same evening every
  runner's source became Antigravity and its switch went on. Why: the maintainer, "is cloud a viable source? ... can it
  be purchased I mean, if not, I don't think we need that choice anymore", then quiz: "Drop it" and "On for all five
  now".
  Then (2026-10-31): on Antigravity, grooms and the docs sweep run on Gemini 3.8 Flash; plans and builds keep Claude.
  The two families have separate pools (that night 23 % of the Claude week left, 89 % of Gemini's), and a refusal holds
  only its own family. Why: the maintainer, "have you weighed the agy model usage rates relative to their capability, or
  are you using claude models in agy cause its consistent?" (it was consistency, not weighed), quiz "Grooms and docs on
  Gemini Flash" (tools item agy-light-sessions-gemini).
  Then (2026-11-01): every session runs on Claude again, grooms and the docs sweep too; no Gemini model is used. Gemini
  3.8 Flash on high scores 31 on Artificial Analysis' index, as Sonnet 5.5 on medium (30). That is against Sonnet high's
  41, at $7.77 a task against $1.64; its read-only queue check named two items shipped that were not. Why: the
  maintainer, "keep all claude".
  Then (2026-11-03): every build and fix runs on Antigravity's Gemini 4 Argon high first; plans, grooms, reviews and the
  docs sweep stay on Claude. When Argon's week is out or a run stops partway, the session goes on as Claude at once, as
  today. Why: Argon's week was 100 % left and Antigravity's Claude week 1 %. Argon trails Claude by 3 to 8 points on
  coding boards, far above Flash (dev/topics/antigravity-argon.md). The maintainer: "nah, I want some coding tasks
  building, why not?", then "every build on Argon first" (tools item builds-on-argon).
  Then (2026-11-06): with both switches on, a session goes down one order. The order is API credit, Antigravity's Claude
  models, Antigravity's Argon (builds and fixes only; plans stay off it), the subscription. A used-up source is skipped,
  never switched off. API credit's switch stays on when the credit runs out, and pressing Antigravity's switch no longer
  wipes its wait. A source comes back as soon as it can. Antigravity returns at its refill time, read from its quota.
  API credit returns an hour after its refusal, by the next session trying it (a refused call costs no tokens, so no
  probe). The runner's Source dropdown stays, so a runner can still be held to one source. "Argon" means the strongest
  Gemini for coding Antigravity offers, not a fixed name. Why: the maintainer, "I want to be able to switch both of
  those, to keep them on, but the fallback still would work", "as soon as available use those", "API > Antigravity
  (Claude) > Antigravity (Argon - or latest strongest for coding) > Subscription", quiz "It stays", "if it can be code
  only, no token usage, then hourly is ok", "Keep plan off Argon" (tools item source-order).
  Then (2026-11-06, 13:36): the order is set in Settings, not in code. A small Sources table under By size holds a Plan
  order and a Build order, shared by all runners. Each step is a source. Antigravity steps also name a model, picked
  from the models agy lists live, so a new Google model shows up by itself. API and subscription steps use the runner's
  own Plan or Build model and By size effort. Steps can be added, removed and moved. A runner's Source dropdown says
  "Order" or holds it to one source. The defaults are today's. Plan is API, Antigravity Claude, subscription; Build adds
  Antigravity Argon before the subscription. Why: the maintainer, "I want to be able to configure in settings what I
  want for plan and for build, what kind of approach, not hardcode (no argon for planning) what if google releases a
  cool coding model", quiz "One per stage" and "Runner's model".
  Then (2026-11-08, 01:32). The docs sweep and the errors triage run on Gemini 3.8 Flash through Antigravity again,
  reversing "keep all claude" (2026-11-01). Saves up to 3 % of a week. Risk: Flash once called two unshipped items
  shipped. The maintainer picked it (topic week-split).
  Then (2026-11-08, 02:14). The API credit and Antigravity switches get one place, for runners and jobs alike. It is a
  Sources card in the left column under Runners and Jobs. It holds both switches with their used-up and quota lines,
  which leave the Runners card's foot, and the Plan and Build orders. Every runner and job has "Order" in its Source
  dropdown, and it is the default, stored as no key. A row can still be held to one source. A job follows the order of
  its stage, Plan for groom, doctor and triage and Build for the docs sweep. A job held to Antigravity on Gemini Flash
  falls back to its Claude model when Flash is used up. That is Sonnet for the docs sweep and Opus for the triage. It
  does not wait. Why: the maintainer, "I still don't like that we configure API and antigravity in runners, either
  duplicate them , or find a common place for them cause it affects jobs as well as runners", then a yes to the mockup,
  B with B1 (topic sources-place, tools item source-order).
- **A dev board card's status stays on its title line when it is open (2026-10-25).** "▾ PARKED  2", "▾ QUEUE  62
  waiting", "▾ DONE  3 today": the same line as folded, and the body no longer repeats it. It wraps under the title
  only when it does not fit beside the buttons. Why: the maintainer, "these should always be in the title … they
  consume an extra line expanded and the title has a lot of room for short messages."
- **Each dev board lane is one box, its name and counts in the top border (2026-10-25).** "╭─ ▾ FEATURES  ● building
  · 4 waiting · 7 done · 0 parked ─╮", its four cards (In flight, Queue, Done, Parked) inside, a blank line between
  lanes; a folded lane is its box's two border lines. It costs 4 columns of row text (76 to 72 at 80 columns). Why:
  the maintainer, "maybe we should've just used cards instead of header titles with a line", then "B: lane box" on
  dev/mockups/lane-cards/{narrow,wide}.png.
- **A band has no line under its chevron (2026-10-25).** Every band (Your turn, Author's turn, Quiet, Not reviewed,
  My PRs' bands) opens with its content after the chevron's column but no line in it. A fold inside a card keeps its
  line (the fold line decision of 2026-10-24 stands there). Why: the maintainer, "I think chevrons in other repos view
  don't need lines", then "Every band".
  Then (2026-10-25) an opened My PRs card's body (and the folds inside it, Not ready, Settled, optional checks) starts
  at the title column. That is 32 px, after the 8 px pad, 18 px chevron and 6 px gap, not 14 px. It matches Review
  bands' 42 px and My tickets' +26 px. Why: the maintainer, on dev/mockups/band-no-line/band-no-line.png, "now that we
  removed the line for the top level chevron, I noticed that the second level chevron isn't aligned to the left of the
  text content, it is slightly to the left, is that so in the real app?", then "Queue a bug to align My PRs' opened
  card body (and its folds) with the title column (32px)".
  Then (2026-11-10) My tickets' groups (Open, Pending, Ready to Test, Closed) keep their line under the chevron and
  the line between groups. An open group, though, has no line under it, so the two lines never meet in a T. Why: the
  maintainer, "doesn't look ok when expanded the T shape, I don't need a separator under when I have expanded an item".
- **A question leaves Questions for others once its session read the answer (2026-10-25).** One answered but not yet
  read stays; questions.json keeps it whole, so the ticket's chat still shows it. And New ticket on a phone stays the
  full-height sheet with its × as built. Why: the maintainer picked "Once the session read the answer" and "Yes" on
  dev/mockups/new-ticket-phone/phone-sheet.png.
- **A shipped or done item is deleted, never parked (2026-10-25).** An item cut because it shipped in another item,
  is done, or whose test passes on main is deleted outright (git keeps it). Parked holds only what waits for a fix or
  an answer, and items dropped for other reasons. Why: the maintainer, "if they're shipped remove them completely,
  everything that is shipped can't be parked", "we cut for economy not for having a history", then "Only shipped ones".
- **While a source's master switch is off, a runner's source dot sits on what really runs (2026-10-25).** "● subscription
  ○ API credit ○ cloud", a line under it "API credit is off for all: back to it when on"; the runner's own pick is kept
  and comes back when the master goes on. This replaces "each keeps its pick (shown dim)" of the usage sources
  decision. Why: the maintainer, "it looks like we are using API credit and we're not", then "Dot on what runs".
  Then (2026-10-31): the line under the row goes, in the wide table and the narrow one. The dropdown still shows what
  really runs, and a hover on it says the pick and until when ("Your pick is Antigravity. It is out of quota, so this
  runner runs on the subscription until Fri 6 Nov 18:41.", on today's date "until 18:41"; off for all: "Your pick is
  Antigravity. It is off for all, so this runner runs on the subscription until you turn it on."). The Settings foot's
  Antigravity line says the wait once, "Out of quota, back at 18:41". It adds the day when the time is not today ("back
  Fri 6 Nov 18:41"). The runner's log line and its message to the dev chat say the day the same way. Why: the
  maintainer, on dev/mockups/antigravity-note/sheet.png, "looks bad, not neat, out of place, the messages about
  antigravity, maybe it should be in the antigravity line? given that it is the same message", "so no need for that
  text", "would be nice to know the date as well", quiz "2 with the hover" (tools item settings-flat-dropdowns).
- **A teammate's PR row has Stages at the right end of its second line, right under "…" (2026-10-25).** "…" stays at
  the right end of the title line. Stages ends at the same right edge on the byline, on every row of a band. The title
  gets the first line. Replaces the title-line place of "The state map's button is called "Stages" everywhere"'s
  2026-10-25 Then. Why: the maintainer, "there's something wrong with the alignment of the stages when ... is
  present", "can you put the button on the second line?", picked "Stages on two, … on one", "aligned to the right
  under ...".
- **The Tests heading says what every lane says; the test run's words sit in its In flight (2026-10-25).** "▸ TESTS
  stopped · 2 waiting · 0 done · 0 parked"; "Last run v1.259.10 · 3 failing · 3 queued" is In flight's first line (a
  running run shows there already, with its bar). In every lane box the words never touch the buttons and never cut
  mid-word. Why: the maintainer, on "3 q…[ Pause ]", picked "Run into In flight".
- **A dev board lane is a card like the others: its name and counts on its title line inside the box (2026-10-25).**
  "▸ FEATURES  done · 0 done · 3 parked" as USAGE or SESSIONS draw theirs, the buttons at its right end, its four cards
  inside when open. Replaces "Each dev board lane is one box, its name and counts in the top border". Why: the
  maintainer, on the built border look, "I don't like this style", "should be like this" (a screenshot of USAGE,
  WAITING ON THE SIDE, SESSIONS and RELEASED folded).
- **A runner's red error goes to the dev board's Errors card, is sorted by the errors loop and queued as a tools bug item; Notifications keep only news (2026-10-26).**
  "Runner stopped", "Bug runner stopped", "Bugs inbox:/Tests inbox: ... not applied" and "Stuck: ..." become Errors
  records. They carry the source "Tests runner", "Bug runner" and so on, next to the installed app's records. The errors
  loop sorts each one as it does the app's (a bug item, known, network, other); a bug item goes to the tools lane. The
  Errors row shows what the sorting made of it ("queued: tools bug <title>"). Notifications show releases, test results
  and costly builds only. The dev chat (`pr-watch-dev`) gets one line per new record. The path exists
  (`tellSession('pr-watch-dev', line, folder)` in `runner/ts/flowworld.mjs`, used by the flow watch and the clone wait,
  `runner/ts/livewait.mjs`), so no new path. The errors loop calls it once per record. Why: "Tests inbox: inbox not
  applied: fatal: unable to read tree (a79d72d2e5f..." sat unseen on the board; the maintainer, to "Where should the
  runners' red errors go?", "Errors, sorted, and I'm told". The picture, `dev/mockups/runner-errors/errors.png`, waits
  for the maintainer's yes before the item is queued.
  Then (2026-11-03): the loop reads PR Watch's errors with `prw errors --json` and acknowledges them with `prw
  errors-ack`. When it cannot read them, the Errors row says so in red with the reason, never as 0. It queues an app
  defect in the Rust lane, as DECISIONS "No work goes into the old Python app after the switch" asks. `run-queue.sh
  restart` starts the loop again on new code. Each error record carries the release it happened on, and "came back"
  reads it there. Why: since the switch on 31 Oct the loop had called `pr-watch-ctl.sh`, which the app no longer ships,
  and it said nothing. PR Watch's Errors link showed 29 open errors while the row showed none in progress. The
  maintainer took the quiz's picks on 2026-11-03 (items errors-loop-reads-prw and rust-error-records-carry-release).
  Then (2026-11-13). The row says "not queued" only, as `inbox-take` is gone and so is its "inbox not applied". Tools
  item inbox-goes.
- **A fix that is no commit is done without a push, and its session is told once to apply it.** This holds when every
  finding is settled. The diff your session sent for the review's read names only files that exist on this Mac outside
  the repo. An example is a description it wrote in its scratchpad. No push can carry it. The findings fixed locally
  become `done` (the same step a carrying push takes, `localreview.mark_done()`). The read goes. The session is told
  "Nothing to push:
  apply the new description on GitHub yourself and post your replies with `<command>`" (`bin/fixpush/nopush.py`). A
  path of the repo, a diff read in a checkout, a comment's or a handed change's fix keep waiting for their push.
  PR Watch writes nothing to GitHub. Why: the maintainer's dev chat, 2026-10-26 ("is this frozen or what"). Trading
  #201 sat in Pushing · "Fixes not pushed" for 80 minutes over a description-only fix.
- **Every chat can read everything the app knows, with PR Watch's own read words. Its own tools are free too
  (2026-10-26; every read in every chat, 2026-10-29; free tools 2026-11-12).** This Claude Code has no Grep or Glob
  tool. So the New ticket chat got the words of `bin/chatreads/` in its spec's `ctl_words`. That chat is the only chat
  with its own session that `bin/chatstart.py` launches, besides future ones. The words are `code <repo> <pattern>` and
  `code <repo> show <path>` (git at origin's main of a watched repo, fetched first, never the work tree). They also
  include `board open` and `board "<words>"` (the team's open tickets, or a search by words). The rest are `prs
  all|<repo>`, `pr-checks <repo> <number>`, and `refs` (the reference repos). Each only reads; the guard allows only the
  words a spec names. The Ticket chat borrows the ticket's session, which already runs every word; its message only
  names these. A rule is `<word> *`, so a word with no argument is not allowed. The session says `board open`, `prs
  all`. Why: chat d8967421, 2026-10-26: the New ticket session could not check Jira for a duplicate or find the PR
  behind a failing check. The maintainer said "you're the boss".
  Then (2026-10-27) the Ticket chat has its own session and its own word list. The list is made from one table per spec
  with the guard's words and its first message. A word may run bare only where its table says so. ("A chat has its own
  session; it reads its card's sessions and messages them only through PR Watch", 2026-10-27).
  Then (2026-10-29) the reads are one list that every chat has. Only a chat's changes stay its own (New ticket its
  draft, the Ticket chat its messages to its ticket's sessions). The list is everything the page shows, by one word over
  the page's own read addresses. Those are cards, tickets, sessions and their history, Activity, Errors, Logs, Usage,
  Settings without passwords or tokens. So a new screen is readable by every chat at once. The list also holds what the
  page does not keep, read from GitHub and Jira. That is a PR's description, changes and comments (open or merged), one
  ticket's whole text, main's history of a file. Why: the New ticket chat of API-5121 could not read #172's changes and
  said "I could not read the #172 diff here, only its title"; the maintainer, 2026-10-29: "there is a presumption that
  an AI chat in an app knows everything about the app, or at least can check everything", then "yes".
  Was: each chat's spec named its own reads (New ticket: `code`, `board`, `prs`, `pr-checks`, `refs`).
  Then (2026-10-31, `prw`): the list is `prw read list` (each address with what it holds). It also has `prw read
  <address>` over the page's GET addresses with passwords and tokens cut (a POST address is refused). Then `prw read pr
  <repo> <n>` (the checks failing on it too), `ticket <KEY>`, `board [open|<words>]`, `prs [all|<repo>]`. It has `log
  <repo> [<path>]`, `code <repo> <pattern>` and `code <repo> show <path>`, with `refs`. Each argument is checked as a
  name, a number or a path inside the repo, and a bad one exits 2. The bare-word bug cannot come back, because a kind's
  table is the guard and the first prompt.
  Then (2026-11-12 12:25) a chat's session may also read with its own tools, as your settings allow. PR Watch's read
  words stay as the way to read what the app knows. Was: never Grep or Glob or free Bash. Why: a chat's session is your
  own Claude session now ("A chat has its own session", its Then of the same time).

- **A chat has its own session; it reads its card's sessions and messages them only through PR Watch; a told session may ask back. The session is your own Claude with no guard, and it steers its card's flow (2026-10-27, ask back 2026-11-09, no guard 2026-11-12).**
  Every chat starts a session of its own; the Ticket chat no longer borrows the ticket's. A chat talks only to PR
  Watch's own sessions of its card. It reads the history of each, live or ended, read-only (`sessions <id> read`). It
  messages the story's sessions while they run (`sessions <id> tell`). A running fix session hears only about its own
  findings and comments, never a new change. Never a private review, your own sessions or another card's. A change asked
  in the chat is the event "change asked", sent through the door (`bin/core/statemachine.py`, `bin/tickets/states.py`),
  sender "you via chat". The case "the open PR needs a change" moves to Reworking. The app, never the chat, resumes the
  build session (the one conversation with the plan), the merge held while it is open. The case "the plan changes" goes
  back to Planning; an answer only moves nothing. A question to an ended session is answered from its history. Rework is
  the build session's job, never the fix session's. These wait for state machine step 3. PR Watch sends each message
  with its messenger, in the receiving session's own mode, marked, once. A session mid-turn gets it when its turn ends.
  One held by a prompt gets nothing. A gone one gets nothing, and the chat says "Resume it on My tickets". The chat
  never uses SendMessage and never waits inside a turn. The told session replies with `chat <id> say` while its ask is
  open, shown under its name. While the story's session has a question open, what you type is its answer, word for word,
  as today. A chat never starts, stops or resumes another session, pushes, writes outside its folder, writes Jira or
  changes another session's work. Each spec lists its words once (`Word(name, forms, says)`). The permission list, the
  guard's words and the first message come from it. `tests/test_chatwords.py` runs every word of every spec through the
  list and the guard, bare and with arguments. A chat's session runs on a new "Chat" row of Settings › Model, Claude
  Code's own by default. Spec: `dev/specs/chat-sessions.md`. Why: the maintainer, 2026-10-27: "didn't we agree somewhere
  that a chat session is a new session? it can interact with card related sessions, albeit PR or ticket, messaging them,
  reading their histories if they are ended, to avoid interfering with the actual session work (like fix, or other
  specialized session)"; then "own session but we need to determine a robust set of permissions and communication rules
  to avoid bugs, like not having a permission for something and stuff". To the spec's four questions, all as proposed. A
  new "Chat" model row. The story's and fix sessions (a fix session only about its PR's work). What you type is the
  answer, word for word. Live and ended history, read-only. Then, on a change asked of an ended session, the maintainer
  picked "through the table" (2026-10-27). Fix sessions keep only findings and comments, and the move goes through the
  table's door (`dev/specs/state-machine.md`, "Chat with the ticket session"). Then the Ticket chat gets `ticket-draft`,
  as New ticket has, limited to editing its own ticket and its subtasks. Only your "Update <KEY>" press writes Jira (the
  2026-10-21 press rule stays). The preview shows an edit's body as a diff, variant A (the maintainer picked "A, lines
  in place", 2026-10-27, dev/mockups/ticket-edit-diff/). It has a count line, changed lines red and green with the
  changed words marked, unchanged runs folded.
  Then (2026-10-27): "These wait for state machine step 3" now means step 5 for "change asked" and Reworking; the
  session words they named shipped on 2026-10-20. The maintainer: "step 5, as the spec says".
  Then (2026-10-31, `prw`): a chat's thread is in pr-watch.db (`chats`, `chat_messages`, `chat_asks`) and its session's
  folder is `chats/<id>/`. A chat idle for 30 minutes ends its session. The New ticket chat ends with it; the Ticket
  chat stays and your next message starts the session again. `tell` answers "Queued for <name>" and sends once, marked,
  when the session is idle. A working one gets it after its turn, and one held by a prompt gets nothing. After 10
  minutes without a reply, the chat says "<name> has not answered yet". The story's `ticket-needed-done <id>` takes its
  own ask back; another story's is refused. A change asked through the door waits for rust-pr-flow.
  Then (2026-11-09 14:04) each My PRs card and each opened My tickets row has a chat of its own, with your authority. It
  unblocks its card and tells you the state of the card's sessions. Its head lists those sessions with their live state,
  your own session first. A switch that can be flipped back flips at once, with Undo in the thread. A rebase, a push, or
  a session start or stop is a step you press first. It shows the same rows as the card's dialog, plus Scope and Undo.
  The chat may message your own session, and each message shows in the thread. While your session holds the ticket, a
  pressed rebase runs as Rebase now does. The chat then tells your session to pull before its next push. It may edit PR
  Watch's own comment on its PR, keeping the old body for Undo, never anyone else's. It never merges without approval,
  never force pushes over the lease, and never acts on another card. Each action is an Activity line, "you via chat".
  Chat shows only on an opened My tickets row. For card chats, the sentences above no longer hold where they keep a chat
  from starting or stopping sessions, pushing, or messaging yours. Why: the maintainer, 13:09: "I wanted a chat
  interface for the user to be able to chat with each PR or ticket, and perform actions via chat, to unblock stuff like
  we are unblocking now". Then on mockup dev/mockups/card-chat/: "One chat per card", "Switches at once, rest waits",
  "Yes, shown in the thread", "Rebase, then tell your session", "Only on the opened row" and "Yes, with Undo" (topic
  card-chat).
  Then (2026-11-09 16:35) the maintainer picked "Only after the pass (Recommended)". The card chat may not edit a review
  lock comment while its pass runs, because the pass rewrites that comment each minute. After the pass it may, with
  Undo. This narrows the 14:04 line on editing PR Watch's own comment.
  Then (2026-11-09 18:06) a told session may also ask you back with `chat <id> ask` while its ask is open. The question
  shows in the thread under its name and keeps the ask open. Your answer goes to that session, as `tell` sends it. Its
  `say` gives the result and closes the ask. A refused word states the real rule, and the chat words its asks for that
  reply. Was: the told session replies only with `chat <id> say`. Why: at 18:05 the maintainer said "yes yes yes" to the
  true refusal words, a question back, and an ask kept open for it (topic chat-wrong-session).
  Then (2026-11-12 12:25) a chat's session is your own Claude session, with its card's context and no guard. It starts
  as Start in my session does, with your settings and permissions. It has no guard hook, no permission mode and no word
  list. On top of your settings the launch allows only PR Watch's own command. Its first prompt is the card's context,
  and the `prw` words in it are advice. Its name follows the one name rule, with its stage last. A Ticket chat is
  `<ticket>-<repo>-ticket-chat` and a PR chat is `<ticket>-<repo>-<number>-pr-chat`. The New ticket chat stays
  `<id>-chat`, and Ask PR Watch is `app-chat`. Opening a chat starts nothing, and your first message starts its session.
  "End chat session" shows only while that session runs. The bottom box speaks only to the chat's session, and its
  placeholder names it. It never answers a work session's question. Such a question is a bubble with its asker's name
  and its own answer row, the same part as the card's. The recommended answer is a button, and a field takes another
  answer. An amber line over the box shows while an open question is out of view. A told session that asked back is
  answered on its bubble too. Three hard actions are never refused and never silent. They are a merge, a forced push
  that names no lease, and a change on another card. A hook answers "ask", a second hook writes a bubble with buttons in
  the chat, and your press lets the session go on. Every other prompt of the chat's session shows the same way. Work
  sessions (plan, build, fix, review, conflict, check, watch) keep their guard.
  Was: a chat's session ran under the guard on a fixed word list. What you typed was the answer to an open question. A
  chat never started or stopped a session, pushed, wrote Jira or changed another session's work. A card chat was refused
  a merge without approval, a force push over the lease and an act on another card (14:04). Those three now ask first. A
  card chat was refused an edit of a review lock comment while its pass ran (16:35). It now asks first and says the pass
  will overwrite the edit within a minute. Why: on 2026-11-12 a Ticket chat could not open a draft for its user, and his
  order went to a plan session as its answer. The maintainer, 11:24: "I don't like when a chat can't do what I tell it
  to do, and it should be generalized, when I open a chat for a PR or ticket, it only adds relevant context, but it is
  not guarded or filtered in any way, just like we do here". At 11:43: "I thought we would have a dedicated chat
  session", then "regular claude session ...-pr-chat" and "regular claude session ...-ticket-chat". At 11:45: "a guard
  only if it prompts a decision in chat with buttons and stuff, never block the user from something, it's bad". At
  12:25: "your picks", on the mockup (`dev/mockups/chat-unguarded/sheet.png`) and on the first message starting the
  session. Topic: `dev/topics/chat-unguarded.md`. Items chat-own-session, chat-answer-row and chat-hard-asks.
  Then (2026-11-12 12:46) a chat steers its card's flow as you. It does what the card's buttons do. It starts, tells,
  stops and resumes a session, flips Auto-fix and Auto-push, starts a review, and moves the PR or the ticket to another
  stage. Each is a `prw` word it runs as you. A stage move goes through the door, so the state machine stays the one
  writer. Every move a card's button makes gets such a word, and a test holds that. Only the three hard actions ask
  first. A switch it flipped has Undo in the thread, and each act is an Activity line, "you via chat". A stop from the
  chat holds the work at its stage, and nothing starts again by itself. Stop and Resume themselves are settled in the
  topic session-no-end. Was: a rebase, a push, or a session start or stop was a step you pressed first (14:04). Why: the
  maintainer, 12:46: "also, I want to be able to manipulate the flow from chat to make course corrections if needed".
  Item card-chat-steps.
  Then (2026-11-14) a chat's first prompt holds the thread so far. A message that starts a session is in it and is not
  typed again. Was: the Rust port dropped the thread, so the message that started a Ticket chat's session never reached
  it. The old app kept it (`bin/chat/session.py`, `SO_FAR`). Item port-chat-losses.
  Confirmed: "dev chat, 2026-11-14 04:03, night mode, Recommended pick of [jira-assignee-name-2]".
  Then (2026-11-14) the family refusal of `prw ticket-draft` goes with the word list, and the chat may draft a new
  subtask under its own ticket. A change on any other card asks with buttons and runs on your press, by the hard-asks
  rule above, and is never refused. Two words are added, `prw jira parent <KEY> <PARENT>` and `prw jira assign <KEY>
  <name|me>`, as the 2026-11-12 12:46 Then says every move gets a word. Was: the Ticket chat's `ticket-draft` took only
  `edit`, `body` and `set summary=`. It worked on its own ticket and its subtasks. No word moved a ticket under a
  parent. Why: on 2026-11-14 at 03:57 and 04:04 a Ticket chat refused to move a ticket or draft a new subtask. The
  maintainer moved it by hand. Items chat-own-session and jira-parent-assign.
  Confirmed: "dev chat, 2026-11-14 04:03, night mode, Recommended pick of [jira-assignee-name-3]".
- **A runner resumed under the top Pause ends the top pause; the others stay paused on their own (2026-10-27).** The
  top Pause holds every runner. Resume on one runner removes it and pauses each other runner on its own button; the top
  Pause then pauses only the runners still going. Why: the maintainer, "it's not a global pause anymore, and if I press
  on the global pause again, the one unpaused runner will pause, the rest will stay paused".
- **Items live only in the queue folders; WORK.md keeps only "Resume here" and "Rules for building" (2026-10-27).**
  Queued, parked and done items are files under `dev/queue/` (the `queue` branch). WORK.md and dev/work.md list none of
  them, and the runners write neither. Why: the maintainer, "I don't want parked items in work.md, I want them in queues
  parked", then "should it track items if we have queues as folders with items?" and "Rules only"; 21 stale "Waiting"
  lines had pointed at files gone since the folder move. Then (2026-10-27): WORK.md is the one rules file for every
  builder, Claude or not. AGENTS.md keeps only what is special to non-Claude agents and points to it (the maintainer:
  "One rules file"). Then: the kinds are defined once there, and order the queue with the sizes. The kinds: bug (broken,
  lies, or needed a person to step in), behaviour (works differently), feature (new), docs (words only), polish (looks
  only). No extra tag for "removes an intervention". Then (2026-11-03): a sixth kind, parity (Rust does what the old app
  did), sorts right after bug. Every Rust item that copies the old app carries it, so copy work and real bugs read apart
  (items-kind-parity). The maintainer: "kind - parity", then "yes".
- **Five principles every plan, build, review and proposal is checked against (2026-10-27).** Simplicity, order, rules,
  small pieces, honest state, restraint, proof, one voice, undo, written once in `dev/runner/charter.md` ("What we build
  toward"), which every runner session's prompt opens with. Why: the maintainer, "I want to make something beautiful, in
  usage, design, graphical and experiential, structural, architectural, and I believe that simplicity, order and rules
  are the keys to that goal, maybe there are more"; "this is one of the reasons I am pro components, plugins, modules
  ... like unix philosophy"; then "Write all".
  Then (2026-10-27): five, not nine. They are simplicity, order, rules, honest state and undo. Restraint, small pieces
  and one voice fold into them, and proof is how a change is judged. The maintainer: "five is good, keep undo and honest
  state".
- **Queued, parked, waiting, deleted: one meaning each, moved by the runner, every move one line (2026-10-27).**
  Queued: do it, in order. Parked: blocked on a named condition the runner checks ("Waits: item X done", "state machine
  step N", "maintenance mode", "the maintainer's word"). When it is met, it goes back by itself and the maintainer gets
  one line of what moved. Later (`dev/queue/later/<lane>/`, its row button "Queue it"): valuable, not now, with a
  "Valuable:" line; no timer, no question. Cut items: the groom moves the valuable ones to later and deletes the rest
  (git keeps them). A condition that cannot be checked, or a failed move, is shown, never silent. Why: the maintainer
  sorted about 20 mixed parked items by hand; "having park as a temporary state for the items that can't be queued yet,
  like a backlog", "by themselves, and tell me in one line what moved", "I want a smooth automated pipeline, with robust
  rules and transparent handling of edge-cases and errors". "Later", not "archive": the maintainer, "archive ...
  presumes something saved to history", then "later, with Queue it as the button".
  Then (2026-11-07): later has a "Valuable:" line that names what it waits for. That is an item done, an empty lane, a
  decision or the maintainer's word. The groom reads later and brings an item back when its reason is gone (see "Groom
  the queue means checking..."). Why: the maintainer, 2026-11-07 01:45, "not only when dry, the groom is an overseer of
  the whole devboard and it grooms the queues, making sure they make sense and are correctly organized, like an
  orchestrator".
  Was: "no timer, no question", and later was never looked at again.
  Then (2026-11-07): a done item leaves the folder once a release carries it. The overseer deletes its json and its
  text; git keeps them and the log line says which commit to restore from. One index on the queue branch keeps the
  item's id, title, size, kind, sha and release, so a "Needs: item X done" check still holds. The item stays until Mark
  all seen has passed it, so the Done list keeps its text. Why: the maintainer, 2026-11-07 02:26, "also queue groom
  should cleanup released items, no need for them to occupy space". Built in groom-overseer, part 5. Was: done items
  stayed in done/ for good (569 of them).
  Then (2026-11-07, 23:56). A done item leaves 14 days after its commit, released or not, unless a queued, later or
  parked item still needs it. No index is kept. A need whose item is gone counts as met when the queue branch's log
  shows it moved to done. The Done list reads a cleaned item's text back from git. Was: it left once a release carried
  it and Mark all seen had passed it, with an index. Tools items are never released, so 237 of 578 would have stayed.
  The maintainer, "yes" (groom-overseer part 5).
  Then (2026-11-08, 00:00). Shipping does it, not the groom. When an item moves to done, the code drops it from the
  needs of every queued, later and parked item. A later or parked item with no needs left moves to the queue. The done
  file goes in the same commit, and the Done list reads it back from git. No item stores its dependents, since two lists
  of one fact drift. Was: the groom deleted done items at a sweep. The maintainer, "it's not a grooms job, an item that
  other items depend on is done - those items unwait anymore, automatically, in code".
  Then (2026-10-27): an item that depends on other items is not parked. It stays in the queue with the items it needs
  listed (`Needs:`). The runner skips it, in any lane, until each needed item is done, and picks the next one. The board
  shows it in the queue list as "waits for <item title>", never under Parked. A needed item that was cut or does not
  exist is shown, never silent. "Parked" means only waiting on something that is not a queue item. That is the
  maintainer's word, maintenance mode, or work not queued yet (e.g. "state machine step N" while that step has no item).
  Why: the maintainer, "why do we need parking with waits for if we have a queue which is ordered", picking "needs in
  the queue; park only non-item waits". It fixes: alive-readers stayed parked after alive-one-check shipped; sm-step6-3
  had to be parked by hand because the runner ignores `Needs:` lines.
  Then (2026-11-08, 01:28). Later becomes Waiting. It holds only items with a need still open, each need a real item in
  its `needs` field, never words alone. The queue holds only items that can build now, the first of each chain. When a
  need ships, its waiting items move to the queue by themselves. Parked keeps one meaning, something went wrong.
  Was: an item with open needs stayed in the queue as "waits for" (Then 2026-10-27), and later held items kept for a
  reason in words. The maintainer: "the first in the chain to be built, that doesn't wait for anything, should be in the
  queue, other items in chain waiting, should be in Parked, or renamed to Waiting".
  Then (2026-11-14): a clash with main on the tools lane is settled by a short session, as the other lanes do it. It
  parks only when that session fails. Why: seven tools items parked on a clash from 2026-11-07 to 2026-11-14, and no
  runner can check "rebase it by hand". The maintainer's pick through the dev chat in night mode, 09:24, the recommended
  pick of [add-builder-missing-2].
- **"Groom the queue" means checking every queued item against the latest decisions; order is not grooming (2026-10-13,
  updated 2026-11-06).** An item that disagrees with a decision is merged into the item it belongs to. It is moved to
  later if it is valuable, or deleted (git keeps it). That is as in "Queued, parked, later, deleted". The order is the
  groom's own work (`run-queue.sh groom`), by the queue's turns. The groom runs by itself after each add. It runs the
  app and bugs lanes together, and the tools lane only when a tools item is added. No grooming by hand after an add.
  Why: the maintainer (2026-10-13), "grooming the queue means checking that all items agree with the latest decisions,
  some may be deleted, some may be merged"; a day of decisions leaves older items describing the old behaviour and a
  builder builds the wrong thing. 2026-10-06: "groom the queue, I'd rather not ask you to do it randomly, but you do it
  yourself somehow". 2026-10-19: "groom the queues every time a new item is added, build and bugs go together, tools are
  another thing, groom it only when a tool item is added to the queue". Then (2026-10-23, superseded 2026-10-27): "never
  fully drop items, make sure they're archived or something" (the tools groom had dropped "click a day on the usage
  chart" and nobody could find it). A cut item now goes to later or is deleted, per the lifecycle entry above.
  Then (2026-11-06): the Rust lane is groomed with the app and bugs lanes, and a code check runs by the clock. The
  maintainer's ask, 2026-11-06 10:27: "I need a scheduled or conditional grooming sweep of all queue items, in all
  queues, for consistency and relevance, it should be in rust in the devboard app". `prw-dev run groom-check` reads
  every lane, parked and later, with no model. It writes its flags as asks into `state/groom.json` and drops nothing.
  The watchdog runs it at most once an hour and when the queue changes. Then the maintainer, 2026-11-06 10:37: "yes to
  both groom questions". (1) A model sweep on Opus, high, on a short list. It runs at most once a day, when DECISIONS
  gained a title or the check flagged something new. Once a week it reads every live item. The weekly read costs about
  0.2 % of a week. (2) An add starts no model session when the code check finds nothing about it. That saves about 1.5 %
  of a week. Was: the groom ran after every add, for the app and bugs lanes together.
  Then (2026-11-07): the groom is the overseer of all the queues, like an orchestrator, and keeps them in sense and in
  order. It reads every lane, parked and later. It runs on an add and when a lane is empty or under 3 items. It also
  runs when DECISIONS gains a title and when an item is parked, unparked or shipped. Once a week it reads everything.
  Alone it moves a later item to queued and unparks an item whose reason is gone. It also merges items that share files,
  adds a need or a pin, and moves a queued item to later. It asks when the reason is the maintainer's word or two
  decisions disagree. A lane under 3 items takes the next ones from later, up to 5, bugs first. It starts a lane's
  runner that is down while the lane holds an item, unless the maintainer stopped or paused it. Every move is one line
  in the log and one to the dev chat, and `queue-it` or `later` undoes it. It is built in Rust in the devboard, in parts
  (queue-groom).
  Why: the maintainer, 2026-11-07 01:45, "not only when dry, the groom is an overseer of the whole devboard and it
  grooms the queues, making sure they make sense and are correctly organized, like an orchestrator"; quiz 02:11, "Build
  it (Recommended)". Was: the groom looked at queued items, asked about parked ones and never opened later.
  Then (2026-11-07, 03:09). The groom has its own model, effort and source in the devboard's Settings. Its state is a
  row of the Jobs table ("Background Claude jobs are jobs, not runners").
  Then (2026-11-08, 19:00). The groom never asks. Each case has an action it takes alone. It folds two items only when
  both change the same code for the same goal, or ask the same thing. Items linked by Needs stay apart. It fixes a wrong
  kind. The newer of two decisions wins. The DECISIONS order breaks a Needs loop. What no decision settles stays as it
  is. It reports what it did, never a question. The `groom ask` command, the asks in `state/groom.json`, the devboard's
  Groom row and the "asked" count are gone. The code check's flags are the sweep's short list. This replaces the asks in
  the 2026-11-06 and 2026-11-07 lines above.
  Why: the maintainer, 2026-11-08 19:00, "groom should not ask questions, ever, it should be an independent operator, it
  grooms, it's responsibility is grooming, not doubting itself". Was: it asked about folds, wrong kinds, specs, loose
  files and decisions that disagree.
  Then (2026-11-08, 19:30, the dev chat). A shared file alone is no reason to fold. On 2026-11-08 at 19:21 the overlap
  listed four unrelated items that only name dev/run-queue.sh. It folds only when both items change the same code for
  the same goal, or ask the same thing.
  Then (2026-11-14, 12:06). The groom folds items by feature, in every lane. All items for one feature, such as the gallery items or
  the New ticket chat items, become one item shipped in parts. Items linked by Needs become its parts in that order.
  This widens the same-code rule of 2026-11-08 above. A shared file alone is still no reason to fold.
  Why: the maintainer, 2026-11-14 12:05, "groom should fold items by feature"; 12:06, "we expanded the definition, it's
  ok". Was: it folded only items that change the same code, so many gallery and chat items stayed apart. 12:08, "same goes for all other runner queues not only features".
  Then (2026-11-14, 12:46, the dev chat, away pick). A fold stays inside one lane. A feature that needs a bug of another lane gets a Need on it, and the bug ships first as a patch.
  Why: a bug goes to the bugs lane and a feature to the app lane, so a fold has one kind and one lane. The fold command also works in one lane only.
  Then (2026-11-09, 17:51). The groom finds a lane with queued items and none it can build. It pins the item that blocks
  the chain first in that item's own lane. It says so in one queue.log line and one dev chat line. It also names a lane
  that finished nothing for 3 h with ready items. A named hold, such as the Bugs-first wait or the usage gate, is given
  as the reason and not flagged. Why: on 2026-11-09 the refactor lane sat idle from 09:13, all 20 items behind tools
  code-shape-guard, and the groom did not see it. The maintainer kept the Bugs-first wait at 17:51.
  Then (2026-11-13, 18:40). Three more moves are the groom's own, each with its why in the log. A queued item whose
  commit is on main goes to done with that commit, not deleted. A queued item that waits on the maintainer (a mockup not
  accepted, a look not settled) is parked with what it waits for. An item in the wrong lane by the Kinds rule moves to
  the right lane. Still the maintainer's: deletes and unparks with no reason, pins, new words. Why: of 107 hand moves
  from 2026-11-06 to 2026-11-13, these three kinds were 24 and the groom could make none
  (dev/notes/groom-moves-2026-11-13.md). The maintainer, 2026-11-13, quiz: done with commit, park with its why, move the
  lane.
  Then (2026-11-14, 00:59). The groom sorts across all lanes, as the priority sweep of 2026-11-13 did
  (dev/topics/queue-priority.md). It may change the queues any way it sees fit. That means order, pins, VIP, folds,
  words, lanes, parks and later. Each move has its why in the log. One exception: a delete opens a topic in dev/topics/
  for the maintainer, and the item stays until it is settled. `groom cut` parks the item and writes
  `dev/topics/delete-<id>.md` from the session's four lines, Why, Replaced by, Proof and Lost if deleted. The maintainer
  picks Delete, Keep or Later in the chat quiz. Keep is written in the item, so the groom never cuts it again for the
  same why. The dev chat never picks alone, in any mode. Why: the sweep found the app lane stuck for a day, the bugs
  waiting on app items and the app waiting on the bugs. The maintainer, 2026-11-14: "it should be the groom's job it
  being able to see the big picture over all queues", then 01:01: "the groom can edit any way it sees fit the queues,
  with one exception, when it deletes, it must open a topic". This replaces the 00:59 quiz (pin, VIP only for a stall)
  and the moves kept as the maintainer's at 18:40.
  Then (2026-11-15 15:03). The groom's sweep has no time of day. It runs after an add, on a refill and on Run now. On
  news, a new DECISIONS title or a new flag, it runs at most once in 24 h. Every live item is read once 7 days passed. Its off switch is
  the row's Pause; `groom-check sweep on|off` goes. Why: the maintainer, 01:07, "I think the groom should be
  conditional only, a fixed time is too arbitrary". Topic cron-settings, "your picks" at 15:03.
- **Background Claude jobs are jobs, not runners. One Jobs table shows when each runs, on its own conditions, and each
  has its own model, effort and source (2026-11-07).** The groom, the docs sweep, the doctors and the errors triage have no lane and
  no items. The devboard shows them in a Jobs table under Runners, in the same look. Each row has the job's state, its
  last run, its next run ("on trouble" for the doctors), its share of the week and its Session. The groom and the docs
  sweep also have Run now. The Settings table has a row for each job, with one model, one effort and a source. Each
  starts at what it used before. The watchdog starts the docs sweep once a day in a tmux session of its own, as it
  starts the groom's sweep. Waiting on the side keeps only what waits on the maintainer.
  Was: the four borrowed the Features runner's settings, its plan line for three and its build line for the docs sweep.
  The docs sweep ran inside the Features runner's loop. So it waited while that runner built, and never ran while it was
  stopped. The doctors showed as a bare "1 of 3".
  Why, from three quizzes on 2026-11-07, 03:09 to 03:17. The maintainer asked when the groom runs and how to start it by
  hand. They also asked to set its model and effort, and what the doctors are. A sixth runner would add a "not a lane"
  case to about 8 devboard files that count five runners. A runner's Start, load hold and build steps give a job
  nothing. The known pattern is a scheduled job with a Run now button, as in GitHub Actions. Tools item jobs-table.
  Then (2026-11-07, 14:16). Each row says when its job runs, and a cron line in Settings sets it. The table also gets
  the release cut, the tests job's night run and the Windows and Linux check. Next run shows the local time, the line in
  words and any event rule, such as "after each release". The Groom row's times are its model sweep, with what the last
  sweep did. Its hourly code check moves to the hover. The doctors and the errors triage start on trouble and show that
  rule as text, and their off stays the Pause. Each job's row in Settings gets a When field with the line and its words
  under it. The three timers' rows hold only that field. A wrong line is refused as you type, and an empty line means
  Off. A job is due at the first watchdog look after a cron time. So a time missed while the Mac sleeps runs at the next
  look, as anacron does. Its own rule still says whether there is work, such as a DECISIONS change for the groom's
  sweep. The defaults keep today's times. The croner crate reads the line and writes its words, with jiff. The docs
  sweep reads the changed pages daily and every page weekly.
  Was: the heading said "One Jobs table shows them, and each has its own model, effort and source". Three jobs ran 24 h
  after their last start, so their time of day drifted. The Groom row showed its code check's times, and only a command
  turned its sweep off. This entry said the docs sweep ran once a day and left out the weekly read.
  Why: on 2026-11-07 the maintainer asked that each job say when it runs and that it can be set. In their quiz they
  picked a cron line with its words over three fixed choices. They also picked croner over cron and saffron, and the
  three timers in the same item. Tools item job-when.
  Then (2026-11-07, 15:26). The jobs get a Jobs card of their own under the Runners card, with their table and a
  Settings part of their own. The runners' Settings card keeps the five runners and By size. Each job's row starts with
  Pause or Resume, then Session, as a runner's row does. A control that cannot act on a row stays in place, greyed, with
  its reason in the hover. Run now is a flat icon of its own after Next run. It is not Play, because Play is Resume. No
  bordered button with words sits inside a table. A job's Pause holds its next start and lets a running session finish.
  That is the dev chat's pick, and Airflow's pause works the same way. The tests job keeps its one Pause.
  Was: the Jobs table sat at the foot of the Runners card. The job rows sat in the runners' Settings card under Plan.
  Run now was a bordered button with words. Only the triage had a Pause.
  Why: the maintainer, from 14:45 to 15:13, "this button style has no place inside a table", "I want to be able to pause
  any job I want", "put the pause before the session button", "I think we need a jobs section ... with a separate
  settings section, not mix em all together in one settings section", "no pause button, no session button". Then "yes"
  at 15:26 to the redrawn mock. Tools item "the Settings card lines up, and the jobs get a card of their own".
  Then (2026-11-10 02:25). The groom gets a freer prompt first, then runs on Fable 5.2. A dig settles which queue moves
  it may make itself. Why: in 3 weeks it made 28 moves against 388 by hand, as its prompt forbids most moves. A better
  model is wasted while it may not act. The maintainer picked this order at 02:24.
  Then (2026-11-12). The Pause on every job is built. Its hold ids in `state/holds.json` are `groom`, `docsweep`,
  `doctor` and `errors` (the errors triage). `prw-dev run pause <id>` and `resume <id>` write them. Under the top Pause,
  a Resume of one runner or job ends the top Pause. Every other runner and job is then paused on its own. The tests job
  (`suite`) stays out of that rule, as before. The triage session's `flags()` keeps `pauses` empty. With `errors` named
  there, its Pause would end a triage that runs, and a job's running session must finish. While Doctors is paused, a
  runner that stopped with a word stays down until Resume.
  Was: only the top Pause held the jobs.
  Why: the maintainer on 2026-11-07, "I want to be able to pause any job I want". Tools item jobs-card.
  Then (2026-11-13). The devboard's group "Waiting on the side" is gone, and so are `dev/inbox/` and `inbox-take`. An
  inbox file never waited on the maintainer. The runner took it in at its next pass. "Needs your answer" stays in
  /progress only. Why: the maintainer on 2026-11-11, "your picks btw". The picks were to remove the group and its inbox
  count, with no "Needs your answer" in its place. Tools item inbox-goes.
  Then (2026-11-14). A runner's and a job's "Share of the week" is called "Share of use". It is each one's part of what
  the week used, and the parts add up to 100 %. It was a runner's units over 1 % of the week with the resets added back,
  so five runners read 131 % while This week said 49.7 %. Why, the maintainer, 2026-11-14 04:08, "2. yes". Tools item
  `share-of-use`.
  Then (2026-11-15 15:03). No cron lines. Every job runs on its own conditions, and Next run says them in words, as
  Doctors and Errors triage do. The When column, the Timer table and the croner crate go. Each job's rule lives in its
  own entry. Was: the heading said "each has its own cron line, model, effort and source". Why: no When box was ever
  changed, and a box showed a gate as the schedule. Groom said "At 12:15" and ran 19 times at other hours on
  2026-11-14. The maintainer, 2026-11-15 01:06, "these crons are confusing", then "your picks" at 15:03. Topic
  cron-settings.
- **A queue item is a JSON file in its state's folder that points to its markdown content (2026-10-27).** Content:
  `dev/queue/items/<id>.md`, prose, never moves, never parsed. State: `dev/queue/<lane>|parked|later|done/.../<id>.json`
  with fixed, checked keys (title, size, kind, lane, content, queued, pinned, confirmed, waits, valuable, parked, cut,
  done). The folder is the state, the JSON has no state field. One module reads and writes it; an orphan or invalid file
  is refused and shown. No index: the folders are. Why: the maintainer, "can we rely on structure in markdown?",
  "structure and predictability are important for the programmatic approach to work", then "queue folders store only the
  json metadata items which point to the markdown content somewhere".
  Then (2026-10-27): `content` is a list of markdown files, and `needs` a list of item ids (replaces "Waits: item X" and
  "Needs:" text). `group` is an optional id, and `steps` an optional ordered list of parts that each ship alone. All
  optional fields default to empty. The maintainer: "this way one item can hold more than one markdown", then "add steps
  from the start".
  Then (2026-10-27): seven verbs (add, park, unpark, later, queue-it, done, delete) replace drop, remove, cut, parkinbox
  and the second unpark. `pinned` means first or nothing. "Pinned: after X" becomes `needs`, "last" becomes the later
  folder. The maintainer: "7".

- **Every message to a session goes through one door, `reviews.tell` (`bin/reviews/tell.py`) (2026-10-27).** It picks
  the way by the session's state. The way is the messenger when the session takes messages. It is the window when the
  session waits at its prompt and takes none. Those are a pause's "go on", a dev session given back, the nudge to keep
  going, your session's message to the review. It is "not reached" when no process of it runs. Each message carries a
  mark. One that is in the session's log, or was sent with no answer in time, is not sent again. One line in
  `actions.log` says what, to whom, how and the result. `tests/test_layers.py` fails any `messenger.send`,
  `messages.send`, `reviews.send` or `paneinput.type_into` outside the door and `bin/core/`. The maintainer: "queue it
  whole".
- **A rebase done and not pushed shows as "solved, not pushed yet", the fix session's (2026-10-28).** When the fix
  session runs `settled … fixed` on a change that asked for a rebase, PR Watch keeps the sha of its folder's head
  (`done.rebased`, `bin/handed/rebased.py`). While the PR's head on GitHub is still the one it was done on, these hold.
  The checklist's conflict row reads "Conflict solved, not pushed yet" with the fix session as owner. Its kind is
  `rebased` and its state is Staged or Pushing, never "Conflicts with main". The Push step also reads "rebased <sha> ·
  push waits for the build, ≈ <time>". The time is when it was done plus the last wait from a change done to its push
  (`done.pushed_at`; none known, no time). A push moves the head and both go back to normal.
  Why: the maintainer, 2026-10-27, trading #201 (the fix session rebased at 16:40 and held the push for its build, about
  80 min). The card kept "Conflicts with main · You" the whole time, asking him to fix a conflict already fixed. Flow
  watch flagged it at 11 min (limit 3).
- **What a push fixed lives in the Push step, one row per fix, no hover box.** The Push step says "pushed 468f9df ·
  fixed 3 ⌄" (a phone: "pushed ⌄", the word itself the button). The ⌄ opens a small panel hanging from the step (a
  notch, heading "Last push 468f9df · fixed 3"). A row says the session's own answer for the item in one line, the
  teammate's first words muted before it. A click opens the row's own fold, with the comment, then the fix, code in
  monospace as the chat shows it. A handed change and the comments of other PRs (kept with the push: `fixpush` "others")
  are rows too. No loose "pushed … fixed …" line under the card.
  Why: the maintainer, 2026-10-27, on #121's four cut-off comments and a hover box over the cards: "wtf is this format".
  Look B of `dev/mockups/pushed-in-push-step/`, and "Yes" to the phone rule.
- **prw's tables are enums with rows as data, in their feature's crate; the door reads only the data (2026-10-30).** A
  state's id, word, owner and time limit are one exhaustive `match` (no `_` arm). A row is (from, event, to, who may
  send it), and a key with no state starts only by a first row. A move that no row allows by that sender parks its key
  with one line and is kept as a refused move. An event that already led to the state a key is in changes nothing. prw's
  logs are `<state folder>/logs/<name>.log`, archived to `logs/archive/`, apart from the old app's files in the same
  folder. `prw libfile --find <name>` with no path exits 2 and names the caches (error d48383cbe6ba). The path goes
  first.
  Why: the item "The Rust ground and the door" (the maintainer, 2026-10-29, "yes to all five and the split").
  Then (2026-11-08, topic review-mac-wait, "C2+N" at 02:58): a pass in Queued has no time limit. A PR's In review limit
  does not run while its pass is queued, running or paused. The app's park, the flow watch and Health's Late rule all
  skip it. The Running (10) and Paused (15) limits stay, and so does In review for a PR with no pass. Three things
  together make one Errors record after 10 minutes. They are a queued pass with no hold, a free worker and a start that
  fails for any reason but a hold. Was: Queued 10, In review 10 beside it. 9 false alarms in 3 days, every one a named
  session of the same PR holding the review, 0 real stalls.
- **A session says what it does through its hooks, never by its screen (prw, 2026-10-30).** The launch adds Stop,
  Notification (permission_prompt, idle_prompt), SessionEnd and PostToolUse. Each runs `prw event <session>
  stop|approval|idle|end|tool` with the hook's JSON on stdin and keeps the latest event, the state and the live line in
  pr-watch.db. The live line is the Stop hook's `last_assistant_message` and the newest tool call's description, with no
  extra Claude turn. A session's done is a row of `dones` under its own id written since its current host began. A stop
  after it closes the session (the host ends, Claude's id stays). A SessionEnd with no done starts it again once with
  `claude --resume`; a stop clears that, a second end is Stopped. A finding, a comment or Open terminal for a PR whose
  session ended resumes it under the same id, in a new host. Starting lasts 10 minutes and Idle 30 (the table's limits):
  prw closes a session past them.
  Why: the maintainer, 2026-10-30, "Sessions in prw" part 4; on 2026-10-29 two plan sessions sat idle 12 h on a Mac that
  was swapping.
  Then (2026-11-05): an idle session of another kind whose job has ended no longer holds its PR from a review. The
  review closes it, as it closes an older review, and starts. Claude's id stays, so it can be resumed. A session that
  works still holds the PR. So does one that waits for an approval or for the maintainer's answer, and one with a
  terminal open. While one holds it, the card says which and when it was last heard, never "starts next". Was: any
  session not ended held the PR, so an idle fix session whose job had ended stopped the review for 30 minutes. Why: on
  2026-11-05 a card sat at "Queued · starts next" for over 10 minutes. The review retried every 80 seconds, and nothing
  on the card said what it waited for.
  Then (2026-11-06, the dev chat added it): the ticket's row and button follow the record. A plan or build session that
  ended with no done, with the step still read, plan, build or test, is started again once. The check does it when Plan
  by itself is on. The end word's own start counts as that once. After a second end the row says "Its session ended" in
  amber with Resume, and Errors holds one record. Resume gives the session its one start again. Was: nothing at the
  ticket's level looked at an ended session, so API-4849 sat at plan with no words and no button.
  Then (2026-11-06, the dev chat added it): a status with "deployed" or "verified" in its name (Verified on Dev) counts
  as delivered for this row. A testing one does too. This is because a PR that merged before the store began has no
  picture, and the status is all there is. API-4934 showed "Its session ended" with Resume though its PR was merged.
- **The check loop runs inside `prw serve`, one check at a time (prw, 2026-10-30).** A check starts at once, then
  `check_interval` seconds after the last one ended (60 by default, 30 at least). Outside the working hours it waits
  `after_hours_interval` (3600, 60 at least). 0 is Manual in both, and then only Check now checks. The hours are read in
  local time. Check now pressed during a check waits for the next one. Shut down is kept in pr-watch.db and holds after
  a restart until Power on; Power on checks at once, except in Manual. While GitHub cannot be reached nothing is
  checked. There is one line, `paused: can't reach GitHub`, and one look every 30 s until it answers. Changes on a PR
  you are in are a new comment, an approval, a merge, a close and a required check turning red. Each is one line in
  `events.log` and one notification by `notifications.on` and the kind's own switch, none outside the working hours. A
  PR prw sees for the first time is no news. A change is one row of `KINDS` in `features/loop/src/events.rs`.
  Why: the item "The check loop inside prw serve" (the maintainer, 2026-10-30, "No releases, bigger items"). One process
  does what the LaunchAgent, the server and the review timer did.
- **Pushing is the app's job, and a session only stages (prw, 2026-10-30).** `prw fixes-staged <repo> <pr>` ends the fix
  job. The fixes staged in the PR's worktree (`checkouts/<repo>-<pr>`, one clone per repo in `checkouts/.repos/`) are
  folded into the PR's one commit. Its message is kept (`git commit --amend --no-edit`). They are pushed with
  `--force-with-lease=<branch>:<head>`, the head being the worktree's when the session said so. A refused lease (someone
  pushed meanwhile) pushes nothing. The staged items are open again, the replies written for the lost fixes are dropped
  and the PR is In review. Pushed, each reply is posted once in its thread (`addPullRequestReviewThreadReply`, a
  comment, never a review) and the PR is In review. Its findings and teammates' comments are the review's to read again.
  Auto-push is the global `auto_push.on` (on by default) and each PR's own switch (`prw switch`, kept in pr-watch.db);
  off, the PR waits in Staged. A failed push (the network) stays in Pushing and runs again at the next check. A worktree
  goes when its PR is merged or closed and no live session has its folder inside it.
  Why: the item "What prw does to a PR", part 1 (the maintainer, 2026-10-29, "yes to all five and the split"); on
  2026-10-27 "Yes, PR Watch pushes", and the job orders#167 lost was this one.
- **Errors, Health and the logs are read through prw (prw, 2026-10-30).** An error is one record in pr-watch.db per
  distinct cause (the source, the repo and the message without its numbers, ids and times). A repeat counts up and keeps
  the newest words; secrets are blanked out before anything is kept. It is announced when it first happens, and again as
  "still failing" every `errors.still_failing_minutes` (30; 0 never) until acknowledged. It is announced as "works
  again" once it stayed fixed 10 minutes. Outside the working hours, or with Notifications off, only a critical one is
  announced, and none while shut down. An acknowledged error quiet for an hour comes back (`back`) when the same cause
  happens again. Any session or the app reports with `prw report "<what>" [--pr <repo> <pr>] [--detail <text>]`; the
  caller is "reported by". `prw health` answers "PR Watch: green" or one line per problem (exit 1); `--json` carries
  `version`. The Activity and Logs sheets read the logs and the db (`GET /api/activity`, `/api/logs`). `prw events
  --follow` is the stream tools read, one versioned JSON line per move, error and session event. The support bundle is a
  zip with the secrets blanked.
  Why: the item "The check loop inside prw serve" part 2 (the maintainer, 2026-10-30). Every part reports into Errors,
  and the dev tools read these through words, not files (DECISIONS "PR Watch's public interface").
- **Auto-fix starts the fix session, and its words are the fix table's (prw, 2026-10-30).** A PR in Fixing with open
  findings, handed changes or teammates' comments gets its fix session (`prw-fix`, kind fix). That happens after the PR
  has waited 10 minutes (`autofix::WAIT`). It needs the global `auto_fix.on` (on by default) and the card's own switch
  (`prw switch <repo#pr> auto_fix on|off`) on, and no session holding the PR. `prw claim` holds it back until the PR
  leaves Fixing. Your own session, the ticket's plan or build session, is told first, once per set of work. The session
  that holds the PR hears only about its own PR. The fix words print one line and refuse with one line. They are `open`,
  `ack`, `settled` (an id and fixed, no-code, no-change or not-mine, with `--reply` and, for fixed, the folder) and
  `your-call`. `reply` is for a teammate's thread (the draft posted after the push). `change` is for a change handed to
  the fix session, which is an item `h<n>`, closed by `settled`, and it holds the merge. The rest are `claim`,
  `unclaim`, `now`, `net-failed`, `post-replies` and `fixes-staged`. A word takes its own arguments after it; the guard
  checks a form only for the words that have forms. The card's Post posts a draft once, at once. A comment that comes
  after the PR merged reaches the ticket's session marked as merged, so it asks first.
  Why: the item "What prw does to a PR" part 2 (the maintainer, 2026-10-30, "No releases, bigger items"). Auto-fix and
  its words were spread over about 15 files.
  Then (2026-11-05, plan-on-open-pr): "your own session" is the maintainer's own session. PR Watch's plan or build
  session never hears a PR's findings, which go to the PR's fix session. Quiz pick "Only the PR's fix session". Why:
  finding f1 of team-repo #138 reached API-4844's plan session, whose guard refuses every fix.
  Then (2026-11-10, fix-wait-shown): while the 10 minutes run, the card says when the fix session starts: "fix session
  starts at 11:54" in the Fix step. It also says it in place of "No session" over the open items. The time is the tick's
  own (`autofix::Wait`, as `thread.tell.startsAt`). Nothing is said with Auto-fix off, with a claim, or while your own
  session holds the ticket. Why: on a card in Fixing the rows said "No session" and the step "yours" during the wait,
  and the maintainer asked "why is it not addressing any comments".
  Then (2026-11-12 12:06, fix-starts-at): the PR waits no 10 minutes and `autofix::WAIT` goes (the rule "Auto-fix starts
  the ticket's dev session itself when none exists", its Then of the same time). The Then of 2026-11-10 ends with it.
  The card never says "fix session starts at <time>", since nothing waits for a time.
- **Behind main is the app's rebase and Conflicts with main is the conflict session's, or your session's when it holds
  the PR (prw, 2026-10-30).** A PR in Behind main is rebased by `prw-rebase` on its base's head. This happens only when
  the global `auto_rebase.on` (off until set) and the card's own switch (`prw switch <repo#pr> auto_rebase on|off`) are
  on. It runs in the PR's worktree with `git rerere` on, and is pushed with a lease on the head its owner read. Clean
  gives done(rebased). A lease lost means nothing pushed and back to In review. A conflict `rerere` cannot replay gives
  done(conflict), and the rebase stays stopped for the conflict session. A PR built on another of yours waits while that
  one is behind, in conflict or being pushed, and then moves only its own commits. Staged fixes and a push come first.
  The priority picks Pushing before Behind main, and Rebase now refuses a PR with staged fixes. Rebase now (`POST
  /api/action rebase-now`) ignores the switches; with `ask` it only lists what it would do. The conflict session starts
  when `solve_conflicts.on` (on by default) and the card's switch are on. Its words are `prw conflicts-solved <repo>
  <pr>` (the app continues the rebase, pushes with a lease). The other word is `prw conflicts-call <repo> <pr> <why>`
  (the stopped rebase is given up, your call). Each check trial-merges your open PRs in prw's own clone (`git
  merge-tree`), and "behind" and "conflicts with main" are facts of the picture. A repo with no clone yet keeps GitHub's
  facts. Every push of PR Watch is `lease::push`. A push moves the kept picture's head to what was pushed, so the next
  job's lease is the head just pushed.
  Why: the item "What prw does to a PR" part 3 (the maintainer, 2026-10-30, "No releases, bigger items"). On 2026-10-29
  PR Watch rebased orders #170 under a running fix session. The old rebase was 2,356 lines in `bin/rebase/`.
  Then (2026-11-07, 01:47). On your PR, a conflict found at PR Watch's first look starts a conflict session at once, as
  `prw` does. The old app only noted it at the first look. This is the one place where the Rust way wins in the parity
  run. Why: the maintainer, asked which way, "that's the point of auto, auto push, auto fix, auto merge, fully auto,
  etc., isn't it?". The parked item rust-parity-git-conflict is removed with no change.
  Then (2026-11-11 16:46): a "Rebase now" press that meets a clash starts the conflict session at once, with the "Solve
  conflicts" switch on or off. That session finishes the rebase. A rebase stopped in the PR's folder is never read as
  leftover files. The press aborts it and runs it again. Real leftover files refuse the press in red, with where to act.
  The check's own rebase keeps the switch. Why: on orders #195 a rebase stopped on two files at 13:04, the card said
  "Behind main" and "Leftover files", and each press went in a circle. The maintainer, 14:13: "when I press rebase, if
  there are conflicts, a conflict session should start and rebase", then "orders - ok" on [rebase-now-1] to
  [rebase-now-3].
  Then (2026-11-11 19:50): after a push of PR Watch, a picture with the head that push replaced is not kept and moves
  nothing. This holds for 5 minutes (`crates/features/pr/src/replaced.rs`). The PR waits for a picture with another
  head. Why: on orders #196 a check that read GitHub before the push sent the solved PR back to Conflicts with main ten
  seconds after it. The rebase ran again from the old commits (error a5c4947bd5c6). After 5 minutes the old head is news
  again, so a branch someone put back never waits for ever.
  Then (2026-11-11 17:12): PR Watch's own fix session never stops its rebase or its conflict session. The rebase gives
  its own stopped rebase up and runs again, unless the conflict session or a session of yours works in the folder. It
  also does not when the fix session has a file of its own staged or unsaved there. Its work is never lost. On a clash
  the conflict session closes the fix session, whose conversation Auto-fix takes up again. A rebase of the PR's head
  stopped in its folder is Conflicts with main, whatever a merge of the two tips says. Its row has no "Rebase now". A
  press refused there names who holds the PR. A rebase or a conflict start refused at two checks in a row is in Health
  (`refused`). Why: on orders #195 the fix session waited for the rebase and the rebase waited for the fix session, and
  nothing listed it. The maintainer, 17:12: "I'm away so you're gonna figure out how to fix this".
  Then (2026-11-11 19:40): a conflict session and a failing-check session never hear the PR's findings, comments or
  failing checks. Send finds no session in them. While one lives no fix session starts. The fix session starts, or takes
  its conversation up again, at the first check after it ended. Why: on orders #195 the conflict session was told a
  finding about the PR description after it had solved the conflict. Its `prw pr-edit` was refused, and it lived on and
  held the review off. The item's "Expected", queued 19:03.
  Then (2026-11-12 18:10, held-pr-rebase): on a ticket a session of yours holds, a conflict is that session's. PR Watch
  tells it once, like a finding, and starts no rebase and no conflict session. The session rebases onto the PR's base
  and stages. `prw fixes-staged` then takes a branch rebased from origin's head, not only origin's head itself. PR Watch
  pushes it with a lease on the head it read. While the conflict waits, the card says "Not ready · 1 left" and the Push
  step stays unlit; the owner stays on the row. Why: on orders #207 ORD-034-orders rebased by hand, `prw fixes-staged`
  refused the branch as diverged, and the card said "all agreed · ready to push" with Auto-push lit. The maintainer
  pushed by hand. The maintainer picked "Your session, PR Watch pushes" and "Head and Push step stop lying". Built by
  the item `own-session-conflict`.
- **What a PR needs to merge is prw's, in `prw-merge` (prw, 2026-10-30).** Ask for reviewers: once per PR, when prw
  first sees it with nobody asked (GitHub asked no person and no person reviewed). It asks one person who reviewed the
  repo's PRs merged in the last 30 days, in turn by login. This covers every PR of yours, a subtask's too. After a push,
  whoever's last review (a verdict or a comment) is of an earlier head is asked again, once per push. This holds when
  none of their comments waits for your answer. Never a bot, you or a draft. Check failing: a required check that is red
  runs again once at each head (`gh run rerun --failed`). If it is still red at the next check, the check session (kind
  check, pr-check) starts in the PR's worktree. Its words are `prw check-staged` (pushed like any fix) and `prw
  check-call` (your call). If the base branch's own checks are red, the PR is not blamed. Nothing runs again and no
  session starts. Waits: `prw wait <repo> <pr> <who> <what> [--link <url>] [--story]` holds the merge of a PR and the
  PRs of yours built on it. With `--story` it holds the whole ticket. `prw wait <repo> <pr> --after <pr>` holds it until
  that PR merged. `prw unwait` and `POST /api/waits/set|clear|after/clear` take them off. Merging is the app's, with
  `auto_merge.on` (off until set) and the card's switch (`prw switch <repo#pr> auto_merge on|off`). It merges when the
  PR is approved, every required check green, nothing open, no wait, no change asked, and not built on another open PR.
  Then it runs `gh pr merge --<method> --match-head-commit <the head it read>`. GitHub's refusal is kept. The PR is
  Merge refused with GitHub's words on its card. It is tried again once at the next check, and a new head starts again
  (Then of 2026-11-16 below). The merged list: `POST
  /api/merged/remove|clear` take PRs off the page. `/branch|branches` delete the head branch on GitHub (never from the
  phone), unless an open PR is based on it or opened from it.
  Why: the item "What prw does to a PR" part 4 (the maintainer, 2026-10-30, "No releases, bigger items"). On 2026-10-29
  orders #170 waited with nobody asked. The old merge's parts were spread over `bin/reviewask/`, `failingchecks/`,
  `checksession/`, `mainred/`, `waits/`, `automerge/` and `merged/`. Known gap: a push that only rebased also asks
  again.
  Then (2026-11-15): the check session's call shows plainly, and you can try it again. `prw-merge` keeps each rerun with
  its time and who ran it. The card shows the rerun line and the check session with its kept screen. Its call row
  says "The check session could not fix <check>" with the session's reason, as the old app did. A conflict session's
  call gets the same row. The call row has the press "Try the fix again". It moves the PR from Your call to Check
  failing, and the ended check session is taken up again in its own conversation. This is the one exception to "once
  per head and check", and it never runs by itself. Sometimes the check session's call is the PR's only cause, and
  that check is now green at the head. Then the app takes the PR out of Your call, to where the picture says.
  Why: on 2026-11-14 #214 showed only a red test and Re-run. PR Watch had rerun it, and its check session had named a
  cause outside the repo. The maintainer asked "really, all I can do about a failed test is a rerun?" and "is there
  not button to fix failed tests?". They said yes to all three parts (2026-11-15 00:27).
  Then (2026-11-15 00:38): every step after one that is not done shows its default wait, such as "after the push". It
  keeps no fact from before, because that fact is stale. While the check session fixes, Fix is the live step and Push
  and Merge wait. The maintainer asked for this on the picture of the card.
  Then (2026-11-16 13:09): this entry follows "Merge only into main" again. A refused merge is tried again once at the
  next check, and a new head starts again. After the second refusal at one head the card is yours, with GitHub's words
  and "Try the merge again". A head the app just pushed waits for its own checks and approval before a merge. Was: no
  try again, so orders#207 stayed in Merge refused with no way out. The app had tried the merge in the second of its
  own rebase push. The maintainer picked "Retry once per head" ([waits-for-your-call-3]) and wants one coherent app.
- **When review passes start, and the queue, is prw's, in `prw-reviews` (prw, 2026-10-30).** A PR of someone else that
  is In review (its head not reviewed) gets a pass by itself. That needs the Automatic review switch and its repo's on
  (`auto_review.on`, the repo's `auto_review`). It must also be no draft and within `auto_review.max_lines`, and a
  worker of the queue must be free. It waits outside the working hours and past `auto_review.max_per_day` (counted on
  the local day, at each start). Over the size it starts no pass and the card says why (`notStarted`). One pass per
  head: a pass that was stopped or whose session ended is no try. It starts again by itself only for a new head. Review
  now (also `prw review-now <repo> <pr>` and Go first) queues that PR at the front in press order, out of your order. It
  works at any hour and also with nothing new, but within the size and daily limits. Over one of them it refuses with
  the reason. Order: asked first, then yours (`prw queue-order <repo#pr> ...`, `--auto` to forget it), then the ones
  that waited `auto_review.max_wait` (900 s), then the smallest. `auto_review.at_once.prs` workers run at once (1 to 8,
  1 unless set); a raise answers `ask` and saves only with `ack`. A PR sent to the front of a full queue answers `busy`.
  Its answer (`review-busy`: pause, add or wait) pauses the review that started by itself last, adds a worker, or waits.
  `always` keeps it as `auto_review.when_busy`. The paused one goes on first once that PR started. Pause, Resume, Stop
  and Close are the page's presses (`POST /api/action review-pause | review-resume | review-stop | review-close |
  review-busy | queue-order | at-once | review-now`). One held record per pass. Each reason (hours, limit, pause) has
  its since and until. The one that ends last is named on the card (`queued.held`, all in `queued.holds`). A Pause has
  no end and wins. The pass table has `stop` (you) from Running and Paused, and `pause`/`resume` by you.
  Why: the item "Reviews in prw" part 1 (the maintainer, 2026-10-30, "No releases, bigger items"). The old
  `bin/reviews/` is 7,472 lines and why a pass waits was kept in five files. Known gaps: the usage and network holds
  (prw does not read the plan's usage yet; the check loop pauses whole when GitHub is gone). Also the quiet time of a
  raise and of an author at work, and the My PRs queue (part 3).
  Then (2026-11-03): a pass stopped at its time limit is the one exception to "no try". It is tried once more by itself,
  as "A pass stopped at its time limit is tried once more by itself" says. Was: a stopped pass is no try, and starts
  again by itself only for a new head. Why: this entry had dropped that retry in the port; the older entry stands.
- **The review session's words are prw's: `prw review ...`, one lock, one footer (prw, 2026-10-30).** A pass runs `prw
  review start-pass <repo> <pr>` (the claim, then one lock). The lock is a change request whose body is "Reviewing ·
  step N of 6". From step 1 it has "How this review works" as its own closed fold. Its other words are `heartbeat` (the
  step and detail; the check also refreshes a live lock after a minute). `post <file>` posts the findings, one COMMENT
  review, never a change request or an approval. The rest are `threads`, `resolve`, `hide`, and `end-pass --head <sha>
  --verdict approve|request|comment|none [--note <file>]`. End-pass gives the lock its final body, dismisses it, posts
  the verdict and the triage note (the note before is deleted). It marks the head reviewed only when both went up, and
  always frees the claim. It starts the posting as a program of its own and answers within 30 s; past that it says the
  posting goes on. A post GitHub refuses or does not answer in time is exit 1 and one line, marks nothing and frees the
  claim. A lock left on comes off with its final body at the next check (`prw review tidy`). What a pass may end with
  follows the PR's rule. The most specific wins: a repo and a login, a repo and a group, a login, a group. After those
  come a repo, the repo's own entry, then Everyone's `review_level`. Comments only, also when no rule answers, refuses
  an approval and a change request with nothing posted. Full review with `auto_approve` off refuses an approval and
  offers the head instead. Approve on the card (`POST /api/approve`) then posts it once, at that head. Every comment prw
  posts on GitHub ends with `<sub>🤖 Written by AI. It can be wrong.</sub>` (inline comments of a review: `<sub>🤖 Written
  by AI. If this comment is wrong or you disagree with it, resolve the thread.</sub>`); `prw_core::footer` adds it,
  once, and an edit keeps one.
  Why: the item "Reviews in prw" part 2 (the maintainer, 2026-10-27: "a footer note on each github comment ... generated
  by AI"; 2026-10-30, "No releases, bigger items"). On 2026-10-28 end-pass marked PRs reviewed with no verdict posted.
  It said "final status pushed" when GitHub refused it, and ran past the 120 s Bash limit. Known gaps: the lock's
  stepper and "What the review checked" fold, approving again after the dismissal dropped an earlier approval. Also no
  approval on a PR that conflicts with main, and a stacked PR never approved.
  Then (2026-11-09 20:06), PR Watch writes the whole frame, the triage note's first line too. It cleans the session's
  progress and waiting lines like its questions. The lock's words stay in Rust, with no template file. The maintainer
  said "rebuild means no template". A built-in template still needs a rebuild to reword. Item bugs pr-lock-frame.
  Then (2026-11-09): the stepper and an open "How this review works" fold are back; see that entry's Then of 12:50.
  Then (2026-11-04), see "The review lock shows its six steps as rows from step 1": the lock holds one row per step from
  step 1, and "How this review works" is no fold. Was: "How this review works" as its own closed fold, from step 1.
- **A claim on a ticket puts it in Not yours, and a ticket's checkout goes only when nothing is lost.** `prw
  claim-ticket <KEY>` keeps the claim (the first stays). It moves the ticket and a story's subtasks at work to Not yours
  and ends their sessions. It makes the session's `step`, `ask` and `question` exit 3; the check never takes a claimed
  ticket back and Start refuses it. `prw unclaim-ticket` moves them to plan and their conversation goes on. A subtask
  that goes to plan gets its plan session at once. A ticket's checkout is removed once all of these hold. Its step is
  finishing, over or done. Every PR of it is merged or closed. No session works in the folder and `git status` is clean.
  The ticket keeps its repo.
  Why: the item "Tickets in prw" part 4 (the maintainer, 2026-10-30, "No releases, bigger items"). The old claims.json
  and the checkout sweep lived in two files each. The removal runs `git worktree remove --force`, so unsaved work stops
  it.
  Then (2026-11-10): a ticket row you claimed has a Give back button on My tickets; an own task has none. With your own
  open PR, Give back moves the ticket to PR open and starts no plan; PR Watch then rebases and watches that PR. A
  teammate's PR or branch still refuses it. With no PR, it goes to plan as before. A card of a claimed ticket's PR names
  you, not PR Watch: "Behind main · you claimed API-5412". Why: API-5412 was claimed by Start in my session, and its PR #194
  sat behind main. The unclaim refused because of the ticket's own PR, and the card said PR Watch should act. The
  maintainer, 00:59: "a button that restores the ownership to the app"; picked at 01:05.
  Then (2026-11-13 03:03, give-back-name): Give back is named Claim, and a claim is ownership, with one owner at a time.
  A move hands it over and the old owner is told. Claim is a red word on the row and asks first. The server words the
  question. It says which session has the ticket, working or idle since when, and that PR Watch may then rebase and push
  its PRs. On yes the old session's hold on the PRs ends at once, as the fix hold's take. Its words on them are refused
  with "is taken". It keeps running and gets one message, and may claim again. A session's `prw claim-ticket` still ends
  PR Watch's session with no question. The row names the owner ("Claimed by ORD-034-orders · idle"), and a claim names
  the Claude session that ran the word again, as the Python app did. A `Claim` type reads the note into an owner enum,
  and the planning steps' door asks for no claim. App item, folded into mytickets-row-words. Why: "Give back" read as
  letting go, while it hands the ticket to PR Watch. It also moved nothing from a running session of yours, asked
  nothing, and named nobody, since the Rust port lost the claimer's name. The maintainer, 02:31: "name it just Claim",
  "there should be safeguards, maybe a confirmation dialog", 02:32 "remember borrowchecker?", then 03:00 picked keep the
  session running and told, and keep a session's claim with no question.
  Then (2026-11-15 01:22, claimed-pr, the dev chat, the maintainer away): a claimed PR is read only on My PRs. It
  counts for a claim on the PR's ticket or its story. The card says "Claimed by ORD-034-orders · idle since 01:22",
  and a closed row says "claimed by ORD-034-orders". Claim is the red word at the bar's right, with the same question
  and move as on My tickets. Auto-fix, Auto-push and Review now stay, grey, with the reason on hover. The fold's rows
  name the claim's session as owner and draw no act. What only reads stays. The private review at a new push still
  runs. A `prw claim <repo> <pr>` alone keeps today's card. Third part of the Claim item, after the two htmx items. Why:
  the maintainer, 2026-11-14 23:41, "if my session claimed a PR, it should be read only in My PRs with a mention
  somewhere that it is claimed and by what (session name), also the Give back ... in My PRs as well". DECISIONS puts a
  running session's controls on My PRs. Open: whether re-run, the reviewer ask and Auto-merge stop under a claim.
- **Settings › Usage in prw keeps its state in pr-watch.db, and a held review names the limit (2026-10-30).** The
  reading (5 min), the failed read, the units a % costs, the resume hold, what holds each kind and the day told are
  notes. The notes are in pr-watch.db (`usage-plan`, `usage-per-point`, `usage-held`, `usage-waits`, `usage-told`), not
  in the files of `<state folder>/usage/`. A learned % costs is learned again from the next reading of 10 % or more.
  Every session starts through `prw-sessions`' `launch::start`, which refuses with the limit's sentence (your own chat
  never waits). A queued review keeps a `usage` hold with its `limit` ("week budget") in its held record.
  `PRW_PLAN_ADDRESS` and `PRW_PLAN_TOKEN` are the tests' stand-in. With them the secret store is never touched. Gaps for
  later items: the chart, the week's series and `POST /api/usage/mine`.
  Why: the item "Settings and Usage in prw" part 2 (the maintainer, 2026-10-30, "No releases, bigger items").
- **Every lane's Done holds what it finished until Mark all seen, and nothing else clears it (2026-10-30).** Features,
  Bugs, Tests, Tools and Rust show the same sections from the same code. They are the item in flight, Queue, Done,
  Parked and Later, each shown only while it has something. Done lists every item and part the lane finished since its
  last Mark all seen (every one when never pressed). It is read one way for all five, with no cut at midnight and none
  for the log's size. An app lane's item shows once a release carried it live. Why: the maintainer, "am I mistaken or
  there's no done section in tools queue? make sure all queues have all sections, and share some kind of common
  component to avoid code duplication ... done is never cleared automatically". Tools' Done had been empty since 10-25
  and its read named the branch as a pattern git takes for `queue/*` (tools item done-for-every-lane).
- **A test that fails on main too still holds an item that adds a failure of its own (2026-10-30).** The runner compares
  the failure lines of the item's run and main's (each failing test and subtest, each entry an assertion lists). A line
  only the item has holds it and is named. The same lines do not hold it. No test to run is said and skipped, never
  called a failure. Main is made green first (Rust item architecture-test-green, VIP). Why: main failed
  test_architecture from 12:34 that day. The rule "fails on main too, not held against it" let new breaks in unseen
  (team ticket keys in Rust code at 22:01). The maintainer's quiz: "Clean main, then hold new breaks".
- **The devboard's read moves to Rust in parts until the window starts no node: each part typed, wrong values shown in
  red, tested on real files (2026-10-30).** Three time-tested patterns, one plan. The strangler fig, finished (Martin
  Fowler): what node's read still gives the window moves to dev/board-window/src/reader/ part by part. Each part deletes
  its TypeScript twin. The last one deletes the reader, its agreement test and the window's node call, and keeps
  /progress as a Rust command. Parse, don't validate (Alexis King): each part reads into Rust types once. A missing
  field or an unknown value shows in red where it belongs. It is counted in the header beside "Nothing stuck", never as
  a blank, a zero or an empty list. Don't mock what you don't own (Freeman and Pryce). A reader's tests run on a temp
  git repo and real state files, never a faked git. Part 1 is every lane's Done (tools item done-for-every-lane). Why:
  the maintainer, "how do we introduce reliability and robustness into the devboard?", "maybe a design pattern,
  architecture pattern, or something time-tested", then quiz "All three as one plan". That night: Tools' Done empty for
  five days with no error (its test checked for the broken git command itself). The Source cells were blank on a value
  they did not know. The read half moved (the item "The board window reads the dev state itself in Rust" done, the
  window still running node's read under it).
- **A devboard button whose words do not say what it does has a hover text (2026-10-30).** Clean up, Session, Log, Stop
  all, Start all, Restart to update and Mark all seen each say in a hover what they do. So do Clear done, VIP, Pause
  here, Unpause, Queue it and the API credit switch. Words that say it all (Pause, Resume, Start, Park) get none. The
  texts live with the buttons in one table, so a new button cannot miss its text. In flight's Watch goes: it opened the
  same window as Session. "Remove pause" is called Unpause (Resume already names the lane's Resume). Why: the
  maintainer, "I want tooltips on vague buttons, like Pause is not vague, Watch, Clean up, what else is vague?", "can
  Remove pause be called Unpause or Resume? it's too... verbose", and the quiz "Keep Session, drop Watch" (tools item
  hover-texts-vague-buttons).
  Then (2026-10-31): one hover text at a time. Over a row's control only the control's text shows; over a cut title only
  the full title. The row's own tip shows only where neither is. Why: the maintainer, "there are two conflicting
  tooltips in queues, vip, park, pause and the full text". The fix is queued in tools/hover-texts-vague-buttons.
- **My tickets shows the last list at once, with its time, and updates it in place after the check (2026-10-30).**
  Stale-while-revalidate (RFC 5861): prw keeps the last read with its time. The page shows it at once with "as of HH:MM"
  and "checking now" while a check runs. It shows "Reading your tickets…" only when no read was ever kept. A failed
  check keeps the last list and says so. Built in the Rust lane after Tickets in prw (item tickets-last-read-at-once),
  not in the Python app the switch deletes. Why: the maintainer, "I always see this when I open tickets ... a previous
  state view would be nice, that's updated after check", quiz "In the Rust lane".
- **Antigravity's quota shows behind a Quota link by its switch (2026-10-30).** The devboard reads `agy -p "/usage"`
  every 5 minutes (it uses no model): the 5-hour and week % left of each family and when each refills. Settings' foot
  shows only a "Quota" link after the Antigravity switch, amber under 25 % left for the Claude models, red at 0 %. A
  click opens a popup with the rows and local refill times. Google has no web page to link to. Why: the maintainer,
  "there's no usage info on antigravity? or link", "kinda verbose, maybe a button to show in a popup?", quiz "A Quota
  link" (tools item antigravity-quota-popup). That night `/usage` said 23 % of the Claude week left, refilling Fri 6
  Nov.
  Then (2026-11-12, the dev chat, the maintainer remote): the quota is read on need. That is when the popup opens,
  before a session picks Antigravity, and after a refusal. Was: every 5 minutes. Why: up to 288 runs a day with nobody
  there is the one use of ours that fits the words "unattended polling loop". Replies on Google's forum name that as not
  allowed on a personal plan. They are not confirmed as staff, and Google's own pages were not read. The sessions stay
  as they are, 50 in 7 days and 2 at once at most. Tools item quota-on-need.
- **The devboard's Settings card as drawn (2026-10-31).** Every dropdown is flat (no fill or border at rest, a faint
  fill on hover). The runner names are semibold. The Workflows switch sits centred in its column. By size gets a heading
  of its own under the runners table and a small table, S, M, L and XL across. The runners use its efforts (the mockup
  dev/mockups/settings-dropdowns/sheet.png, state a). It includes the Antigravity note, once on the foot with its day
  (the Then of 2026-10-31 under "While a source's master switch is off ..."). Why: the maintainer, "I wish those
  dropdowns didn't look like buttons", "'By size' unclear ... configurability", "the first column values need to stand
  out", "how about a header and a table under it?", quiz "a: sizes across" (tools item settings-flat-dropdowns).
- **A devboard table fills its width: Title takes the rest, Name is at most 200 px (2026-11-13).** Every devboard table
  refills its width each frame. Title is not resizable and takes what the other columns leave. Name is at most 200 px,
  cut with "…" and shown whole on hover. "Waits for" has the same 200 px cap (2026-11-15). Other columns keep their fitted width. A cut text draws its backticks as
  code, so a queue Title and the In flight title show no backtick marks. The Topics list shows a topic's title
  without its `**`. Why: on 2026-11-13 a lane's Queue table ended at about 60 % of the lane's width.
  Title was cut by "…" with free space on its right. The maintainer, 01:16: "they don't expand fully horizontally ... we need a
  limit on the width of the name column, title column can use up as much as possible, and other columns as well
  limited"; 01:32, "Yes, 200 px" to [nested-table-width-1]. Tools item nested-table-width.
  Then (2026-11-15, 12:29). A Parked row with a long reason squeezed Title to about 70 px. The maintainer, "yes" to
  [parked-name-1], the same cap for "Waits for".
- **By size has a Plan row and a Build row (2026-11-01).** The devboard's By size table keeps S, M, L and XL across,
  centred. It has two rows, Plan (medium, high, xhigh, max) and Build (medium, medium, high, xhigh). A runner on By size
  plans at the Plan row's effort for the item's size and builds at the Build row's. An old one-row setting is the Plan
  row. Why: the maintainer, "two rows in by size table, one for plan another for build", "a well planned plan on max
  [doesn't need] a sonnet 5.5 on max as well", "also center the SML XL labels", "my yes" (tools item
  by-size-plan-and-build-rows).
  Then (2026-11-07, 15:26). Every dropdown in a column has one width. Its text is at the left and its chevron at the right
  edge, so a column's chevrons line up. By size lines up with the runners' table, and its heads S, M, L and XL stand at
  the left over their text. Was: each face as wide as its text, and the size heads centred.
  Why: the maintainer, 14:21, "chevrons should be all aligned in settings and I think by aligning the contents of the
  columns to the right". The dev chat picked one width for a column over text set to the right, because a label is
  read from its start. Then "yes" at 15:26 to the mock.
  Then (2026-11-08, 01:32). XL builds run at high, not xhigh. 10 xhigh builds cost 3.3 % of a week (3.05 M each against
  0.32 M at medium). The maintainer picked it (topic week-split).
- **Chats settle by topic, not by size (2026-11-01).** Each topic has its own notes file (dev/topics/), kept in a
  done folder when finished. A new chat in the clone starts with only the open topics, one line each, like the skills
  list. It reads one topic's file when named. /settle checks the decision is recorded and the item queued, then saves
  the topic. It clears the chat and resumes by itself (Ghostty's scripting, as resume does). Claude runs it when the
  maintainer's message opens a new topic. The fresh chat answers that message. Not at the queue itself. That night,
  after By size was queued, the maintainer still asked "what about the build row numbers?". Ghostty now; T3 Code threads
  later, where settling is a new thread. Why: the maintainer, "start any chat from scratch in the pr watch directory and
  automatically have all the required context to address one single issue", "a single command that does
  handover+clear+resume ... or somehow do it yourself", "notes could be split in separate files by topics/threads, after
  they're finished"; quiz "On a new topic", "Ghostty now, T3 later" (tools items topic-files, settle-command).
  Then (2026-11-02): /settle shipped first (39915d8). It writes the topic files, moves a finished one to done and saves
  the hand-over. The item topic-files keeps only the rest. That is the open topics listed when a chat starts, the chat
  named after its topic, resume-here.md gone. The maintainer, quiz: "Cut it to what /settle lacks".
  Then (2026-11-03): a waiting topic is dug into at once. While one topic is open, each waiting topic gets a
  background agent. It writes the facts, cause, queued items, options, pick and questions into a Dig section of the
  topic's own file. The maintainer's questions still come one topic at a time, the urgent first. Only the dev chat
  writes DECISIONS.md, memory and the queue. Why: the maintainer, "can agents work on topics in parallel and you just
  orchestrate and relay questions?"; quiz "Dig all, answer one by one".
  Then (2026-11-03): a big chat hands over without settling. /handover saves the open topic and the hand-over,
  clears the chat and goes on with the same topic. /settle checks the decision and the item, then runs /handover.
  The size hook asks for /handover from 5 MB, then every 5 MB more. It asks at the first point where the topic
  waits only on agents or the maintainer. Why: the maintainer, "don't forget to settle periodically if chat size
  grows", then "or make it a separate command / hook, that settle uses, cause settle has a certain responsibility
  attached to it" (tools item handover-command).
  Then (2026-11-05): the clear and the resume run through a small Claude Code mod, not Ghostty's scripting. At
  00:44 the Stop hook typed /clear into a message the maintainer was still writing, and it went out cut at "and I".
  Ghostty cannot read its screen, so typed keys cannot wait for an empty box. The mod runs Claude Code's own /clear
  and submits "resume", and a probe showed a half typed message stays in the box. Rust still decides when, in
  `settle stop`. The mod is the one TypeScript exception in "Rust for everything but UI". Why: the maintainer, "you
  wrote clear when I was typing"; quiz "Now, in tools" (tools item settle-clears-by-mod).
  Then (2026-11-05): one resume per chat start. `settle resume` takes each session id once, and only the newest
  start asks (0c9c6193d). Was: each start after a clear sent one, so two clears 0.5 s apart sent two. Why: the
  maintainer saw "resume" twice after one settle.
  Then (2026-11-06): no prompt and no topic file renames the dev chat. The UserPromptSubmit hook `topics prompt` is
  gone and the open-topics list no longer says the chat takes a topic's name. The notes files of the modes
  (dev/topics/away.md, overnight.md) are never listed as topics. Was: typing "away mode" renamed the chat "away".
  Why: the maintainer, 11:36: "never rename this session, you're pr-watch-dev".
  Then (2026-11-10): "resume" goes only to the dev chat, and by a grant. The rule came at 16:58 (dc26c930c). Only the
  session named pr-watch-dev gets a resume after a clear. That fix read the name from the mod's ask, and a mod
  loaded before it passed none. At 17:55 /settle cleared the dev chat and no resume came for 74 seconds. Now the
  start hook (`topics start`) leaves a grant for the session id after the dev chat's clear. `settle resume` prints
  resume only when it takes that grant, and waits up to 2 s for it. The mod passes no name, so a mod of any
  age works. Each grant and each ask is one line in dev/state/settle-resume.log. Why: the maintainer, quiz "Yes,
  build now", "Yes, wait up to 2 s" (tools item resume-by-grant).
  Then (2026-11-17, topic-lane): a waiting topic's dig is queued, not started at once. /settle puts a dig item in
  the queue's digs lane. The runner starts it on Sonnet only when the usage gate is open. The topic whose turn comes
  goes to the front. A topic settled before its dig ran drops that dig. Why: the maintainer, 2026-11-16 17:01, "by
  queueing the topics, to postpone the digs and stuff", with the week 11.9 % ahead of the calendar. Drop on settle:
  dev chat pick, maintainer away (tools item dig-lane).
- **The devboard is an app a developer installs by choice (2026-11-01, changed 2026-11-06).** Not in dev/setup.sh
  and no release carries it. `board-window app` builds `dev/state/Devboard.dmg` from the clone (the app plus an
  Applications link, as `bin/build-app.sh` does) and installs the app into /Applications, beside PR Watch. /devboard
  is a skill, only a chat shortcut. It installs the app when missing or broken, then opens it. The app reads the
  clone's state and restarts itself on new devboard code. Why: the maintainer, "Can devboard be an actual installer
  app", quiz "App, no DMG, but only by choice. I just wanted to exclude it from setup" (tools item devboard-app); then
  2026-11-03, "/devboard should install the dmg in applications or run the app if already installed", "the command is
  just a shortcut, a helper", quiz "Yes, local DMG", "/Applications", "Yes, skill" (tools item devboard-install).
  Then (2026-11-06): the window restarts, and tells "Devboard updated", only when code the window runs changed. A commit
  that changes only a dev command builds the program quietly, with no restart and no note. Such commands are the hooks,
  topics, groom-check, the guard and away. So are the moved commands in cmds/ that the window does not import
  (`COMMAND_ONLY` in stamp.rs). The window builds it after each fetch (restart::rebuild). Was: any commit under src/
  restarted the window.
  Why: the maintainer's pick, 12:04, after the note "Devboard updated: 1 change" for a commit that changed only the
  topics hook command.
  Then (2026-11-14): the tools runner writes a part's commit subject itself, so the note and the Parts list name the part. Prompt step 6 stops telling the session how to write it. Why: "Part 1 of 4:" made the note print "×2", and the Parts list found no commit for parts 1 and 2. The maintainer's pick through the dev chat in night mode, 09:24, the recommended pick of [add-builder-missing-3]. The note keeps printing subjects.
- **Status in the devboard's header (2026-10-31).** "Status" takes the place of "Nothing stuck". It is green, amber or
  red with the count of what wants a look. A click opens a popup with Stuck, Watchdog (its hover says what the watchdog
  is) and Read problems. The Watchdog row leaves the Runners card. It has a Builds row too, between Watchdog and Read:
  which Mac holds the build lock (the bullet "The old board's losses", below). Why: the maintainer, "maybe a more
  general name like Status, that opens a (something) when you click it, instead of Nothing stuck", "I still to this day
  don't know what watchdog is", quiz "Build as drawn" (tools item devboard-status).
  Then (2026-11-13, 16:40). A "Done N" button sits between Status and the week figure. N is the sum of the lanes' done
  counts since each Mark all seen, at 13 pt, green above 0. A click opens one read-only row per lane with its count and
  its mark's time. No today or week figure, and no Mark all seen for all lanes. Why: the done count hid in small green
  labels under each lane (topic done-stats). The maintainer, 2026-11-13: "I wanted to see a total of done items in the
  status bar maybe, or somewhere visible", then quiz: top bar button, 13 pt green, since Mark all seen, read only.
- **The dev tools' loops leave tmux with their move to Rust; PR Watch's sessions keep it for now (2026-10-31).** One
  Rust supervisor, started by launchd at login, owns the runners, the watchdog and the other loops as its children. It
  starts each again on a crash or on new code (the supervisor pattern of supervisord and Erlang's supervisors). So no
  loop runs old code and its state is one typed read. It comes with the planned move of the dev tools to Rust, not
  before. PR Watch's ticket and review sessions keep tmux until Windows is a real target; then a PTY host (portable-pty,
  with the page's xterm.js). Why: the maintainer, "maybe we shouldn't use tmux anymore? ... pros, cons", quiz "Loops off
  it with the Rust tools". That night the paused runners kept code from 02:30 in their tmux sessions, ignored VIP and
  pause here, and auto mode refused to end one.
  Then (2026-11-14 02:47): its first piece is `prw-dev tray`, a menu bar icon that starts at login and lives as long as
  the work. Its menu shows each lane's state, Open the devboard, Pause all or Resume all, Stop all or Start all, and
  Stop all and quit last. Cmd+Q in the devboard window closes only the window. Why: Cmd+Q left nine loops running with
  nothing on screen to show them. The maintainer, 01:54: "what if I want to stop the app, and it turns out there's
  still stuff working in background?", then "Yes, queue it" to the mockup (topic devboard-tray).
  Then (2026-11-16 15:07): no build runner runs old code past one item. A build runner checks its program at the top of
  every pass, not only when its queue is empty. A new program ends the runner after the item it ships, by the stop path
  it has, and the runner starts on the new program. Why: three runners ran the program of 2026-11-14 until 15:07 today.
  So the VIP fix of 2026-11-15 never ran, and the refactor lane lost four hours to 30-minute waits at the usage gate.
  The maintainer, 2026-11-16: "Queue it (Recommended)" on [vip-parts-gate-1].
- **One away mode for the dev chat, and no quiz while away (2026-11-14).** The modes are Normal and Away. Away covers any
  absence, day or night. While away the dev chat fixes what can be undone. A blocker becomes a topic, raised when the
  maintainer is back, with no quiz and no phone push. Night and remote fold into away, and backpack goes. The
  watchdog sends the dev chat each new problem from the two health checks once, so `watch.sh` goes. Why: night and
  remote did the same thing, backpack paused nothing since 11-12, and the watch missed a park at 19:59 for five hours.
  The maintainer, 02:45: "fold, but call it away, cause remote means something else", "on away blockers should be
  topics to be raised with me when I'm not away anymore, cause AskUserQuestion blocks your work", and on backpack: "I
  have 100GB of internet data per month, there's a reason I don't put the laptop to sleep and want you to work while
  I'm on the move" (topic modes-review).
  Then (2026-11-14 03:15): the mode once called off is Normal. No mode handles networks. macOS joins known Wi-Fi and
  the hotspot by itself, and a dropped hotspot is a pause for the runners. Why: the maintainer, 03:11, "I don't like
  the name - off - for the mode, like what is off?", then "Normal". On backpack's role of switching networks: "if this
  can be done without this mode ok", then "Yes" to [modes-review-6].
  Then (2026-11-14 04:08): the band writes the two modes in lowercase, normal and away, as the commands do. Why: the
  maintainer, 04:07, "I hope normal and away will be lowercase".
- **The week chart's hover line (2026-10-31, 2026-11-02).** While the pointer is over the Usage card's week chart, a
  dashed line runs across the plot at the pointer's height. It is in the week line's own colour (grey, amber or red),
  and that height's % is written on the axis in the same colour. It reaches the chart's top and bottom edges (103 %
  above the 100 line, -3 % under 0). It is painted over the chart, never as a plot item, so the chart never grows with it.
  Why: the maintainer, "I want a horizontal line ... dashed, whole chart width length, showing the hovered vertical
  percentage value in the week used color in the percentages axis", quiz "Build as drawn" (tools item
  week-hover-line); "the line showing percentage follows the horizontal axis not vertical" (2026-10-31); "don't lock
  horizontal usage line indicator at 100, but also don't let it expand the horizontal axis to infinity, let it cover
  all visible range", then "Ship it" on the two pictures (2026-11-02).
- **A runner's session row says where it runs and on which model (2026-10-31).** Each running session's row in
  Sessions › Runners and its lane's In flight line say where it runs and on which model at its effort. Examples are
  "Antigravity · Sonnet 5.5 high" and "Claude · Sonnet 5.5 high". A Claude session that took over from a refused
  Antigravity one adds "(Antigravity out till HH:MM)". The pid moves into the row's hover. A session whose source or
  model the read cannot tell shows "source unknown" in red. It builds on the Rust read of the sessions (part 4 of the
  devboard's read in Rust). Why: the maintainer, "also would be nice to know what model antigravity is using", quiz "On
  each session's row" (tools item session-row-source-model).
- **The devboard's Sessions card is one column (2026-10-30).** Runners, then Your pr-watch sessions, then the other
  Claude sessions folded; every session row ends from its right-click menu. Why: the maintainer, "would be nice Your
  pr-watch sessions to be under the Runners", quiz "One column" (tools item away-sessions-end-in-menu).
- **The htmx pages' plumbing: pages.rs's crate, a fold sends the state it will have, the live stream is the one address
  without the token (2026-10-31).** The pages live in `crates/features/pages` (templates, the packed copy, the live reload,
  the vendored htmx at `/vendor/htmx.js`); prw-serve only merges its routes. A fold's summary posts `open=1` or `open=0`
  (the state a click gives it) and the answer is its new summary. So a phone and a Mac that disagree still end with the
  db saying what the last click did. And htmx runs with eval off, same-origin requests only and no history (it keeps
  nothing in the browser). The pages' CSP is `script-src 'self' 'unsafe-inline'` (htmx is a file of ours). The live
  reload's stream (`/_tower-livereload/event-stream`) needs no token. The Host and client rules still hold, and it
  exists only while the templates are read from a folder. Why: rust-install part 1 (the spec's "The page's small memory"
  and "Templates"), built so the screens of the next parts only add templates.
- **Claude's own files have one writer in prw: `prw_core::claude` (2026-10-31).** `~/.claude/settings.json` changes only
  through it, whole at once, after a copy in the state folder's `backups/` (a linked file stays a link). These are the
  permission rules, the waiting-PRs hook and their removal at Uninstall. `prw install` finds a tool with the programs
  adapter. It fixes a missing one with the system's installer (brew, winget, the distro's), else shows the download
  link. The release's skills and marketplace are found from prw, or `PRW_RELEASE_DIR`. Not carried from install.sh: the
  LaunchAgent, the Desktop app and the clean-up of repos (prw never wrote there). Why: the item rust-install, part 2,
  from the spec's "Shell scripts" and "What differs per system".
- **The old board's losses: the build lock and the costly-build note come back (2026-10-31).** The Status popup gets a
  Builds row between Watchdog and Read. It shows "Here" in green while this Mac holds the build lock. It shows "On
  <host> since HH:MM" in plain words (not counted in Status's number) while another Mac does. It shows "No lock held"
  with none, and an amber, counted "No network" when origin cannot be reached. Its hover says what the lock is (tools
  item devboard-status). Notifications tells a costly build once per build, in amber, after the red notes and before the
  green: "Tools: <item> has cost 9.0 M, twice a usual build (3.0 M)" (tools item costly-build-note). The Flaky row stays
  gone (nothing has been marked flaky since 6 Oct, and the Python tests it could mark go with the switch). And so do the
  failed-test notice (Notifications and Status already show failed tests), the API credit's spending and the calm-week
  fold. Weaker side, accepted: nothing shows at rest; you open Status to learn why nothing builds. Why: the maintainer,
  choosing from what the old board lost, "Another Mac's builds" and "Costly build". Of the Flaky row and the failed-test
  notice, "why not 3 and 4", then "Drop both". Quiz "Build as drawn" (dev/mockups/old-board-back/sheet.png).
- **Needs your answer lists only what waits on you (2026-10-31).** Items parked until the switch or until another item
  show only under Parked, with their why. The groom's questions and the parked items that wait for an answer stay. It is
  built in the Rust read, and /progress follows it when it becomes a Rust command. Why: of the 23 lines /progress
  printed, 19 waited for the switch, not for the maintainer; quiz "Yes, only under Parked" (tools item
  needs-answer-only-yours).
- **The first run is parts under /setup; screen 1 stays screen 1 until Continue (2026-10-31).** Every screen is the
  path `/setup` or a part htmx swaps in under `/setup/…` (local only, never the phone). Screen 1 polls itself while
  something blocks and keeps showing, with Continue on, once the last blocker is fixed. Start watching on a run again
  keeps every other key of config.json. It only sets the host, the login, the ticked repos and Automatic review. A first
  run writes config.json.bak as a copy of the first version. Why: the item rust-install, part 3.
- **Settings wears the dashboard's look from one link, and General shows the page's name first (2026-11-04).** Every htmx
  page links `/look.css` (the dashboard's fonts, shared rules, buttons and fold caret, read from its own files). So no
  button or fold marker is the browser's, and the page has a header with `‹ Dashboard`. View › Dashboard ⌘1 loads the
  dashboard when the window shows another page of the same server. General's Title is shown first, so 39 settings show
  first, not 38. Why: the maintainer, 2026-10-31: "settings is not the same". General said "Your name on this page" and
  showed no field. On 2026-11-03 the only way back was the menu bar app (the item "Settings in Rust" part 1).
  Then (2026-11-06): the title in the dashboard's header renames in place. A double-click makes it a field in the title's
  own font, size and colour. It has the underline of the typed fields (dotted until 2026-11-06, solid now). What you type
  shows as the title. Enter saves through this setting's save (Undo last save works). Escape puts the old title back. A
  click away saves, as Finder's rename does. An empty title keeps the old one. The hover says "Double-click to rename".
  The maintainer: "double click from main page on the title should make it an input, editable with an underline, but
  keep the font style and size as it was when not editable, out would be like a preview before hitting enter and
  saving"; on a click away: "no keep it as in finder".
- **The Sessions card's groups have air above them, and its fold looks like the devboard's other folds (2026-10-31).**
  Runners, Your pr-watch sessions and the fold of the other Claude sessions each have 6 px more above them. The sheet's
  other try, 10 px, was not chosen. A heading stays 3 px above its first row, and rows stay 22 px. The fold has the card
  headers' chevron (› closed, ⌄ open) and its words in the subheadings' grey, not egui's white triangle and white words.
  Its whole row opens it. Why: the maintainer, "a little bit of space above runners and your pr-watch sessions plz",
  then of the fold "▼ 1 other Claude session on this Mac": "inconsistent spoiler, plz use a chevron and not white text";
  the sheet dev/mockups/sessions-gap/sheet.png, quiz "A + gap above fold" (tools item sessions-gap-chevron).
- **Settings' tools: rules are rows, a preset saves at once, Uninstall is one press and a dialog (2026-10-31).** Rules
  are rows in the groups Repo + author, Authors and Each repo. A row moves only inside its kind, and a drop elsewhere is
  refused with the reason. Everyone is one line. The form posts the rows in page order, and config.json keeps them
  lowest first, a new row on top of its kind. The built-in per-repo rows of the old page are not drawn. A repo's switch
  stays in Repos. Effective settings and the findings under a rule come from `prw_settings::effective`, the one port of
  the resolution. A team preset's Use saves at once through Settings' checks (Undo last save puts it back). It waits
  with "Save your changes first" while the form has an unsaved change. Start in my session is kept at once, never a
  change for Save, as Your instructions are. Uninstall is a red button in the frame. One press opens a dialog with the
  old Uninstall dialog's words and Keep my settings in it. It keeps your settings unless that is ticked off. A fold
  opens for a link or the tour through the page's script (`window.prwatchReveal(id)`). It also opens for the address's
  `#setting`, never through the page's memory. Why: the item
  rust-install, part 5; the old page's tools, with the least code that keeps every feature.
  Then (2026-11-06, added by the dev chat). Uninstall is one press and a dialog, not two presses. The fold is gone. The
  dialog asks as every dangerous action does (see "Every dangerous action asks first"). Was "Uninstall sits in the frame
  behind a fold. Opening it is the first press, the red button the second."
- **Settings › Jira and Claude Code act at once, and only on this computer (2026-10-31).** Work email and API token are
  not config.json keys. Test asks Jira who the token belongs to and saves nothing. Save keeps the pair where `prw jira
  login` keeps it. An empty token keeps the saved one; the email field holds the saved email and an empty one is refused.
  The four Claude Code switches are the flags of `prw install` (`--skills`, `--session-list`, `--ticket-workflow`,
  `--ticket-board`). On does what the flag does, off undoes it, never a change for Save. The board on turns the skill on,
  the skill off turns the board off. A folder of your own is kept and a developer's linked board is never touched.
  "How it works" is a fold under the switch that reads the steps when it opens. The steps come from the installed copy,
  else the release's. The board's come from its README. The old panel's count of changed lines is one line, "Your copy
  differs from the release's". Your instructions and Permission rules sit under Advanced and act at once. What these
  change outside config.json is on the guard's local-only list. They are Uninstall, Jira's Test and Save, the switches,
  the rules, the instructions and a skill's file shown. The phone sees the page and presses none of it. Why: the item
  rust-install, part 6; the old Settings and setup step 4, with the least code that keeps every feature.
- **The shipped skills in prw's words wait in `skills-prw/`, and a skill names only words its sessions may run
  (2026-10-31).** Each skill there has every command as a `prw` word (`prw step`, `prw review start-pass`, `prw read
  refs`, `prw jira fetch`, `prw config`), no script and no PR Watch file or folder. The writing-std check is `prw writing
  check <file>...`. `skills/` stays for the old app; prw's install takes `skills-prw/` when a release has it, and the
  switch drops `skills/`. `prw <word> --help` exits 0 for a word of prw and 2 for any other, so a test can ask. The kind
  tables gained what the skills use. `config` and `writing check` go to review, fix, plan, build and chat, and
  `writing check` also to conflict and check. A read-only `jira` goes to review, fix and chat. `step` goes to fix. `now`
  and `chat` go to plan and build. `open`, `wait` and `unwait` go to build. pr-review follows the pass prw runs.
  `start-pass` claims and locks, `heartbeat --step --detail` shows the progress, `post` sends the findings, `end-pass`
  gives the verdict and the triage note. A review session resolves a thread and folds a review away. It cannot reply to
  or delete a comment, so "What the review checked", the status loop and the plan script are not ported. The generic
  rules of the old copies are in. The word "released" means published and registered. A QA query is run once before it
  is posted. The skill write-ticket reads the team's ticket rules (TEAM.md, "Creating a ticket (write-ticket)") and
  names no production environment its sources do not name. PR Watch adds the AI note to every GitHub comment, so a
  session writes none. Why: the item rust-install, part 8 (the maintainer, 2026-10-30: "Every script that ships with the
  app becomes a `prw` command"). At the switch the installed skills must name only words prw has and the kind's guard
  allows.
- **Outside skills: we take nine changes, not the sets (2026-11-01, 2026-11-03).** 97 skills from pstack (MIT) and mattpocock/skills
  (MIT) were checked against our 23 skills, this file and the maintainer's notes
  (https://claude.ai/artifact/9B9LPgV5VSChCahQM8eWyg). We take seven changes. (1) Two shared skills, tests and diagnose.
  (2) pr-review's two checks (spec, standards) and blast radius. (3) writing-std married with unslop. (4) One question
  round with recommended answers. (5) Lessons become checks, in /settle and in one pass over the memory notes. (6) Short
  skill descriptions, with the session-only skills loading only in PR Watch's sessions. (7) The clean-up (simple-message
  goes, pr-implement and pr-fix share their rules). Skipped: second-model panels (every session runs on Claude),
  Cursor-only skills, TypeScript-only skills, heavy fan-out, and Pocock's plain-chat questions (we keep the quiz tool).
  Each change is a queued item.
  Why: the maintainer, quiz 2026-11-01 about 18:05 gave picks 1 to 4 "all 4 and writing-std should incorporate unslop, it
  seems very useful, the information density in this skill is high, gotta marry them somehow"; picks 6 to 8 "6 One
  question round, 7 Lessons become checks, 8 Clean-up"; the Accept button for recommended answers: "A, one message
  (Recommended)".
  Then (2026-11-03): two more from the page's tables, which the quiz never showed. (8) pr-implement's plan opens with
  the goal in one line. And ticket-workflow changes what another service reads in three steps, which are add the new,
  move the users, remove the old (item skills-goal-line-three-steps). (9) Four rules for building PR Watch. They are
  remove before you add, every step safe to run twice and split shared state before locking it (WORK.md "How to build").
  The fourth is the bar for a new entry here (top of this file). Was: seven changes.
  Why: the maintainer, 2026-11-03: "yes, and keep 3", to queuing 8 into the shipped skills and keeping 9 for PR
  Watch's own building.
  Then (2026-11-11): pick 2 is built. The skill pr-review is a short core and eight step files. It has a Spec check, a
  Standards check and a blast radius (item prw-skill-rename, folded with pr-review-two-checks).
- **PR Watch's session-only skills load only in its sessions (2026-11-01).** pr-check, pr-conflict, pr-fix and
  pr-implement are no longer linked into `~/.claude/skills`; their descriptions (3,564 characters) stop loading in the
  maintainer's own sessions. They load in the sessions PR Watch starts in tmux. The builder picks the mechanism after
  checking it works there: a plugin folder passed to those sessions, or typed-only skills the first prompt invokes. An
  earlier link is removed once. Amends "The installed skills are your copy..." (a Then line there points here).
  Built (2026-11-06): a plugin folder, `<state>/session-skills/` (`.claude-plugin/plugin.json` and `skills/<name>`,
  links to the copies), passed with `--plugin-dir` to the fix, conflict, check, plan and build sessions. A session
  invokes the skill by its plain name, as before. Checked with a real `claude -p --plugin-dir` run that loaded a skill
  only the folder held.
  Why: the maintainer, quiz 2026-11-01 about 18:05, pick 1: "all 4". The skills are only for sessions PR Watch starts,
  and every description in every request costs tokens and wrong skill picks.
  Then (2026-11-11): the four are named `prw-pr-check`, `prw-pr-conflict`, `prw-pr-fix` and `prw-pr-implement`, so a
  session invokes `prw:prw-pr-fix` and so on. An earlier link at the plain name moves with the copy.
  Then (2026-11-16 15:23): the installer removes a link in `~/.claude/skills` to a session-only skill, at install and at
  each update's skills step. It also removes the four old `pr-*` links in the plugin folder. A link or a folder of the
  user's own stays. A session whose skill does not load says so. Why: since 2026-11-11 02:51 nine fix, conflict, check,
  plan and build sessions ran without their skill. Claude Code skips a plugin skill when a user skill links the same
  folder, and the step that removed the link was deleted on 2026-11-11. The dev chat removed the five links by hand at
  15:23. The maintainer, 2026-11-16: "Queue as VIP (Recommended)" on [fix-skill-denied-2].
- **writing-std and unslop are one standard, every unslop rule kept whole (2026-11-01, 2026-11-03).** pstack's unslop
  (MIT) is merged into writing-std without repeating rules writing-std already has; its copyright notice is kept, as "writing-std keeps the standards behind its
  rules in `references/`, copied only where the licence allows" asks. Its mechanical rules become checks in
  `prw writing check`, beside the 25-word and reading-grade checks. They are long dashes, a colon in the middle of a
  sentence, symbol-speak such as arrows and its banned word list. Its judgement rules join writing-std's text. The PR
  body template (Why, What changed, Scope, Blast radius, Verification) and questions for others (most important first,
  say what you need back) join it.
  Why: the maintainer, 2026-11-01: "writing-std should incorporate unslop, it seems very useful, the information
  density in this skill is high, gotta marry them somehow".
  Then (2026-11-03): every unslop rule goes in with all its examples and word lists, never cut to one example. Each rule
  keeps its unslop number as an id. A rule both have keeps the stronger wording and both sets of examples; none is
  dropped as "already there". The checks also catch the phrases a program can find: "serves as", "not just X, but Y",
  chatbot lines and flattery. They also catch filler such as "in order to", title case headings, a bold label the line
  repeats, and the plain-word list. Was: "without repeating rules writing-std already has", and four kinds of check.
  Why: of unslop's 28 rules, 6 were in writing-std, 5 only in a weaker form, 17 missing. The maintainer, 2026-11-03:
  "what are we losing by cherry picking?", then "yes" to keeping them whole (item writing-std-and-unslop).

- **No work goes into the old Python app after the switch (2026-11-02).** App and bug items build in Rust, in the Rust
  lane. The app runner and the bug runner rest, and the tests job and the tests runner are paused. One item
  (python-goes) deletes the old app's Python, its tests and `skills/`, as dev/specs/rust-migration.md says for after the
  switch. It waits for every item that reads the Python as its reference. The two features that shipped only into Python
  that day are ported (rust-question-round-and-accept). A queued item that asks for the old look of a page the decisions
  redrew is built to the decided look. The item rust-settings-look-as-before (v1.272.0's Settings) is folded into
  rust-parity-settings-screen with "The first run is one screen ... Settings holds the rest". Why: since the switch two
  features went only into Python and never reached the app (2cef4c46e, f8f979a54). The shipped pr-implement skill runs
  `prw ask` with `--recommended`, which Rust joins into one question. Also, 19 Python test fixes shipped, and the tests
  job ran 3,160 Python tests after each release (89 min). The maintainer, 2026-11-02: "yes to all three". The first is
  to port both to Rust and send app and bug work to the Rust lane. The second is to pause the tests job and the tests
  runner and queue "The Python goes". The third is to fold the two Settings items into the decided layout.
  Then (2026-11-08): the port and the Python are gone, so app and bug work builds in the app and bugs lanes again, in
  Rust. See "The Refactor lane makes the code better and changes no behaviour".

- **An item that waits for another item is queued with `needs`, never parked; what waited for "the switch" moved
  (2026-11-02).** A park waits only on what the watchdog can read (`Waits:` a state machine step, maintenance mode, the
  maintainer's word). The 21 page items parked "until the switch" change the old page, which moves to htmx card by card.
  They go to Later, each marked for the htmx move of its card, and come back with that card's item. devtools-rust (the
  dev tools' move to Rust) goes back to the tools queue and waits for python-goes. The app's Rust is done right first,
  then the dev tools start by themselves. Why: after the switch 23 parks had no way back and hid the real ones. The
  maintainer, quiz 2026-11-02: "Tools after python-goes; 22 to Later" (for 21 the docs sweep is a real park).

- **Linux and Windows gate a release from the start of the Windows work (2026-11-02).** The maintainer's yes of
  2026-11-01 00:10 (linux-test-command: "Linux and Windows run once per release cut ... a release whose Linux or
  Windows run fails is not cut") starts with the Windows work, after the Rust done right. Until then Linux and Windows
  run once a day on main's head and never block a release. That is as "PR Watch's backend is rebuilt in Rust" (1) says.
  Part 2 of linux-test-command stays parked until the Windows work is queued, and goes with it. Why: on the last run
  (2026-11-01 19:38) Linux and macOS were red and Windows did not answer. So a gate now would stop every release, the
  live bugs' fixes too. The maintainer, quiz 2026-11-02: "Record it, start with the Windows work".
  Then (2026-11-15 15:03). Until the Windows work, the check runs after each release that changed `crates/`, not at a
  time of day. It still blocks nothing. Was: "once a day on main's head". Why: topic cron-settings, question 3, "your
  picks" at 15:03.

- **Test programs start without macOS's first-start check: the Rust tests are one program, and a developer's terminal
  is listed under Developer Tools (2026-11-02).** crates/prw/tests is one test program (tests/testsuite/), and a test
  refuses any other top-level file there. A developer adds their terminal under System Settings › Privacy & Security ›
  Developer Tools. No script can do it, so `dev/setup.sh` times a freshly built small program. The script prints one
  line saying where to add the terminal when the program's first start takes over a second (item
  setup-checks-developer-tools). Why: on 2026-11-02 each Rust ship compiled in 2.5 min, then waited about an hour while
  macOS checked 82 new test programs. Test runs timed out at launch. After the maintainer added Ghostty a new program
  started in 0.13 s (nextest docs, nexte.st/docs/installation/macos/). The maintainer, 2026-11-02: "yes".
- **A finding about the description is closed by a `prw` word, and PR Watch makes the edit (2026-11-09).** The fix session writes the new description or title to a file and says a `prw settled <id> no-code` word after it. PR Watch edits the PR through its one `Github` type. No session runs `gh pr edit`. A review session never hears fix work and never holds the PR from the fix session. `--folder` marks need a staged change.
  Was (2026-11-03): the fix session edits the PR description or title with `gh pr edit --body-file` / `--title` (never `--base`), then says `prw reply <id> <text> --description`; no push.
  Then (2026-11-09 15:41) the maintainer reopened it, because only PR Watch writes on GitHub (see "The code is one tree of types under `App`; each job has one owner"). The maintainer picked "Yes, only PR Watch writes (Recommended)". It deletes about 120 lines, which are the fix kind's `gh pr edit` exception and the `core/src/bodyedit.rs` marks. PR Watch then knows each edit itself, so it needs no mark to learn that a session made one. The build session's base and body steps in the `pr-implement` skill become `prw` words handled the same way. The card chat's own edits go through the same `Github` type. Queue item `session-github-words`.
  Then (2026-11-11) built as `prw pr-edit <repo#number> [--title <text>] [--body-file <file>] [--base <branch>]`. The
  session says it first, then `prw reply <id> <text> --description`. The word is the session's own PR only. A fix
  session gets no `--base`, and `--base` is refused once the PR below merged (Auto-rebase sets the base then). The guard
  refuses `gh pr edit` for every kind.
  Then (2026-11-12 17:42) the maintainer picked "pr-edit for your session (Recommended)". A session of yours that holds the PR says `prw pr-edit` from its own shell, for the title and description only, never `--base`. Why: on a held PR it had no word that closes a description finding, so it ran `gh pr edit`.
  Then (2026-11-12 17:42, own-session-description): `prw pr-edit` also takes a running session of yours that holds the
  PR, for the title and the description. PR Watch still makes the edit, and `prw settled <id> no-code` then closes the
  finding. `--base` stays with PR Watch's build session. Why: on orders #206 ORD-034-orders, a session the maintainer
  opened, was refused `pr-edit`, `no-code` and `fixed` for a description finding, and edited with `gh`. The maintainer
  picked "pr-edit for your session (Recommended)". Built by the item `own-session-pr-edit`.
- **A ticket's first PR is opened by PR Watch, on its build session's staged word (2026-11-03).** The session stages
  its change and writes a commit message file, a title and a description file, then says
  `prw pr-staged <KEY> --title … --message-file … --body-file …`. PR Watch makes the branch named after the key from the
  base the plan's `Base:` line names. It commits once with the message file, pushes the branch and opens the PR ready
  for review, never a draft. A second word opens no second PR. The guard still refuses a session's `git switch`,
  `git commit` and `git push`. Why: the Rust guard let a session run only `git add`, `git rm` and `git mv`, so no first
  PR could open. Who pushes follows "Auto-push needs no dev session". A PR that opens ready follows "A ticket you start
  is planned and built by PR Watch's own session". Queue item "My tickets in Rust: Start and the plan as the old app did
  them", part 2.
- **The move to Rust copies the old app first, then improves (2026-11-03).** Rust does what the old Python app did,
  no more and no less, before anything is made better. Where the two differ, the old app wins, unless a decision
  here records the Rust way. A better way is its own item after the copy. The parity check runs both apps on the same
  scenarios once. It compares everything people see, both ways. Queue item rust-parity-run-both does it, in place of
  parity check parts 3 and 4. Why: the check went piece by piece, and on 2026-11-03 Rust showed a teammate's PR In review,
  which the old app never did (not-reviewed-pr-quiet). The maintainer: "there are rules of refactoring, and migrating
  to another language is no different, first you copy the logic without extra effort, and then you improve piece by
  piece".
  Then (2026-11-03, 22:30): no comfort work until the port works as before. Every lane builds only the copy and what
  speeds it up, such as fewer failed checks or a faster check. The devboard's comfort items wait in the queue's
  `later/`. The runner does not group items by shared files. The time goes into the check, and the check ignores
  files. A pair fails its check 58 times in 100, one item 35. Overlap is folded by hand at queue time, with
  `run-queue.sh overlap` (queue-overlap-command). Why: the maintainer, 2026-11-03: "let's stop all quality of life
  improvements and focus on porting well remaining code to rust fully, so that it works as before", then "this is
  not qol, this is productivity and speed", then quiz picks. Fix the repeat failures first, build the small overlap
  command, and run only speed items in tools.
  Then (2026-11-03, 22:40), on tools-check-flakes, the runner reruns a failed check part once before it starts a fix
  session or parks. A test that passes on the rerun is written to flaky.log and the item is not parked (tools item
  check-reruns-failed-parts-once). Quiz picks: "Rerun once"; "Only name them" (flaky runner tests are named in
  flaky.log, no bug item each); "Yes, after the rerun" (unpark progress-in-rust once the rerun ships). It speeds up the
  port, so it is not comfort work.
  Then (2026-11-03, 22:49), on stacked-pr-after-merge, quiz picks: "Stay to last part". A VIP mark stays until an
  item's last part ships (tools item vip-stays-to-last-part). "Also when it stays". Rust retargets a stacked child PR
  onto main when its base PR merged, even when the base branch still exists on origin. It is folded into
  rust-parity-rebase-extras part 3, with a test for a base branch that survives the squash merge. "Copy the old hold". A
  review does not approve a PR GitHub calls conflicting, as the old app held it, bin/watch-prs.py:774-786 and :890
  (rust-parity-review-holds-conflicting). Ask (a), start-pass and self-start print the mergeable state: "not in the old
  app, so it goes to dev/queue/later/ as comfort work" (rust-start-pass-prints-mergeable-state).
  Then (2026-11-04, 21:09), from comfort-in-running-lanes. While the Rust lane has items, queue-add refuses a tools or
  app item with neither a "Speeds:" line nor "Placed: last". Comfort goes to `later/` with "Placed: last", and
  `--force` skips the check, as the runners' own adds use it (tools item queue-add-comfort-to-later). Why: comfort
  items went into tools twice on 2026-11-04, and their kind does not tell comfort from speed. The maintainer said yes.
  Then (2026-11-06, 13:55, from review-card-look). One exception to the hold. The running review card's look A2
  (review-card-look-a2, chosen 2026-10-26) builds now, after the card's data fix 6b0c89bbe. Why: the maintainer
  called the card "not polished/beautiful" on 2026-11-06. Quiz pick "Build A2 now".
  Then (2026-11-07, 01:47). The port works as before. The parity run (4a5cf70, 2026-11-06) found eight differences. Seven
  are built. The eighth is settled as the Rust way, above under "Behind main is the app's rebase". So the 2026-11-03 hold
  on comfort work ends by its own words. Later items may come back, and the groom decides the order (queue-groom).
  Then (2026-11-07): the hold has ended, so queue-add asks for no "Speeds:" line and comfort no longer goes to
  `later/` by default. Was: the 2026-11-04 21:09 rule, a refusal of a tools or app item with neither "Speeds:" nor
  "Placed: last" while the Rust lane has items.
- **The devboard's usage figures and its own commands move to Rust now (2026-11-04).** The devboard runs `usage` and
  its eight own commands in Rust, as `devboard run <command>` inside its own program. The eight are gate-set,
  session-window, lane-mark, endsession, set-setting, api-credit, antigravity and the restart. `run-queue.sh` forwards them, so hooks and
  runners change nothing. The twelve control, queue and error buttons move later with the runners (devtools-rust).
  This takes a slice out of "tools after python-goes" (`:6433`), because it is port work, not comfort work. Tools item
  devboard-commands-rust, after devboard-install. The JavaScript plugin named as the one exception in `:4613` is
  gone. Why: the usage call starts two node programs a minute, the only repeating node start (devboard-typescript-left).
  The maintainer, 2026-11-04 00:32: "I don't like board window name", then "but yes".
  Then (2026-11-11 10:49). A Fable reset is a drop inside the week, and the week never starts again. The Usage chart
  keeps its lines from the week's real start and draws the fall at the reset. The red line is the real climb from the
  session logs. Calendar, the pill and the calibration always count the whole week, plus the points a reset gave
  back. Tools item usage-reset-drop. Was: a week's % that fell to under half started the lines again from that moment (`note_refill`, carried
  from the gate of 2026-10-07). Why: the reset of 2026-11-11 10:38 emptied the chart, set Calendar to 0.0 % and
  spoiled the calibration (topic usage-chart-refill). The maintainer, 10:46: "this reset only resets fable's usage
  there's no full reset". Then 10:48: "the climb should be the real usage".
  Then (2026-11-13 03:03, day-used-negative): a day's use counts its climbs, with each fall's drop added back. This
  holds in the Week chart's tooltip, the Day view's table, its hours and its rows (`day_who`). The day's allowed share
  stays what the week had left at the day's start. A day with a fall has one more row, "Resets gave back ≈ N %". The
  lines and bands stay levels and keep the fall. Folded into tools item day-axis-zeros. Why: Thu 12 Nov read "-11.7 % used,
  29.2 % under", Builds -17.5 %. That was because the day's use was the level at its end less the level at its start,
  across two resets. By the climbs it is 73.9 % used, 56.4 % over. The maintainer, 02:36: "weird stuff", then 03:00 picked
  the reset row and building it though no reset is left.
  Then (2026-11-14 11:45, day-view-colors). The Day view's bands fill from 0 % up to the line. Each one's share is
  its level of the week. The whole area under the line is coloured, and a band is a level, not the day's climb. The
  table and the hours still count the day's climbs. Why: after a reset the bands hung from the day's start level down
  to the line. So Thu 12 Nov showed a blue Builds block that was nobody's use. The maintainer picked panel D of four,
  "D". The others were today, start again at each reset, and clamp at the start level.
  Then (2026-11-14 21:06, day-bands). The Day chart colours only what is over its floor, and splits that area by each
  band's share of the week level at that hour. Builds at their share, PR Watch on top of them, then all use. The
  bands still drop with the line at a reset. The table and the hours still count the day's climbs. The line sentence
  under the table counts climbs too. It says what the builds spent that day against how much their line climbed, falls left
  out. Why: Fri 13 Nov was all orange, though the builds used 21.1 % that day, because their level sat under the
  floor. Thu 12 Nov said "-13.4 % of -10.8 %". The dev chat picked it on a resume turn, the maintainer away.
- **Messages to people outside the team carry only questions, with no recommended answer (2026-11-04).** In the skill
  writing-std, "Questions for others" splits by reader. To people outside the team who decide (the architect,
  Compliance), a message states the facts and the options and does not recommend. To the user, a session recommends as
  before. The question file still keeps `pick` and `pickWhy` for the user to see, but they are not sent. This amends
  "A question for someone else is kept in parts" (`:5364`), because the pick is kept in the file and not sent to
  people outside the team. pr-implement stays as it is.
  The learned rule "Only ask what the reader must decide" now says a message to the architect carries only questions.
  What is undefined becomes a question. What is settled goes in the status comment or the PR. The message opens with
  "N questions". ticket-workflow step 11 names `prw writing check` for every Jira comment.
  The skill uses `git add -N` for a new file only before the branch has a PR. Once the PR is open, a new file is
  staged normally. An intent-to-add file counts as uncommitted for `git status --porcelain --untracked-files=no`
  (bin/rebase/localbranch.py:67, bin/fixmove.py:120). On a watched branch Auto-rebase would skip it and the
  fixed-locally stash would fail. Then (2026-11-04 01:34), the maintainer to that session: "Only before the PR".
  The IDE trap ("The IDE can save a planted break back into the file") and the stacked-PR rule are taken in. Do not hold
  a push because it may drop an approval on a stacked PR, because PR Watch asks the reviewer again ("Ask for
  reviewers"). Why, the maintainer on recommending, 2026-11-04: "do not recommend". On fyis, "don't overload sam's
  head with fyi's if something is undefined, make it a question". On stacks, "approves don't matter on non-into-main
  branches, cause it's gonna be merged one by one and rebased each time". And at 01:14 a "yes" to all of it.
- **The review lock shows its six steps as rows from step 1 (2026-11-04).** One row per step holds its bar, its name
  and one line of what it does. A skipped step says why. The horizontal stepper and the numbered list in the fold go.
  This is a Then on the entries "The lock shows the review's questions, its broad search and its limits" and "The
  review session's words are prw's". Line 1, `Waiting for` and `Updated`
  stay, because `bin/cardread.py` reads them. Step 6 says "gives its verdict" in place of "approves or asks for
  changes". Rust item review-steps-as-rows, queued in the Rust lane now and not in `later/`. Why: the maintainer,
  2026-11-03: "how review works should always be visible, as soon as the progress message appears". Then
  2026-11-04: "b", then "queue it now in rust lane". Then (2026-11-09 12:50) the stepper comes back across the top.
  Under it, an open fold "How this review works" holds the numbered list of the six steps. A skipped step keeps
  "skipped (why)" in its item. Ticket's two lines are plain continuation lines under item 2, with no math. No lock
  body holds a macro GitHub refuses, such as `\phantom`. Why: new locks showed "The following macros are not allowed:
  phantom" on orders#188. The maintainer, 12:40: "I pick A" (mockup A of 2026-11-04), then "Open fold" (topic
  phantom-macro).
  Then (2026-11-09 18:02, dev chat pick, the maintainer away). While the review runs, How is open and the checked
  fold is closed. Once it has ended with a list, "What the review checked" is open and How is closed. With nothing
  checked, How stays open. Why: the maintainer, 17:47, asked How to close once the checked list shows (topic
  review-spoilers, mockup option A).
- **The devboard's program is named prw-dev (2026-11-04).** The crate, the binary, its command `run-queue.sh prw-dev`
  and its state files carry the name, and its own commands run as `prw-dev run <command>`. The app stays "PR Watch
  (Devboard)" and the window stays "the devboard". The folder `dev/board-window/` moves to `dev/devboard/` once the
  old TypeScript has left that folder. Folded into tools item devboard-install. Why: the program holds more than the
  board (progress, settle, topics, run). The maintainer: "I don't like board window name", then "prw-dev, go ahead".
- **(Retired 2026-11-08) The Rust lane builds the port first (2026-11-04).** The Rust lane is now the Refactor lane, below. The four new things in the Rust lane wait in `later/rust/`
  until the 52 parity items are done. The four are jira-worklog-auto, prw-jira-assign-and-mention, review-steps-as-rows and
  session-names-widest-scope-first. Bugs stay in the lane. rust-lane-two-builders is VIP in tools. Why: the lane's
  74 items take about 7 days at 10 a day, and the maintainer: "its at least twice as long as I hoped", then "yes,
  keep the bugs".
  Then (2026-11-05), quiz pick "15 folds". The lane's items that touch the same code are folded, 2 to 4 per fold. 45
  items become 15 folds, and the lane holds 43 items in place of 73. Each part folded in saves a check of about 21
  minutes. A fold may fail its check more often, about 82 times in 100 at 4 parts, and still needs fewer checks than
  its parts alone. A fold of bugs keeps the kind bug, so its bugs ship as soon as before. Why: the maintainer,
  2026-11-05, "can we group rust queue items more into larger items?".
  Then (2026-11-05 02:57), quiz picks "Yes, all" and "XL for big folds". More joins take the lane to about 33 items. A
  fold of 5 parts, or with 3 or more M parts, is XL and builds at Sonnet xhigh. XL waits behind the L items in L's turn.
  This replaces "Its size stays L" in "A fold is built whole". Why: the maintainer, 2026-11-05, "we have XL as well, never used".
  Then (2026-11-08): the port is done and the lane is the Refactor lane, below. Its port items left it.
- **The Refactor lane makes the code better and changes no behaviour (2026-11-08).** The Rust lane is the Refactor lane
  (tools item rust-lane-becomes-improve-lane). Its queue is `dev/queue/refactor/`, its runner `pr-watch-refactor` (builder 2
  `pr-watch-refactor-2`), its folders `refactor` and `refactor-fix`, its queue.log tag `[refactor] `. Its items make the Rust
  code faster, simpler or closer to Rust's own idiom. Each names its gain as a number (ms saved, lines deleted, lints
  cleared). An item changes no behaviour, so its tests pass unchanged. No number, no item. That keeps the lane from
  rewriting working code without end. Its push is released at once, like the app's and the bugs' (2026-11-06). Then: see
  "Shipping never waits for the full suite". The port's items left the lane. A bug goes to the bugs lane; a behaviour,
  feature, parity or polish item goes to the app lane. Both lanes build Rust and ship it as the Refactor lane does. That
  is the cargo check (fmt, clippy, nextest, doctests), the rebase with a short session on a clash, and the release.
  Their build prompts carry the cargo words too (`runner/ts/cargo.ts`, CARGO_NOTE). On 2026-11-08 twelve items moved
  with their queued time and needs. To app went backups-kept-7-days, pr-review-two-checks, prw-skill-rename,
  rust-fixed-words-pass-writing-check, rust-session-screen, rust-start-pass-prints-mergeable-state,
  session-names-widest-scope-first, subtask-run-dot, and from later settings-pages-ux-check. To bugs went
  fixing-no-session, rust-usage-follows-plan, and from parked linux-test-command. Five stayed: row-sender-test,
  typed-pr-step-events, one-private-door-per-machine, job-trait, pr-ticket-types. A fix item the daily systems run and
  the errors loop queue now goes to the bugs lane. Older lines here that say the Rust lane mean this lane before the
  rename. The lane's finder pass (new items from clippy's pedantic lints, the slowest checks and requests, the biggest
  files and functions) is not built yet.
  Then (2026-11-10, the dev chat): the finder pass shipped on 2026-11-08 (f204f39e1, `dev/runner/ts/finder.ts`). It
  runs only on an empty lane and reads the lints and file sizes, with no model.
  Why: the maintainer, 2026-11-08 00:32: "move rust items to the other queues, including parked and later, and rename the
  rust queue to Improvements how we planned, cause we got rid of python already". The item first picked the name Improve.
  Then (2026-11-08 00:53): the name is Refactor, key `refactor`. The maintainer's "ok" to the pick "Refactor: the standard
  term for same behaviour, better code".
  Then (2026-11-08, the dev chat added it). settings-pages-ux-check went to the app lane by that rule. It is polish and
  changes what people see. Its 2026-11-06 12:59 yes asked for the Improve (now Refactor) lane, so the maintainer may send
  it back.
  Then (2026-11-08 03:54). The Refactor lane has one builder. The maintainer said "don't need this anymore" about the empty
  "In flight, builder 2" card. The switch is `"refactor": {"builders": 1}` in `dev/state/sessions.json`, and
  `pr-watch-refactor-2` is stopped. Set it to 2 to bring builder 2 back.
  Then (2026-11-09 13:20) a refactor item may change a test's call line when a function becomes a method. The
  inputs and the expected values stay the same, and nothing else in a test changes. See "The code is types with methods".
  Then (2026-11-10 02:25). The Refactor lane plans its M and L items, as the other lanes do. Its L plans run on Fable
  5.2 at high. Was: no plan at any size, a leftover of the Rust move (`noPlan` in buildloop.ts). Why: a refactor's
  tests pass by rule, so a wrong shape fails no test and shows nowhere. The plan is the one place to catch it. The
  maintainer said yes at 02:24.
  Then (2026-11-12, the dev chat, the maintainer remote): the finder pass is the lane's scheduled code scan, and no
  second job reads the queue. It runs when the lane holds under 3 items. It reads more measures: long functions, slow
  tests, the shape guard's counts and unused dependencies. At most once a week a Fable 5.2 session at high reads the
  three worst crates and writes at most three items. A read of all the code stays a dig by hand. Was: only on an empty
  lane, lints and file sizes, no model. Why: the groom already owns the queue, so a new job would be a second writer of
  the same items. Counts cannot see a wrong owner or bug-prone code, so a model reads the short list. The lane is one
  chain of 13 items today, so the pass does not run and costs nothing. Not taken: `cargo-llvm-cov`, `cargo-mutants`,
  `cargo-udeps` and criterion, since each needs a full or repeated build on this Mac. Tools item finder-grows. The
  maintainer may undo it with a word.
- **The code is types with methods; a free function is for a handler, `register`, `main`, word dispatch or a pure
  helper (2026-11-09).** A function whose first argument is a state folder, a connection, a `Ctx`, a repo or a card is
  a method of a type. A list or a map with functions of its own is a newtype, with `Deref` and never `DerefMut` on a
  type that keeps a rule. Settings are read once per check, request or command into a typed `Settings`. Traits stay at
  the edge, and a closed set of kinds is an enum. One type per file and newtypes apply to new code and to code a build
  moves. Old files are reshaped by Refactor items, about 15, in the order of `dev/topics/code-composition.md`. A guard
  test comes first. It counts per crate the free functions on a context type, the collection aliases and the tuple
  arguments, and its baseline only goes down. Items that touch over 100 files (`Settings`, `StateDir`, the `keep`
  tables) build only while the app and bugs queues are empty. Why: the crates hold about 3,400 free functions and
  about 440 methods, and 538 functions take `state_dir` first. scenario-rs, the maintainer's own project, keeps these
  rules where it was written with care, and lost them where it grew fast with no check. The maintainer, 2026-11-09
  12:47: "I meant for the whole project, we have a lot of loose functions and not much composition", then 13:20
  "Allow call-line changes", "Wait for quiet lanes", "Guard first", "New and moved code" (topic code-composition).
  Then (2026-11-13 02:56, rust-file-shape): a type's file holds its struct, all its impls and its trait impls. A new
  method goes in that file, never in a new one. A folder is a module for one job, and its files are that job's types. A
  folder with no job of its own, or with one file, moves up a level. Tests leave the type's file. It keeps
  `#[cfg(test)] #[path = "tests/<type>.rs"] mod tests;` and the tests sit in `tests/` beside it. A crate's testsuite is
  one file per feature. A file over about 800 lines means the type has too many jobs. The type splits into smaller
  types, one job each, each in its own file. The file is never cut by line count (the maintainer, 02:57). The split is
  composition. The big type holds the smaller ones as fields and hands calls to them. No `Deref` to fake a parent type.
  No big trait whose default methods stand in for a base class (the maintainer, 02:58, "ok" to composition over
  inheritance). This holds in the app and the devboard. Why: the app has 1004 Rust files and the devboard 544, half with
  no type; `Card` has impls in 9 files and `StateDir` in 18. Refactor items kept methods where the functions sat, so
  each added a file. Inline tests make every read of a type load its tests. The maintainer, 02:26: "I want less files in
  rust, I want struct centric files". Then 02:53 folders stay to group a responsibility and to scan by eye. Then 02:55
  tests in their own folders to save tokens, 02:56 "Yes, queue it".
- **Errors are typed inside a crate and carried with context at the edge: thiserror and anyhow (2026-11-13).** Each
  crate of the app and the devboard has one `Error` enum made with thiserror, for the errors a caller acts on. The enum
  uses `#[from]` for the causes it wraps. The edges use anyhow with `.context("what was being done")`: `main`, serve
  handlers, `prw` words and devboard commands. No `Result<_, String>` in new or moved code; a caller never tests an
  error's words. New and moved code follow it now; Refactor items convert crate by crate, and the guard count of string
  errors only goes down. Why: neither crate was used, no error type existed, and 806 functions returned a `String` as
  their error (445 in crates/, 361 in the devboard). So a cause was lost and callers matched words. The usual Rust
  split, a tested design. The maintainer, 03:14: "should we use anyhow or thiserror, or even a combination of both?",
  then 03:15 picked "Both, by layer" and "New and moved code, plus Refactor items" (topic error-crates).
  Then (2026-11-14 02:37): the app's edges keep typed errors and `Failure`, with today's one-line words and exit codes.
  Only the devboard uses anyhow. A crate's errors split by concern, one enum per part of the crate, so a caller matches
  only what that part can do. Core's 77 variants from about 20 modules split first. The 7 lines that show only a bare
  cause get the step that failed. Why: with anyhow, `prw send s9 hi` printed "prw: sending to s9" and lost the reason.
  `Client::send` can fail 5 ways but its type said 77. The maintainer, 02:36, "Typed only", "Yes" to the 7 lines, and
  "the split should be reasonable and logical, the specific part/layer/concern of the app has its own errors, single
  responsibility principle applies" (topic errors-edges).
- **A subtask with nothing to code is your own task: `prw own <KEY> "<why>"` hands it back (2026-11-09).** A plan or
  build session says it last, after plan.md and `prw now`. It takes a subtask or a lone ticket, never a story. It is
  a claim marked as an own task, so the ticket stays out of Plan, its session ends and Start is blocked. My tickets
  shows "Your own task · <why>" with no button, and the reminder after 4 hours still comes. The guard lets a ticket
  session run `git update-index --chmod=+x <path>` in its own checkout. It also lets the session run a read-only `pgrep`
  with only the f, l and a flags, and `bash -n <script>` in its own checkout. Why: API-5109 is a staging walk with no
  code, and its plan session had no word to hand it back. Not yours goes back to Plan at the next check while Jira says
  the ticket is yours. API-5108's build could not make a script executable, and the maintainer's verify skill asks for
  `pgrep -fl`. The maintainer, 13:29: "Your own task row", "Plan and build", "Allow both" (topic own-task-word).
  Then (2026-11-12 17:21, claimed-session-told): an own task ends by itself when a PR of yours opens on its ticket.
  The app gives the ticket back at the next check, as `prw unclaim-ticket` does, and the PR runs as any PR of yours.
  A plain claim stays until you let it go. Why: API-5109 was an own task with "no code", then its story's session
  wrote code and opened orders #206. The old claim stopped the fix session on the review's two findings. The
  maintainer, 17:19: "shouldn't there be a software condition/trigger, if problems found start fix session or
  something?". The dev chat decided, the maintainer remote. Built by the item `own-task-ends-at-pr`.
- **A kind is any one word (2026-11-04).** The maintainer, 2026-11-04 01:18: "kind should allow Other/Custom enum with a
  string value, so that parity isn't hardcoded, especially after rust migration is done". Then "yes" (01:19) to these
  rules. Any one word of lowercase letters and hyphens is a kind. The six known ones (bug, parity, behaviour, feature,
  docs, polish) keep their order inside a size. An unknown word builds after polish in its size. The devboard shows the
  word as written. The item check (`item.ts`), the order (`order.ts`), queue-add and the devboard's `Kind`
  (`Other(String)`) follow. An empty or two-word kind is still refused.
  One bad hand-written file no longer blocks the queue sync. The good files are committed. The refused one is left out
  with its own error row, and its `.md` is never deleted as a stray. A file with only a wrong lane takes the lane
  from its folder.
- **PR Watch's ticket skill is `prw-ticket-workflow`; your `ticket-workflow` is your own small skill (2026-11-04).**
  The maintainer's ask, 2026-11-04: "api-ticket-workflow becomes ticket-workflow, and ticket-workflow becomes
  prw-ticket-workflow, separation of concerns and customization", then "yes, option 3" (01:47). The shipped skill is
  replaced on each release. The user's `ticket-workflow` is a real folder with `TEAM.md` and the team's rules. It keeps
  the triggers ("start <KEY>", "what's next"), loads `prw-ticket-workflow` first, and its rules win where they differ.
  The shipped skill reads `TEAM.md` from the folder of the skill that sent it. Release never touches the user's
  skill, like `TEAM.md` today. The ticket board and the other skills keep naming `ticket-workflow`, which is the
  user's. Option 1, a rules part in `TEAM.md`, was weighed and not taken.
  Step one is done by hand on the maintainer's Mac, with the TEAM.md edit and `THIN-SKILL.example.md` in
  `skills-prw/ticket-workflow/`. The repo folder keeps its name until step two, because the installers (`bin/skillsync.py`,
  `skills.rs`) find the skill by that name. Step two is the queue item prw-skill-rename in `later/rust`. It is one rename
  in the installer, the session lists and the tests, and it waits for the port (2026-11-03 22:30). Until then the
  hand-made `prw-ticket-workflow` on his Mac gets no release updates.
  Then (2026-11-05): Settings › Claude Code's "Ticket-workflow skill" row showed off and "Not installed." while
  `prw-ticket-workflow` was installed, because it still asked for `ticket-workflow`. The maintainer: "this is weird".
  For this one skill step two is done now. The release ships `skills-prw/prw-ticket-workflow`. The row and its switch
  read and install that name. The switch never reads, moves or removes the user's `ticket-workflow`. It used to move
  a real folder of that name aside and carry its files over. "Open TEAM.md" is gone from the panel, because the team
  rules sit in the user's own skill. The other eleven skills still wait for step two.
- **Every shipped skill gets the prw- prefix, all in step two (2026-11-04).** All twelve shipped skills become
  `prw-<name>`. Each plain name becomes the user's small skill that only loads its `prw-` one, unless the user
  adds team rules. Only ticket-workflow is split by hand now. The other eleven wait for step two. Each shipped
  file names itself, so a link plus a small skill would give two skills of one name. Step two is prw-skill-rename in
  `later/rust`, after the port. Until then the hand-made prw-ticket-workflow gets no updates. Why: the maintainer:
  "all skills in pr watch should have prw-prefix, to avoid collision with skills used outside", then "yes, option 1".
  Then (2026-11-11): built. The release folders are `skills-prw/prw-<name>` with `name: prw-<name>`. An install writes the
  copy as `prw-<name>`. An update moves each earlier copy and its merge base to that name, with edits kept. It takes out the
  link PR Watch made at the plain name, and links the new one (once; a second run changes nothing). The plain name is
  then the user's own small skill. It is the release's `THIN-SKILL.example.md`, written once when nothing is at that
  name, and never read, replaced or removed after. A real folder or a link of the user's at the plain name stays. The four session-only
  skills get no small skill. Skills name themselves and the session-only four by their `prw-` name, and any other
  shipped skill by its plain name. The guard allows both names of a shipped skill.
  Then (2026-11-16): an update points the six plain links and the old copies at the current skill text. The six are
  `check-reference`, `diagnose`, `jira-ticket`, `pr-review`, `tests` and `writing-std`. Why: the same skip left them on the
  text of 2026-11-10. The maintainer, 2026-11-16: "Queue it (Recommended)" on [fix-skill-denied-3].
- **PR Watch's build-and-test rules are `prw-verify-changes`; your `verify-changes` keeps what is only yours (2026-11-06).**
  The maintainer's ask, 2026-11-06 14:18: "let pr-fix sessions load verify-changes too and integrate it into prw-watch
  then as prw-verify-changes and customization remain in verify-changes". It is split like `prw-ticket-workflow`.
  The shipped skill holds the general rules. Run the smallest sufficient check once, into a log of its own. Read the log,
  not the exit code. Watch for stale reports and the wrong branch. Edit nothing while a build runs, and start no second
  test run. It also holds the Maven and cargo nextest greps, and the rule that a timeout under load is not yet a
  failure. It names no team, repo or service, and no `prw` word. A release replaces it.
  The user's `verify-changes` is a real folder. It loads `prw-verify-changes` first and wins where they differ. It keeps
  the team's repos, the traps, the pr-watch Rust notes and its "unfinished on purpose" part. Release never touches it.
  The fix, check and build sessions may load both, through the guard's skill lists. The pr-fix, pr-check and
  pr-implement skills point their test step at them. The conflict session is not changed. The skill is linked into
  `~/.claude/skills` like the other review skills, so the user's skill can load it. Sessions already running keep the
  list they started with.
- **Rust tests run under nextest everywhere (2026-11-05).** Builders, agents and the devboard's check run `cargo nextest run`
  plus `cargo test --doc` (nextest skips doctests), as the runner's check does. So a pass by hand is a pass in the
  check, with the same limits and output. The maintainer's quiz pick, "nextest everywhere". The devboard has its own small
  `dev/board-window/.config/nextest.toml`, with no setup scripts.
- **Rust builds here carry no debug info (2026-11-05).** `Cargo.toml` and `dev/board-window/Cargo.toml` set
  `[profile.dev] debug = 0`, and the test profile follows. On macOS, debug info leaves one `.o` file per code unit, and
  cargo never deletes the old ones. The fix folder's `deps` held 870,634 files from 1,774 builds. Each of the 31 doctest
  runs read all of them, so doctests took 17 of the check's 42 minutes. A panic still names its file and line. Only
  `RUST_BACKTRACE` frames lose them, and the checks read panic lines. The dig in `dev/topics/rust-item-folds.md` has the
  measurements.
- **A refused push or a fix start that fails 3 times goes to Your call with the reason (2026-11-05).** After 3 failed
  fix starts of one PR, the PR moves to Your call. Its card shows the start's text with Keep or Set aside. A push
  that git or GitHub refuses (not the network) moves it at once. The card shows git's full answer, with every `!` and
  `remote:` line, as one line of 300 characters. A push that fails on the network (offline, down, rate limit, login) still
  retries at each check. The old app did the same for a push (bin/apppush/push.py). The two moves are in
  dev/specs/state-machine.md. PR Watch still pushes over https with the gh login. This only shows the refusal.
  Then (2026-11-06): Throw away on such a PR sends it on. The fix session starts at the head, or the PR goes back to
  Behind main. The dev chat added this overnight to match Keep, which already sent the PR on.
  Then (2026-11-06): Throw away is now called Set aside, and it no longer loses anything. It asks first in the page's
  dialog and names the files, in these words. "Set aside N leftover files of <repo>#<n> and start the fix on a clean
  copy? They are kept in a git stash until the PR merges." The leftovers are saved with `git stash push
  --include-untracked -m "pr-watch: <repo>#<n> leftovers <time>"` in the PR's copy, then the copy is reset as before.
  When the PR's worktree
  is removed after the merge (or the close), its stashes are dropped, and no other stash. The maintainer, 2026-11-06
  10:13: "all dangerous actions should have a confirmation dialog". Keep in a fix session is unchanged.
  Then (2026-11-11 21:04): a rebase stopped in the PR's folder never fails a session's start. The PR's checkout
  (`crates/features/push/src/stopped.rs`) gives it up for every start (fix, check, conflict and `prw checkout`). A live
  session in the folder keeps it, as the rebase path has it. A Your call that only a stopped rebase caused is left by
  the app itself. The next check gives the rebase up and sends the PR back to Fixing (Your call, `fix_again`, app).
  Real leftover files still wait for Keep or Set aside. Why: on orders #196 a second rebase stopped in the folder
  after the solved one was pushed. Three fix starts read it as "Unsaved changes" and the PR sat in Your call. The
  dev chat picked it with the maintainer away, 2026-11-11 20:52; it can be undone.
  Why: the maintainer's quiz pick of 2026-11-05 22:20, for both starts and pushes. Two PRs retried a fix start every
  2 minutes for hours on unsaved changes left by an earlier session. A third sat in Pushing because the log kept
  only git's first line, and its second line named the missing `workflow` scope. The maintainer saw no need to
  change the push path for that rare case, so https stays. Queue item push-refused-your-call, in the rust lane.
- **A debate has three rounds, then the finding is yours (2026-11-06).** Your session's first answer to a finding opens the
  debate; each later answer is a round. The third round without agreement, or a position the review hears again
  (`prw review settle ... round|repeated`), sends the finding to Your call, with the reason on the card. Your session
  answers it no more, and the review's verdicts refuse it; only your pick on the card settles it. The review's other
  verdicts are agreed, not a problem and left as is. A finding whose fix only narrows the problem (`"closes": false`)
  is refused by `self-end`, as the old app did. Why: the parity check found findings that stayed Debating for ever.
  Then (2026-11-06, the dev chat added it from the old app, no new yes) your session's answer wakes the review. The old
  app did this. `prw settled <id> no-change` on a finding sets a note that the answer is unread. The PR is then In review before Fixing.
  A private pass is queued, and it names each Debating finding with the answer and asks for `prw review settle`.
  The verdict takes the note away. So does the end of a pass that began after the answer. A pass that gives no verdict
  is then not started again for the same answer. The fix session is not told a Debating finding. A PR with one is never
  picked to merge. A card counts the review's unmarked findings, Debating included, as point 1 of the ready check. One
  sent to you is point 7. The card then reads Not ready and its fold draws the finding with its mark box.
  Why: orders#180's finding f3 sat in Debating for 39 minutes with no review, and its card said "Ready to merge".
  Then (2026-11-11, a bug build, no new yes): a pass that agrees a finding and leaves it out of its findings file closes
  it. The pass read the head and did not find it, so the fix is there. An agreed finding whose fix is still owed is named
  again in the file (`earlier`) and stays open. `self-start` says so under its debating lines, and `self-end` names each
  finding it still counts with its state. Why: orders#195's f5 was agreed as fixed in the head, and the PR went back to
  Fixing for it (error e8efaf612ff9).
- **A telling is claimed before it is sent (2026-11-06).** `tell::once` takes the note of what a session heard in one
  write, then sends, and gives the note back if the send fails. Two checks at the same moment used to tell the session
  twice whenever one ran slightly behind the other. The test `two_checks_at_the_same_moment_tell_the_session_once` only
  passed by timing, until a step added before the telling shifted it.
- **The empty Rust lane first clears the way for the Python's end (2026-11-06).** The maintainer said yes to five picks on
  2026-11-06, four at 12:55 and the fifth at 12:59. They come from the dig in `dev/topics/queue-empty-next.md`.
  (1) Start now. Four tools items go first. The Rust 2 note names its own folders. A parked item leaves no base for the
  next one. A run of `tests/run.sh` with no such file passes with no test. The cargo check finds the workspace at the
  root or in `rust/`. Then "Parity check, once" part 3 is unparked, with these as its needs. It runs the old app, and the
  Python's end deletes that app. Then python-goes runs. Commit b5f7c48 is its part 1 and is replayed, not built again.
  Its part 2 renames `rust/` to the usual layout, with Cargo.toml and Cargo.lock at the root and the parts under
  `crates/`. It touches `dev/` for the paths. It needs the parity run and the three runner fixes. Every fold and cut the
  dig listed for Later is done with it.
  (2) "Jira time and assign" is queued right after the parity run. Its hold behind the port (2026-11-04) ends.
  (3) After python-goes, the tests job and the tests runner run `cargo nextest`, not Python (item
  tests-job-runs-nextest). They stay paused until the maintainer resumes them.
  (4) The ticket board plugin moves its logic to `prw` commands. That is reading Jira, syncing and sorting. The pane and
  the hooks that Claude Code must load as JavaScript stay. The item waits in Later beside the dev tools move
  (ticketboard-logic-to-prw). It adds a case to the one TypeScript exception in "Rust for everything but UI".
  (5) Every Settings page gets a thorough ux-check, as a polish item in the Improve lane. It waits until the Rust lane
  is renamed and works (settings-pages-ux-check, in Later, with a need on python-goes).
  Why: the port is nearly done, and the Python can go only after the parity run. The runner fixes block both, so they go
  first. The maintainer: "Start now".
  Then (2026-11-08): (5) is moved to the app lane, see "The Refactor lane makes the code better and changes no behaviour".

- **Health has no Watcher check.** `prw serve` is the watcher, so the old app's `watcher` line and problem are dropped.
  Health lists `config`, `login:<host>`, `repo:<name>`, `state`, `background` (while background reviews are wanted)
  and `updates`, each green, amber or red, and `ok` with `problems`. A rule that finds nothing (sessions, errors,
  moves) has a line only while it is red. Why: the parity run (2026-11-06) found the page keyed on these ids.
  The maintainer: "The old app wins every difference".

- **The old Python app is gone; `code.rs` block `python_gone` keeps it gone (2026-11-06).** The repo holds no `.py` file outside
  `dev/`, no `skills/` folder (the shipped skills are `skills-prw/`) and no Python test.
  In `bin/` there are only `build-app.sh` and `release.sh`. The root installers (`install.sh`, `uninstall.sh`, `Install PR Watch.command`) and
  `launchd/` went with it, because `prw install` and `prw uninstall` do their work. `bin/release.sh` cuts a release in
  bash alone (the version and CHANGELOG checks, the heading, the push, `gh release create`), tested by `updates.rs` block `release_cut`.
  It no longer takes the README pictures, whose scripts ran the old dashboard. The page's static rules (tokens for
  colours, one way to the server, htm's `${…}`, no system list) are checked in Rust by `pages.rs` block `page_rules`. The dev tools
  skip what is gone. A run of the Python tests is a pass with no test (`runner/ts/world.mjs`), and a release's shipped
  files are judged in `runner/ts/releasetime.mjs`. Not moved, and left to the maintainer, are the page component and page
  tests that drove the old dashboard in Chrome. They cover render budgets, the gallery in every theme, and the guard
  ratchets for raw spacing and big files. The README pictures are not moved either. Why: since the switch builds kept changing Python the app no longer ships,
  and every skill change was written twice. The maintainer, 2026-11-02: "yes to all three" (queue "The Python goes").

- **A ticket chat hands itself over and starts fresh with `/settle`, a separate thing from the dev chat's /settle (2026-11-08).**
  The ticket goes on; only the chat is cleared. The steps are the "Settle" section of `prw-ticket-workflow`. A ticket
  session writes a `## Hand-over <session name>` section in the ticket's `WORK.md` and calls the tool
  `mcp__ticket-settle__clear`. At the turn's end the chat clears, and a prompt that begins with Resume and the key
  continues from that section. The team's `ticket-workflow` can change the section like any step.
  The mod is `plugins/ticket-settle/`. It has one tool and keeps its flag in its own memory. It is linked into
  `~/.claude/skills/ticket-settle-mod` like ticketboard. It also adds the command `/settle`, which runs the team's
  `ticket-workflow` (else `prw-ticket-workflow`) on its Settle section. The command exists only in an interactive
  session PR Watch did not start, whose folder has no `.claude/skills/settle`. So in the pr-watch clone the dev chat's
  own `/settle` is the only one. A tmux run showed one `/settle` in a plain repo. It showed only the project one in a folder
  with a project skill, the pr-watch clone included. A user-level skill named `settle` would have shown up beside the
  project one, first and preselected, so there is none.
  A session PR Watch started gets no tool, because `PR_WATCH_BACKGROUND` is set. The mod reads it with `$.env.get`. A
  clear there would read as the session's end.
  The maintainer's answers, carried by the dev chat on 2026-11-08 at 02:31. One, clear after finished work. Clear
  during a long wait on someone other than the maintainer (a reviewer, CI, an architect). Never clear on a question to
  the maintainer. Two, it ships with PR Watch. Three, one allow line for the tool in `~/.claude/settings.json` and
  nothing else in settings. At 03:08 the dev chat carried one more answer. The text lives in `prw-ticket-workflow`, with
  no skill of its own, and the mod answers `/settle`.
  The rule, the maintainer, 2026-11-08 02:27: "settle for ticket-workflow is a separate thing, don't keep all eggs in
  one basket". It shares no code, file or flag with `dev/skills/settle`, `dev/settle-mod` or `prw-dev settle`. Patterns
  may be copied, files may not.
  A tmux run with two sessions showed that the session name, the message socket and the ticketboard pick all hold
  after a clear. A message sent to the old address still arrives.
  Why: ticket sessions run long, and every reply rereads the whole chat. The dev chat's clear lives in `dev/` and does
  not load where ticket sessions run (`dev/topics/ticket-settle.md`).
- **The Day view's Y axis shows the week's real % (2026-11-08).** The lines, bars and shapes stay as they are. Each label
  is the week % at its height, on round steps. The day's bottom edge is labelled too, and it wins over a round mark next
  to it. The red line marks the week's real 100 % and shows only when the day reaches it. The maintainer, 11:16: "chart
  day view should display real week percentages instead of its own budget". Topic: `dev/topics/day-view-week-pct.md`.
- **A queue item changes only through queue commands, its fold parts too (2026-11-08).** The dev guard keeps refusing a
  hand edit under `dev/queue/`. `queuedir replace-part` and `drop-part` change or remove one part of a fold. Each
  refuses an item its lane builds now. The maintainer, 11:22: "instead of making exceptions let's review the rule and
  it's edge cases"; picked "Build now" and "Hold it" at 11:32. Topic: `dev/topics/queue-edit-fold-parts.md`.
- **Every queued item names the DECISIONS line it carries out (2026-11-09).** `queue-add` wants a line `Follows: DECISIONS <commit or quoted entry title>` in the item. It refuses an item with no such line, or with a commit or title that `DECISIONS.md` does not hold. A new rule gets its DECISIONS line first, and then the item names it. `--force` still passes, for a fix with no choice in it. The groom flags a queued item with no line and never deletes it.
  Why: on 2026-11-09 at 14:52 the dev chat queued a wider guard for the build session, because a command was refused. DECISIONS 73d4f29c0 already said who does it, the card chat. The same mistake happened on 2026-11-03, so the memory rule became a check. The maintainer, 14:53: "the question is how do we not make workarounds/hacks, but plan the right way and queue the fix the right way".
- **The code is one tree of types under `App`; each job has one owner (2026-11-09).** Five rules.
  1. One root type, `App`, with `App::run()`. It is the `Scenario` of PR Watch.
  2. Each part owns its parts. A parent tells its children what to do. A child never calls a sibling.
  3. Each type has its own verbs, and the code reads top-down from `App::run` to the last call.
  4. Tell, don't ask. A caller says what it wants and the owner decides. A caller never reads the owner's fields to decide for it.
  5. The outside world sits at the leaves, one type each in `core`. The outside world is GitHub, git, Jira, Claude, sessions and the clock. No other crate runs `gh` or `git`, starts a program or reads the clock.

  Closed sets are enums, parsed once where text comes in. Text comes in at the database row, the web request, the `prw` word, GitHub's answer and Jira's answer. Where the outside set is open, such as a Jira status or a group name, the enum has `Unknown(String)`. An unknown word is reported through `prw-errors`, which `prw-dev` reads. `prw` never names `prw-dev`. Our own enums get no `_ =>` arm, so the compiler lists each match that a new variant breaks. The shared closed sets, `Kind`, `PrKey` and the pass states, live in `core`.

  A state machine is an enum whose `links(self)` is an exhaustive match. It lists the moves out of each state. A `Machine` struct holds the row and the state, and the door's table is built from the links. Typestate stays out, as "The state machines get typed edges first, then a PR type and a ticket type" says.

  Only PR Watch writes on GitHub. A session never runs a write. It says a `prw` word, and PR Watch does the write through the one `Github` type in `core`.

  A test over `cargo metadata` holds the crate graph and the owner table in `ARCHITECTURE.md`, and its counts only go down. The owner items build before the 13 items of "The code is types with methods", in this order. They are `github-owner`, `kind-in-core`, `pull-request-everywhere`, `pr-key`, `edge-cuts`, `machine-shape`, `action-enum` and `app-root`.

  Why: the port copied the old app's functions and dropped its checks, so the code grew by the shortest path. Today `Gh::find()` runs 28 times in 23 files, 17 GitHub writes sit in 5 crates, and 102 state words are plain text outside their home. One queued item asked for a cycle, and nothing stopped it. The maintainer, 2026-11-09, 14:53 to 15:09. "what is conceptually correct, consistent and organic". "the architecture of the code should be beautiful, structured, composed, modular, etc.". "it should be a blessing to read". "topological and architectural beauty matters over simplicity, cause we could write all the code with orphan functions". "Scenario was a struct that was basically the whole app, and it had an execute method, that went through tasks, etc, it was beautiful". "and the state machine, can be a struct". "I love rust enums how util they are, how powerful, gotta take advantage of that". "for example _ => can send an error message or something that will be handled by prw-dev but (prw doesn't know about it, we keep them independent, prw-dev knows about prw though)". At 15:41 he picked "Yes, enum + links() (Recommended)", "Yes, only PR Watch writes (Recommended)", "Yes, owners first (Recommended)" and "App" for the root. The dev chat picked `core` for the shared sets while he was away. Topic: `dev/topics/refactor-architecture.md`. It builds on "The code is types with methods".

  Then (2026-11-09 16:35) a leaf verb reads before it writes and answers `Wrote`. Already so counts as done. Only a write that never left this Mac is tried again. See "No outbox: the door is the outbox, and a write that waits is a state of its owner's machine".

  Then (2026-11-12 14:57) a feature crate never names `App`. It hands its check steps to `Registry` in `core`, as the four crates with `register(&mut Registry)` do today. `App` owns the `Registry` and runs the steps in the order it called the crates. The item `app-root` asked for `register(&mut App)`, and that is a crate cycle. `App` owns the features' types, so its crate uses theirs, and they would use it back. Its two build sessions ended on "crate cycle prw-pr -> prw" on 2026-11-12 at 06:30 and 06:33 and built nothing. Routes stay in `pages` and `serve`, because axum is not in `core`. The dev chat picked it by rule 2 while the maintainer was at work. Topic: `dev/topics/app-root-parked.md`.

  Then (2026-11-12 16:06, app-root part 2) a check step has a place, `Place` in `core`. A place is before the switches, one of the five switches, or after the Jira read. The check takes the places in its own order. The steps of one place run in the order `App::new` calls the crates. Why: tickets hands in the story line before the switches, and its Jira read comes after them. So a crate's turn alone cannot order the steps. The build decided it, because the item's finding (e) asks for a place.

  Then (2026-11-12 16:45, app-root part 3) a step that works on the pictures gets them from a slot of `Round`. `Picture` stays in `prw-pr`, which owns a PR's facts. `Round` carries the pictures untyped. `Ctx::round` puts them in and `pictures::found` hands them to a step, and both are in `prw-pr`. Three places come before the switches. `Read` is before the cards are written, `Base` is after main's CI is read, and `Cards` is after the cards are written. A step hands nothing back, so a call whose failure stops the check stays a direct call. Why: a move of `Picture` to `core` touches 58 files and raises core's `contains_as_str` count, and the architecture check is never raised. The build decided it, because the item's finding (a) asks which of the two.

  Then (2026-11-12 17:20, app-root part 4) the loop of `prw serve` is handed the check. `Check` is a trait in `prw-pr`, with the verbs `check` and `offline`. `App` is the one that checks, and `prw_serve::run` hands it on to the loop. `Report`, `Progress` and the times of the read sit beside the trait. `prw-pr` is the lowest crate that knows `Picture` and `Answer`, and `prw` and `prw-loop` both name it already. `Notice` sits in `core` and sends itself. Why: `code.rs` block `owners` takes no new crate edge, and `prw` has no edge to `prw-loop`. The build decided it. `prw` has no edge to `prw-mainred` either, so `App` cannot ask for main's CI read. That pick is open in the item, as finding (w).

  Then (2026-11-12 17:58, app-root part 5) `App` runs the check itself, as `App::check` in `prw`. It goes through the read, the cards and the act, and tells the progress after each. `App` asks each owner itself for a call that hands back a value. The tickets give the Jira step, and the reviews give the first look and the count in line. `App` also asks the reviews for the offline pause. The read stays in `prw-check` as the type `Read`, and main's CI read stays inside it. Why: a step hands nothing back, and `prw` names tickets and reviews already, so no crate edge is new. `acts::lines` in `prw-check` still makes the lines of the act. Its home is open in the item, as finding (ab). The build decided it.

  Then (2026-11-12 19:10, app-root part 6) the read of the check lives in `prw-pr`, as `Repos::read` and `Repo::read` in `prw_pr::read`. Main's CI read moves in with it as `prw_pr::mainred`. The crates `prw-check` and `prw-mainred` are gone. `acts::lines` follows the act to `prw`, as `app/acts.rs`. Why: this is the second pick of finding (w). A new edge `prw -> prw-mainred` would have needed a baseline rise, and `prw-cards` and `prw-merge` already name `prw-pr`, so they lose an edge each. The moved code had 15 loose functions and 1 text match. Ten of the functions became methods of `Ctx`, `Faillog` and `Main`. The rest moved as they were. So `prw-pr`'s counts rise by 5 in `code_shape.json` and by 1 in `owners.json`, while the two crates' counts fall to 0. It is a move, not new debt. The build decided it, because the item's finding (w) asks for a pick.

  Then (2026-11-12 19:50, app-root part 7) `App` owns its parts as typed values, one slice at a time. `Settings` (in `prw`, `app/settings.rs`) reads the repos and the three global switches, and `Store` (in `prw_core::store`) opens the database. `App::check` asks them, and builds no path. The other parts (Tickets, Sessions, Chats, Services and the leaves `Github`, `Git`, `Jira`, `Claude`) move in part 8 of the item, one owner for each. Why: each of them is reached from many words and crates that pass `state_dir`; `store::open` alone has 82 calls. One build moving all of them would change most of the code at once. The gain of the item, the fall of `once` and of the crates `prw-check` names, is already built. The build decided it.

  Then (2026-11-12 20:30, app-root part 8) a word that needs a `Ctx` asks `App` for it. `App::open` gives the database and `App::ctx` the `Ctx` with the tables, the clock and the three global switches. `App::watched` gives the repo a word names. The seven word files take `&App` and build nothing. They are the files of the merge, the conflict, the fix, the review queue, the review pass, the PR flow and the push. Why: each of them built the same `Ctx` with the state folder, 7 copies, and the check built the 8th. The slices left are the words that pass `state_dir` and the registry to a part. The parts are Tickets, Sessions, Chats, Services and the leaves `Github`, `Git`, `Jira` and `Claude`. The item is built in 9 parts, since one build moving all of them would change most of the code at once. The build decided it.

  Then (2026-11-12, Refactor item core-settings) `Settings` lives in `core`, as `prw_core::config::Settings`. It is one read of `config.json`, with its values asked through methods. `prw_core::config` owns the file: `StateDir::settings` reads it and keeps the last good copy, `StateDir::put_setting` writes it. A function reads it once and borrows it, and a loop reads it before it starts. `Ctx::new` builds a call's `Ctx` from it, for `App` and for the page's presses. The app's own `Settings` in `app/settings.rs` is gone. `Round` carries no `Settings` yet, so each step of a check reads the file once. Why: each value read the file again, and some loops read it once per card or row. The build decided it.

- **No outbox: the door is the outbox, and a write that waits is a state of its owner's machine (2026-11-09).** PR Watch builds no outbox table and no relay. A write that waits for a person or a push is a state of the machine that owns it. The door's time limit ends a stuck one, and its `moves` row is the history. The check's act step is the relay. Before each write, the owner reads the target as it is now. GitHub and Jira hold the truth, and what a person did by hand wins. An approval, a merge, a reopen, a dismissal or an edit made by hand is read and followed, never undone. Each GitHub and Jira verb answers one closed enum, `Wrote`, parsed once where the answer comes in. Its cases are `Done`, `Already`, `Unsure`, `Unreached` and `Refused`. `Already` counts as done, for example a 404 on a delete, a review already dismissed, or our reply already there. A verb that answers `Unsure` is read before any retry. Only `Unreached`, a write that never left this Mac, goes again by itself. A read that gets no answer does not stop the write. The write meets the same trouble and says so. A write nobody wants any more (the PR ended, the words or the approval are there, the reviewer is asked) answers `Already`. One that would be wrong (an approval on a head that moved or a PR that ended) answers `Refused` (2026-11-10, the `Github` leaf). A reply is a state of its PR. It ends as posted or dropped, and it also ends when its thread is gone or resolved, or when its PR is merged or closed. `prw waiting <repo> <pr>` tells a session what a PR still has to post or push. The build order is the items `prw-waiting`, `reply-ends`, `jira-read-first` and `closed-not-final`, then the `Wrote` part of `github-owner`. After `machine-shape` and `keep-replies-table`, a reply machine and the pass's end receipts follow. They need their own items.

  Why: the maintainer, 2026-11-09 15:48: "analyze on max if we need an outbox pattern given that we have sqlite". At 16:04: "btw the user can interfere with a PR, for example approve it manually, and do other stuff, the app should be resilient enough to handle these cases". At 16:35 he picked "Yes, no outbox (Recommended)". An outbox solves a database and a broker that cannot share a commit. PR Watch has no broker, and GitHub and Jira answer at once and can be read back. SQLite already puts a state and its intent in one transaction. A stored command can also be stale when it runs, so its relay would read the target first, and that relay is today's check. What was missing is an end for the writes that wait. Eight kinds of them keep their intent in eight ways, six paths record only after the call, and three word lists decide "it never reached GitHub". 9 of 27 replies were unposted on 2026-11-09, and 8 of those were on merged PRs. Topic: `dev/topics/outbox.md`. It builds on "Reuse what time has tested", "The code is one tree of types under `App`" and "One reader of GitHub: the watcher's check".

- **The dev chat's agents run on Sonnet; max work runs on Fable at high (2026-11-10).** Edits, queue edits, digs,
  mockups and hand builds run on Sonnet at high, small edits at medium. A design debate or a hard bug runs on Opus at
  high. Work that would run at max runs on Fable at high instead. The dev guard `agent-max` refuses an agent at
  max on Sonnet or Opus. While Fable is at its limit, that work runs on Opus at xhigh and does not wait. A hand build
  above one file stays on Sonnet. Runner builds stay on Sonnet too.

  Why: the maintainer, 2026-11-10 02:34: "I want to use appropriate models, for appropriate usecases, and spend less
  tokens, having written bad code and needing to fix it consumes more tokens that it would've used on fable probably".
  Since 2026-10-28, fixes and Opus retries cost 6 % of what Sonnet builds cost. Opus on every build would add
  about 35 % of a week. The waste was six agent runs at max, about 4 % of one week, and Sonnet does
  worse at max than at xhigh. The maintainer said yes to all four picks at 03:09, and then: "don't forget that fable is limited
  and the app should allow fallback". Topic: `dev/topics/model-fit.md`. Judge the builds again after the review step
  has logged its finds for two weeks. It sits beside "The queue runner builds the queue, one fresh session per item".

  Then (2026-11-10 11:32), digs run on Fable at high, not on Sonnet. The maintainer has 3 free Fable resets until
  2027-03-08, and a reset gives back only the week's Fable share. So the maintainer picked "Hard work only", with digs
  and max work on Fable and the runners as set. A reset is pressed only in a week near 100 % that Fable used a lot of.

  Then (2026-11-16), Fable only plans, orchestrates and decides. It never researches or builds. Digs and investigations run on Sonnet or Opus, however hard. The maintainer, 16:14: "fable is supposed to be a planner, an orchestrator, a decision maker, not an implementor or researcher". At 16:13 a Fable dig was stopped for usage.

- **Their own rate is one line for the week, b % at the week's start and then a % a day (2026-11-10).** Settings ›
  Usage gives Rate mode two numbers, "Start at" (b) and the rate (a, % a day). The builds' line is b + a × days since
  the week started, up to 100. It no longer restarts each day at the builds' use, so room left unused carries to the
  next day.

  Why: the maintainer, 2026-11-10 10:59: "I'd like to configure the f = a*x + b for the build line, so how many
  percentages it starts with allowed, and what is the rate of change after that". At 11:04 they put it in Rate mode,
  with b for the start of the week and a in % a day. Topic: `dev/topics/build-line.md`.
- **A queue item is written by `prw-dev item` in its own session, never by hand in the dev chat (2026-11-10).**
  Writing an item is planning, because the item decides what gets built. The dev chat hands `prw-dev item` the
  maintainer's words, their yes and the mockup's path. Its session checks the queue for overlap, writes the item in
  queue-add's form, runs `prw writing check` and queues it. It runs on the plan model and effort that the devboard's Settings hold for the item's lane and size, with no
  row of its own. With no size handed over it takes M. The agent type `queue-edit` goes once the command is
  built. Until then the dev chat sends every item to `queue-edit`. The mockup or three lines and the yes stay in the
  dev chat, before anything is queued.
  Why: on 2026-11-10 the dev chat wrote two items by hand. One had the wrong kind and went in VIP with no yes. The
  maintainer, 16:18: "creating items, is planning - agreed? how about we delegate that to the prw-dev, with
  appropriate planning model". Then "Yes, prw-dev item" (item-writer-1), and at 16:19 "should use planning model in dev settings".
  Topic: `dev/topics/item-writer.md`.
- **The Day chart's floor is the day's lowest value, rounded down to a whole 10 % (2026-11-13).** It was the week's
  level at the day's start. After a fall the week sat under that floor, and the chart drew a flat block. This adds to
  "The Day view's Y axis shows the week's real %". The dev chat picked it at 02:31 on a resume turn, the maintainer
  away. The maintainer, 02:24: "is this normal for day view?" Item: tools `day-axis-zeros`, queue 2b4a76e98. Topic:
  `dev/topics/day-view-fall.md`.
- **A fix session that stalls shows it on the card, and a missing skill fails loud (2026-11-16).** A fix session can sit
  idle for 10 minutes after its ack, with items open. Then the Fix step reads "idle N min" instead of "on it", and
  the keep-going message goes out. While the session's waits mark is set (a Maven run), the step
  stays "on it". The Fix step's "n of m" counts settled teammate comments too, not only review findings. A session
  started with an unknown skill name fails loud at launch and is restarted. It does not wait for a person.
  Why: on orders#209 (API-5108) the first fix session got "Unknown skill" for `prw:prw-pr-fix` and waited 42
  minutes (15:02 to 15:44), while the card said "on it". The maintainer, 16:19: "Both B and C", then "just fix the
  problems". Topic: `dev/topics/fix-stuck-5108.md`.
- **My PRs shows your merged and closed PRs by sprint, in a History fold, from GitHub's search and a small link table
  (2026-11-17).** "History · <count>" is a fold at the bottom of the My PRs card, closed by default, and the tab keeps
  it open or closed. It also shows when you have no open PR. Open, it holds the active sprint open at the top, a closed
  fold per past sprint, newest first, and "No sprint" closed at the bottom, as My tickets. A sprint and a story are
  folds; a ticket with no parent and a subtask are plain rows. Every fold is the shared fold piece with its line under
  the chevron, and the column follows its rule: half for a fold holding only folds, else full. A PR is one line:
  "merged" in violet or "closed" in grey, the day, a link to GitHub. While History is open, each check runs one search per host for your merged and closed PRs (`is:pr
  author:@me is:closed`, after the first full search only those closed since the last one). The search gives title,
  state and day. A new table keeps one small line per PR of yours: PR key, its ticket (subtask or ticket), the parent
  story if any, and the sprint. A PR the table lacks gets its branch read once, then its line. A ticket's sprint
  is its sprint, else its last closed one, from My tickets' Jira read. Full PR rows go after `keep_logs_days` as
  before; the link table is never pruned. All your PRs show from the first tick, older ones too. The Merged list
  stays, and Clear all does not hide a PR from History. It builds after part 9 of "The page moves to htmx, card by
  card".
  Why: the maintainer, 2026-11-16 23:49: "I want to see non-open PRs here as well that belong to me". On 2026-11-17
  00:28: "can we do all sprints? spoiler closed at the bottom and current sprint at the top just like in tickets?".
  At 00:43: "you can get most of the info about a PR from github, by author, but you'll need to store the
  relationship to the subtask or ticket, and the parent ticket if any". Then: "delete as usual, but create another
  table with stripped down info, I just need to know what PR belonged to what subtask+parent (if there's a parent) and
  in what sprint". At about 01:05: "I like C" (a fold, over a checkbox or a button), with "chevrons with lines the
  usual 2x2 grid we discussed, for sprint and story". At 01:12: "the rule about half width should apply only to the
  spoilers inside spoilers", as scenario-rs's expandable does. Picture: dev/mockups/my-prs-history/c-folds-4.png, "Yes,
  both" at 01:14. The search runs only while History is open: dev chat pick. Topic: `dev/topics/my-prs-history.md`.
- **DECISIONS.md and CHANGELOG.md are entry points to decisions/ and changelog/, one file per entry, and WORK.md's
  rules live in BUILDING.md (2026-11-17).** DECISIONS.md keeps its top text and one bold title line per decision,
  linking to decisions/<name>.md. CHANGELOG.md keeps its top text, Unreleased, and one line per release, linking to
  changelog/<version>.md. Both folders sit in the root, beside their index, as MEMORY.md sits with its notes. WORK.md
  goes: its rules for building move to BUILDING.md, its tracking is the queues and dev/topics/. A Rust command does
  each split once, so no session reads the big files whole.
  Why: the maintainer, 2026-11-17 01:57 to 02:03: DECISIONS.md was 940 KB and CHANGELOG.md 16,230 lines, a lot to
  read, and a session that opened one took in all of it. MEMORY.md as the index of memory/ was the shape to copy.
