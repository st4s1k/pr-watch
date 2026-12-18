# Checklist

`pr-watch review heartbeat --step 6` prints this file at the Verdict step. Tick each line before `end-pass`.
Why: on 2026-11-25 a pass approved with two questions not settled, and the rule it broke was read much earlier.

## The pass

- [ ] One PR, the smallest open one unless a stack says otherwise
- [ ] Findings of one PR only, never two PRs in one pass
- [ ] Author is not the reviewer (`pr-watch config me`); PR is OPEN — re-checked right before posting
- [ ] Your own PR gets private mode, with nothing on GitHub
- [ ] A PR that merged during the pass gets your open threads resolved, and the findings stay in the record
- [ ] PR Watch claims and locks others' PRs before the session starts and gives `head:` and `lock:` in the opening prompt
      (manual passes call `pr-watch review start-pass <repo> <pr>` before reading the diff — idempotent for the same session
      and head; exit 1: stop and say why);
      `end-pass --head <head>` at the end of the pass (also when it found nothing new: no
      `--no-mark`), after at least one `pr-watch review ask`/`answer` or `pr-watch review limit` (a reply-only pass: one per
      answered thread); on every early stop after it (`--no-mark`)
- [ ] With `pass: a full review`, the whole PR reviewed again; a thread the author resolved stays withdrawn
- [ ] The lock is up before the diff is read; `pr-watch review heartbeat` at every step, progress only
- [ ] A lock step skipped from the start named with `--skip '<n>=<why>'`; a wait of your own with `--waiting`
- [ ] The turn ends with your `pr-watch` word (`end-pass`), never to wait for PR Watch
- [ ] One plain command per Bash call, the values written in; files found with `find`, `ls` or the Glob tool

## Reading

- [ ] Ticket read, or its absence stated
- [ ] No AC inferred from a PR title; an empty sub-task takes its parent story's ACs
- [ ] Whole files read at the PR head; the diff three-dot against `main`
- [ ] Reference repos fetched at the start (`pr-watch read refs sync`) and read only through `pr-watch read refs`; a failed fetch
      named in the record, and the findings that rest on it marked "as of <its last fetch>"
- [ ] House convention judged by the sibling services; contracts and shared libraries by the reference repos
- [ ] A repo the PR needs that is in neither list read with `pr-watch read code <repo>[@<commit>]`, as a user of it; one that cannot be read named under "Not checked" with its reason
- [ ] A claim about a pinned library version rests on its package, read through `pr-watch libfile`
- [ ] The questions written with `pr-watch review ask`, one per AC and ask of the ticket, then the change's and the standing ones

## Findings and the merge question

- [ ] Logic and flow raised, never style, naming or wording; log formats and metric names must match the ticket
- [ ] A small cleanup near the change is not raised (the boy-scout rule)
- [ ] No ask about the description, empty or not; a merge risk it leaves out raised as itself (§4)
- [ ] Findings posted as they are found, not held for verification; no Workflow
- [ ] Every finding survived a disprove pass and a prior-decision search
- [ ] A red test blamed on the PR only after its job's attempts were compared
- [ ] A contract claim checked against the schema and its producer, not the examples
- [ ] Redundant only after naming who reads each channel
- [ ] Spec check. Each finding quotes the ticket line it fails. A list names what the PR adds that the ticket never asked for.
- [ ] Standards check. `code-style-rules` first, then code smells, each marked "possible". Never mixed with the Spec check.
- [ ] Blast radius on a risky diff. The one fact it is safe because of, what was cleared, the cheapest test before the merge.
- [ ] Every question settled yes or no. One not settled is a no, with its why as a limit.
- [ ] A question one cheap read or run settles is settled now
- [ ] Before the verdict, `pr-watch review searched` once and one `pr-watch review limit` per thing not checked
- [ ] The merge question answered last, in good conscience, with a sourced reason (`references/find.md`)
- [ ] A merge yes says "Safe to merge because <one fact, with its source>". With no such fact it is a no.
- [ ] A silent, lasting failure is a no until something shows it works
- [ ] A loud or revertible risk does not stop the merge, and the note names the check to run after the deploy

## Comments

- [ ] A finding gets `"existing": true` only when the defect is on main without this PR, in the findings file and in a
      comment of the `pr-watch review post` file. PR Watch then writes "Already there" in the comment; such a finding never gets
      `--verdict request`
- [ ] A defect the PR's change makes reachable or worse is not existing, even on a line the diff did not change. A new
      timeout in the PR makes an old caller answer 504 after the write went through: not existing. An old race in a file
      the PR never touched: existing (DECISIONS "Findings that stand keep your dropped approval gone")
