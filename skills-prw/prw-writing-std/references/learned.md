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
anything that would rewrite an instruction the user gave in their own words.

**Where a correction goes.** Every correction from the user becomes an entry in `## Learned rules` at the end of
this file, the moment they make it. Write the rule in one bold line, then what to do, then **Why:** with their words and
the date. If it contradicts a rule above, change that rule to point at the learned one, so the file never says
two things.

PR Watch keeps edits made here when it updates, so after editing this file just say what changed.

## Learned rules

- **No colons as connectors; write whole sentences joined by words.** Use "because", "but", "so",
  "which", "while", "if … then" instead of "X: Y" or "e.g." fragments. Start an example with "Take an
  order of 10.00 for…". Why: colon-packed one-liners were rejected as hard to read: "use words,
  grammar, make it easy to read, tie together parts of the sentence".

- **Only ask what the reader must decide.** A message to the architect carries only questions. What is undefined
  becomes a question. What is settled stays out of it and goes in the status comment or the PR. Open with the count,
  "3 questions", and put each ask first in its item. **Why:** 2026-09-29, three questions to the architect got no
  reply. Two were already answered by the architect's own docs, and every ask sat at the end of a long paragraph. The
  maintainer: "maybe the points are too obfuscated?" On 2026-11-04: "don't overload sam's head with fyi's if
  something is undefined, make it a question".
  Same for a closing "ok?" on a limit nobody can change. On 2026-09-30, "a crash can still leave a gap, ok?" was
  left open in a ticket as a question, and the maintainer said "I thought we resolved all". State the limit as a fact.

- **Cite the architecture as named links.** In a question to the architect, name the rule it rests on. Use a
  link whose words say what it is, "[the refund cut-off rule](…#when-a-refund-is-allowed)",
  "[ADR-0012 on retries](…)", pinned to the commit you read. Never a bare "§4.2". **Why:** 2026-09-29,
  "if you have references include them in text" and "unclear what are you referencing with 4.2".

- **Slack is compact and plain** (see the learned rule "Slack is plain sentences, not fake-casual" below). No
  bold, no headings, one short numbered paragraph per item ending in the plain question. Links as markdown `[what it is](url)`, so they survive a copy from the
  rendered preview. When the same questions also live in a file (`ARCHITECT-QUESTIONS.md`), the Slack message
  is its own shorter file (`SLACK-ARCHITECT.md`), never that file pasted. **Why:** 2026-09-29, the structured
  file offered as the Slack message: "it's supposed to be a compact slack message".

- **Every line of a reply says what it answers and what happens next.** Never a bare "will do", "ok" or
  "agreed" under a topic label. Name the thing and the action, "duplicate counter: I'll delete X and keep
  Y, in the follow-up ticket". **Why:** 2026-09-30, "counter: will do" in a reply to a colleague, and the
  maintainer asked "what does will do mean for the counter? it's an answer to what?"

- **Literal names and values in a Jira comment go in backticks, not double quotes.** `invoice_retries_total`,
  `generation`, `initial`. Double quotes stay for section titles and quoted text. **Why:** 2026-10-01, a comment
  with metric names in double quotes: "use inline code formatting for a bit more contrast in the message".

- **A Jira comment that reports a difference is labelled lines, not paragraphs.** One headline sentence, then
  short `Label: value` lines (`Story:`, `Built:`, `Tags:`, `Source:`) written as a `- ` list, then one `For QA:` line.
  Plain consecutive lines merge into one paragraph in the rendered preview the text is copied from. Each
  separate line must be a list item or have a blank line around it (2026-10-01, "it's rendered as same line"). About 7 lines,
  no item numbering for a single point, no restating the same name in prose. **Why:** 2026-10-01, a one-point
  comment written as a numbered paragraph with every name repeated: "the message is too noisy and unstructured".

