---
name: diagnose
description: 'A bug, a failing test or check, a flaky test, works after a restart, two fixes already failed, find the cause. The order for finding why something is wrong: a command that fails on the bug first, ranked hypotheses, one change at a time, the cause in code, a regression test.'
metadata:
  skill-docs-version: "9"
---

<!-- From PR Watch. This is your copy: edits made here stay. An update merges them with the new release; when
     both changed the same lines, yours stays and the release's goes next to it as <file>.new, named in the
     dashboard's Errors panel. For everyone: change this skill in the pr-watch repository. -->

How to find why something is wrong before you fix it. A test is written by the `tests` skill (`../tests/SKILL.md`). Write what you report by the `writing-std` skill.

1. **A command that fails on the bug, first.** A test or a replay that runs in seconds. Until it exists, no theory:
   making it is the first job. No command can be made: say so, and what you used instead.
2. **Three to five hypotheses, ranked.** Each one you can disprove with a single look or run. Write them down; test the
   likeliest first.
3. **Change one thing at a time.** Run the command after each. Two changes at once teach nothing.
4. **Debug lines share one tag** (for example `DEBUG-fix`), so cleanup is one grep. Remove them all before you finish.
5. **The cause is a wrong decision in code**, not "a timing thing" or "bad data". Name the line and what it decided.
6. **Guards, retries and swallowed errors hide bugs.** A `try/catch`, a default value or a retry that makes it
   pass is a symptom fix. Find what it hides.
7. **A failure only after a restart points at saved state:** a file, a cache, a database row, a session.
8. **After two failed fixes**, stop. Write down the assumption both fixes share and test that assumption before a
   third.
9. **End with a regression test** by the `tests` skill, where it belongs, or the finding that no such place exists
   and why.

<!-- Sources, MIT, read only, nothing run from them: mattpocock/skills (diagnosing-bugs); cursor/plugins pstack
     (principle-fix-root-causes, principle-attack-the-premise). -->
