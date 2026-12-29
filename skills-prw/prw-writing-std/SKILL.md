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

Before you post or save any text, save it to a file, run `ticket-workflow writing check <file>` and fix each sentence it flags. In a review session, run `pr-watch writing check <file>`.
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

Read `references/messages.md` when you write a message for people out of context, a PR body or a question for others.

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
- **Tool and AI self-mentions (unslop 34).** Outgoing PR comments, Jira text, and messages must not name tools or AI
  such as `PR Watch`, `Claude`, `Antigravity`, or `Co-Authored-By`. Remove the mention and write in your own voice.

## The check

```bash
ticket-workflow writing check <file>...     # one or more files
```

It prints each sentence over 25 words with its line. It prints each AI tell a program can find with its line and the
unslop id. Those are long dashes, colons in the middle of a sentence, arrows, the word lists, filler, chatbot
phrases, title case headings, emojis and curly quotes. On files outside docs and skills, it also flags unslop 34 tool
or AI self-mentions such as `PR Watch`, `Claude`, `Antigravity`, and `Co-Authored-By`. It also flags gendered pronouns (`he`, `she`, `him`, `his`,
`her`, `hers`, `himself`, `herself`) in prose ("name the person or use they"). Last it prints the text's reading grade
(Flesch-Kincaid, the school years a reader needs). Aim for grade 8 or under. The grade is a guide, because plain words
matter more than the number. A sentence ends at a full stop, a question mark or an exclamation mark. It also ends at a
blank line, a heading, a list item or a table cell. A colon or a semicolon does not end it. Front matter, HTML comments,
code blocks, block quotes and URLs are skipped, and a name in backticks or a quote counts as one word. It skips what is
quoted, so a rule's own examples pass. It exits 1 while a sentence is over 25 words, a pronoun or a tell is left. For a
`SKILL.md` it also checks the shape of the file, such as its length and its frontmatter keys. It exits 1 while a shape
rule is broken too, and its last line says which kind of fault is left. It exits 2 when a file cannot be read. The
formula and the grade we aim for are in references/reading-grade/SOURCE.md.

## Sources

Read `references/sources.md` when you want the sources of these rules.

## This skill is unfinished on purpose

Read `references/learned.md` when you want the learned rules or to change this skill.