- **Never cite what only we have seen.** Our local notes, briefings, review findings we never posted, and earlier
  sessions mean nothing to the reader; "it came up in reviews" invites "which reviews?". Cite only what the reader
  can open (Jira, a posted PR comment, a Slack message, the architecture), or leave the history out. **Why:**
  2026-10-01, a thread reply to a colleague said "it came up in two earlier reviews"; the maintainer: "what
  reviews? local reviews that they have no idea about?"

- **A thread reply is two or three short lines.** The thread already holds the context, so no recap, no "after
  looking closer" and no explaining why a change is small. One line per point, the ask first, links on the words.
  **Why:** 2026-10-01, the maintainer called the first message to a colleague "a bit verbose" and the thread
  follow-up "too verbose"; the accepted version was 2 lines.

- **Tag someone only after checking their role.** A ticket in Testing is assigned to its QA, not to whoever built
  it; the builder is the author of the ticket's PRs (`ticket-workflow read prs <repo> --search <subtask key>`). Check before writing
  "cc @…", and check whether the work is the user's own. **Why:** 2026-10-01, a reply tagged a QA colleague as a
  subtask's owner because Jira listed them. They were its QA, and the subtask was the maintainer's own work.

- **"Eloquent" or "narrated" still means compact.** A Slack post stays at three or four short paragraphs. They say what it
  is, how it works in two sentences, one concrete example and a closing line. **Why:** 2026-10-01, a narrated Slack
  post about a skill came back with "need a more compact description".

- **A Slack post about something the maintainer built follows their own format.** Normal capitals and sentences, no
  bold, the name in inline code with a dash after it ("Built a small skill, `/my-skill` - coding sessions …"),
  inline code for every command and literal value. The full lifecycle gets one sentence each for start, use and end.
  **Why:** 2026-10-01, the maintainer reformatted a skill's post that way themselves ("this is how I format it") and
  pointed out that the post said nothing about how its work ends.

- **Write a story label exactly as Jira shows it.** `ABC-013`, not the spoken `ABC-13`, because someone who searches the
  short form finds nothing. Same for every label and key in a PR, Jira or Slack text. **Why:** 2026-10-02, in a PR
  review: "The description says ABC-13. The story is ABC-013. A search for ABC-13 finds nothing."

- **When our work overlaps a colleague's, state the plan, don't ask for permission.** "ABC-042 will not add a
  second copy of the rule", not "ok to keep the rule in #68?". Say what each side does and when. **Why:** 2026-10-03,
  a Slack draft to a colleague asked "ok to keep that rule in #68?"; the maintainer: "as a statement don't make him
  guess what you mean".
- **On someone else's PR, write only what the author must change.** Put our own plan, what our PRs add and what
  already works on their side in our PR description, Jira or Slack. Never put them in their threads or triage note. A
  finding that shrank because our work covers part of it is edited in place to the part still theirs. **Why:**
  2026-10-03, a reply on a colleague's PR explained that our PR adds one metric and that the rule stays in theirs; the
  maintainer: "leave only parts that require change on his part, we don't want to confuse the author".
- **A link written as `#N` opens that PR.** Use `…/pull/N`, never a file view pinned to a commit
  (`…/blob/<sha>/…#L128`). To point at a line, name the thing in words ("the retry runbook"). **Why:**
  2026-10-05, a Slack draft to a colleague linked `#68` to the rules file at a commit; the maintainer: "wrong pr url".
- **Every PR and ticket named in a Jira comment, ticket or PR text is a link, at each mention.** `#95`, "PR #95",
  `ABC-123`, all linked, the second mention too, since a reader may start at any line. Before handing a draft over,
  grep it for `#[0-9]` and `[A-Z]+-[0-9]` outside `[...](...)`. **Why:** 2026-10-19, a status comment on a story
  linked one PR once and left two more PRs and a ticket as plain text: "PR references need to be links". The same day
  a new ticket went into Jira with its sources unlinked (the ticket rule on named sources).
