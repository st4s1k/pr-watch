---
name: teammates-comments-on-your-prs-show-on-my-prs-and
date: 2026-10-06
section: product
state: in force
---

# Teammates' comments on your PRs show on My PRs and go to your session.

At every check, every PR of yours is
read. That covers its review threads and its last reviews, one GraphQL query per 10 PRs (bin/teamcomments/, a
feature hooked to the check; `<state_dir>/team-comments/`). The rule is "The check's interval is the only timer for
remote state". Each thread whose first comment is not yours is a finding of its own group, "From reviewers", under
the private review's. It shows "from <login>", path:line opening the thread, its comments (the last 3, older
folded), and "outdated" when GitHub says so. It has Copy as prompt and the status menu (Open, Done, Not relevant,
Left as is), which marks it here only. Your reply last gives "answered, waits for <login>", muted and not counted.
Resolved on GitHub gives "resolved", muted and not counted (from 2026-10-08 it shows as resolved and no longer leaves the
card). An approving review's note your session said "not changed" is settled by that word. It is muted and not
counted, Merge does not wait on it, and a drafted reply keeps Post. GitHub cannot resolve it nor take a reply under
it. The maintainer, 2026-10-13, on a card held by one, said "I don't understand why this is stuck". The card's word
counts the open ones with the private review's ("2 findings"). A change request outranks it, with amber "Changes
requested by <login>" until that reviewer approves or dismisses. A pr-review lock or the old guard's hold is none
(core/reviewbody.py, moved out of prwatch.py for it). Copy all as prompt takes them with their URL and
path:line. With the PR's Auto-fix on, each new comment goes to the PR's ticket's session once, as a finding's news
does. It is in bin/devtell.py's words (who, where, the text, the URL; a thread message of kind "comment",
bin/teamcarry.py). It goes once a session on the ticket can take it. Until then it waits. With nobody on the ticket
for 10 min, Auto-fix starts one for it ("Auto-push needs no dev session").
Nothing is sent for your own comments, a thread you answered or one you marked. Each comment then takes a finding's
settle flow. The message names it by its label (c812, the id of the comment that opened the thread). Your session
says what it did with one command per comment, `pr-watch-ctl.sh comment <repo> <pr> <c-id> fixed|"your call"|"not
changed" "<why>" [--reply "<text>"]` (bin/commentreport.py). The result shows under the comment as a finding's line,
each with why. It reads "fixed, staged" ("fixed, pushed 4a1b2c3" once Auto-push carried it), "your call"
(amber, a call) or "not changed". A call goes to Needs you, the panel, the icon's count and one notification
(bin/needsyou.py). A fix goes to the review as "fixed locally", so it reads the local work again before
the push. This is once per head the review is at. A word said while it was behind goes once it reaches the PR's
head. A teammate's comment the session had not seen when it spoke ends the word. The comment is open again and waits
for a new one. Auto-push counts the comments (below). The reply your
session drafted shows under its comment with Post (a fix's once the fix is pushed). One click posts it on GitHub in
your name, in the comment's thread, once, and the comment counts as answered at once. One that timed out may have
landed, so it is not posted again until the next read shows it is not there. Nothing else is posted without that
click (for a fix's reply with Auto-push on, see below). pr-watch never resolves a thread; your session follows its
own rules. Comments told before the command existed are told once more. The stage line's Result counts the
open comments ("4 from reviewers", amber; "1 finding · 4 from reviewers"), never "Nothing open" while one is. The
page grows by about 8 KB for it (its component and its gallery states). It grows by about 6 KB more for the words,
the draft and Post. tests/architecture.json's dashboard_bytes raised. With Auto-push on, your session is told to
post its drafted replies to the comments that push fixed. That happens once the push it was told to make is seen. It
uses one command, `pr-watch-ctl.sh post-replies <repo> <pr>` (bin/postreplies.py), by Post's path (once, the
timed-out guard, answered at once). The line reads "fixed, pushed 4a1b2c3 · replied".
Post every reply is on by default (Settings › My PRs, `post_every_reply.on`). The maintainer on 2026-10-13 said
"consistency and congruency is key, take from ticket workflow the inspiration and make it automated", then "yes,
queue everything". With it on, a "not changed" reply goes up the same way. It goes with the fixes' replies after the
push, or at once when no push is due (nothing fixed waits to be pushed). Posted so, a no to a teammate holds Merge
until its author reads it. They reply, resolve the thread, or approve the PR after your reply (GitHub's latest
approval of theirs, kept by the read). Here "its author" is the teammate of the thread's latest comment, whom the
reply answers. The card says "waits for lena to read your reply" (bin/teamcomments/readback.py). A critic's hole it
closes. A posted reply counted as answered, so Merge could go before the teammate read the no. An approving review's
note holds nothing. Off: a "not changed" reply keeps Post, and once posted it answers the comment, as before. One
posted while the switch was on still holds until read, or marked on the card, because the hold is kept with the post.
The page grows by about 1.2 KB for the switch's row, its tour stop and a gallery state. tests/architecture.json's
dashboard_bytes raised. pr-watch
never resolves a thread; your session follows its own rules ("A PR of yours keeps one commit", below).
A teammate's comment in the PR's conversation is a finding the same way. So is a review's own text past 4 words (an
approval's past 8: its thanks run longer). The code is bin/teamcomments/conversation.py; the same read takes the
conversation's last 100 comments and each review's text. Where a line comment has path:line, it shows "in the
conversation" or "in a review", its text whole (folded past 6 lines), its label `c<id>`. GitHub cannot resolve one,
so Done or Not relevant closes it here. A comment of yours in the
conversation answers only the comment it names (bin/teamcomments/named.py). It names it by its link, its quote, or
its author's @login (then their latest before yours), in that order. One that names nothing answers only the latest
before it. One that names someone who said nothing answers none. Post puts its reply there after the comment's link
and quote ("> [lena](<link>): Rename the flag."), unless the draft links it already. A quote alone fits a later
comment with the same first line.
The maintainer, 2026-10-13: a reply answers only the comment it names. A reply marked every earlier comment
answered, so a second drafted reply was never posted. Left out: yours, a bot's, one hidden on GitHub. Also left out:
PR Watch's own posts (core/reviewbody.py is_own()). That is triage notes, the failing checks' and conflicts' comments,
a rebase's comment, a pass's verdict review, locks. Also left out: a review pending or dismissed, and a short review
text ("check comments", "LGTM"). Every PR of yours is read at every check (since 2026-10-20: "The check's interval
is the only timer for remote state"). So a Post that may have landed is settled by the next read. A comment made
before an update never stays unseen (2026-10-13: "why does check not recognize new comments in the PR?"). The page
grows by about 2 KB for its words and its gallery state. tests/architecture.json's dashboard_bytes raised.
Why: the maintainer (2026-10-06): "does pr-watch detect new comments to be addressed?" The answer was no, as My PRs
knew only its private review's findings. Then "and yes queue comment fixing" to these three lines. One, a
teammate's open comment on your PR shows on its My PRs card as a finding. Two, with Auto-fix on, a new comment is
sent to the session on your branch, like a finding. Three, pr-watch never answers or resolves a teammate's comment
on GitHub. 2026-10-08, on the Post button, "why doesn't it auto reply? do we need another toggle?", then "yes" to no
new switch. So with Auto-push on, your session posts the replies of the comments its push fixed.
2026-10-07, on a PR showing "4 findings" while its stage line said "Nothing open": "why isn't this auto-fixing". The
session had fixed two of a teammate's four comments, staged them, asked about two and drafted four replies. The card
showed none of it. Auto-push did not cover comments, and a comment stayed open until someone answered on
GitHub. Then "ok" to this. Each comment takes the settle flow of a finding. Auto-push counts comments. Then each
drafted reply shows under its comment with a Post button (one click posts it in your name; nothing is posted without
it). The stage line's Result counts them.
2026-10-12: "my pr doesn't see the comment posted", on a PR whose teammate wrote three numbered points in one comment
in the conversation. The PR also had a review saying only "check comments". The card showed nothing and Auto-fix
told nothing.
Then "yes queue it" to the comment on no line as a finding.
Then (2026-12-08): the stage line says "All handled" where it said "Nothing open", for a PR whose findings are all
handled. A PR whose review found nothing still says "Nothing found". Why: My PRs showed both words in one green, and
a glance could not tell them apart. The maintainer chose "All handled" on 2026-12-08, topic second-ux-sweep.
Then (2026-12-17): the hold is built as written, with two words the old rule left open. A comment by a bot, or by an
account that is gone, holds nothing: nobody will read the reply, so Merge would wait for ever. And the hold lives
only while the thread is open in the last read: a thread that is resolved or gone from a read that succeeded drops
its note, while one read that fails or is cut changes nothing. Why: the check found Merge going ahead before the
teammate saw the no, in the Rust app, which kept no such hold.