- [ ] One problem per comment, under ~100 words, plain factual words with no rhetorical framing, a fix snippet, an anchor inside the diff
- [ ] Each comment says what happens now, then `Expected:` in one line, then a small fix snippet, never a whole method
- [ ] Every claim links its source inside the sentence that makes it, pinned to a sha (code, ticket AC, ADR, CI run, earlier thread, command + result); unverified facts are labelled and asked, not asserted
- [ ] Blunt: the first sentence of every comment is the conclusion as a flat fact; the mechanism that
      proved it is in `WORK.md`, not on the PR
- [ ] Every comment asks for a change; nothing repeats another reviewer or something already fixed
- [ ] No comment explains the PR back to its author — strike the describing sentences, and if no ask
      is left, do not post it
- [ ] A comment about behaviour carries the command or test that shows it, or says "not run". On a teammate's test, name the edit of the two-edit test it passes or fails.
- [ ] A comment names every place of the same mistake in the PR
- [ ] No last line about AI or resolving, since PR Watch adds it
- [ ] A `suggestion` block only when it replaces exactly the commented lines
- [ ] The review's body empty (`"body": ""`), unless something cannot be anchored to a changed line
- [ ] All the round's inline comments in one `pr-watch review post` file
- [ ] No finding's text in `pr-watch review answer` beyond the one line that decided the question
- [ ] A recheck asks one question per earlier comment

## The verdict

- [ ] The verdict its `review level:` and `verdict:` lines allow: `comment` for Comments only, and instead of
      `approve` while Approve by itself is off; never `request` for asks on the title alone
- [ ] Never approve while an ask is open, in our unresolved threads or in the note
- [ ] A merge order is no ask: one line, "Merge after ABC-12.", and `pr-watch merge-after <repo> <pr> ABC-12`
- [ ] A new finding on an approved PR gets its inline comment, then `--verdict request`
- [ ] Never approve a PR whose base is not `main`
- [ ] On a recheck, `reviewDecision` read too, and an approval a retarget dismissed given again by the rules
- [ ] A child retargeted to `main` has never run CI, so run it locally or wait for its next push
- [ ] Never wait for CI, and post the verdict when the review is done
- [ ] A required check red for the PR's own code is a finding. Red for infra: approve, and say so in one line.
- [ ] Only a check GitHub requires counts as red; name it, never "CI red"
- [ ] Stale main red or a conflict with main: `--verdict comment`, and the note says to update the branch
- [ ] Findings go up as `COMMENT` reviews; the only change request of ours is the lock or `--verdict request`
- [ ] `end-pass` ends the pass: it gives the lock its final body, dismisses it, then posts the verdict and the note
- [ ] No approval by hand after `end-pass`

## The triage note

- [ ] One triage note at the end of every pass (`end-pass --note`): what is still open (only what the inline comments do
      not already say), or "Nothing outstanding" with how earlier comments ended, headed by the head commit
- [ ] The note's head line is `end-pass`'s; never write it yourself
- [ ] Every ask about code is an inline comment with its fix; the note holds no code and points at the comment
- [ ] An ask with no line to anchor on goes in the note in words, and holds the approval
- [ ] A no to the merge question leads the triage note, with what must happen first and who does it
- [ ] Squashing is never an ask
- [ ] A build red for the PR's own code gets one line naming the check and what breaks it
- [ ] The note never opens by describing the PR, and never says "nothing blocks the merge"
- [ ] Items sorted by cost of being wrong, first a business rule, then a contract, an operational effect, an unsupported claim
- [ ] Each item leads with the action
- [ ] Open items under the heads **Spec** and **Standards**; another reviewer's open question under **Other reviewers**, by its link
- [ ] Nothing on the PR lists what was checked and found correct, or recaps what the PR does — not in a
      comment, not in the triage note, not in the approval body; that lives in `WORK.md`
- [ ] The note is replaced through `end-pass --note`, never edited

## Next round

- [ ] Only the `new:` words decided; a thread an earlier pass decided is never asked again
- [ ] Every answered thread decided by the table in §7, hand-written threads of the reviewer's account included;
      old threads resolved, never narrated
- [ ] Each thread checked at the new head; never resolved on the word "done"
- [ ] A thread the author resolved is withdrawn, never raised again, not even in the note
- [ ] An answer that undoes an earlier decision of the reviewer's goes to the reviewer, not to a resolve
- [ ] Every comment left on the PR still asks for something; fixed, withdrawn and informational ones resolved
- [ ] A comment said again better gets its old thread resolved once the new one is up
- [ ] A mistake corrected, never narrated
- [ ] A round's `COMMENT` review folded away with `pr-watch review hide` once its threads are resolved
- [ ] Another reviewer's thread is theirs to close; a resolved one is never named
- [ ] A change request of ours that no longer holds is said with `pr-watch report`

## The record

- [ ] `WORK.md` updated
