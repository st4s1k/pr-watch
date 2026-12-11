# Private mode

Read before a review of your own PR (SKILL.md, "Private mode").

## Private mode: a review of your own PR, nothing on GitHub

My PRs in the PR Watch window starts it ("Review your own PR ... in private mode"). The PR is the reviewer's own:
the findings are for them alone, so nothing goes to GitHub. Why: the maintainer, "otherwise it would look like the
user is leaving themselves comments".

- **Nothing on GitHub:** no claim, no lock, no comment, no review, no approval, no status there, no triage note. The
  session may run only `pr-watch read pr`, `pr-watch read prs`, `pr-watch read checks`, `pr-watch read runs`, `pr-watch read run-log`, `pr-watch read comments`, git's reading commands in
  its folder (no `-C`; `git fetch` plain; no `git grep`, its `-O` runs a command: `grep` or `rg`, or `git show
  <commit>:<path>`), `pr-watch read refs`, `pr-watch libfile` and `pr-watch config`, `grep`, `rg` and `find`, and the Read, Grep and Glob
  tools where there are some; it writes only its findings file (below); anything else is refused.
- **Reading the PR where git does not work:** `pr-watch read pr <repo> <pr> file <path>` reads a file at the PR's head
  (`pr-watch read code <repo> show <path>` reads main only, so a file the PR adds is not there); a search at the PR's head is
  `pr-watch read pr <repo> <pr> grep <pattern>`. `pr-watch read pr <repo> <pr>`
  shows the diff 400 lines at a time; when it says "cut at N of M lines", run the word it names,
  `pr-watch read pr <repo> <pr> diff <line>`, until it says "end of the diff". Never review on the first page alone.
- **Start:** `pr-watch review self-start <repo> <pr>` (instead of `start-pass`). It prints the head, the base, the
  ticket (`none`: the PR names no ticket), the findings file to write, who you answer to, the earlier findings (id,
  file:line, mark, problem) and the staged work to read: the fixes PR Watch holds for the PR, as their diff. Read the
  staged work with the earlier findings: a finding the staged work already fixes is not raised again. With them
  come two blocks when they apply, both read before any finding: `ticket's rules:` (your user's instructions for the
  ticket, as PR Watch's session on it had them: a finding never asks for what they rule out, such as a title, a PR
  state or a layout they set) and `the story's decisions:` (below).
- **Later reviews:** after the first private review, self-start lists the earlier findings. Read what changed since
  (`pr-watch read pr <repo> <n> range <old> <new>` for the head you reviewed, or `git range-diff --creation-factor=100 origin/<base>
  <old> <new>` after a rebase or a rewrite: each commit paired with its old self, however much its patch changed) and
  the code those lines call and that calls them (a fix that breaks its neighbour is found); check each earlier
  finding: fixed, still there, or no longer true; one marked done or not relevant is settled, never raised again. A new
  finding outside the changed lines only for a real defect (wrong behaviour, data loss, a race, security), wherever it
  is; anything minor only in the changed lines. When the PR changed a lot since its last full review (40 % of its
  lines or more) or a merge commit came since, review it all as a first review. Review now on the card always starts
  a full review, also at a head reviewed before: findings marked done or not relevant stay settled. Why: the
  maintainer, "how come in github it is easy to reach the nothing outstanding stage from the pr watch, but for my prs
  after I fix something it always finds something else to fix": each push got a fresh full review that found what
  the last one did not look at.
- **Method:** §3 and §4 as in a normal pass, critical first. The ticket: self-start's `ticket:` line names it. Read it
  with the jira-ticket skill (`pr-watch jira fetch <KEY>` prints the XML; nothing is written to `tickets_dir` or anywhere
  else), then the same for its parent; a fetch that fails: say so in the summary and review against the
  description. Go through its criteria one by one, before any detail. The criteria are only what the ticket (or, with
  none, its parent) lists as such, under any heading (Acceptance criteria, Definition of done, Requirements,
  Given/When/Then), never made up from the description. A criterion partly met or missed is a finding that names it as
  `ac`. Self-start's `ticket: none` line, or a key Jira does not know: search first, as `references/read.md` says under
  step 3. Only when no search finds one ticket, review it against its description. Then the whole files; find,
  disprove, check it is not a decision already taken. Skip §1 (the gates are
  for others' PRs), §2, §5 to §8: no posting, no verdict, no record in `tickets_dir`.
  Why: the maintainer, 2026-10-10, on criteria a review had numbered or made up itself: "then maybe those aren't
  ACs, to not confuse them with ACs from actual ticket".
- **Severity:** each finding is `critical` or `minor`. Critical: a criterion partly met or missed (the finding names
  it as `ac`, a finding about the code), wrong logic or flow, data loss, races, security, and a log line's format or
  a metric's name, type and labels that differ from what the ticket asks for (they must match character for
  character). Minor: a description that misstates the code, the tests or the merge risk. Style, formatting, naming and
  wording are not findings at all ("What to raise", §4).
  Why: the maintainer, "I would hope all the critical issues related to the ticket would be caught in the first
  review run": a criterion's gap on a PR of theirs came on the 4th pass.
- **Another service is a heads-up, never "Do not merge".** When the PR works only once another service ships its
  part (it sends a field, it reads the message), say it once as a heads-up in the summary: which service must ship
  what. Never as a finding (an open finding holds Merge), never as "Do not merge" or "merge after": the merge breaks
  nothing here, and where a merge to main deploys by itself, holding it holds the deploy for nothing. "Do not
  merge" stays for what the merge itself breaks: the build, data, a contract.
  Why: the maintainer, 2026-10-03, after a private review turned "deploy after the other service sends `result`"
  into "Do not merge before": "not a hard blocker, just an inter service communication hiccup".
