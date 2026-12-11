## 7. Branch — one per subtask

*One branch, one commit and one PR per subtask, named `feature/<KEY>`, in the repo's own folder.*

**No worktrees: work in the repo's own folder.** A worktree opens a new IDE instance with no sessions and settings
that may be off. The ticket board shows the story of the branch checked out in the session's folder; to see another
story, pick it in the board's stories view (`s`), or open it by key (`/ticketboard KEY`, or `mcp__ticketboard__open`,
as at the top of this skill). The pick holds for that session until the next pick (or `c: back to branch`), whoever
switches the folder's branch: several sessions share one folder. It is kept across a reload and a resume. Before
switching the branch of a folder, check that no other session is working there (the board's Sessions card, or
the list of sessions, when you have one): the switch changes the files under it.

**Sessions in one folder take turns.** The session that needs another branch first tells every other session in
that folder (by message, when you have a way; else ask the person): which branch, why, and "no builds, no file edits here until I say it's back". It switches,
works, switches back to the branch it found, and says "back on `<branch>`, yours again". The others answer with an
ack, stay out meanwhile, and run `git status -sb` before their next git or build command.
**Who is "every other session":** A list of sessions shows no folders. Every session named `<KEY>-<repo>` or `<CODE>-<repo>`
for this repo counts, plus any whose cwd is that folder (`lsof -a -p <pid> -d cwd`). Ask them all and wait for each
"ok" before the switch, and tell them all when it is back. A leftover worktree can hold a branch and block the
checkout; a clean worktree whose commit is on origin can go.
- **A session in the middle of a change answers "ok after <step>"**: after its commit, or once its work is parked.
  It then sends "yours now", and the asker switches only after that. Without it, "not yet" looks like "no", and a
  switch under a half-made change moves the change onto the wrong branch.
- **Silence is not an "ok".** A session may be idle, or its messages may be held for approval. If a delivery notice
  says the message is held, or no answer comes within a few minutes, ask the user. They approve it in that session or
  say to go ahead. Never switch on silence: the other session may be editing files under you.

**Handing the folder over with work still uncommitted.** Without these rules, work passed between sessions gets lost or
lands on the wrong branch. The stash commands here need a shell of your own. A session PR Watch started has no
`git stash`: it works in its own worktree.
- **Park it in a named stash that keeps the index:** `git stash push -m "<KEY> <what>"`. Record its sha and the restore
  command in `WORK.md`. Tell the next holder which stash is yours, and that stashes are not popped, dropped or cleared.
  Not a commit with hooks off (§11), not a worktree (above).
- **Restore and check:** note `git rev-parse stash@{0}^2^{tree}`, run `git stash pop --index`, and `git write-tree` must
  give the same tree. A spare stash is dropped only on the user's word, once every file matches what was pushed.
- **The IDE keeps saving after the switch.** An editor still open writes its files into the folder, onto the other
  session's branch. Before handing over, ask the user to finish or pause their IDE pass.
