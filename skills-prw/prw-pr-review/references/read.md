# Step 3: read the ticket, then the whole files

Read before step 3 of SKILL.md.

## 3. Read the ticket, then the whole files

Use the `jira-ticket` skill for the ticket and its parent. The ticket is the key the PR's branch, title or description names
(`pr-watch read pr <repo> <pr>`). Sub-task descriptions usually export
empty; scope comes from the parent story's ACs. Never infer an AC from a PR title. If Jira is
unreachable, say so in the record and mark verdicts unknown.

**No key, or one Jira does not know: search before you say there is no ticket.** That is when the PR names no key,
or `pr-watch jira fetch` says Jira does not know the one it names. Run `pr-watch jira search <word>` for each ticket-like
word in the branch, the title and the description: a key-shaped word like `OPR-068`, or a word after "ticket",
"issue" or "task".

- One match: that is the ticket. Read it, and name it in the review with the word that found it ("Reviewed against
  OPS-412, found by searching Jira for OPR-068").
- Several matches: list them in the review (key, status, summary) and review against the description.
- No match, or no such word: there is no ticket to read, step 2 is skipped and the review is against the description.

Why: a review asked an author to name the ticket or close the PR, because the word the PR named was no Jira key,
though a ticket held it in its text. The maintainer, 2026-11-26: "the session could have search for that word in
jira and found a ticket".

Read whole files at PR head, never just the diff, and diff three-dot — two-dot lies when the branch
is behind `main`:

```bash
git fetch origin "$BRANCH" --quiet
git show "origin/$BRANCH:$PATH_IN_REPO"
git diff "origin/main...origin/$BRANCH" -- "$PATH_IN_REPO"
```

The reference repos (`pr-watch config reference_repos`: for example an architecture repo with ADRs and
per-domain docs, and a platform library — read the source) are the authorities on contracts and on
what a shared library actually does. Sibling services are the authority on house convention.

**Read the reference repos at their latest main, and only through `pr-watch read refs`.** Why: a platform library
checkout was found 3 days behind GitHub, so a review would have taken old code for the truth; and those
folders may hold the person's own work, so the review never pulls, checks out, resets or edits there.
Fetch them once at the start of the pass, right after the lock; every read then goes to
`origin/<default branch>` at the commit that fetch recorded (where to look: the `check-reference` skill):

```bash
pr-watch read refs sync                                # git fetch each one: "<repo>: main at <sha>", or why it failed
pr-watch read refs ls <repo> [<dir>]                     # a folder's names
pr-watch read refs grep [-i] <pattern> [<repo>] [-- <path>...]   # <repo>:<path>:<line>:<text>
pr-watch read refs show <repo> <path>                    # one file
pr-watch read refs permalink <repo> <path> [<line>|<a>-<b>]   # the link for a comment, at the commit read
```

Never `cat`, `Read` or `grep` those folders themselves: they hold the checked-out branch and its local edits.
**A fetch that failed** (exit 1; its line says why): go on with what is there, write it in the record's
Scope ("platform: fetch failed (<why>); read main at def5678 as of 2026-09-23 10:01 UTC"), and end every
finding that rests on that repo with "(platform as of 2026-09-23 10:01 UTC)", in the comment and in the record.

**What the version the repo pins really ships: its files in a package cache, through `pr-watch libfile`.** Why: the
reference repos are read at their latest main, so they cannot answer for an older version the repo pins (1.6.0 when
main is 1.9); a review was refused `unzip -p` on that jar and could not confirm its point (2026-10-08), and a repo in
another language has no jar. Find the jar or the folder in the cache of the repo's tool: Maven's
`~/.m2/repository` or Gradle's `~/.gradle/caches/modules-2` (jars), NuGet's `~/.nuget/packages`, this checkout's
`node_modules` (npm, yarn, pnpm) or `.venv/lib` (Python), `~/go/pkg/mod` (Go) or `~/.cargo/registry/src` (Cargo). Search
a cache with `libfile`, never a raw `find` or `grep` there: it is refused. Then:

```bash
pr-watch libfile <jar|folder>                  # its entries (a folder's files), one per line
pr-watch libfile <jar|folder> META-INF/        # the entries under a folder
pr-watch libfile <jar|folder> <entry>          # one entry's text
pr-watch libfile <file>                        # a file's text
pr-watch libfile <cache|folder> --find <name>   # folders, files and jar entries whose name holds <name>, under one cache or folder
pr-watch libfile <cache|folder> --grep <text> [--include <glob>]   # files whose text holds <text>
```

It reads only inside those caches; no `unzip`: it is not on the list.

**Write the questions the change must answer, once you have the ticket and the diff.** One question per acceptance
criterion and per explicit ask of the ticket (its source: "AC 1", "ticket", a requirement's name), then the change's
own (source "the change": what the diff touches that the ticket does not name), then the standing ones (source
"always": CI on this head, earlier comments answered). Each is a plain yes-or-no sentence. They stay with you and in
`WORK.md`; none goes on the PR.

The last question is the merge question, with the source "merge". Its words are "In good conscience, would a reviewer
of this repo let this head merge now?". Ask it here with the others. Answer it last, just before the verdict, as `references/find.md` says
under "The merge question".

### Spec check

The first of the review's two checks asks whether the PR does what the ticket asked, no more and no less.

- Each finding quotes the ticket line it fails, and says which criterion it is. A finding with no ticket line is
  not a spec finding.
- The check ends with a list of what the PR adds that the ticket never asked for. One line each, with the file.
- It is never mixed with the Standards check (step 4). The record keeps each under its own head.
