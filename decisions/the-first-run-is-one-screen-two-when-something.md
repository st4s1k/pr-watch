---
name: the-first-run-is-one-screen-two-when-something
date: 2026-10-30
section: how-we-build
state: in force
---

# The first run is one screen, two when something blocks, and Settings holds the rest; the Rust setup item builds both (2026-10-30).

Today's 5-step setup (Check, You & repos, Options, Extras, Install, with 7 clicks, 18 settings and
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
(rust-install) as HTML and CSS with htmx. It follows the pictures in ~/.pr-watch-dev/mockups/setup-lighter (branch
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
Then (2026-11-20): the egui window has no setup screens, only a Welcome tab, a pane like the others, as in VS Code. It
opens while the app lacks something it needs. Examples are GitHub's sign-in, git, the GitHub CLI, a repo, or a Jira token once Jira is used.
Each row says what to do and opens its Settings section, and Add repo is one of them. It closes by itself when
nothing is missing, and the menu opens it again. Every setting has a default, and Settings is only for changing one. A repo with Auto review on is reviewed at once, not at the next check. Tickets are the second, optional part. Until Jira is signed in, the ticket views and tabs are hidden, and Settings › Jira shows how to turn them on. GitHub's sign-in, the other credentials and Jira live in Settings, each with its check. The web
setup under `/setup` stays only until the web window goes, and gets no new work. Why: the maintainer, 2026-11-20: "we
can drop the setup and tour guide shenanigans, it should be intuitive enough, add repo button, config github and
credentials in settings, jira as well", then "there could be a wellcome screen, that suggests what to do, like login
in github and get a jira token, etc. whatever is required for the app to run", then "which means tabs", then "user is still in control, configures what they want, but only if they want to change something, there will be defaults of cours, they can start reviewing selected repos for autoreview and get results rightaway, less friction", then "the ticket implementation and view part is the second part of the program, optional, views and tabs hidden or disabled if use is not signed in".
Then (2026-11-22): the ticket board is no longer one of the things in Settings › Claude Code. It is a local tool and PR
Watch does not ship it ("One optional extra: ticket-workflow ..."). Why: the maintainer, 2026-11-22: "I don't think we
need to ship ticketboard with PR Watch".
Then (2026-11-23): the Welcome tab of the egui window (part 14) lists up to five rows. They are git, the GitHub CLI,
GitHub's sign-in, a watched repo and a Jira login, in that order. `prw` works them out (`GET /api/welcome`, `Missing` in
`prw-firstrun`) and the window only draws them. git and the GitHub CLI have no Settings section, so their button is a
link to the download page. The sign-in waits with no button until the GitHub CLI is installed. Jira is in use when a
`jira_site` is set and no login is saved. The tab opens on the first answer with rows and is removed on the first with
none, even from a kept layout. Later it closes only when the rows go from some to none, so a tab opened from Help ›
Welcome stays. Why: part 14 was built with no maintainer to ask, and these are the smallest reading of "what is missing";
change them only with the maintainer.
