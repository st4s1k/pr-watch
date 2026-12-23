## This skill is unfinished on purpose

It is a record of what has been learned so far, not a fixed specification. Claude should edit it during a
session rather than at the end of one. Update it the moment a pattern shows itself, for example when:

- **The user corrects the same thing twice.** One correction is a mistake; the second is a missing rule. Write
  the rule down, with the reason, so the third correction never has to happen.
- **A step turns out to be wrong, incomplete or in the wrong order**: fix the step, do not work around it.
- **Something cost real time to work out.** It may be a non-obvious gotcha, a tool that needed a flag, or a check
  that had to be read before it could be trusted. That belongs here while it is fresh.
- **A decision was taken and an alternative rejected.** Record the rejected one and why, or it will be proposed
  again in a later session.
- **The user states a preference about how the work is done**, not just what the work is. That is a standing
  instruction and outlives the task.

**You have standing permission to edit this file at any time. Do not ask first.** The user has said so
explicitly; treating each edit as something to be approved is the failure mode this section exists to prevent.
Edit it mid-session, the moment the pattern shows, not in a tidy-up at the end.

Write the rule plus its reason, because a rule whose reason is missing gets dropped the first time it is inconvenient.
Say plainly, in the reply, that the skill was updated and what changed, so the user can veto it. Two things are
still worth raising rather than deciding alone. One is a new rule that contradicts one already written here. The other is
anything that would overturn a standing instruction from the user.

**Where a correction goes.** Every correction from the user becomes an entry in `## Learned rules` at the end of
this file, the moment they make it. Write the rule in one bold line, then what to do, then **Why:** with the essence of what they said and the date. If it contradicts a rule above, change that rule to point at the learned one, so the file never says
two things.

PR Watch keeps edits made here when it updates, so after editing this file just say what changed.

## Learned rules

- **No colons as connectors; write whole sentences joined by words.** Use "because", "but", "so",
  "which", "while", "if … then" instead of "X: Y" or "e.g." fragments. Start an example with "Take an
  order of 10.00 for…". Why: colon-packed one-liners were rejected as hard to read. The maintainer asked for full sentences joined by clear grammar.

- **Only ask what the reader must decide.** A message to the architect carries only questions. What is undefined
  becomes a question. What is settled stays out of it and goes in the status comment or the PR. Open with the count,
  "3 questions", and put each ask first in its item. **Why:** 2026-09-29, three questions to the architect got no
  reply. Two were already answered by the architect's own docs, and every ask sat at the end of a long paragraph. The maintainer noted the points looked buried. On 2026-11-04, they asked not to clutter someone's attention with fyi notes, turning open items into direct questions.
  Same for a closing "ok?" on a limit nobody can change. On 2026-09-30, "a crash can still leave a gap, ok?" was
  left open in a ticket as a question, and the maintainer expected all open items resolved already. State the limit as a fact.

- **Cite the architecture as named links.** In a question to the architect, name the rule it rests on. Use a
  link whose words say what it is, "[the refund cut-off rule](…#when-a-refund-is-allowed)",
  "[ADR-0012 on retries](…)", pinned to the commit you read. Never a bare "§4.2". **Why:** 2026-09-29,
  "if you have references include them in text" and "unclear what are you referencing with 4.2".

- **Slack is compact and plain** (see the learned rule "Slack is plain sentences, not fake-casual" below). No
  bold, no headings, one short numbered paragraph per item ending in the plain question. Links as markdown `[what it is](url)`, so they survive a copy from the
  rendered preview. When the same questions also live in a file (`ARCHITECT-QUESTIONS.md`), the Slack message
  is its own shorter file (`SLACK-ARCHITECT.md`), never that file pasted. **Why:** on 2026-09-29, the structured
  file was rejected because a Slack message needs to stay compact.

- **Every line of a reply says what it answers and what happens next.** Never a bare "will do", "ok" or
  "agreed" under a topic label. Name the thing and the action, "duplicate counter: I'll delete X and keep
  Y, in the follow-up ticket". **Why:** 2026-09-30, "counter: will do" in a reply to a colleague, and the maintainer asked what "will do" meant for the counter.

- **Literal names and values in a Jira comment go in backticks, not double quotes.** `invoice_retries_total`,
  `generation`, `initial`. Double quotes stay for section titles and quoted text. **Why:** on 2026-10-01, a comment
  used double quotes for metric names. The maintainer asked for inline code formatting for contrast in messages.

