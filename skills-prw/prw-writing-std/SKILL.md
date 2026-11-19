---
name: prw-writing-std
description: 'The writing standard for every text people read: messages, Jira and PR comments, PR descriptions, tickets, docs, screen text. Loaded by your own writing-std, or by PR Watch''s sessions directly.'
metadata:
  skill-docs-version: "8"
---

<!-- From PR Watch. This is your copy: edits made here stay. An update merges them with the new release; when
     both changed the same lines, yours stays and the release's goes next to it as <file>.new, named in the
     dashboard's Errors panel. For everyone: change this skill in the pr-watch repository. -->

# Writing standard

One place for every writing rule. It holds the rules for every text, then the practices by kind of text, then the learned
rules.

Called on a file (`/writing-std <file>`), rewrite the text to these rules. Then run the check (below) on it, fix
each sentence it lists, and say what changed.

Before you post or save any text, save it to a file, run `prw writing check <file>` and fix each sentence it flags.
When a file already holds older text, copy only the new text to a scratch file and check that. Do not
rewrite the older text.

## For every text

1. Say the point first, which is what the reader must know or do. (GOV.UK; references/govuk/clear-structure.md)
2. One idea per sentence, at most 20 words for an instruction and 25 for anything else. (STE; references/ste100/SOURCE.md)
3. Use everyday words. If a term is needed, explain it in five words the first time. (GOV.UK;
   references/govuk/clear-language.md)
4. One word for one thing, every time. A "finding" never becomes an "issue". (STE; references/ste100/SOURCE.md)
5. Write active and name who does what (unslop 29, below). (Google; references/google/voice.md)
6. Use verbs, not nouns made from verbs: "decide", not "make a decision". (plain language;
   references/us-plain-language/guidelines.md)
7. Never stack more than three nouns. (plain language; references/us-plain-language/guidelines.md)
8. Talk to the reader as "you". (plain language; references/us-plain-language/guidelines.md)
9. For a problem, say what happens now, then what should happen. (Google; references/google/error-messages-summary.md)
10. Put steps in a numbered list, one action each. A warning comes before its step. (STE, Google;
   references/ste100/SOURCE.md, references/google/procedures.md)
11. Join ideas with words (because, but, so, if), not colons or dashes (unslop 13 and 14, below). (plain language;
   references/us-plain-language/guidelines.md)
12. Cut whatever doesn't change what the reader does, such as history, hedging and apologies. (plain language;
   references/us-plain-language/guidelines.md)
13. Write names, keys and values exactly as the reader would search for them, in backticks. (Google;
   references/google/code-in-text.md)

## By kind of text (only where it applies)

- **Steps and instructions** (Simplified Technical English; references/ste100/SOURCE.md,
  references/google/procedures.md, references/microsoft/procedures.md, references/microsoft/describing-ui.md). Each step
  starts with its verb ("Open", "Run", "Select"). One action per step. A warning or a condition comes before the step,
  never after it.
- **Screen text** (Microsoft and Google style, the rest our own rule;
  references/google/ui-elements.md, references/google/error-messages-tone.md, references/microsoft/top-10-tips.md). A
  button or link says what it does ("Delete branch", never "OK"). An action keeps its name through the flow (the button
  "Push", then "Pushed"). Use sentence case. An error says what happened and what to do next, and never says sorry. An
  empty view says what to do first. Name a control exactly as the screen shows it. Every text an app or a tool shows or
  prints follows these too, errors included.
- **Messages, PR comments, Jira comments** (plain language, ISO 24495; references/us-plain-language/guidelines.md,
  references/iso-24495/SOURCE.md, and the section below). Write for a reader with no context. Put the ask first. Write
  each problem as what happens now and what is expected. End with who must do what. Use the Jira and Slack formats and
  the shape of one item as the section below has them.
- **PR descriptions** (our own rule; the template is the section "The PR body" below). A one-minute briefing, the
  change first, never the story of the work.
- **Tickets** (our own rule). Write the behaviour as Given / When / Then with real numbers.
- **Docs** (Diátaxis; references/diataxis/compass.md). Each page is one kind, never mixed. It is a tutorial (learn by
  doing), a how-to (one task), a reference (facts to look up) or an explanation (why it works this way).
- **Where a rule gives way**. A line other scripts read word for word stays as it is. A plain-text screen writes names
  exactly but without backticks, because it would show them (rule 13). A " · " between facts on one row lays out the row
  and joins no ideas (rule 11).

