# Private mode

Read before a review of your own PR (SKILL.md, "Private mode").

## Private mode: a review of your own PR, nothing on GitHub

My PRs starts this mode for your own PRs so findings stay private and never post to GitHub.

- **Nothing on GitHub:** no claim, lock, comment, review, approval, status or triage note. Allowed commands only:
  `pr-watch read` (`pr`, `prs`, `checks`, `runs`, `run-log`, `comments`, `refs`), read-only git in your folder or
  readable folders (`git -C` and `git grep` are allowed; `git fetch` is refused), `pr-watch libfile`, `pr-watch config`,
  `grep`/`rg`/`find`, and Read/Grep/Glob; it writes only its findings file; anything else is refused.
- **Reading the PR without git:** use `pr-watch read pr <repo> <pr> file <path>` (head, not main) and
  `pr-watch read pr <repo> <pr> grep <pattern>`. `pr-watch read pr <repo> <pr>` pages diffs 400 lines at a time; run
  `pr-watch read pr <repo> <pr> diff <line>` until "end of the diff". Never review on the first page alone.
- **Start:** `pr-watch review self-start <repo> <pr>` (replaces `start-pass`). It prints `head`, `base`, `ticket`,
  findings file path, who you answer to, earlier findings, staged work diff, `ticket's rules:` (your user's instructions
  — never ask for what they rule out), and `the story's decisions:`; a finding the staged work already fixes is not raised
  again.
- **Later reviews:** read what changed (`pr-watch read pr <repo> <n> range <old> <new>`, or
  `git range-diff --creation-factor=100 origin/<base> <old> <new>` after rebase/rewrite) and its callers/callees. Re-check
  each earlier finding; one marked done or not relevant is settled, never raised again. Outside changed lines, raise only
  real defects (wrong behaviour, data loss, race, security); minor findings only in changed lines. Run a full review when
  ≥40% of lines changed, a merge commit landed, or `pass:` says full review (Review now); settled findings stay settled.
- **Method:** §3 and §4, critical first. Read the ticket (and parent) with `pr-watch jira fetch <KEY>` (prints XML;
  writes nothing). If `ticket: none` or unknown, search Jira first (`references/read.md` step 3); if no ticket or fetch
  fails, say so in `summary` and review against the description. Check each criterion listed in the ticket (or parent)
  under any criteria heading, never made up from the description. Skip §1, §2 and §5–§8 (no posting, verdict or
  `tickets_dir` record).
- **Severity:** each finding is `critical` or `minor`. Critical: missed/partly-met AC (named in `ac`), wrong logic/flow,
  data loss, races, security, or log format / metric name, type and labels differing from the ticket. Minor: description
  misstating code, tests or merge risk. Style, formatting, naming and wording are not findings (§4).
- **Another service is a heads-up, never "Do not merge".** If the PR needs another service to ship first, note it once as
  a heads-up in `summary`, never as a finding or "Do not merge" (keep "Do not merge" for what the merge itself breaks).
- **Decisions:** compare each story decision against the ticket and architecture by date; the newest wins. Record each in
  `decisions` as `agree`, `doc lag` (decision newer than architecture; set `says`), or `against` (architecture newer and
  disagrees; set `says` and `link`). Decisions are never findings.
- **Write one file, the findings file self-start named** (Write tool), nothing else:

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

  Write each finding per §5 (one problem, short plain words, small fix snippet, new-file line). Carry over still-open
  earlier findings with `"earlier": "<id>"` (omitting marks fixed, except not-relevant/left-as-is). Set `"existing": true`
  only for defects already on `main` without this PR (not ones this PR makes reachable or worse). Description/title
  findings use `"where": "description"` (or `"title"`) instead of `file`/`line`, with replacement text in `fix`.
- **Each fix closes the problem.** `fix` must fully close the defect (other instances, concurrency, retries, ordering,
  ticket promise); `self-end` refuses `"closes": false`. Put any partial fallback in `"fallback"` with `"stays"`.
- **The ticket, criterion by criterion, in `acs`:** mark each `met`, `partly`, `missed` or `out of scope` with code
  location and test. Use the ticket's own `says`, `acs_from`, `acs_key` and `acs_numbered` (empty `"acs": []`,
  `"acs_from": ""` if none). Every `partly`/`missed` AC needs a code finding with that `ac`, or `self-end` refuses. On
  rechecks, write only touched rows and omit `acs_from`/`acs_key`/`acs_numbered`, unless self-start says the ticket
  changed: then every row, with `acs_from`, `acs_key` and `acs_numbered`. On failed fetch, omit `acs`/`acs_from`.
- **Settling a finding with your session:** answer its evidence with `pr-watch review settle <repo> <pr> <id>` and one of
  `agreed "<fix>"`, `"not a problem" "<why>"`, `"left as is" "<what stays open>"`, or
  `round|repeated "<review position>" "<session position>"`. Repeated position or round 3 goes to the user as "your call".
- **Each finding has a `title`:** its point first, at most 8 words (omitted on a re-named earlier finding keeps the old
  title).
- **End:** `pr-watch review self-end <repo> <pr>`. Fix the file or review the new head if it refuses, then rerun.
