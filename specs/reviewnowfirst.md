# Review now: never held by the working hours, and says at once when there is nothing to review

The maintainer: "that's weird" (orders#142 card, 2026-09-30 23:5x: "Author must rebase: CI ran on old main",
"Review queued · starts at 08:00", a "Queued ✓" button, and "notify only (outside 08:00–23:00)").
From the logs: Review now pressed at 20:51:28Z → queued with why "hours"; 20:51:54Z the watcher: "main moved to 7fbec67
after the approval · review: notify only (outside 08:00–23:00)"; 20:52:03Z the guard's hold. The head d55abef had
been reviewed and approved already ("background review not started: already reviewed at d55abef, nothing new since"
at 12:45:59Z): only main moved.

Fix:
- Review now is never held by the working hours (the maintainer: "so I'm a hostage of working hours"): you pressed
  it, so it starts now, at any hour. It still checks, in this order: nothing new since the last pass (same head, no
  reply, resolve or change request since the mark) → it answers at once "Nothing new since the last pass at
  d55abef" on the card and queues nothing; then the size and daily limits. Events outside the hours keep waiting
  for the morning (while working hours are on). DECISIONS: amend "Review now follows the rules of an event" (drop
  "in the working hours" for Review now) with the maintainer's words.
- One next-step line per card: when the PR is in the line (asked or by an event), the card shows only that line
  ("Review queued · starts at 08:00" / "2nd in line"); the event's "review: notify only (…)" note is not shown next
  to it. When it is not in the line, the note stays as today.
- The Review now button's pressed state reads "In line" (not "Queued ✓"), and goes back to "Review now" when the
  entry leaves the line.
- Tests: Review now on a PR with nothing new → the answer at once, nothing queued (also outside the hours); Review
  now on a PR with something new outside the hours → starts at once; an event outside the hours → queued for the
  morning; a card with a queued entry and a notify-only note shows
  only the queue line.

## The rule behind it: what you press runs now; working hours only pace what runs on its own
The maintainer: "do you see the problem with working hours having the last say?" A schedule overruled an explicit
request, silently ("starts at 08:00"), and it was checked before "nothing new", so the answer was wrong too.
- Add to DECISIONS (Product): "What you press runs now; working hours only pace what runs on its own." Explicit
  actions (Review now, Check now, Approve, Unblock, Resume, Power on, Stop, Close, Update) are never held or deferred
  by the working hours; the hours pace only automatic work (background passes from events, notifications, the slow
  after-hours check). Why: the maintainer's two quotes.
- Audit every explicit action in the dashboard, the menu-bar panel and pr-watch-ctl for a working-hours gate
  (grep the hours checks: prwatch.in_hours / quiet_due / after_hours / "outside"); remove each one that holds an
  explicit action, with a test per action run outside the hours.
- Every limit that does apply to a press (nothing new, size, daily limit) answers at once on the card with its
  reason; never a silent deferral.
