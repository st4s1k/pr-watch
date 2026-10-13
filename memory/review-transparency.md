---
name: review-transparency
description: "What a review shows the PR author on GitHub: its own questions with sources and answers, its broad search, its limits; never an action log"
metadata:
  type: feedback
---

The review's lock comment explains the review's thinking: the questions it set itself (from the ticket's criteria,
then the change), each ✅/❌ with a one-line answer and its source; a "searched broadly" line; a "not checked" list.
Heading, emoji progress bar, italic time under it, everything else in one closed fold (specs/lockqa.md, queued
2026-10-09).

**Why:** the maintainer wants "to communicate the AI algorithm and thinking for the author, for transparency"; the
action log (every tool call, its why) was "not neat, not slick, not modern, not harmonious", grew without end, and
showed keystrokes, not thinking. A question list is not exhaustive, so the broad search and the limits must show too.

**How to apply:** questions are written by the review as it goes, never rebuilt after the fact (Claude's own
reconstruction on #92 was a mockup and was said so). Try GitHub looks by hand on a real PR's lock (PUT the review
body; keep the old body) before queueing: GitHub comments turn newlines into breaks, mermaid needs its own colours,
<sub> is too small for the time. Related: [[no-and-more]], [[preview-before-visual-builds]].
