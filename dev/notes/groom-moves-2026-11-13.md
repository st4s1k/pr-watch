# Which queue moves the groom may make: the dig

Step 1 of the tools item "The groom gets a freer prompt after a dig settles its moves". Dug on 2026-11-13, read
only, no paid call.

**Short answer.** Most hand moves are already allowed to the groom, or are the maintainer's own picks. The dev chat
makes them at once, minutes after the pick, so the groom never sees them. Only three kinds are new, and each needs
the maintainer's answer (the questions at the end). The freer prompt and the move to Fable wait for those answers.

## The data

The 388 hand moves of 2026-10-20 to 2026-11-10 can no longer be listed. The archive of `state/queue.log` keeps about
a week, so its oldest file is `queue-2026-11-06.log.gz`. The commits on the `queue` branch name the move but not who
made it or why. So this dig reads the 107 hand moves from 2026-11-06 01:19 to 2026-11-13 03:19 (`queue folder: ...
by hand`). In the same days the groom made 36 moves.

## The hand moves, by kind

| Kind | Count | The reasons | One example | Could the groom make it? |
|---|---|---|---|---|
| queued to gone | 28 | 12 new words (replaced, split, renamed, re-added). 9 lane moves, 8 of them a doctor's move and its undo. 2 folds on the maintainer's word. 2 built by hand. 1 duplicate. 2 with no reason. | An item "Errors per type" was replaced by a crate item after a pick in DECISIONS. | Yes, today, for the duplicate and the built ones. Never for new words, as the item forbids it. The two with no reason are the maintainer's own. The lane moves are question 3. |
| parked to queued | 14 | 13 "unparked" with no reason, 1 whose hold ended. | An item parked for a failed check came back after a fix. | Yes, today, when its reason is gone. An unpark with no reason is the maintainer's own. |
| later to queued | 14 | All "queued again", 9 of them between 13:04 and 14:13 on 2026-11-06, right after the maintainer's quiz. | A comfort item came back when the port's hold ended. | Yes, today. The groom ran later than the dev chat. |
| queued to done | 13 | All built by hand or on a branch, with the commit. | An item built in the dev chat moved to done with its commit. | Today the groom drops a built item as gone, never as done. See question 1. |
| queued to later | 12 | All name a decision or the maintainer's word, such as "waits for the htmx move of its card". | A look item went to later under the port's hold. | Yes, today. |
| later to gone | 9 | All "removed" with no reason, 7 of them on 2026-11-06 in one quiz. | | No, the maintainer's own drops. |
| a pin | 6 | 4 from the maintainer or a job session ask, 1 "must build before" another item, 1 two items started again. | A job session asked for an item, so it went first. | No, a pin is the maintainer's. A "must build before" is a Needs, and the groom already keeps those. |
| parked to gone | 4 | All "removed" with no reason. | | No, the maintainer's own drops. |
| folds | 4 | All made by the dev chat on the maintainer's word. | Two chart items became one. | Yes, today, for the same code and goal. |
| queued to parked | 2 | 1 waits for a mockup not yet accepted, 1 landed by hand from a branch. | An item waited for its mockup review. | Today the groom cannot park. See question 2. |
| other | 1 | One part of an item was dropped, as it was built. | | Yes, today, as a fold. |

## What follows

- The groom's prompt today already lets it send a later or parked item back and a queued one to later. It may also
  drop a built or duplicate item, and fold. That covers 37 of the 107. Most came minutes after the maintainer's pick, as on
  2026-11-06 from 13:04 to 14:13, so more freedom adds few moves there.
- 46 are the maintainer's own, as drops and unparks with no reason, pins and new words. They stay with
  the maintainer.
- Three kinds are new, 24 moves in all (13 done, 2 parked, 9 lane moves). Each is a choice, so each is a question.

## Questions for the maintainer

1. [groom-moves-1] A queued item that is built already (its commit is on main) goes to done with its commit, or
   is dropped as today? Done keeps it in the Done list, as 13 hand moves did.
2. [groom-moves-2] A queued item that waits on you (a mockup not accepted, a look not settled) goes to parked with
   its why, or stays queued? 1 hand move did this.
3. [groom-moves-3] An item in the wrong lane by the Kinds rule moves to the right lane, or stays? On 2026-11-08 a
   doctor moved 4 items to the app lane, and all 4 came back within 20 minutes.