- **A Jira comment or ticket body that names a decision links its source, on the line that names it.** "Decided: two
  colleagues on 30 Sep, in this [Slack thread](url)", not "(Slack thread, his message)". A link only under
  References does not count. One link per thread or post it relies on. If the link is not in the notes, ask the
  maintainer for it before the text goes out; never send the decision without its link. **Why:** 2026-10-06,
  comments on a story for two PRs: "link slack there in the comments". 2026-10-10, a story body said "On 2026-10-08
  a colleague decided…" with no link: "there's a rule somewhere to always link the source of the decision, like
  slack".
- **Write the draft in the colleague's language, and talk to the maintainer in English.** A colleague who wrote in
  Russian gets the reply in Russian. Domain words stay as the team says them, never translated, such as build, release,
  deploy, merge, ticket, and status values like `MERGED`. Spoken team forms with the language's endings are fine
  ("на релизе", "задеплоить"), dictionary translations are not ("выпуск", "развёртывание", "слияние"). Everything
  said to the maintainer stays in English. **Why:** 2026-10-07, the maintainer pasted a colleague's Russian Slack
  messages and said "in english with me"; then on the draft, "translated too literally we say легах and stuff, using
  domain words literally to avoid confusion".
- **Slack puts literals in inline code and capitalises names.** Event names (`OrderPlaced`), message kinds
  (`tombstone`), fields and status values go in backticks, the same as in Jira. A person's name keeps its capital
  ("Alex", not "alex"); for capitals in general see "Slack is plain sentences, not fake-casual" below.
  **Why:** 2026-10-08, the maintainer reformatted a thread reply before posting it: "<name> is a name, so capital
  letter", and wrapped every event name and `tombstone` in inline code.
- **A title says what changes, in the words a reader would use.** Write "Release notes follow the writing-std
  rules", not "Release notes are written to the writing-std skill". This holds for queue item titles, commit
  subjects, headings and status lines. Writers' phrases ("written to a standard") and a system's own words need a
  plain word instead, or five words that explain them. **Why:** 2026-10-08, the maintainer read a queue item titled
  "Release notes are written to the writing-std skill" and asked "what does release notes are written to the
  writing-std skill?", then "this is why language and it's usage is important, we even created a skill for that".
- **Slack is plain sentences, not fake-casual.** Normal capitals and full stops, short sentences, the ask first, then
  the facts, then what it blocks. No bold or headings either. Lowercase "typed fast" style is out, and so is polished
  structure. **Why:** 2026-10-08, a lowercase, loose draft to the ticket's author was turned down because the casual part looked wrong.
  An earlier structured draft had been rejected as "looks AI", so plain sentences are the line between the two.
- **A draft sent from the maintainer's account says "I", never "we".** The colleague reads it as the maintainer's own
  words, so "I tried", "I see two ways". **Why:** 2026-10-16, a Slack question to the architect said "We tried a
  2-second limit"; the maintainer: "you're talking from my account so We is I".
- **A PR body is scanned, not read, with one table row per commit, colored time differences and details in a spoiler.**
  "What changed" is one table (commit, what it does, before, after, saved), then one short "why it is safe" line per
  commit. No four-column prose tables and no `1.1` number column, because a narrow column wraps the number over three
  lines. Per-change numbers go in a closed `<details><summary>Measurements for each change</summary>` block in the body, not in a comment (the maintainer, 2026-11-19: "can we move measurements into a spoiler in description?"). This replaces the older rule of one Measurements comment. GitHub (Enterprise too) colors text through math:
  `$\color{green}{\textsf{36s}}$` for a saving, with no minus sign under a "Saved" header; use it on time differences only. Write times as `6m 59s` over a minute and `36s` under it, never `419 s` or `7:41` (the maintainer, 2026-11-19: "use [n]m [n]s when over 60s"). **Why:**
  2026-11-19, on a long PR body: "I don't like the formatting", "I want a more compact description, and more
  intuitively formatted, for easier eye-scanning", "feel free to use colored text as well, for example time diffs".
