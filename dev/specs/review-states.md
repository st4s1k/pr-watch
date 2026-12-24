# A teammate's PR in PR reviews: sections, tags and events

Settled by [the section and tag decision](../../decisions/a-teammates-pr-is-in-one-band-by-who-moves-it-on.md) and
[the stopped-pass retry decision](../../decisions/a-pass-stopped-at-its-time-limit-is-tried-once.md). Implemented in
`crates/features/cards/src/section.rs`, `tag.rs`, and `place.rs`.

## The sections

A teammate's PR sits in the **first** row it matches:

| # | Section | Condition | Starts folded | Opens card by itself |
|---|---|---|---|---|
| 1 | **Merged today** | Merged on GitHub within `merged_keep` | Yes | — |
| 2 | **Draft** | A draft on GitHub | Yes | No card |
| 3 | **Approved** | Your last own review on GitHub (`DISMISSED` ignored) is `APPROVED` | Yes | No |
| 4 | **Not reviewed** (by hand) | Moved there with **Move to Not reviewed**, until GitHub asks you again or **Review now** | Yes | No |
| 5 | **In review** | A PR Watch review pass or a non-lock review by you exists | No | Cards with `needs_you` (`Asks you`, `Stopped`, `Ready to approve`) |
| 6 | **Review requested** | GitHub asks you or your team to review | No | Only untagged cards (when auto review is off) |
| 7 | **Not reviewed** | Every other open PR | Yes | No |

Rules across rows:
- PR Watch's lock (`CHANGES_REQUESTED` carrying the lock header, or a `DISMISSED` lock) never counts as your review (`picture.rs`).
- **Move to Not reviewed** (`quiet-move`) is available on open cards in `Review requested` and `In review`. A push, conflict, or comment does not bring the PR back. Only a new review request from GitHub (transition from unrequested to requested) or pressing **Review now** leaves the hold.
- A repo with auto review off, with no rule that takes the PR, starts no review by itself. A new PR there waits in `Not reviewed`, or in `Review requested` with no tag when GitHub asks you, until **Review now**.
- Closed PRs leave the list.

## The 11 state tags

Each card carries at most one tag (`Tag::of`):

| Section | Tag (in priority order) | Tone | Needs you | When |
|---|---|---|---|---|
| `Review requested` | **Auto review** | `muted` | No | A review starts by itself: auto review is on, the repo or its rule takes the author, the PR is within the size limit, and nothing marks it not started |
| `In review` | **Asks you** | `amber` | Yes | Pass asks you in your terminal |
| `In review` | **Reviewing** | `blue` | No | Pass is running, or live lock is held |
| `In review` | **Queued** | `muted` | No | Entry sits in the review queue |
| `In review` | **Stopped** | `red` | Yes | Latest 2 tries at this head stopped, or stopped by you / non-retrying stop on this head |
| `In review` | **Ready to approve** | `green` | Yes | Latest pass offered approval at this head, and Stale main is not red |
| `In review` | **Asked again** | `amber` | No | GitHub asks you or your team again |
| `In review` | **New commits** | `amber` | No | PR head changed since the last finished pass, and no try stopped at this head |
| `In review` | **Changes asked** | `muted` | No | Checks failing, conflicts, open threads, change request, or Stale main red |
| `In review` | **All handled** | `muted` | No | Otherwise, and the review found something |
| `In review` | **Nothing found** | `muted` | No | Otherwise, and the review found nothing |

`Approved`, `Draft`, and `Not reviewed` carry no tag.

## Ordering and counts

- `In review` sorts `needs_you` cards (`Asks you`, `Stopped`, `Ready to approve`) first, then newest `activeAt` first. Other sections sort newest `activeAt` first.
- `In review`'s folded/header note shows `N need you` when `needs > 0`.
- `Panel`'s first tile (`Needs you`), tray count (`yourTurn`), `Status::summary` (`yourTurn`), and `In review` (`needs`) all read the same `needs_you` predicate (`Place::needs_you`).

## A pass stopped early

- A pass that stops on its own (`time_limit`, `closed`, etc. — not `YourStop`, `UsageLimit`, or `NewCommits`) is recorded in `review-runs` and retried automatically once (`Stops::waits` allows up to 1 retry).
- When the second try stops, no further automatic retry runs; `review-stopped` holds the head and the card shows the **Stopped** tag (`red`), **Resume**, and both stop reasons (`Try 1 stopped · ...`, `Try 2 stopped · ...`).
