# Step 3: read the ticket, then the whole files

Read before step 3 of SKILL.md.

## 3. Read the ticket, then the whole files

Use the `jira-ticket` skill for the ticket and its parent. The ticket is the key the PR's branch, title or description names
(`pr-watch read pr <repo> <pr>`). Sub-task descriptions usually export empty; scope comes from the parent story's ACs.
Never infer an AC from a PR title. If Jira is unreachable, say so in the record and mark verdicts unknown.

**No key, or one Jira does not know: search before you say there is no ticket.** Run `pr-watch jira search <word>` for
each ticket-like word in the branch, title or description (a key-shaped word like `SHP-768`, or a word after "ticket",
"issue" or "task").

- One match: read it and name it with the search word ("Reviewed against OPS-412, found by searching Jira for SHP-768").
- Several matches: list them (key, status, summary) and review against the description.
- No match, or no such word: skip step 2 and review against the description.

Read whole files at PR head, never just the diff. A review session's folder is not a git checkout and the guard refuses `git fetch`, so `git show` and `git diff` do not work there. Read the PR head and base code with `pr-watch`:

```bash
pr-watch read pr <repo> <pr> file <path>       # whole file at PR head
pr-watch read pr <repo> <pr> grep '<pattern>'  # search at PR head
pr-watch read pr <repo> <pr> diff [<line>]     # paged diff against base
pr-watch read code <repo> show <path>          # whole file on main
```

The reference repos (`pr-watch config reference_repos`) are the authorities on contracts and shared libraries. Sibling
services are the authority on house convention.

**Read the reference repos at their latest main, and only through `pr-watch read refs`.** Each read fetches
`origin/<default branch>` itself when the last fetch is older than 30 seconds (`check-reference` skill):

```bash
pr-watch read refs ls <repo> [<dir>]                     # a folder's names
pr-watch read refs grep [-i] <pattern> [<repo>] [-- <path>...]   # <repo>:<path>:<line>:<text>
pr-watch read refs show <repo> <path>                    # one file
pr-watch read refs permalink <repo> <path> [<line>|<a>-<b>]   # link at the commit read
```

Never `cat`, `Read` or `grep` those folders themselves: they may hold local edits. **A fetch that failed** (stderr
note): go on with what is there, record it in Scope ("platform: fetch failed (<why>); read main at def5678 as of
2026-09-23 10:01 UTC"), and tag findings resting on it "(platform as of 2026-09-23 10:01 UTC)" in comments and `WORK.md`.

**A repo the PR needs that is not a reference repo and not watched** (a library pinned at a commit, a service that consumes its
messages): `pr-watch read code <repo>[@<commit>] <pattern>` or `pr-watch read code <repo>[@<commit>] show <path>`. A bare name is
under the owner of your repos; `owner/repo` is any repo your token can read. Read it as a user of that repo, never as an authority on
contracts. Never write "not in this session's repos". When it cannot be read (exit 1), put its one reason line under "Not checked".

**What the pinned version ships: read its package cache through `pr-watch libfile`.** Caches: Maven (`~/.m2/repository`),
Gradle (`~/.gradle/caches/modules-2`), NuGet (`~/.nuget/packages`), `node_modules`, `.venv/lib`, `~/go/pkg/mod`,
`~/.cargo/registry/src`. Never run raw `find`, `grep` or `unzip` there.

```bash
pr-watch libfile <jar|folder>                  # its entries, one per line
pr-watch libfile <jar|folder> META-INF/        # entries under a folder
pr-watch libfile <jar|folder> <entry>          # one entry's text
pr-watch libfile <file>                        # a file's text
pr-watch libfile <cache|folder> --find <name>   # folders, files and jar entries matching <name>
pr-watch libfile <cache|folder> --grep <text> [--include <glob>]   # files matching <text>
```

It reads only inside those caches.

**Write the questions the change must answer, once you have the ticket and the diff.** One yes-or-no sentence per
acceptance criterion and explicit ticket ask (source: "AC 1", "ticket"), per extra diff concern (source: "the change"),
and standing checks (source: "always": CI on this head, earlier comments answered). Keep them in `WORK.md`, never on the
PR.

The last question is the merge question (source: "merge"): "In good conscience, would a reviewer of this repo let this
head merge now?" Ask it here; answer it last (`references/find.md`).

### Spec check

Asks whether the PR does what the ticket asked, no more and no less.

- Each finding quotes the ticket line it fails and names the criterion. No ticket line means not a spec finding.
- End with a one-line-per-file list of what the PR adds that the ticket never asked for.
- Never mix with the Standards check (step 4). Keep each under its own head in `WORK.md`.
