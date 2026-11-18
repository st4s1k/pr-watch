# The review's lock comment: a time chart of the steps and a log (2026-10-09)

Accepted look: ~/.pr-watch-dev/mockups/specs/lockbody-accepted.png (the heading and the log; the chart: column I of mockups/lockbody/gen.py). Mockup source: mockups/lockbody (gen.py `i_()`,
`log_g3()`, `logline()`; extra.css). The maintainer, on the running lock of a review (v1.132.10): "I don't completely
like how it looks, plus there are those 'and more ...'"; then, after shapes A–G: "I like the log way, but I wish we
could limit the height and have a scrollbar" (GitHub allows neither: a fold is the closest), then "let's try I".

## What is wrong today

The lock (bin/review-status.py) lists the six steps twice (a table, then "What the review did" per step), each
step's actions in a 3-column table where full paths wrap over three lines and the Why column is mostly empty, and
cuts each step at 15 rows with "and N more" (bin/reviewactions.py action_rows(), MAX_ROWS). Its last row says
"pr-watch bookkeeping", which breaks "Nothing posted on GitHub names the app".

## What you will see (running)

1. **The heading** (the maintainer, 2026-10-09: "can we keep short title, the current state not sub, and below it
   updated date sub", "can we make updated italic and state colored?", then "can updated time be top right aligned?
   above the title"): first the time, small, italic, at the right, `<p align="right"><sub><i>Updated 11:38 UTC (14:38
   GMT+3)</i></sub></p>` (GitHub keeps `align`); then the short title "### 🟡 Reviewing: step 3 of 6, Code"; then the
   current state in normal size, coloured as the running step's state is (orange; green when finished, red when
   stopped) through reviewsteps.coloured()'s math markup, its words escaped for it (words it cannot hold safely:
   plain text). The emoji progress bar goes (the chart says it). bin/cardread.py LOCK_UPDATED ("Updated HH:MM UTC")
   must still find the time. Picture: ~/.pr-watch-dev/mockups/specs/lockbody-accepted.png.
2. **A time chart**: a ```mermaid gantt block GitHub draws. Title "Review of #97 at 4f1c2a0". One bar per step that
   started, from its start to its end (the running one to now, `active`; done ones `done`); a skipped step none.
   Times in UTC, as the "Updated" line (dateFormat HH:mm:ss, axisFormat %H:%M, tickInterval 1minute, todayMarker
   off). **Its own colours in a `%%{init: …}%%` first line** (theme "base"; done bars #238636, active #bb8009, light
   text #f0f6fc on every bar and outside, grid #30363d, sections #151b23/#0d1117; gantt barHeight 22): GitHub's
   default drew grey bars with unreadable labels and repeated "11:52" ticks on #92. The exact line that worked:
   scratchpad build of 2026-10-09, copied in mockups/lockbody/pr92-build.py. Steps that
   have not started: a row with no bar if mermaid allows it, else left out of the chart.
3. **The steps, one line each**: "🟢 1. Lock · done, 3 actions · Holds the merge while the review runs" (state in its
   colour, what it does after it). A step with actions is a fold: done ones closed, the running one open.
4. **Each step's log**, inside its fold, **newest first, one short line per action** (picked "J", the maintainer:
   "there are some nasty wrappings", then "can we make the why italic"):
   - "13:56 read CancellationWatch.java": the time in plain text (no code box); a file read shows only its name, a
     link to the file at the head the review reads (`https://<host>/<repo>/blob/<head>/<path>`), its path as the
     link's title.
   - A search shows its first term and "|…" in a code span, linked to the same search on GitHub (code search in the
     repo), the whole pattern as the link's title: "13:55 searched `ScheduledTaskHolder|…`". A one-term search shows
     whole.
   - The why, when there is one, on its own small italic line under the action: `<br><sub><i>to know if CI ran green
     on this head</i></sub>`. No why: no second line.
   - "×2" only when an action repeats; repeats of the same what and why merged as today.
   - **The newest 8 actions show; the rest sit in a fold under them, "9 older actions"**, opened in place. Nothing is
     cut.
   - **No bookkeeping anywhere** (the maintainer, on the result posted to api #92: "bookkeeping notes are
     redundant"): the app's own calls (lock, status, review notes, start and end of pass) are neither listed nor
     counted. A step's count and the fold's total count only the review's own actions; a step with only bookkeeping
     (Lock, Verdict) is a plain line, "🟢 1. Lock · done · Holds the merge while the review runs", no fold.
   - **Lines join with a newline only**: GitHub comments turn every newline into a line break, so "<br>\n" leaves a
     blank line under each action (seen on #92). The why's own break stays `<br>` inside the line.
5. No "Updated" line at the bottom any more.

## Finished

The same heading shape: "Finished 11:52 UTC (14:52 GMT+3)" small, italic, at the right, then "### ✅ Reviewed: 6 steps done", then one fold "Steps and what the review did"
holding the chart (every bar done) and the step lines, each step's log folded the same way (8 newest, the rest
folded).

## Size

No "and N more" at any size. Only when the body would pass GitHub's limit (BODY_LIMIT) does within_limit() drop the
oldest steps' logs first, keeping their step lines and counts, and say on that step "its actions are too many for
one comment". With rows of about 150 characters that is several hundred actions.

## Where

bin/review-status.py (running_body(), final_body(), within_limit()), bin/reviewactions.py (action_rows(),
actions_table(), actions_fold(), cell_text(); the rows need each action's time from the session log), bin/reviewsteps.py
(headline(), steps_table(), final_table(); the bar). card_did() and the dashboard's card stay as they are (the queued
"What it did" panel item owns them). DECISIONS.md, "A review shows on the PR what it did": the table and the Why column
become the chart and the log, and "one row for pr-watch's bookkeeping" goes: bookkeeping is neither shown nor counted
(the maintainer, 2026-10-09: "let's try I", then "bookkeeping notes are redundant").

## Tests

- The running body starts with the right-aligned small italic "Updated HH:MM UTC (…)", then the short title, then the
  coloured state line; no Updated line at the end; cardread's LOCK_UPDATED reads it.
- No log line wraps at 600 px for the mockup's actions: long searches cut to their first term, the whole in the link's
  title; a why is its own small italic line.
- A running body has one mermaid gantt block with a bar per started step, the running one active, and no emoji bar.
- With 19 actions in the running step: 8 log lines, newest first, then a fold holding the other 11; no "more" word.
- A file read is its name linked to the file at the head; its full path is the link's title; no full path as text.
- The body never contains "pr-watch" or "PR Watch" outside hidden markers, nor "bookkeeping"; a step's count
  leaves bookkeeping out; a step of only bookkeeping has no fold.
- No line of the log ends in "<br>" followed by a newline.
- The chart's block starts with the %%{init} line.
- 300 actions in one step: the body stays within BODY_LIMIT and every action is in it; 2000: the oldest steps' logs
  are dropped first and say so.
- The finished body: headline, then one fold with the chart and the step lines.