- **A Jira comment that reports a difference is labelled lines, not paragraphs.** One headline sentence, then
  short `Label: value` lines (`Story:`, `Built:`, `Tags:`, `Source:`) written as a `- ` list, then one `For QA:` line.
  Plain consecutive lines merge into one paragraph in the rendered preview where text is copied from (noted on 2026-10-01). Each
  separate line must be a list item or have a blank line around it. About 7 lines,
  no item numbering for a single point, no restating the same name in prose. **Why:** on 2026-10-01, a one-point
  comment written as a numbered paragraph with repeated names looked too noisy and unstructured.

- **Never cite what only we have seen.** Our local notes, briefings, review findings we never posted, and earlier
  sessions mean nothing to the reader; "it came up in reviews" invites "which reviews?". Cite only what the reader
  can open (Jira, a posted PR comment, a Slack message, the architecture), or leave the history out. **Why:**
  2026-10-01, a thread reply cited two earlier reviews. The maintainer asked which reviews those were since private local reviews stay invisible to colleagues.

- **A thread reply is two or three short lines.** The thread already holds the context, so no recap, no "after
  looking closer" and no explaining why a change is small. One line per point, the ask first, links on the words.
  **Why:** on 2026-10-01, the first message to a colleague was too wordy, and the follow-up was longer still. The accepted version took two lines.

- **Tag someone only after checking their role.** A ticket in Testing is assigned to its QA, not to whoever built
  it; the builder is the author of the ticket's PRs (`ticket-workflow read prs <repo> --search <subtask key>`). Check before writing
  "cc @…", and check whether the work is the user's own. **Why:** 2026-10-01, a reply tagged a QA colleague as a
  subtask's owner because Jira listed them. They were its QA, and the subtask was the maintainer's own work.

- **"Eloquent" or "narrated" still means compact.** A Slack post stays at three or four short paragraphs. They say what it
  is, how it works in two sentences, one concrete example and a closing line. **Why:** on 2026-10-01, a narrated Slack
  post about a skill came back asking for a shorter description.

- **A Slack post about something the maintainer built follows their own format.** Normal capitals and sentences, no
  bold, the name in inline code with a dash after it ("Built a small skill, `/my-skill` - coding sessions …"),
  inline code for every command and literal value. The full lifecycle gets one sentence each for start, use and end.
  **Why:** on 2026-10-01, the maintainer reformatted a skill post into this structure and pointed out that it missed how work ends.

- **Write a story label exactly as Jira shows it.** `ABC-037`, not the spoken `ABC-37`, because someone who searches the
  short form finds nothing. Same for every label and key in a PR, Jira or Slack text. **Why:** on 2026-10-02, a PR
  description wrote ABC-37 for story ABC-037, which misses searches for the full ticket key.

- **When our work overlaps a colleague's, state the plan, don't ask for permission.** "ABC-042 will not add a
  second copy of the rule", not "ok to keep the rule in #68?". Say what each side does and when. **Why:** 2026-10-03,
  a Slack draft to a colleague asked whether keeping that rule in `#68` was okay. The maintainer asked to state the plan clearly instead of making the colleague guess.
- **On someone else's PR, write only what the author must change.** Put our own plan, what our PRs add and what
  already works on their side in our PR description, Jira or Slack. Never put them in their threads or triage note. A
  finding that shrank because our work covers part of it is edited in place to the part still theirs. **Why:**
  2026-10-03, a reply on a colleague's PR explained that our PR adds one metric while the rule stays in theirs. The maintainer asked to include only what requires changes from the author so nobody gets confused.
- **A link written as `#N` opens that PR.** Use `…/pull/N`, never a file view pinned to a commit
  (`…/blob/<sha>/…#L128`). To point at a line, name the thing in words ("the retry runbook"). **Why:**
  2026-10-05, a Slack draft to a colleague linked `#68` to the rules file at a commit, and the maintainer flagged the wrong PR URL.
- **Every PR and ticket named in a Jira comment, ticket or PR text is a link, at each mention.** `#95`, "PR #95",
  `ABC-123`, all linked, the second mention too, since a reader may start at any line. Before handing a draft over,
  grep it for `#[0-9]` and `[A-Z]+-[0-9]` outside `[...](...)`. **Why:** on 2026-10-19, a status comment on a story
  linked one PR once and left two PRs and a ticket as plain text. The maintainer asked for PR references to be linked everywhere. A new ticket also went into Jira with unlinked sources.

