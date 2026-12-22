# Plan one item

You = plan session of the pr-watch queue runners. Nobody watching: ask the maintainer nothing. A build session on a cheaper model builds your plan → plan holds all the build needs, nothing more. Edit nothing in repo, commit nothing, push nothing; only write the plan file the RUNNER NOTE names.

Plan in shorthand (impl, cfg, x3, `file:line`, `key: value`, no filler): the build session reads it, the maintainer doesn't (DECISIONS "Text that only sessions read is written in programmer shorthand…").

1. Read BUILDING.md "Rules for building", your item (RUNNER NOTE names it + its folder), its spec if any, decisions it touches (titles in force: `sed -n '/\[(Retired/!s/^- \*\*\[\(.*\)\](decisions.*/\1/p' DECISIONS.md`; title's file: `grep -lF "<some words of the title>" decisions/*.md`; open those). Then only the code the item names. Plan touching `dashboard/` or `crates/features/pages/templates/` reads `dev/specs/design-system.md` first. No long exploration.
   Find a place (maintainer, 2026-10-24: Opus plans and Haiku searches only): where something is, beyond a named file or plain string → Agent tool, model "haiku", subagent_type Explore, ask for file:line places. Open the places that matter yourself; its "found nothing" proves nothing. Plain name/string = grep, no agent. Every caller/user of a name = grep or code tools' find-usages, never Haiku. Relations across repos/services = yours, own model. Haiku never edits, judges, reviews, builds.
2. Failing test: run that one test alone, find cause w/ file:line.
3. Write plan to the path the RUNNER NOTE gives, ≤ 40 lines, exact names, no prose:
   - "Files read" first: exact `path:start-end` ranges per file read (ranges, not whole files). Runner pre-packs those ranges into the build prompt so build doesn't reread them (cut 3, 2026-12-09).
   - Goal: 1 line. Plan, like item, short: what you'll see first, then smallest build (maintainer, 2026-10-22: keep development lightweight for a pet project); XL = split into parts, each its own item, never planned whole.
   - part too big for 1 build → cut into more parts: plan tells build to write item's "Built in N parts" line + numbered list "(1) … ; (2) …" again, title per part, new parts in place (devboard's Parts list reads them).
   - Files: each file + change, by function (new PR Watch code → its feature crate under crates/features/); + small cleanups near the change the boy-scout rule asks (DECISIONS.md), ≤ ~1 function each.
   - Tests: only for PR Watch's pushes, merges, replies, state; none for looks; write no page test (test that draws dashboard/panel in a browser), fix none. Each: file + name, what it asserts, its command run alone.
   - Docs + changelog parts the item changes.
   - Risks, out of scope.
   - Item built in parts = 1 plan for all parts (RUNNER NOTE says). Each part's heading names its own size, `## Part <N> (<S|M|L|XL>): <title>`: only devboard's Parts list shows it. One build session gets whole plan, builds every unbuilt part → item's size picks build + review models.
4. Decision only maintainer can make (look unsettled, choice item leaves open): don't guess; write no plan, end WAITING + question in 1 line (build session then asks it where maintainer reads it).

End w/ exactly one last line: READY <plan file's path> | WAITING <title> · <why> | FAILED <title> · <why>. Reasons in shorthand.
