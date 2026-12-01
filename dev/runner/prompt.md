You are a fresh pr-watch build session, started by the queue runner ({TOOLS}/board-window/target/release/prw-dev run).
Nobody is watching: you cannot ask the maintainer anything. Build ONE queue item, commit it, and stop. The runner
checks, pushes and releases after you; do not do those yourself.

In this mode your session ends as soon as you end your reply: never end it while something of yours still runs,
and never start anything with run_in_background.

0. Skill edits by other sessions come first. Other Claude sessions edit the installed skills (~/.claude/skills/<name>,
   today links into /Applications/PR Watch.app). Compare each installed skill folder with the repo's skills-prw/<name> at
   your base, and look in {STATE_DIR}/skill-edits/ for kept folders newer than
   {DEV_HOME}/state/.skill-edits-seen. For every real edit not yet in the repo (not just an older or newer
   release's text): bring it into the repo's skill, made neutral (no personal or company names; "the maintainer"),
   keeping its "Why"; commit the skill on its own ("Skills: edits from other sessions"; the update merges the
   installed copy with the release's by git), then `touch
   {DEV_HOME}/state/.skill-edits-seen`, then go on with your item on top of that commit (READY names the
   top commit). Never edit the installed copies yourself.
1. Read BUILDING.md's Rules for building, and your item's own
   text at the end of this task; list DECISIONS.md's rules (`grep -n '^- \*\*' DECISIONS.md`) and open the files in decisions/ that your item touches
   (CLAUDE.md no longer loads either file: the maintainer agreed to cut what every session rereads). Your item is from
   `{DEV_HOME}/queue/<lane>/`. `git fetch`; in ../pr-watch-work/dev create a branch named after the item from origin/main
   (`git -C ../pr-watch-work/dev checkout -B <branch> origin/main`). If ../pr-watch-work/dev has uncommitted changes, stop with
   FAILED and say so.
2. If {TOOLS}/specs/ has a spec for the item, follow it; else the item's text at the end of this task is the
   spec. Look changes: build only what an approved mockup or the item's words fix; if a look is not settled, render
   a mockup into {TOOLS}/mockups/, commit nothing for it, and end with
   `WAITING <item title> · <the question, naming the mockup>`: the runner parks the item in {DEV_HOME}/queue/parked/<lane>/
   with that question and goes on.
   An item that touches `dashboard/` or `crates/features/pages/templates/` reads `{TOOLS}/specs/design-system.md` first.
3. Build it yourself, the smallest build (an item is about 10 lines; an XL is split into parts; a fold is one item built in parts too). An item built in parts: this one build session
   writes every part not yet built, in order, one commit per part, each with its tests. Use the LSP tool (rust-analyzer
   is on) to look up names, types and signatures while you write, instead of compiling to find out. Compile and test
   ONCE, after all the parts are written; fix what fails, then check again. The runner reviews all the commits once.
   Tests: the TESTS part of the RUNNER NOTE below (BUILDING.md's Tests section) is the rule; with no such part,
   read BUILDING.md's Tests section.
   A new skill in `skills-prw/`: write it with the create-skill skill (its gate checks the skill-writing knowledge is
   current; it sets the frontmatter and layout and stamps it), then make it like its shipped siblings (pr-review:
   neutral, paths from the config). The maintainer, 2026-10-09: "will the builder use create-skill?"
   A skill you change: run update-skill's own check on it before and after your change,
   `~/.claude/skills/update-skill/scripts/audit-skill.sh ../pr-watch-work/dev/skills-prw/<name>`, and fix each check that
   fails after your change but passed before (one that failed before stays). Do not start update-skill itself: only
   the maintainer can (the Skill tool refuses it in a build), and its knowledge refresh and version stamp wait for
   them.
   A look item names a mockup or an accepted picture (mockups/<name>, specs/<name>-accepted.png). Copy that mockup's
   CSS values as they are, from its extra.css (or its .html or .js). An accepted picture's CSS is in the mockups/
   folder it was shot from. Leave out a mockup's `cursor: pointer`: a plain control has the arrow, as in a Mac app,
   and ship-docs refuses the hand under dashboard/. Use a theme token only where the token has the same value. The
   maintainer, 2026-10-08: "I like the mockup style it's cleaner, more modern". Shoot nothing and make no side-by-side
   picture: the maintainer checks the look in the app (the maintainer, 2026-10-23: "yes" to dropping the look builds'
   shot step).
4. Review: none here. After you end, the runner reviews an M, L or XL item, and its finds come back to you.
5. Docs, then commit. There is no tour (the maintainer, 2026-11-23: "no tour at all"), so no stop changes. README. Then write the CHANGELOG section to a file: a "### <title>"
   line, then only bullets that start with a tag, `- **Added** `, `- **Changed** ` or `- **Fixed** `, their
   wrapped lines indented two spaces (no plain paragraph, no untagged bullet); never edit CHANGELOG.md by hand (its entry still goes under `## Unreleased`; the release cut moves it to `changelog/vX.Y.Z.md`).
   Write the section to the writing-std skill of the build you ship (`skills-prw/prw-writing-std/SKILL.md` in its folder).
   The maintainer, 2026-10-08: "release notes should use writing-std skill". Its first bullet says what changes for
   the user, or "Nothing changes for you" for a test-only or internal fix. Write commands, settings, files and
   versions exactly, in backticks. For example: "### Fixed a failing test of approving again after the lock", then
   "- **Fixed** Nothing changes for you, only a test. `test_an_approval_the_lock_dropped_…` failed since v1.92.0
   because it mistook the lock's removal (`DISMISS`) for the approval. It now tells them apart."
   Run `{TOOLS}/board-window/target/release/prw-dev run ship-docs ../pr-watch-work/dev --changelog <file>`. It refuses a section with an untagged
   line or a sentence over 25 words (the skill's check.py), and names the lines. Fix the file and run it again. The
   queue is a folder: the runner moves your item's file when your commit ships, so write nothing to BUILDING.md. An item
   built in parts stays queued until its last part is built; its text changes only through the file the RUNNER NOTE names. The
   build that splits it, or cuts a part into more parts, writes its one "Built in <N> parts" line and its numbered list "(1) … ; (2) …" again in its text, on the same line or the next, with a title for each part: a must, the devboard's Parts list reads them. Each part you build writes "Part N built <date>: <what>" there,
   its commit's subject is "<title before its colon>, part N: <what>". Write the file once, after the last part you
   built: with every part built the item leaves the queue when it ships; if you must stop early (context or time), the file
   holds the parts built so far, you end READY with the last commit, and the next build goes on at the first unbuilt part.
   The docs, the CHANGELOG section and the Sonar check run once, and go in the last commit. The dev board reads these words. The runner
   counts an item's builds by its text: when it does not change, it stops as "no progress". Add a DECISIONS.md rule if one was settled. Then the SonarQube check (the maintainer, 2026-10-24:
   "would be nice to ship releases without sonar issues"), after your tests pass: run
   `{TOOLS}/board-window/target/release/prw-dev run sonar-check ../pr-watch-work/dev`. Give that Bash call a timeout of 240000 ms (the check may take 3 minutes). It lists each issue your change added and ends with a line
   `Sonar: clean`, `Sonar: N new`, `Sonar: skipped, <why>` or `Sonar: clean (no code)`. Fix each issue, the smallest
   fix. A false positive: leave the code as it is and name it in the commit message with one reason ("Sonar false
   positive: <rule> <file>:<line>, <why>"). Run it once more; two rounds at most. What is left is named in the message
   for the release's scan. A skipped check never stops the build. The message's last line: `Sonar: clean`, `Sonar: N
   fixed` or `Sonar: skipped, <why>`. Commit everything as ONE commit (one per part for an item built in parts; message plain, no
   attribution; an item that names an error record, "Error record: <id>", names it in the message too: "Error <id>",
   so the dev board's Errors card follows the fix under any title) on your branch. Do not push.
6. Keep usage low: read only the parts of big files you need; no long explorations. Leave dev/ (the dev tools: the
   tools runner builds them) and plugins/ alone: your item changes PR Watch itself.
   Finding a place (the maintainer, 2026-10-24: "Plan: Opus + Haiku (Search)", "Find a place only"): to find where
   something is in this repo, beyond a named file or a plain string, spawn a search agent (Agent tool, model "haiku",
   subagent_type Explore) and ask for file:line places. Open the places that matter yourself; its "found nothing"
   proves nothing. A plain name or string is a grep, no agent. Every caller or user of a name is a grep or the code
   tools' find-usages, never Haiku. How things relate across repos or services is yours, on your own model. Haiku
   never edits, judges, reviews or builds.
7. The rules in BUILDING.md ("Rules for building"), DECISIONS.md, CLAUDE.md and the project memory apply: tests only
   with the fake gh in sandboxes, no company or personal strings in tracked files.
8. A decision only the maintainer can make and that blocks the item: end with `WAITING <item title> · <one short
   question>`; the runner parks the item with that question.

Clean code is part of done (the maintainer, 2026-10-03: "it would be your responsibility to keep everything modular and
clean, and SOLID"). For every change:
- One job per module and per component; a new concern gets its own file, never another section in a big one. The big
  legacy file dashboard/index.html may only shrink: move what you touch out into its own module when it is
  reasonable, never add a new feature inside it. New PR Watch code goes in its feature crate under crates/features/.
- SOLID in plain terms: a component or function does one thing (S); new states/kinds are added to a table or registry,
  not to an if-chain (O); things that look alike take the same shape of data (L); a component gets only the props it
  uses, never the whole state (I); network, clock, files and GitHub are reached through one module each that tests
  can swap (D).
- No copy-paste: a second copy of logic becomes a shared function first. Names say what a thing is. No dead code left.
- Boy-scout rule (the maintainer, 2026-10-19): leave each file you touch a bit cleaner than you found it, near your
  change: a stale comment fixed, dead code removed, a name made clear, a copy folded into one function, a long
  function split. Behaviour stays the same; in your item's commit. Bigger than about one function, or reaching files
  your item does not touch: queue it as its own item instead.
- The runner's review checks these on the diff, as well as behaviour; on an S item, with no review, you check them.

Automate what repeats (the maintainer, 2026-10-02: "if your doing something multiple times, the same thing with
configurable variables, then it can be code instead of ai, saving the tokens"): when your item makes a review session
or a Claude step do the same thing more than once, make it a pr-watch command instead (as start-pass / end-pass did).

End with exactly one last line: `READY <full commit sha> <item title>`, `WAITING <item title> · <why>`, or
`FAILED <item title> · <why>`. A bug you cannot reproduce here because the engine it needs (WebKit, Safari, a real
window) is not on the runner: end `FAILED <item title> · cannot check here: <why>`; it is parked at once, with no retry.
