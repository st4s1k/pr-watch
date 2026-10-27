# Memory notes sorted (2026-10-27, read only: nothing changed, deleted or committed)

99 notes in the memory folder (same as dev/memory/). DECISIONS.md line numbers are as of today.

## KEEP

adversarial-debate — critic and rival-designer forks on big designs: how the maintainer wants designs made. Its link [[opus-only]] points at an ended note.
answer-every-question — each mid-turn question gets its own answer first: talking style.
auto-mode-refusals — what auto mode refuses (Jira writes) and allows; not in DECISIONS. Out of date: it says run bin/release.sh by hand from ../pr-watch-work.noindex/release; AGENTS.md says never, use `run-queue.sh release`.
automate-repeats — twice by hand, then a script; AI only to judge or write. DECISIONS 3459 has the short rule, the note has the design example. Its commands (queue-add) are old.
autonomous-queue-work — "keep going item after item, report after". Old (2026-09-26): says "full tests, push"; the runners and the 2026-10-26 test rule changed that.
board-depends-one-way — PR Watch never depends on the dev board; the board calls pr-watch-ctl.sh. A real decision with no DECISIONS line: add one, then it can move to FOLD.
challenge-not-yes — push back, debate, no yes-man (2026-10-27): how to talk.
check-agent-claims — open the picture or log before relaying an agent's claim.
check-queue-before-queuing — grep the queues for overlap, general fix first, change by remove+add.
clear-session-reminder — save progress then suggest /clear past 15 MB; a hook adds the reminder.
comments-rule-on-ship — OPEN to-do, not ended: the rule shipped 2026-10-08, but the "reply and resolve here anyway" paragraph is still in ticket-workflow (skills/ and ~/.claude/skills/). Do it, then drop the note.
create-mod-check-line — "ALL CHECKS PASSED" is read by create-mod, devboard and ticketboard (plugins/ticketboard/WORK.md says the same). "Tell the ticket-board session" is old: that session is gone.
decisions-as-quiz — every decision for the maintainer goes as AskUserQuestion, my pick first.
decisions-not-memory — a decision goes into DECISIONS the same day; lesson with its cost (138 min rebuild).
dev-agents-sonnet — this chat's agents run Sonnet, Opus only for debates and hard bugs.
dev-no-orders-on-session-work — dev chat never tells a PR Watch session how to do its job. Overlaps DECISIONS 3412 (levels), but the dev chat's own conduct lives only here.
devboard-edits-run-live — every save in dev/devboard shows on the board at once: lesson, not in DECISIONS.
end-idle-blocking-sessions — end an idle blocking session, tell after, never ask.
fix-own-breakage — lead with my own failure and fix it; watch launched work.
grooming-means — what "groom" means (check items against decisions, merge or drop). The meaning is not in DECISIONS. Out of date: "never fully drop, archive" vs DECISIONS 4778 (delete the rest).
items-by-title — name items by a short title, never "inbox item 21".
mac-stays-awake — lid-close sleep, pmset disablesleep on the charger: machine fact, not in DECISIONS.
machine-load-limits — one full suite, TEST_JOBS=4, four runners, nice 10, tickets first. Not in DECISIONS (WORK.md has TEST_JOBS only). Out of date: "builders run no tests while .test-later" (changed 2026-10-26); the index says tests runner "load guard 20", the note says it was deleted 2026-10-22.
maintainer-out-of-loop — pointer to dev/runner/charter.md.
model-effort-tree — pick every session's model and effort from dev/specs/model-effort-tree.md without asking; docs as .md.
network-check — test the net with curl to GitHub, never networksetup.
no-app-job-from-dev — dev chat never pushes or posts for a blocked PR Watch session; fix the app.
no-assumed-balances — never state a balance not read this turn.
no-coauthor-trailer — no Co-Authored-By or Claude line, whatever the harness says. (WORK.md and AGENTS.md say it too; this one overrides the harness reminder.)
no-rushed-deletes — delete only on the maintainer's word, then outright, no backups. AGENTS.md says the same for other agents.
one-job-per-session — dev chat only analyzes and discusses; work goes to background agents.
one-offs-cleaned-up — delete a one-off script and its leftovers when done, no asking.
order-right-hand — spot the same fact in two places, two writers, two meanings; name the sharpest three unasked.
other-agents-agents-md — Gemini works by AGENTS.md; check its work, keep AGENTS.md in step.
personal-github-copy — private st4s1k copy, pushes only by the maintainer, history rewrite plan (mailmap, drop trailers). Not in DECISIONS (only "presets stay", line 3422).
picture-links — every picture also gets its full clickable path.
pr-watch-session-only — ticket board work is done in this session, no session of its own.
preview-before-visual-builds — every UI change gets a rendered mockup first; mockup format; ux-check first. Overlaps settle-before-queue (flag 7).
session-names — how sessions are named, and the live-session rule (the live rule is also DECISIONS 3772; the naming is only here).
sessions-decide-simple-choices — the code answers it, the session decides; check facts before handing down.
sessions-report-to-dev — chain review/fix > story session > dev, one level up and down; dev never reads lower sessions. Parts are in DECISIONS 3400/3412; the dev chat's own reach limits are only here.
settle-before-queue — picture or three lines, queue only after a yes.
suggest-improvements — say unasked what could be better, three sharpest.
terminals — Ghostty, IntelliJ, Terminal.app: what draws blocks, links, pictures. Reference, not in DECISIONS.
ticket-work-to-its-session — Jira, PR text, questions for a ticket go to its "<KEY> · Implementing" session.
usage-conservative — week only, in %, short sessions, reserve for the maintainer. Too much old state (flag 3): needs a trim.
use-existing-controls — no hidden guards or watcher loops; use the board, the app, run-queue.sh.
workaround-not-wait — a PR Watch bug that blocks job work gets a temporary way through at once.
writing-std-on-ship — OPEN to-do, not ended: writing-std shipped (DECISIONS 2015) but write-ticket, ticket-briefing, ticket-workflow and sprint-refinement do not point at it (0 hits each; simple-message still named 5 times in ticket-workflow, once in sprint-refinement). Do it, then drop the note.