## Messages for people out of context

The reader is a non-native English speaker who has not seen our code, our notes, or this chat.
The message must work with zero context.

### Rules

- Short words, short sentences. One idea per sentence.
- No code identifiers, no file paths, no local document names, no ADR numbers. Event and API
  names from shared contracts (e.g. `OrderPlaced`) are allowed, because they are the shared language.
  Questions to the architect are the exception. See "Cite the architecture as named links" below.
- No jargon, no abbreviations the reader may not know. If a term is unavoidable, explain it in
  five words the first time ("PARTIAL means some items shipped and some did not").
- Every problem item shows two things, **what happens now** and **what is expected**, and nothing else.
- Number the items. One item, one problem. Never mix two problems in one item.
- A question is one paste-able block. It has the facts in two or three sentences, then one question
  sentence, then what it blocks.
- End the message with who must do what. Say which items need a decision, which need an owner,
  which are information only.
- Cut everything that does not change what the reader will do. History, effort, apologies
  and hedging all go.
- **Blunt. Lead with the conclusion as a flat fact, in the strongest true words.** "The exception is
  never thrown. The try/catch is useless." Say it first, then the one fact the reader needs to act.
  Never walk the reader through the mechanism to arrive at the point, because they should know what is wrong
  from the first sentence. Words like "never runs", "dead", "useless", "wrong", "does nothing" are
  the right words when they are true; do not soften them to "may not", "in some cases", "could".
- Never mention Claude or AI anywhere in the message. No footers, no attribution.

### Format

- **Jira**: plain text only. Jira markup does NOT render in pasted comments, so no `*bold*`, no `# ` lists, no
  `{{monospace}}`. Use `1.` `2.` for numbered lines and a plain heading line for each section. Put literal names and
  values (metrics, tags, fields, statuses) in backticks; see the learned rule on inline code.
- **Slack / chat**: max ~10 lines, plain sentences. See "Slack is plain sentences, not fake-casual" below.
- Always write the result **to a file** so it can be copied, and say the path. If nothing names a folder
  for it, ask where, or use the job tmp dir.

### Shape of one item

```
*1. <One-line claim, plain words.>*
<What happens now, 1 to 2 sentences.>
Expected: <what should happen, 1 sentence>.
<Optional: one note for QA or one question.>
```

### Anti-patterns

- "As per the cache rework driven by ADR-0412 D2…". The reader has no idea what that is.
- "We might want to consider possibly aligning…". Say "Expected: X".
- Explaining the investigation ("I unzipped the jar and checked…"). State only the fact
  ("The newest library version still does not have these events").
- One giant paragraph. Numbered items or it will not be read.
- Building up to the point: "save calls merge. It does not flush. The update runs at commit, and
  commit happens after the method returns, outside the try. So a failed write never reaches the
  catch." Four sentences before the reader learns anything. Blunt: "save never throws here. The
  catch never runs. The rollback code inside it is dead." Same facts, conclusion first.

## The PR body

A reviewer reads it in one minute. Use these five parts, in this order, each a heading or a bold label:

1. **Why.** What changes for the user or the system, and the reason, in one or two sentences.
2. **What changed.** The change itself, as a short list.
3. **Scope.** What this PR leaves out, so nobody looks for it.
4. **Blast radius.** What breaks if it is wrong. Say whether the step is a one-way door or a two-way door. A one-way door
   cannot be undone (a migration, a deleted field). A revert undoes a two-way door.
5. **Verification.** The test that failed before the change and passes now, and how you ran it.

Link logs, never paste them. `prw-pr-implement` uses this body for every PR it opens.

## Questions for others

For an architect, a business analyst or any person who must answer. Pattern from Pocock's grilling, as `prw-pr-implement`'s
question round has it.

- Put the most important question first.
- Say what you need back, such as a yes, a choice between two, a number, a name or a date.
- To people outside the team who decide, such as the architect or Compliance, state the facts and the options. Do not
  recommend an answer in the message. The question file keeps `pick` and `pickWhy` for your own user to see, and they
  are not sent. Why: the maintainer, "do not recommend".
- To your own user, give each question your recommended answer, worded so that one "yes" settles it: "I will keep the
  limit at 5 retries. Yes?"
- Ask only what is unblocked now. A question that depends on another open answer waits for the next message.

## AI tells (unslop)

