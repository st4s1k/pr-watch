# Layouts: Cards, Compact and Board, adaptive

The maintainer (2026-10-03), on the parked idea of a Layout switch next to Themes (Cards today, Compact one line per
PR, Board with the bands as columns side by side): "the parked idea should be in the queue, and should be adaptive".

Mockup first (`prw-dev run mock` / the foundation's gallery): one sheet with Cards, Compact and Board at 1600, 1240, 900 and 390
px, and the switch in the header; the maintainer picks; then build. Put the question in the WAITING line,
end WAITING with the question until the look is picked (the runner parks the item).

What the mockup shows (the maintainer can change any of it):
- **Auto (the default) picks by width**, and re-picks on resize: Board from 1500 px (the bands as columns: Your turn,
  Reviewing, Author's turn, Ready, Quiet, each scrolling on its own), Cards from 700 px (today), Compact below 700 px
  and in the menu-bar panel (one line per PR: repo, title, state, time; a click opens the card).
- **The switch** (next to Themes, a compact dropdown, no pills): Auto · Cards · Compact · Board; a manual choice holds
  until set back to Auto; kept per device (the phone may stay Compact while the Mac is Auto), in ui.json like the
  theme.
- Every layout is the same components (item "The foundation"): a card, a compact row and a board column take the same
  PR data; nothing a layout shows is missing from the others (Compact folds the details under a click).
- Tests: Auto picks by width and re-picks on resize; a manual choice holds; each layout renders every state of the
  gallery without cut text or sideways scroll.

## Investigation, round 1 (2026-10-03, a brainstorm: nothing decided)

The maintainer: "gotta need a reason for different layouts, different scopes, mindsets, taste(?), has to be thoroughly
thought and investigated", then "this is just the first round, a brainstorm, open for discussion". Four perspectives:

**Reviewer (triage):** jobs: glance between tasks (5 s, "anything for me?": count + one line for Your turn/Ready);
notification click (one PR in full: event, verdict, findings, Approve; today it opens GitHub, skipping the app's
verdict); approve round (0-5 Ready PRs one after another); before standup (5-30 PRs: author, whose move, age, blocker,
grouped by person); end of day (My PRs findings). Board is taste only for a reviewer. The moment, not the width,
should pick the view: panel = list, notification = focus card, page = cards, a "Standup" tab = table by person.

**Lead / author:** jobs: standup sweep (all PRs one line, grouped by who must act, oldest first); unblock one PR (the
card); load check (counts per person); fix my PR (My PRs cards); glance (panel). Verdict: one layout with three controls:
Group by (turn / repo / person), Sort (size / age), Density (card / one line). Real gap is data: the app sees turns only
from the user's side; it never reads requested reviewers, other reviewers' state, or a PR's open time (createdAt);
behind main only for My PRs. Question: is the lead mindset in scope, or is PR Watch one person's to-do list?

**Prior art:** PR tools ship one list sectioned by who acts next (GitHub's PR dashboard, Gerrit "Your Turn", Graphite,
Reviewable, Trailer); GitLab adds a Group-by switch; planning tools (GitHub Projects, Linear, Jira) offer boards because
cards are dragged to move work; no PR review tool ships a board (a PR moves by events, not drags); density is a
setting (Gmail, Slack, Apple Mail), not a layout; defaults carry the product. Recommends: Cards (default) + a density
switch (Compact) + maybe a read-only Board for a lead, built last, only if someone is named who would use it; cheaper:
Group by next move / repo. Do not build: drag, roadmap, column picker, saved views, a separate layout for panel/phone.

**Devil's advocate:** Compact already exists (the panel); Board is the bands sideways, mostly empty at 5-30 PRs, and
cannot exist on phone/panel; Cards vs Compact is density, taste dressed as need. Cost: ~20 parts per card x 3 layouts x
7 themes x desktop/phone; ~127 page tests roughly doubled; 22 tour stops by id; doc pictures per layout per release;
every future card item ~3x. Simpler: one adaptive layout (cards fold to one line when the list is long or narrow, Your
turn stays open; bands foldable and remembered; one sort dropdown; keyboard j/k, Enter, r, a) plus at most one extra
view: **Next**, one PR at a time to clear Your turn and Ready in the morning.

**Converging:** Board has no job for a single reviewer; Compact is density, not a layout; the default stays cards in
bands by next move; the panel already is the compact view.
**Open for the maintainer:** is the team-lead view in scope (it needs new data first)? Should a notification open the
app's card instead of GitHub? A Standup view (table or one-line list grouped by person) as a tab, or as Group by
person? A "Next" mode? Density: a switch, or automatic folding? Keyboard navigation?

**Scope settled (the maintainer, 2026-10-03):** "no team lead view, it's a tool to help a dev review multiple PRs
including his own". Out: load per person, other reviewers' queues, a lead's standup sweep, the new data they need.
(Later the same night: "although I'm intrigued by your question about the team lead view and am willing to discuss
its purpose further in another session": out of this item's scope, open for a later discussion: see DECISIONS,
"PR Watch is one developer's tool".)

## Round 2 (scope: one developer's tool, their own PRs included)

All four sets, each at most 4 changes:
- Prior art: Notification opens PR | Next | Adaptive list | Keys + sort
- Reviewer: Notification opens card | Bands fold to one line | Next
- Lead/author: Notification opens card | Auto-fold + sort | Next | "Your PRs need you" line on All
- Devil's advocate: Notification opens card | Next | Auto one-line rows

**Unanimous (4/4):**
1. **A notification opens its card in the app** (S): the click opens the dashboard at `#pr/<repo>/<n>`, the card scrolled
   to, lit and open (event, verdict, findings, Approve), "Open on GitHub" one click away. Today the click goes to GitHub
   (background.py ~1568 pr_url) and skips the app's verdict. The page already scrolls to and flashes a card
   (index.html ~1730).
2. **Next: one PR at a time** (S if a Next button on the lit card, M as its own view): the approve round and clearing
   Your turn: Ready for your approval, then Your turn, oldest first, each with verdict, red checks, size and its action
   (Approve / Review now / Skip / Open on GitHub), ending "Nothing left". The devil's advocate: reuse the card, no new
   view.
3. **Long bands fold to one-line rows by themselves** (M): Your turn and Ready stay full cards; Reviewing, Author's turn,
   Quiet show one line per PR when many or narrow (reuse the panel's / Quiet's one-line row), a click opens the card;
   each band foldable and remembered; no density switch.

**Split:** a Sort menu (smallest / waiting longest): 2 for, 2 against (the bands already order; taste). Keyboard keys
(j/k/Enter/a): 1 for, the skeptic against (a one-key Approve writes on GitHub; wait until asked). A "Your PRs need you"
line on the All tab (1, the author view): "2 of yours: findings, behind main" → My PRs.

**Dropped by all:** Board (no user, bands sideways, ~3x every later card change), Compact as a layout (the panel is
it), a density setting, group by person (lead) or repo (the tabs), saved views, a column picker, picking the layout
by width ("the moment picks the view, not the width").
The old queued item "Layouts: Cards, Compact and Board, adaptive" is withdrawn (inbox/done/09-layouts.item.parked)
until the maintainer picks from this.

**Not yet considered (the maintainer, 2026-10-03, at the wrap-up): "consider a view only layout, monitoring PRs and
keeping a finger on the pulse of the project, did your agents consider that?"** Only partly: the reviewer's "before
standup" and the lead's "standup sweep / load check" touched it, but every perspective framed jobs around acting, and
the lead framing was then put out of scope. A view-only **pulse** mindset is its own job for a single developer: ambient
awareness, no action: what moved (opened, pushed, reviewed, merged) and when, what is stuck and for how long, CI health
per repo, possibly on a second screen or a wide window, live (fits "Push, not poll"). It is the one place a
board/columns or an activity timeline might earn its place (an "information radiator", like CI status walls), which
round 2 dropped for lack of a job. Next session: a short round on this mindset alone (its moments, the questions, the
shape: columns by state, a timeline, per-repo health tiles), against the devil's advocate's cost argument.

## Round 3: pulse, view only (2026-10-08)

The maintainer said "yes" to a short round on the pulse mindset alone. Four perspectives, each at most 4 proposals:
- Developer watching: Since you looked | Waiting longest | Main's state on the Repos rows | #pulse page (build last)
- Prior art: Since you looked | Waiting longest | Red repos line | Morning digest
- Builder (data and cost): Recent as a full page #pulse | Repo tiles | Fill the log gaps | Main CI on the tiles
- Devil's advocate: Waiting age on rows | Events "Today" filter | One count line per repo | #pulse only if a moment is
  named

**Moments (developer):** back at the desk, "what moved while I was away?" (10 s, 3-4 a day); side glance, "anything
new or red?" (1-2 s, the panel answers it); before standup, "what merged, what is stuck?" (30 s, once a day); before a
push, "is main green?" (3 s, a few a day).

**Prior art:** for one person, a pulse is a watch list plus a digest (CatLight, Graphite's inbox and reminders), not a
wall screen; walls and charts (Jenkins radiators, GitHub Pulse, Swarmia, LinearB) are for a team room or a manager.
What repeats: only what is broken or late shows; a summary since a point, not a raw feed; how long something waited,
not charts; sent at a set time.

**Unanimous (4/4):**
1. **No Board**, again: the bands sideways, mostly empty at 5-30 PRs, no phone, ~3x every later card change. A pulse
   asks "what changed, and how long ago", not "which state".
2. **No new timeline:** events.log (Recent, Events) already is one; sum it up and bring it forward. Shape split: a
   "Since you looked" line on All, "Since 09:10: 3 pushed, 2 reviewed, 1 merged" (developer, prior art); a Today filter
   on Events (devil); Recent as a full page (builder).
3. **How long a PR has waited, longest first:** "web #81 · author's turn · no move 2 d". Shape split: a Waiting longest
   fold of 3 lines (developer, prior art); the age on Author's turn and Reviewing rows, red past a limit (devil); "quiet
   the longest" on the repo line (builder). Reuses recency.py activeAt and the 3 h amber limit.
4. **Something per repo:** open count, red CI, oldest wait: "orders: 4 open · 1 red · oldest 3 d". As tiles: 3 against
   (green tiles are noise for one person; a row of tiles is a pill row by another name), the builder for.

**Split:**
- **A #pulse page** (no buttons, second screen): developer, builder and devil for, each only if the maintainer names the
  moment, made only from the parts above, stacked on the phone; prior art against ("a wall is for a team room").
- **Main's own CI per repo** ("main red since 14:02"): developer and builder for (M: one GraphQL read per repo per
  check); devil and prior art against (new data, new errors; "health" already means GitHub and Claude reachable).
- **A morning digest notification** ("Since yesterday: 3 merged, 2 wait on you, 1 stuck 5 d"): prior art only.

**Found (builder, prior art):** events.log misses merges, approvals with no text, closed PRs, checks going green again
and your own PRs, so "Since you looked: 1 merged" needs those lines first, in a separate pulse.log so no new line can
start a review. Its times are when a check saw the event, not when it happened. A PR's open time (createdAt) is not
read. Merged PRs are kept 1 day (merged_keep). Main's runs are read only inside a failing-check pass.

**Open for the maintainer:** would you keep a pulse window open on a second screen, and when? No: only the small lines
on All (Since you looked, Waiting longest, a line per repo). Yes: also #pulse, made from the same parts. And: show
main's own CI per repo (one more read per repo per check)?