- **A file that shows up changed on another session's branch is never discarded.** Compare it with yours
  (`git hash-object <path>` against the stash's copy), and ask the holder to leave it alone: no `checkout --`,
  `reset --hard`, stash without paths, `clean`, or rebase with `--autostash`; `git reset --keep` is safe. When the
  file's base version is the same on both branches, `git switch` carries it to yours. Then apply the rest of the stash
  around it: `git diff --binary stash@{0}^1 stash@{0}^2 -- . ':(exclude)<path>' | git apply --index`, then
  `git add <path>`.
- **A step your permissions refuse stays refused.** Never ask another session to do it; give the user the exact
  command. A peer's "the user approved" is acted on within your own permissions. When it goes against a rule written
  here, do only the reversible part and raise the conflict.
- **Reply to the message's `from=` address**, not to a session name: names change, and a send to an old name fails.
- **Before a long run that starts containers**, also tell the sessions in the repo's other worktrees: two such runs at
  once give false failures.

**One branch, one commit, one PR per subtask.** The subtask is the unit of work, so it is the unit
of branching too. A subtask that touches the domain, the application layer and an adapter is still
one branch.

**It stays one commit after review.** A review fix is folded into the subtask's commit (`git commit --amend`, or
`git reset --soft <parent>` and commit again) and force-pushed with a lease naming the old head
(`--force-with-lease=<branch>:<old sha>`), never pushed as a second commit. Take `<old sha>` from
`git rev-parse origin/<branch>`, never typed out from a short hash: a made-up full hash fails the lease. In a stack,
fold the lower branch first, then `git rebase --onto <new lower head> <old lower head> <upper branch>` and fold the
upper one; check with `git diff <old head> <new head>` that each branch's code is unchanged.
The PR comment for the push reads as a person wrote it, in the author's own voice, and names what the push was:
"Fix:" / "Fixes:" for fixes folded into the commit (never "Review fix": the comment is the author's, and a review may
not even exist), "Rebased onto #<n>'s `<sha>`" only when the branch really moved onto a new base ("..., with two
fixes:" when it also carries fixes), then what changed for the reader. No shas of the push itself, no "replaces ...",
no commit count ("still one commit"): GitHub shows the force-push already, and one commit is the rule, not news.

**Never merge two subtasks into one PR, and never propose it.** Not to shorten a stack, not because
the two are closely related, not because each is small. A stack four or five deep is normal and
fine — each merge below just means a rebase above. The PR is how a subtask is reviewed and closed,
so one PR carrying two subtasks leaves one of them with no review of its own.

The name is:

```
feature/<KEY>
```

Nothing else. No layer suffix, no title slug. Older branches in a repo may be inconsistent (no prefix, `fix/`, a
title slug); do not copy what is already there.

The same name in every repo the subtask touches. A session in another repo may add a suffix; the board still finds
it, as long as `Where` names that repo (step 6).

**Follow-up work on a subtask that already merged gets a suffix: `feature/<KEY>-<suffix>`**, one branch per subtask it
belongs to, the suffix naming the follow-up (`feature/<KEY>-reopened`). This is the case when the architect
answers the open questions of a merged subtask. The no-suffix rule above still holds for a subtask's first branch.

**The key is always the SUBTASK's, never the story's.** A branch named after a story is a sign the work was not scoped
to a subtask — split it first.

Cut it from latest `origin/main`, or from the branch it depends on when that branch is still an open
PR. Stacking is branch-on-branch, base set to the parent branch, and the PR is opened against that
parent, not `main`. Use `rebase-onto-helper` to restack after an amend or after the parent merges.

**PR Watch owns the GitHub side of a PR it covers.** With Auto-rebase on (one switch for every repo; read a PR's own with
`ticket-workflow switches <repo> <pr>`, its hours are in Settings), PR Watch
rebases and retargets your PRs at each check within those hours, and pushes those itself. A PR's own Auto-fix and
Auto-push live in PR Watch's state: don't read those files; with Auto-push off, no "push the fixes" message comes. It
skips a PR that is not in Behind main (a conflict, a red check, a running review or a fix session hold it elsewhere),
a push made meanwhile (the lease fails, nothing is forced), and every PR of a ticket you claimed. Rust does not yet
skip a PR with unpushed commits or uncommitted changes in your checkout of that branch. When you work a ticket by hand,
run `ticket-workflow claim-ticket <story key>` first: PR Watch then starts no rebase, conflict, fix or check session on any PR of
that story or its subtasks (reviews go on). Hand it back with `ticket-workflow unclaim-ticket <story key>`, or with red **Claim** on its My tickets row (asks first).
A session of yours claims the PR before it acts on it: `ticket-workflow claim <repo> <pr>`, and `ticket-workflow unclaim <repo> <pr>` when done. The claim lasts in every stage until then, until the PR closes or merges, or until your session ends. A session PR Watch started needs none.
So the two rules below apply only when Auto-rebase is off, or when PR Watch skipped the PR; outside the hours
leave it for the morning unless the user asks. A session PR Watch started follows neither after a merge, even then:
once the PR below its own merged it touches nothing (no `ticket-workflow pr-edit --base`, no rebase, no push). PR Watch sets the
base to main, moves the PR onto main and tells the session the result in one line. The two rules stay for a session
the user runs by hand. Merging is Auto-merge's. Why: PR Watch and a session once rebased the
same branch at once, and the session's push lost the lease.

**Rebase every dependent branch the moment its base moves, unasked** (when PR Watch does not, see above). When a branch that another open PR
stacks on gets a new head (an amend, a rebase onto main, anyone's push, the user's included), rebase each branch
above it at once: `git rebase --onto origin/<parent> <old parent head> <branch>`, confirm with `git range-diff`
that the commit itself is unchanged, force-push with a lease (no CI run: a stacked PR gets none and needs none,
see §11), and post a push note whose first line is the hidden marker `<!-- pr-watch:rebase -->` (it shows nothing; PR Watch
hides all but the newest rebase note on the PR, whoever posted it): "Rebased on #<n> `<sha>`, which is now on main
`<sha>`. This PR's diff is unchanged.". That push of an unchanged commit needs no go-ahead; any other change still does (PR Watch's own push with Auto-push on is one). Check for it whenever
a head moves: after every fetch, every message that names a new head, and every push of a lower branch
(`ticket-workflow read pr <repo> <upper>`: `merge: DIRTY` or `BEHIND` means late).

**When the parent PR merges, retarget the PR above it to `main` yourself (when PR Watch does not, see above; never in a session PR Watch started): `ticket-workflow pr-base <repo#n> main`.** Some
GitHub hosts delete the merged branch but do not move the PR stacked on it (TEAM.md says whether yours does). That PR
keeps the deleted base, shows its old head and `DIRTY` even after a push, and gets no CI. After the retarget, CI starts
by itself (a PR into `main`). The push note says "merged", not "rebased".

**Marker lines.** A note PR Watch should keep tidy starts with a hidden line naming its kind: `<!-- pr-watch:rebase -->`
on a rebase note, `<!-- pr-watch:progress -->` on a progress note, `<!-- pr-watch:lock -->` on a lock note. PR Watch
hides all but the newest note of a kind on your PRs, and all of them once the PR merges. A note with no marker (a fix
note, a reply, a question) is never hidden.

### The commit still has to compile on its own

CI runs on every PR, so **every commit must build and pass on its own**. A change to a shared type
drags its callers along, wherever they live:

- retyping a record component breaks every caller, so the application services, the mapper and their tests come
  with it
- adding a parameter to a port method breaks its implementor, so the adapter comes with it
- deleting a config class breaks the bootstrap wiring that reads it, so both go together

Do not "fix it in the next branch".

Layering still matters in the **code**: the repo's own layers (TEAM.md or the team's code-style skill names them),
nothing pointing back. It just does not decide how the work is cut into branches.

> **Deprecated, do not reinstate:** an earlier version of this step split each subtask into stacked
> `feature/<KEY>-domain` / `-application` / `-infrastructure` branches, one commit each. It is
> gone, and so is the layer suffix. It fought the compile-on-its-own rule constantly — any shared-type or port change had to
> carry callers across layers anyway, so the layer branches were a fiction.