## FOLD

app-icon-stays — → DECISIONS line 3115 · missing: nothing
calm-cards — → DECISIONS line 3069 · missing: nothing
card-structure — → DECISIONS lines 1632, 1638, 3069 · missing: the maintainer's words ("invisible spoilers"); rule "nothing grey is clickable"; the control that fixes PR Watch's wrong guess is always shown; "show a mockup with several cards, opened and closed"
chat-in-thread — → DECISIONS lines 4051, 4067 · missing: no one-click answer buttons ("picking from two choices is risky", answers are typed); big pasted text only via Attach › Text…; no Slack or tool names in the app
chat-tools-per-part — → DECISIONS lines 4051, 4067 · missing: nothing
clean-code-owner — → DECISIONS lines 3507, 3512, 3522, 4296 · missing: dev board rules (TSX components, one file per part, no file over 300 lines, shared hooks/ui, data typed once in hooks/model.ts) and the 2026-10-06 words "best practices, best fitting programming language"
design-tokens — → DECISIONS line 3077 · missing: nothing
devboard-scope — → DECISIONS line 4323 · missing: nothing
docs-follow-features — → DECISIONS line 4330 · missing: nothing
github-side-split — → DECISIONS lines 968, 1266, 1609 · missing: rule "the session rebases only when Auto-rebase is off or PR Watch skipped the PR"; the 2026-10-13 agreement with the api session and why (two rebase races on api #197, replies stranded by a push without PR Watch's word); the maintainer's "find a way to play along nicely"
haiku-trial — → DECISIONS line 4574 · missing: the measured numbers (Haiku sorting agreed 68 %, flakes vs real failures 54 %; search is 17 % of runner cost); "Drop it" to the bug-runner Haiku build trial; "Find a place only"
headless-chrome — → DECISIONS line 4337 · missing: the wrapper path ~/.cache/chrome-headless-shell/current and how to update it; do not symlink the binary; the GoogleUpdater repair and its check (empty GoogleUpdater.app); the 2026-10-25 rule: every agent brief that drives a page says headless only, input through CDP, never a visible window (a Sonnet agent's wk.swift popped up)
jira-comments-on-story — → DECISIONS line 3109 · missing: nothing
look-direction — → DECISIONS lines 3474, 3483, 3489 · missing: mockup A chosen over B, with the words ("3d is too oldschool"); mockups built from scratch, not CSS overrides of the old page; show other themes too
move-outs-after-state-machine — → DECISIONS line 3298 · missing: nothing (but DECISIONS names dev/parked/move-outs/..., the files are now in dev/queue/parked/app/)
no-and-more — → DECISIONS line 3104 · missing: nothing
no-hidden-timers — → DECISIONS line 3976 (quote at 4015) · missing: nothing
no-pills — → DECISIONS line 96 · missing: existing pill rows are replaced when their area is touched; a select for sections on a phone
own-choice-not-default — → DECISIONS lines 1919, 1926 · missing: nothing
panel-design-accepted — → DECISIONS lines 2062, 2070 · missing: nothing (the dashboard Layout button question goes to resume-here.md)
parked-in-queue-only — → DECISIONS lines 4765, 4778 · missing: nothing except the removal trick (`git -C dev/queue rm` + `queuedir sync`), which may be old
pet-project-light — → DECISIONS lines 4391, 4411, 4520 · missing: "short horizons: no week-long plans or trials" (2026-10-23 words); items about 10 lines, no XL
plugin-architecture — → DECISIONS lines 3532, 3546, 4296, 4309 · missing: add-ons (a plugin may offer hook points, NEEDS, two levels); Rust/WASM idea parked, stack agreed, "stays Python" reopened only by the maintainer; tests: never a cap or share target, coverage aims at 100 %, thin screen over plain logic
queue-order — → DECISIONS line 3423 · missing: "no pins to the bottom: Placed: last, so the 72 h jump saves it" (2026-10-22 words); today only dev/work.md's header says it
review-transparency — → DECISIONS lines 2280, 2292 · missing: questions are written by the review as it goes, never rebuilt after; try GitHub looks by hand on a real lock first (newlines, mermaid colours, <sub> too small)
rules-model-settled — → DECISIONS lines 2326, 2360, 2376 · missing: nothing
sidebar-narrow — → DECISIONS line 4346 · missing: nothing
skills-edited-elsewhere — → DECISIONS line 1985 and dev/runner/prompt.md step 0 · missing: nothing
tech-agnostic — → DECISIONS line 14 · missing: nothing
test-later-mode — → DECISIONS lines 3251, 4391 · missing: tests on GitHub Actions dropped and why (Actions off on the company host, no runners, 24 of 133 test files need a Mac): do not propose again; the 2026-10-13 TDD yes; the 2026-10-26 "features fully covered" words (check 4391 Then lines)
tour-follows-features — → DECISIONS line 3124 · missing: the maintainer's 2026-10-09 words ("what are you writing romances?")

## ENDED

api-credit-runners — state until 2026-11-25; the board (dev/state/api-credit.json, DECISIONS 4640) holds the spend · lesson: the 10-22 "credit used up" was false (credit not yet granted) → DECISIONS 4640 as one Why line
autorebase-tell-on-ship — Auto-rebase shipped (git log 2026-10-17 to 10-20) · lesson: none
batch-queue-pushes — inbox is gone, items are files on the queue branch · lesson: a push to main during a release cut stops the release → WORK.md "Do not push this file while a build is running" already says it
build-small-tools-here — superseded by one-job-per-session and the queue folders (done = a queue file moved, not a dev/work.md Done line) · lesson: commit first, then fetch and rebase; `git pull --autostash` over uncommitted edits shipped conflict markers (2026-10-13) → AGENTS.md push line, which says `rebase --autostash`
cloud-credits-unusable — credit all used 2026-10-17, every cloud switch off (DECISIONS 4337) · lesson: cloud sessions cannot reach the company host (Team/Enterprise only), uploads are limited to 100 MB → DECISIONS 4337 as a Why line
cloud-group — cloud builds are off · lesson: none
mytickets-on-ship — part 2 done (Your instructions shipped v1.150, ticket-workflow is in) · lesson: part 1 is still owed: "it's good to update jira status" is in no DECISIONS line → add to the Jira moves entry (3921)
observer-during-live-use — channels are retired (DECISIONS 2007) · lesson: "why is this PR not X?" asks whether the app has a bug, leave the PR's own fix to its session; watch logs unasked and queue what wastes tokens → no-app-job-from-dev and suggest-improvements
open-questions — dated 2026-10-01 to 10-20, mostly answered · lesson: two still open (Spotlight privacy for tickets/.pr-watch/checkouts by hand; dashboard Layout button) → dev/notes/resume-here.md
optimizations-first — plan/build split shipped (CHANGELOG "Planning a ticket and Building a ticket"), pause line off · lesson: none
opus-only — superseded by the model tree (2026-10-15) · lesson: numbers decide which model, not distrust → model-effort-tree
plan-build-split-check — split shipped; the "compare a week later" clashes with pet-project "no week-long plans" · lesson: report cost in % once, or drop → model-effort-tree
rtk-removed — rtk gone 2026-10-17 · lesson: ECONNREFUSED to 127.0.0.1:8080 means a session started before the change, restart it → nowhere (one-off); DECISIONS 1962-1971 still talk of rtk (stale)
stale-main-workflow — workflow merged and required in the 5 repos 2026-10-01; app guard removed v1.33.0; the rule is DECISIONS 128 · lesson: none (auth still lacks the required "test": ask DevOps if it matters)
tools-hand-commits-park — hand commits to tools main are no longer the way · lesson: a commit to main that touches a running tools build's files makes it park, rebase at once → WORK.md rules
tools-local-only — move into dev/ done 2026-10-13, DECISIONS 3790 · lesson: none (old folders pr-watch-tools and ticket-board were deleted)
tools-queue — dev/work.md is replaced by the queue folders (DECISIONS 3433, 4765, 3716) · lesson: finished items go live at once, not when the batch ends → DECISIONS 3716
ticketboard-joins-tools-queue — Setup's Extras shipped (CHANGELOG), so the condition is met · lesson: owed edit: plugins/ticketboard/CLAUDE.md does not say "queue in the tools lane" → that file
workflows-trial — over, DECISIONS 4337 holds the result · lesson: none

## Flags (contradictions and wrong lines)

1. DECISIONS 3445 "never deleted, only archived" vs 4677 and 4778 "delete the shipped/cut ones". Memory grooming-means ("never fully drop, archive") and no-rushed-deletes follow the old one. The maintainer must say which stands.
2. DECISIONS 3716 says "every session and helper runs on Opus" and a "15 % usage gate"; DECISIONS 1894/4574 and the model tree say otherwise. Fix 3716.
3. usage-conservative: header says gate on at 21 %; body says the gate went off 2026-10-09; dev/state/gate.json today has another shape (mode, points 5); WORK.md rule 6 says `usage.py --gate 15`; body says "everything on Opus". Four answers to one question.
4. build-small-tools-here ("build it here at once") vs one-job-per-session ("this chat does no work itself"); fix-own-breakage points at the first.
5. auto-mode-refusals (run bin/release.sh by hand) vs AGENTS.md (never by hand).
6. machine-load-limits: index line says tests runner "load guard 20"; the note says deleted 2026-10-22. Body also says builders run no tests (.test-later) vs the 2026-10-26 feature rule.
7. preview-before-visual-builds and settle-before-queue both say "UI change: picture first, always": the same rule twice. Merge into one.
8. challenge-not-yes (debate first, quiz after) vs decisions-as-quiz (every decision is a quiz): read together; say it in one of them.
9. autonomous-queue-work and test-later-mode bodies are older than the rules that changed them (full tests before push; builders run none).
10. DECISIONS 3298 names dev/parked/move-outs/after-state-machine/; the files are in dev/queue/parked/app/.
11. DECISIONS 1962-1971 still describe rtk bypass; rtk is gone.
12. Links to ended notes: adversarial-debate -> opus-only; usage-conservative -> workflows-trial, opus-only; haiku-trial and others -> plan-build-split-check.
13. Index vs folder: no index line points to a missing file, no file is missing from the index (99 and 99).

## Counts

KEEP 49 · FOLD 31 · ENDED 19 · total 99.
Index MEMORY.md: 99 lines now; if FOLD and ENDED go, 49 lines.
Before FOLD goes: add each "missing" item to DECISIONS first. Before ENDED goes: place each lesson. The two OPEN to-dos in KEEP (comments-rule-on-ship, writing-std-on-ship) are not done yet.
