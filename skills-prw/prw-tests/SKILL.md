---
name: prw-tests
description: 'The rules for a test that proves something: red first for the right reason, the smallest change, the two-edit test, expected values from the requirement, each type tested alone with its parts mocked. Loaded by your own tests, or by PR Watch''s sessions directly.'
metadata:
  skill-docs-version: "9"
---

<!-- From PR Watch. This is your copy: edits made here stay. An update merges them with the new release; when
     both changed the same lines, yours stays and the release's goes next to it as <file>.new, named in the
     dashboard's Errors panel. For everyone: change this skill in the pr-watch repository. -->

The general rules for a test. The project's own rules (its commands, its folders) stay in its own docs and win.

- **Red first.** Write the test, run it alone on the code as it is, and see it fail before you change anything.
  Passes before the change, and it proves nothing.
- **Red for the intended reason.** The behaviour is missing. A typo, a missing import or a setup error is not red:
  fix the test until it fails for the requirement.
- **The smallest change.** Then write the least code that turns it green. Nothing the test does not ask for.
- **One test, then one change.** Not all the tests first, then all the code. Each pair is a small step.
- **The two-edit test.** Break the behaviour on purpose: the test must fail. Change only the internals (rename,
  split, reorder): it must still pass. A test that fails the second way tests the code's shape, not its behaviour.
- **A test fails only when the behaviour it names breaks**, never on an unrelated row, count or value. A new row,
  field or rule beside it must not turn it red.
- **Assert what the test is about, and nothing else.** A count, a whole line or a whole struct the requirement does
  not name is incidental. Check the part it names. Find an element by its row or its name, never by a count over the
  whole screen or by its place.
- **A break on a change the test is not about is a finding about the test.** Remove or narrow the value it does not
  own. Never just move the number.
- **Build test values the way the code does.** A name, an id or a count comes from the code's own function or list,
  or from one test helper. Never type it out in many tests.
- **Abstract only repeated setup.** The check stays in the test, in plain sight.
- **A test whose behaviour another test owns is deleted, not fixed.**
- **The expected value comes from the requirement**, the ticket, the contract or a worked example. Never copy it from a
  run of the code: that proves the code equals itself.
- **Test each type alone.** A type does one job and gets the parts it is composed of through its constructor, as
  traits. Mock those parts through their traits, so the test covers only that type's own job. Plain data and pure
  functions are not parts, so use them real. A store or file type's own test uses the real thing (an in-memory
  database, a folder in your session's scratchpad), because that is its job.
- **Assert what leaves the type, not its helpers.** That is a call to a part (a command sent, a payload posted, a
  file written, with its words) or a value it returns. Prefer the resulting state when you can read it. A reply the
  type asks a part for is a stub, so do not count or order those reads. A call to a private helper is not behaviour,
  so do not mock or count it.
- **A type that opens its own parts inside a method cannot be tested alone.** Give it its parts, then test it.
- **No new test beats a bad test.** If you cannot say what behaviour a test pins, or it cannot fail, write none and
  say why.
- **Never edit a test to match wrong code.** A red test is a finding. Change a test only when the requirement changed.
- **A test that cannot fail first** (a config change, a race that does not show on demand) says why, in the place the
  project keeps such notes (the PR's description, the commit).

<!-- Sources, MIT, read only, nothing run from them: mattpocock/skills (tdd); cursor/plugins pstack (tdd,
     principle-test-behavior-not-implementation). -->