Edit text to remove AI patterns. Scan for the patterns below, then rewrite. Keep the meaning and match the tone.
The number after "unslop" is the rule's stable id, so other skills can cite it. Five ids (1, 2, 4, 6, 21) are not
used. (Source: pstack's unslop, MIT; references/unslop/SOURCE.md.) Rules 2, 3, 12, 13, 14 and 24 of the numbered list
above and the learned rules on colons cover the same ground. This section has the examples and word lists.

### Content

- **Superficial -ing phrases (unslop 3).** "highlighting...", "ensuring...", "reflecting...", "showcasing...",
  "fostering...". Delete them or expand with real sources.
- **Vague attributions (unslop 5).** "Experts believe", "Industry reports suggest", "Some critics argue". Name the
  source or delete.

### Language

- **AI vocabulary (unslop 7).** "Additionally, crucial, delve, enduring, enhance, fostering, garner, interplay,
  intricate, landscape (abstract), pivotal, showcase, tapestry (abstract), testament, underscore, vibrant". Replace
  with plain words.
- **Fancy ways to say "is" (unslop 8).** "serves as", "stands as", "boasts", "features". Say "is" or "has".
- **"Not just X, but Y." (unslop 9).** State the point directly instead.
- **Rule of three (unslop 10).** Do not force ideas into groups of three. Use the natural number.
- **Synonym cycling (unslop 11).** Protagonist, main character, central figure and hero in one paragraph. Pick one
  and repeat it. This is the numbered rule 4, one word for one thing.
- **False ranges (unslop 12).** "from X to Y" where X and Y are not on a meaningful scale. List the topics directly.

### Style

- **Long dashes (unslop 13).** No em dash, no en dash, no parentheses and no hyphen used as a dash. Use a period or a
  comma. If a thought needs separation, end the sentence or join with a word (because, but, so, if).
- **Colon overuse (unslop 14).** A colon is fine before a list or an example, not as a mid-sentence connector. "If
  you're coming from traditional automation: instead of registering event handlers, you describe conditions" gains
  nothing from the colon. Let the point stand without the comparison: "Describing when the scheduler should fire
  works best as plain English." Same meaning, no crutch punctuation.
- **Boldface overuse (unslop 15).** Do not bold every proper noun or acronym.
- **Inline-header lists (unslop 16).** The tell is a bold label and a colon that restates the line: "**Performance:**
  Performance improved...". Convert it to prose. A bold lead-in that ends in a period, names the item and is
  followed by new detail ("**Schema in TypeScript.** Tables live in one file.") is fine.
- **Sentence case headings (unslop 17).** Every heading is in sentence case, in docs, tickets and PR bodies as well
  as on screen: "Release notes follow the standard", not "Release Notes Follow The Standard".
- **Decorative emojis (unslop 18).** Remove them from headings and bullets.
- **Curly quotes (unslop 19).** Use straight quotes.

### Communication artifacts

- **Chatbot phrases (unslop 20).** "I hope this helps!", "Let me know if...", "Of course!", "Certainly!", "Found the
  smoking gun!". Remove.
- **Sycophantic tone (unslop 22).** "Great question! You're absolutely right!" Answer directly.

### Filler

- **Filler phrases (unslop 23).** "In order to" becomes "To". "Due to the fact that" becomes "Because". Delete "It is
  important to note that".
- **Excessive hedging (unslop 24).** "could potentially possibly be argued that it might" becomes "may".
- **Generic conclusions (unslop 25).** "The future looks bright." State the specific plan or fact, or end the text
  where the facts end.

### Jargon

- **Abstract metaphor nouns (unslop 26).** These read as technical but usually have a plainer, concrete word. Pick it. The words are "substrate (base), wedge,
  wedge in (add), vector (way, method), locus, vantage, nexus, primitive as a noun, harness as a metaphor, surface
  as in the API surface, bedrock, scaffolding as a metaphor, modality, paradigm, gold-plating (more than the job
  needs), ratchet as a metaphor (the mechanism's real name, or a limit that only tightens), evacuate for moving
  code (move out), endgame (the last phase), north star, flywheel".

### Plain speech

- **Say what it does, not how it feels (unslop 27).** "the database stays close at hand", "SQL you can read", "types
  that follow your schema" name a feeling. Name the mechanism or a number, such as "`.toSQL()` returns the exact string sent
  to the database", "a column rename fails the build". Ask what the sentence tells the reader to do or know, then
  write that. If you cannot restate it as a concrete instruction, fact or number, cut it. One more check. If the
  sentence could appear unchanged in another project's docs, it says nothing about this one. Cut it.
- **Shorten or split dense sentences (unslop 28).** If the reader has to backtrack to parse a sentence, break it in
  two or drop clauses. One idea per sentence (numbered rule 2).
- **Active voice (unslop 29).** Catch "is/are/was/were + past participle" and name the actor: "queries are validated"
  becomes "the compiler validates queries", "the file is parsed by the loader" becomes "the loader parses the
  file", "the file is skipped" becomes "the review skips the file". Passive is fine only when the actor is unknown or
  does not matter.
- **Cut adverbs, or use a stronger verb (unslop 30).** "runs quickly" becomes "is fast" or the number. "significantly
  improves" becomes the measured delta. An adverb propping up a weak verb means the verb is wrong.
- **Prefer the plain word (unslop 31).** "utilize" and "leverage" become "use", "facilitate" becomes "help",
  "numerous" becomes "many", "in the event that" becomes "if". The fancier synonym is rarely clearer.
- **Mannered prose (unslop 32).** A metaphor or flourish where a literal phrase exists. Examples: aphorisms ("wire it or delete
  it"), rhetorical fragments for effect, personified code ("the plan holds it"), figurative verbs ("rides along",
  "stands on"), stock framing phrases. "A dial worth turning" becomes "a parameter worth varying". Say what you mean.
  Unslop 26 covers the metaphor nouns.
- **Over-compression and symbol-speak (unslop 33).** Dropped articles, verbless fragments, arrows and abbreviations
  make the reader decode instead of read. "Parser rejects bad date → exit 2, no write" becomes "The parser rejects a
  bad date, exits with code 2, and writes nothing." Write whole sentences with their articles and verbs, and spell
  out arrows and abbreviations. This holds for every text a person reads, not only the long ones.

## The check

```bash
prw writing check <file>...     # one or more files
```

It prints each sentence over 25 words with its line. It prints each AI tell a program can find with its line and the
unslop id. Those are long dashes, colons in the middle of a sentence, arrows, the word lists, filler, chatbot
phrases, title case headings, emojis and curly quotes. Last it prints the text's reading grade (Flesch-Kincaid, the school
years a reader needs). Aim for grade 8 or under. The grade is a guide, because plain words matter more than the
number. A sentence ends at a full stop, a question mark or an exclamation mark. It also ends at a blank line, a
heading, a list item or a table cell. A colon or a semicolon does not end it. Front matter, HTML comments, code blocks, block
quotes and URLs are skipped, and a name in backticks or a quote counts as one word. It skips what is quoted, so a rule's own examples pass. It exits 1 while a sentence is
over 25 words or a tell is left, and 2 when a file cannot be read. The formula and the grade we aim for are in
references/reading-grade/SOURCE.md.

## Sources

The rules above are in our own words. Each one names the source behind it, and `references/` holds that source.
Read a source only when a rule needs its detail. The sources back the rules but never replace them. The rules for
messages and the learned rules below come from the maintainer's corrections, so they name no outside source.

- **Plain language**, the US Federal Plain Language Guidelines, on words, sentences and order.
  `references/us-plain-language/`
- **Plain English**, the GOV.UK style guide, on words to avoid, tone, structure and the A to Z. `references/govuk/`
- **Plain language, the ISO standard** (ISO 24495-1) and its four principles. ISO sells it, so the folder only says
  where to buy it. `references/iso-24495/`
- **Simplified Technical English** (STE, ASD-STE100) on steps, sentence length and one word for one thing. It is given out
  on request and may not be passed on, so the folder only says where to get it, with our summary. `references/ste100/`
- **Google developer documentation style guide**: voice, tone, the word list, screen text, steps, lists, headings,
  links, names in code, error messages. `references/google/`
- **Microsoft Writing Style Guide**: voice, steps, screen text, bias-free words. `references/microsoft/`
- **Diátaxis** has the four kinds of docs, and the compass that tells which kind a text is. `references/diataxis/`
- **Reading grade** (Flesch-Kincaid) is the formula the check uses. `references/reading-grade/`
- **unslop** (pstack, MIT) has the 28 rules against AI-sounding text. `references/unslop/`

Each folder's `SOURCE.md` gives the official address, the date, the version and the licence.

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
  it; the builder is the author of the ticket's PRs (`gh pr list --search <subtask key>`). Check before writing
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