- **A Jira comment or ticket body that names a decision links its source, on the line that names it.** "Decided: two
  colleagues on 30 Sep, in this [Slack thread](url)", not "(Slack thread, his message)". A link only under
  References does not count. One link per thread or post it relies on. If the link is not in the notes, ask the
  maintainer for it before the text goes out; never send the decision without its link. **Why:** on 2026-10-06,
  comments on a story missed Slack links, so the maintainer asked to include them. On 2026-10-10, a story body claimed a colleague decided without a link, breaking the rule to link decision sources.
- **Write the draft in the colleague's language, and talk to the maintainer in English.** A colleague who wrote in
  Russian gets the reply in Russian. Domain words stay as the team says them, never translated, such as build, release,
  deploy, merge, ticket, and status values like `MERGED`. Spoken team forms with the language's endings are fine
  ("на релизе", "задеплоить"), dictionary translations are not ("выпуск", "развёртывание", "слияние"). Everything
  said to the maintainer stays in English. **Why:** on 2026-10-07, the maintainer pasted Russian Slack messages and asked to keep replies in English. The draft had also translated domain terms too literally.
- **Slack puts literals in inline code and capitalises names.** Event names (`OrderPlaced`), message kinds
  (`tombstone`), fields and status values go in backticks, the same as in Jira. A person's name keeps its capital
  ("Alex", not "alex"); for capitals in general see "Slack is plain sentences, not fake-casual" below.
  **Why:** on 2026-10-08, the maintainer reformatted a thread reply before posting it to capitalize names and wrap every event name and `tombstone` in inline code.
- **A title says what changes, in the words a reader would use.** Write "Release notes follow the writing-std
  rules", not "Release notes are written to the writing-std skill". This holds for queue item titles, commit
  subjects, headings and status lines. Writers' phrases ("written to a standard") and a system's own words need a
  plain word instead, or five words that explain them. **Why:** on 2026-10-08, the maintainer questioned a queue item title that said release notes are written to a skill, and asked for clear, natural words.
- **Slack is plain sentences, not fake-casual.** Normal capitals and full stops, short sentences, the ask first, then
  the facts, then what it blocks. No bold or headings either. Lowercase "typed fast" style is out, and so is polished
  structure. **Why:** 2026-10-08, a lowercase, loose draft to the ticket's author was turned down because the casual part looked wrong.
  An earlier structured draft was rejected as overly polished, so plain sentences sit between the two.
- **A draft sent from the maintainer's account says "I", never "we".** The colleague reads it as the maintainer's own
  words, so "I tried", "I see two ways". **Why:** 2026-10-16, a Slack question to the architect used "we" for a 2-second limit; the maintainer noted messages from their account should use "I".
- **A PR body is scanned, not read, with one table row per commit, colored time differences and details in a spoiler.**
  "What changed" is one table (commit, what it does, before, after, saved), then one short "why it is safe" line per
  commit. No four-column prose tables and no `1.1` number column, because a narrow column wraps the number over three
  lines. Per-change numbers go in a closed `<details><summary>Measurements for each change</summary>` block in the body, not in a comment (requested on 2026-11-19). This replaces the older rule of one Measurements comment. GitHub (Enterprise too) colors text through math:
  `$\color{green}{\textsf{36s}}$` for a saving, with no minus sign under a "Saved" header; use it on time differences only. Write times as `6m 59s` over a minute and `36s` under it, never `419 s` or `7:41` (requested on 2026-11-19 for values over 60 seconds). **Why:**
  on 2026-11-19, reviewing a long PR body, the maintainer asked for a more compact, intuitive table layout with colored time diffs for quick scanning.
- **No GitHub links or references in text for QA.** QA has no access to GitHub, so `For QA` sections and Jira replies
  to QA must not name pull requests, commits, CI deploy runs, or repo files, and must not ask QA to clone a repo or
  open a pull request. Put queries, payloads, and config values inline and use only tools QA can reach. The status
  comment's `Pull requests` table keeps GitHub links for developers. **Why:** on 2026-12-21, the maintainer stated
  that QA has no access to GitHub while `For QA` notes linked build and deploy runs, commits, pull requests, and repo
  files.