- **Decisions:** self-start lists the story's decisions, each with its date, its link and its whole text. Read each as
  you read the ticket, and give each a verdict in the findings file's `decisions`. The ticket, Jira, the architecture
  and the decisions each have a date; when they disagree, the newest wins. `agree`: nothing to do. `doc lag`: the
  decision is newer than the architecture; the PR follows it and stays ready, and `says` names what the architecture
  has yet to say. `against`: the architecture changed after the decision and says otherwise; `says` is what it says
  now, `link` its permalink. PR Watch then asks the architect which holds, and the PR waits for the answer. A
  decision is never a finding.
  Why: the maintainer, 2026-10-19, settling that the newest of them wins and that the review reads every decision.
- **Write one file, the findings file self-start named** (the Write tool), and nothing else anywhere:

```json
{"head": "<the head self-start printed>", "summary": "<one line>",
 "findings": [{"file": "src/app.ts", "line": 42, "title": "<its point, at most 8 words>",
               "problem": "<plain words, one problem>", "fix": "<a small snippet>",
               "earlier": "<id of the earlier finding, when it is still there>",
               "severity": "critical", "ac": "<the criterion it is about, when it is about one>"}],
 "acs": [{"ac": "3", "says": "<the ticket's own words>", "verdict": "met", "file": "src/app.ts", "line": 40,
          "test": "<the test that shows it>"}],
 "acs_from": "<their heading as the ticket writes it>", "acs_key": "<the ticket they are in>", "acs_numbered": true,
 "decisions": [{"id": "d1", "verdict": "agree", "says": "<for doc lag or against>", "link": "<for against>"}]}
```

  Each finding as a comment would say it (§5): one problem, plain short words, the fix as a small snippet, the
  line the problem is on in the new file. An earlier finding still there goes in again with its id as "earlier"
  (it keeps the person's mark); an earlier one not named again counts as fixed, except one marked not relevant or
  left as is: it stays, with its mark. A finding also gets `"existing": true` only when the defect is on main
  without this PR: main has the same failure before the PR's change. A defect the change makes reachable or worse is
  not existing, even on a line the diff did not change. A new timeout in the PR makes an old caller answer 504 after
  the write went through, so that finding is not existing. An old race in a file the PR never touched is existing
  (DECISIONS "Findings that stand keep your dropped approval gone"). A finding about the PR's
  description or title has `"where": "description"` (or `"title"`) in place of `file` and `line`, and its `fix` is
  the text to put there; the page shows it under "The PR description".
  Why: a finding about the description anchored on a code line was shown under a file, and its fix (an edit of the
  description, no push) was never seen as one.
- **Each fix closes the problem.** `fix` is your best fix, checked to close it: its other instances, transactions at
  the same moment, retries, ordering, the ticket's own promise. One that only narrows it is not the fix (`"closes":
  false`, which `self-end` refuses). A smaller fix or a fallback ("name it in the CHANGELOG", "out of scope") goes only
  in `"fallback"`, beside the full fix, with `"stays"`: what it leaves open.
  Why: a fix that only narrowed a problem was offered as the answer, and the problem came back on the next pass.
- **The ticket, criterion by criterion, in `acs`:** each criterion is met, partly, missed or out of scope, with where
  in the code it is met and the test that shows it. `says` is the ticket's own words; `ac` is the ticket's number, or
  with none its place in the ticket's order. `acs_from` is their heading as the ticket writes it, `acs_key` the ticket
  they are in, `acs_numbered` true only when the ticket numbers them. Neither lists any: `"acs": []` and `"acs_from":
  ""`; the card then says the ticket has none. Each criterion partly met or missed needs a finding about the code that
  names it as `ac`, or `self-end` refuses the file. On a recheck self-start prints the earlier table: write again only
  the rows the change touches, and leave out `acs_from`, `acs_key` and `acs_numbered`. A fetch that failed: leave out
  `acs` and `acs_from`; the next pass reads the ticket again.
- **The pass:** self-start's `pass:` line says what this pass is. A recheck names the head the last review read and
  prints the `range:` to read (`pr-watch read pr <repo> <n> range <old> <new>`, or `git range-diff` after a rebase or a rewrite). A full
  review says why: the first one of the PR, or Review now at a head reviewed before. Review it all then.
- **Settling a finding with your session:** your session may answer a finding with a better fix or with evidence.
  Give your verdict on its answer with one command: `pr-watch review settle <repo> <pr> <id> agreed "<the fix in a few
  words>"`, or `"not a problem" "<why>"`, or `"left as is" "<what stays open>"`, or `round|repeated "<the review's
  position>" "<your session's position>"` (no agreement yet). Each round must bring something new. A repeated position,
  or the third round, goes to the person as "your call"; answer that finding no more.
- **Each finding has a `title`:** its point in at most 8 words, the point first: "AC 3 not met: empty cap still
  refused", "The retry never stops on a 400". The My PRs card lists each finding by it; a finding named again with
  none keeps its earlier title.
  Why: the maintainer, 2026-10-10: "need to improve the visual on my pr cards, hard to read, a lot of text, little
  structure". A row showed the problem's first line, cut mid-word with "…".
- **End:** `pr-watch review self-end <repo> <pr>`. It reads the file into the record the page shows; when it says the
  file does not read, or that the head moved, fix the file or review the new head and run it again.
