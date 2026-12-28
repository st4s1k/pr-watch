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
- Never name PR Watch, `pr-watch`, `ticket-workflow`, or AI tools or sessions in Jira comments, tickets, PR
  descriptions, or GitHub replies. That includes Claude, Claude Code, Antigravity, and `Co-Authored-By` trailers. No
  footers, no attribution.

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
  are not sent. Why: the maintainer asked not to recommend an answer.
- To your own user, give each question your recommended answer, worded so that one "yes" settles it: "I will keep the
  limit at 5 retries. Yes?"
- Ask only what is unblocked now. A question that depends on another open answer waits for the next message.
