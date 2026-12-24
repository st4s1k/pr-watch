# Ticket board: work

## Now

Done 2026-10-09: 0.28.4, Refresh in the Stories view takes clicks and spins beside itself; 0.29.0, the start
question asks in the pane, and `/ticketboard KEY` asks too for a story with no branch; both checked with real mouse
events in tmux; 0.29.1, a subtask's state says "no branch", "drafted" or "ready for PR"; see DECISIONS.md. pr-watch-dev took devboard's same fault (queued in pr-watch-tools work.md, 45b776e)
and added the fault and the tmux click check to create-mod; it reports back only if its fix differs.

Done 2026-10-10: 0.30.0, a click on any card's heading folds the card, remembered for every session (the
maintainer's ask for the dev board, brought by pr-watch-dev, which builds the same there). Checked with real mouse
clicks in tmux. 0.31.0, the Sessions card shows only sessions that run (16 of 22 were dead, left by closed IntelliJ
tabs), with repeated names told apart; one rule with pr-watch-dev, which fixes PR Watch's sessionlist.py and the dev
board the same way; 0.31.1, one dim line says how many closed terminals the card hid.

Done 2026-10-12: 0.32.0, `/ticketboard KEY` outside a service repo (the maintainer hit "Unknown command" in
acme-architecture) shows the story from its own repo, and only shows it. 0.32.1, it names the session after its
own repo (`ABC-7833-architecture`). Both checked in tmux there. 0.33.0, a ticket with no subtasks is its own one
subtask (ABC-7833 showed planning 1 of 6 with PR #198 open); read on the real ABC-7833. 0.34.0, a subtask closed
in Jira with no PR of its own open is done (ABC-7775-billing's report: a bug fixed under other tickets' PRs showed
0/6); read on the real ABC-7775.

Done 2026-10-13: 0.35.0, a linked ticket's new status (a blocker moved, say) is told to the session as the plugin's
message; the story and its subtasks are not. Not yet seen live. 0.36.0, a linked ticket's PRs in any repo and their
deploy run on main, on the card and told the same way (ABC-7833-pricing's a and b). Not yet seen live. 0.37.0, a
check WORK.md declares (`Check: AC 5 waits on 404 from <urls>`), read every 2 minutes since 0.37.1 (the four ticket sessions told), its changes told (their c).
The skill's table and rule changed with it. Told the four ticket sessions about 0.36.0 and 0.37.0;
ABC-7833-pricing got the check syntax for AC 5 and drops its poller. Told the open ticket sessions (ABC-7833-pricing,
ABC-7833-platform, PRC-652-pricing, BIL-637-billing); no reply asked. Nothing in progress: pick from Open.
0.37.2, pr-watch-dev's read-under-way fault: a read asked for while one runs gets one more after it (the Jira card
after a pick, a planning step); "Starting" no longer ends on the last story's board. No reply asked.
0.37.3, no real names or machine paths in the current files, for the move into pr-watch (pr-watch-dev's ask).
The dev board's press counter (pr-watch-tools 5d6edcc) is not mirrored: here only read() writes the board's data, so
an old read never replaces a press's result; the pin guard and 0.37.2's read-again cover the rest.

Plan 2026-11-11 (the item ticketboard-logic-to-prw), since 2026-11-22 the program `ticketboard`, a crate of its own
(`crates/ticketboard`, out of the workspace). The logic moves from `ticketboard/hooks/` to its words in Rust. The pane
and the hooks Claude Code must load stay JavaScript. The 57 files of `hooks/`, each marked:

- Pane, 21, stay: `components/{Card,Pane}.tsx`, `ui/{HitLayer,Line,Segment}.tsx`, `ui/context.ts`, `hit.tsx`, `paint.ts`,
  `lines.ts`, `fold.ts`, `scroll.ts`, `rows/{jira,next,prs,sessions,stack,stories,story,subtasks,text}.ts`, `model.ts`
  (the types of the program's answer).
- Hook, 14, stay: `register.tsx`, `program.ts` (was `facts.ts`), `state.ts`, `tool.ts`, `timing.ts`, `text.ts`, `jira.ts`, `checks.ts`,
  `notices.ts`, `pause.ts`, `planning.ts`, `rename.ts`, `start.ts`, `talk.ts`.
- Logic, 22, move: all 17 of `reader/`, and `jirasync.ts` (gone in part 5), `checknews.ts`, `comments.ts`, `peers.ts`, `backoff.ts`.

Thirteen parts, one item each. Part 8 was too big for one build, so it is cut in four. Part 11 was three moves, so it is cut in three:

1. The story's files: the crate `ticketboard`, `ticketboard probe <folder>`, and the reading of `words`, `work`,
   `checks`, `tickets` and `locate`. Built.
2. Subtasks from git and GitHub: `reader/{real,ci,says,subtask,stack,acceptance}.ts`. Tests: `reader-work`,
   `reader-story`, `single`. Built. Some work came early. The story half of `build.ts` is `board.rs`. Three pure
   functions of `linked.ts` are in `linked.rs` (`host_repo`, `followed`, `pr_state`). Three tests of `comments.test.ts`
   are in `says.rs` (the ones that call only `prInfo`).
3. Jira: `reader/{jira,jirahttp}.ts`, `linkedPrs` of `linked.ts` and `jirasync.ts`, on the board's own `Jira`
   (`jiraapi.rs`). Tests: `jira-probe`, the Jira tests of `reader-around`. Built. Two words, and nothing called them
   until part 5.
   `ticketboard jira <folder> <ask>` gives the card. The ask is one JSON argument:
   `{"key":"","seen":{..},"fresh":false}`. `ticketboard jira-probe <folder> <ask>` asks Jira the `updated` of the
   card's keys and the story's subtasks. Its ask is `{"card":..,"stamps":..,"kept":..,"tried":..}`. When a save is due
   it saves the story's exports itself, in the same process (`export.rs`). It says `{ok, seen, own, sync, changed}`.
   The timer, the backoff and the 4-minute read stay in the hooks (part 8). What differs: the login comes from
   `ticket-workflow jira credential` (`JIRA_SITE`, `JIRA_EMAIL`, `JIRA_TOKEN`). The site is `JIRA_SITE`, else the
   `jira_site` of `~/.config/ticketboard/config.json`. `JIRA_CREDENTIALS` is no longer read. The search is a POST.
   A linked ticket's PRs are asked on the host of the session repo's origin.
4. Sessions, stories, Slack and the whole board: `reader/sessions.ts` and the rest of `build.ts`. That is the clock, the
   repo's name, sessions, stories, Jira, Slack, the buttons and the answers with no story. `ticketboard board`
   equals `tests/fixture/board.js`. Tests: `sessions`, `reader-around`, `reader-snapshot`.
   Built. Sessions, stories and Slack are in `sessions.rs`; the state folder rule went. The board's JSON is
   `answer.rs`. `ticketboard board <folder> <ask>` gives the whole board; nothing called it until part 5.
   It also equals the TypeScript reader in made-up worlds, in `tests/fixture/scenarios.json`. They are away,
   outside git, no story, closed terminals, a PR with changes asked, an acceptance table and more. Part 6 records the
   program's own answers in them (`boards.js`), so that file now comes from the program.
5. The hooks call the program: `program.ts` runs `<HOME>/.local/bin/ticketboard <word> <folder> <ask>` for the
   probe, the board, the Jira card and the Jira probe, with no shell between. `facts.ts` and `jirasync.ts` are gone,
   and the hooks make no `prw` call. The program's `jira-probe` saves the exports itself. A read tells it `fresh` and
   `keep_s` (the GitHub cache grows with the wait). Built. `tests/engine.ts` answered a run of the program with the
   TypeScript reader on the fixture, so the pane tests still ran. Part 6 gave it the program's recorded answers.
   `tests/fixture/asks.js` holds one ask for each word. The hooks' asks have its keys (`program.test.ts`), and the
   Rust crate runs them through the words. The program is linked by `prw-dev run setup ticketboard`, which also moves
   PR Watch's `tickets_dir` into the board's own config.
6. The hook tests answer from the program's recorded answers. Built. `src/tests/answer.rs` writes `tests/fixture/board.js`
   and `boards.js` with `UPDATE_FIXTURE=1`, and holds them otherwise. `boards.js` has `{probe, board, jira}`, as
   what differs from one whole world (`worlds.ts` puts them together), for each made-up world of `scenarios.json`, and
   for each story picked in it ("<world>, <key>"). A hook test names its world (`world.scenario`) and moves Jira's
   times (`world.stamps`). `tools/fixture.mjs` writes only `data.js` now. The tests whose reader is called directly
   (`prInfo`, `checksOf`, `listSessions`, `repoPart`, `build` in `away` and `single`) wait for part 7.
7. The TypeScript reader goes. Built. `hooks/reader/` (17 files), `tools/compare.mjs`, `tools/fixture.mjs`,
   `tests/fakefacts.ts`, `readkit.ts` and `tests/fixture/data.js` are gone, with `reader-around`, `reader-snapshot`,
   `reader-story`, `reader-work` and `single`. Every one of those tests has a Rust twin, checked by name first. Four
   were missing and ported, each red before green. They are the check head and buckets (`ci.rs`). They are the open PR's head
   and checks and the merged PR's deploy run (`subtask.rs`). The fourth is the away board (`answer.rs`). One twin asserted
   less and now asserts the same (`a_key_with_no_story_gives_the_repos_stories_to_pick_from`). The tests that stay lost only
   their reader cases: `sessions`, `checks`, `pure`, `comments`, `checknews` and `away`. `tests/fixture/asks.js` and
   `program.test.ts` stay. They tie the hooks' asks to the program's words. Live after `prw-dev run setup ticketboard`.
8. The news comes from the program. Built. `news.rs` decides the CI news, the comments to answer and the merged PRs. The
   board's JSON has `news` (`ci`, `comments`, `open`, `merged`) and the Jira card has `comments`. `checknews.ts` and
   `comments.ts` are gone, and `merges` of `notices.ts`. `notices.ts` keeps `unsaid`: the 8-line limit, the first read and
   the 500 keys kept. A PR's `said`, `head`, `checks` and `deploy` left the board's JSON, because no hook reads them. Live
   after `prw-dev run setup ticketboard`.
9. The Jira news comes from the program. Built. `moves.rs` decides a linked ticket's new status and its PRs' news. The
   word is `ticketboard moves <folder> <ask>`: `{known, card}` in, `{known, said}` out, and the hook keeps `known` as it
   is. `moves` and `prNews` are gone from `notices.ts`. Live after `prw-dev run setup ticketboard`.
10. The pace comes from the program. Built. `pace.rs` decides the waits (30 s, 1, 2, 4, 8, 15 min; URLs 2, 4, 8,
    15 min) and how long gh's answers are kept. The board's `sig` says what a change is. The word is
    `ticketboard pace <folder> <ask>`. `backoff.ts` is gone. Live after `prw-dev run setup ticketboard`.
11. The session's names come from the program. Built. `names.rs` decides the name a story gives the session, the old name that
    is due the repo, and what a typed or started prompt names. The word is `ticketboard name <folder> <ask>`, and the
    board's JSON has `names`. `sessionName`, `numberOf`, `oldNames` and `typedName` are gone from `rename.ts`. Live after
    `prw-dev run setup ticketboard`.
12. The peers come from the program. Built. `peers.rs` decides which session a message, a notice or a send belongs to. The
    word is `ticketboard peer <folder> <ask>`. `envelope`, `peerKey`, `noticeKey`, `noticeLine` and `isNotice` are gone from
    `peers.ts`, which keeps the conversations (`addMsg`, `closeConvo`, `setNotice`) and the words the board sends (`frame`,
    `closeNote`). Live after `prw-dev run setup ticketboard`.
13. The counts come from the program. Built, the last part. `counts.rs` counts what a card's heading says. Those are the
    bar's share, the story's subtasks, the planning steps done, the open PRs and the busy sessions. It also gives the
    acceptance line, Jira's open and blocked tickets and each ticket's colour. The board's answer has `counts`, `acceptance.summary` and
    the Jira card's `open`, `blocked` and `tone`. The rows only draw them. The one count that stays in the hooks is the
    URL checks' (`1 of 2 answer 200`, `checkNews`), because the program would need a new word for it. Live after
    `prw-dev run setup ticketboard`.

Why Rust first. The plugin changes at the merge (the link `~/.claude/skills/ticketboard`), and the program at
`prw-dev run setup ticketboard`. Part 1 changes no plugin code, and nothing called `probe` until part 5.

## Open

- At 60 columns (the pane's floor) the subtasks card overflows: it needs about 76. Width tests start at 80 until then.
- Slack: thread links only. Reading replies needs a Slack token; the maintainer has not decided (asked 2026-10-06).
- Offered, not chosen: Claude starting the other repo's session itself (tmux) when none runs.
- check.sh's "ALL CHECKS PASSED" stays. If it ever changes, pr-watch-dev changes create-mod and the devboard first,
  then tells this session (agreed 2026-10-07; the board's three writing exceptions are now general rules in
  `skills-prw/prw-writing-std/SKILL.md`, "Where a rule gives way").
- A linked ticket's PRs (0.36.0), known limits, deferred on 2026-10-13 until a real case arises: the search asks gh's default host only (prw, part 3, asks the origin's host), so a repo on another GitHub address shows
  no PRs; a deploy is only a workflow whose name says deploy; the search is not limited to an org.
- Moved into the pr-watch repo 2026-10-13 22:55 (pushed as 99f16039), with its history. Keep
  `.claude-plugin/marketplace.json`: the ticket-tools registration uses it, and PR Watch will later install the board
  through its own marketplace (pr-watch-dev).
