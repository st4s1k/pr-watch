# Copy as prompt states the findings; it tells no one what to do

The maintainer (2026-10-02): "copy as prompt shouldn't instruct to do anything dangerous, it's up to the individual
user's session: Change only what this needs, add or fix the test, run the tests, then commit and push. I don't like
this message and instruction", and on "Fix this review finding:": "should be neutral not commanding". This replaces
the decision part "Its prompts end with commit and push: a fix only on the Mac is one the next review cannot see" in
"Your own PRs get a private review on My PRs".

Build (dashboard/index.html promptOf(), rebasePrompt(), and any other text the app copies as a prompt):
- One finding:
  ```
  Review finding

  <file>:<line>
  <problem>

  Suggested fix:
  <fix>
  ```
  Several: "Review findings (N)", then "1. <file>:<line>", the problem, "Suggested fix:" indented, one blank line between.
  A finding about the PR description (item "My PRs: a changed description counts as new"): "The PR description" in
  place of file:line. No line before or after the findings: no "Fix", no "Change only…", no tests, commit or push.
  Still no repo, PR or branch line (decision: the prompt goes to a session already open in that repo).
- The behind-main prompt states the fact only: "Branch behind <main>: <main> is at <sha>; the branch's base is <sha>."
  (and "Conflicts with <main> in: <files>" when GitHub says so). No fetch, rebase, force-push or test steps.
- The buttons' hovers say what is copied, not what will happen: "The finding as text, to paste into a session open in
  this repo" / "The branch's state as text…". The card's own line "Fixed them? Commit and push: the next review starts
  by itself" becomes information: "The next private review starts after a push."
- DECISIONS.md: that decision changed, with the maintainer's words; the tour's and docs' words for Copy as prompt.
- Tests: the copied text for one, several, a description finding and behind main has none of: "Fix", "Change only",
  "run the tests", "commit", "push", "rebase", "--force"; it has the problem, the place and the suggested fix.
