# Auto-push: your session pushes the settled fixes, its own way

The maintainer (2026-10-08): "auto-push follows dev session convention on pushing", then "yes" to this plan.

## Today

Once every finding and teammate's comment is settled, pr-watch tells your session one command:
`pr-watch-ctl.sh push-fixes <repo> <pr>` (bin/pushfixes.py). That command commits the reviewed change as a new
commit ("<KEY> Review fixes: f1, f3", each one's few words in the body), pushes it (never a force push) and posts
nothing on the PR.

The maintainer's dev session pushes another way (his own ticket-workflow skill, §10 "It stays one commit after
review", §11): the fix is folded into the PR's one commit with the same subject; the push is
`git push --force-with-lease=<branch>:<old sha>`; a PR comment in the author's voice says what the push was ("Fix:" /
"Fixes:", what changed for the reader; no shas, never "Review fix").

## Change

1. **pr-watch no longer commits or pushes.** When everything is settled (the same conditions as now, the same
   holds: the checkout on the PR's branch at the head reviewed, only the read change in it), pr-watch tells your
   session once per read work: the fixes are settled and reviewed, push them the way you push in this repo (your
   own rules for the commit, the push and any PR comment). The message names each finding and comment (f1, c812)
   with its few words, so the session can write its note. It names no commit message and no git command.
2. **The push check takes a folded commit.** A push counts as reviewed before the push when
   `git diff <reviewed head> <new head>` has the patch id the review read, whatever the commits: a new commit on top,
   or the PR's commit amended and force-pushed. A force push with any other change (a newer base, other edits) is a
   recheck, as any other push is now.
3. **`push-fixes` writes nothing.** A session told before this release may still run it: it says to push the fixes
   its own way and that pr-watch checks the push; exit 0. One release later it goes.
4. **Auto-push's meaning:** on, your session is told to push; off, the fixes stay staged, "all agreed · ready to
   push", your session is not told (as now). The card after the push: "pushed 4a1b2c3 · fixed “Rename the amount field” and 1 handed change ›",
   once the watcher or the card's read sees the new head with the read patch id.
5. **Words:** DECISIONS.md ("Auto-fix pushes once everything is settled": the commit and push part replaced, "never
   a force push" gone, with the maintainer's words), docs, README and the tour where they say pr-watch commits or
   pushes.

6. **Replies go up with the push.** The maintainer, on the Post button: "why doesn't it auto reply? do we need
   another toggle?", then "yes" to: no new switch. With Auto-push on, once the push is seen, your session posts its
   drafted reply to each comment that push fixed, through the same path as Post (once, the timed-out guard, the
   comment answered at once); the message names that command. The line reads "fixed, pushed 4a1b2c3 · replied". A
   "not changed" reply keeps Post: a no to a teammate goes out only on your click. Off: Post as now. pr-watch never
   resolves a thread; your session follows its own rules. Replaces "your session never posts or resolves it itself" for fixed comments
   (DECISIONS.md, teammates' comments).

No personal or company strings: the code and the message never name ticket-workflow or a commit style.

## Out of scope

PRs of yours built on this one: whatever moves them today (your session's own rule, or Auto-rebase moving the PRs
built on a rebased one) is unchanged.

## Tests

- An amended commit, force-pushed, whose diff from the reviewed head has the read patch id: the review moves to the
  new head with no pass, the findings are done, the card says "pushed <sha> · fixed" and what, in words.
- The same force push with one more changed line: a recheck.
- A new commit on top with the read patch id: still reviewed before the push.
- The message your session gets names the findings and comments and no commit message or git command; it is sent
  once per read work, and not while a hold stands.
- `push-fixes` writes nothing: no commit, no push, exit 0, its line says to push your own way.
- With Auto-push on, after the push is seen, the message tells your session to post the replies of the fixed comments
  through Post's path; the line reads "fixed, pushed <sha> · replied"; a "not changed" reply is not in the message and
  keeps Post; with Auto-push off nothing changes.
