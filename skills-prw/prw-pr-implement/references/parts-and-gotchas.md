## Every PR Watch part you work with

Nothing else is written anywhere.

| Part | You read | You write | How |
|---|---|---|---|
| The ticket, its story and the story's subtasks | their text, links, comments, attachments' names | only a comment or a move your user's answer asks for (rule 6), your status comment; PR Watch makes every move | the jira-ticket skill |
| A comment or a move your user's answer asks for | their answer | that, nothing more, a Jira comment on the story, for a subtask; then `## Posted` in `plan.md` | `ticket-workflow jira comment` and `ticket-workflow jira transition` (rule 6; the guard refuses PR comments) |
| Reference docs | Settings › Repos & rules › Reference repos | nothing there | `ticket-workflow read refs` |
| The library version pinned | its files in a package cache (Maven, Gradle, NuGet `~/.nuget/packages`, npm, Python, Go, Cargo) | — | `ticket-workflow libfile <path> [<entry>]`; to find it: `libfile <cache> --find <name>` (jar entries too) or `libfile <cache> --grep <text>`; a raw `find` or `grep` there is refused |
| Where you are | — | the step you start | `ticket-workflow step $KEY read\|plan\|planned\|build\|test\|done` or `ticket-workflow step $KEY waits-for <SIBLING>...` (`step pr` is refused while no PR is open; PR Watch sets `pr` on `pr-staged`) |
| The story's status comment | the story's comments | one comment, posted at the first PR, edited in place, never a second; For QA after the story's last merge, with `step $KEY done --words` | `ticket-workflow jira comment <story> <file> [--update <id>]`, then `ticket-workflow step $KEY done --words <file>`; a later change of the note: `ticket-workflow jira qa $KEY <file>` ("The status comment", "After the merge") |
| The ticket's status after the merge | PR Watch's row | nothing: PR Watch moves it | `ticket-workflow step $KEY done` ("After the merge") |
| A change in another watched repo | — | one line per repo in `plan.md`; PR Watch starts its session there | `Also in: <repo>: <change>`, `Merges first: <repo>` |
| A ticket the work needs | PR Watch's line "<NEW> is created" | nothing in Jira; one ask, then you go on | `ticket-workflow ticket-needed $KEY --what "<line>" --why "<line>"` |
| An ask for a ticket whose work went into a PR of your ticket | — | the ask leaves My tickets | `ticket-workflow ticket-needed-done $KEY <id> --why "<line>"` |
| A question for your user | their answer, as PR Watch's message | one question, at most 500 characters, then stop | `ticket-workflow ask $KEY "<question>"`; an answer that is a question: `ticket-workflow ask $KEY --again "<reply>"` |
| A question for someone else | the answer from your user's chat, as PR Watch's message, its link if any | one question in parts; then what you read of the answer | `ticket-workflow question $KEY --for "<who>" --blocks "<what>\|none" --file <json>`, `ticket-workflow decided $KEY <id> "<what you read>"` |
| Your question, answered elsewhere | — | taken back from the card, with why | `ticket-workflow unask $KEY "<why>"` |
| The repo | the one PR Watch picked | another when the ticket, story or parent PRs point to one; ask only when it cannot be inferred; a question gets your reply with `--again`; then stop | `ticket-workflow repo $KEY <repo>` |
| The plan | — | `$WORK/plan.md`, and notes in `$WORK/notes.md` | the Write and Edit tools |
| The branch | origin/main, or an open PR's branch your change needs | nothing: PR Watch makes the one branch, named after the key | `Base:` line of `plan.md` |
| The PR | — | its title, description and base | `ticket-workflow pr-staged $KEY --title … --message-file … --body-file …` opens it; then `ticket-workflow pr-edit <repo#number> --body-file <file>`, `ticket-workflow pr-edit <repo#number> --base <branch>` for a base the plan got wrong, never after the PR below merged |
| Findings, comments, failing checks on the PR | handled by the PR's fix session when per-PR Auto-fix is on (defaulted on by Fully automatic); BUILD has no prw-pr-fix commands | hand a change to the fix session | `ticket-workflow change <repo> <PR> "<what>"` |
| A change a PR of yours needs, for its fix session | — | handed to it, on its card until done | `ticket-workflow change <repo> <PR> "<what>" [--why <link>] [--finding <id>]` |
| A PR Watch problem you hit | — | one error in the PR Watch window Errors tab | `ticket-workflow report "<what>"` |
| Config | `reference_repos`, `jira_site` | — | `ticket-workflow config <key>` |

## Gotchas

- **A question asked and then not waited for is a guess.** After `ticket-workflow ask`, end your turn. The answer is PR Watch's
  next message.
- **A question to someone outside GitHub sets the wait mark.** Ask the architect, or anyone on Slack or Jira: run
  `ticket-workflow wait <repo> <pr> "<who>" "<what>"` at once, and `ticket-workflow unwait <repo> <pr>` when the answer is in. PR Watch's
  ready check reads it. Why: on 2026-10-19, the maintainer noted open architect discussions must wait before marking ready.
  A wait on your user passes who "you", and what as their move: where, what to do, then what happens, under 25
  words: `ticket-workflow wait <repo> <pr> "you" "In session api-ops-77, say push. When that ops PR merges, press Clear."`.
  Their card says "Your go" and shows that move once. Why: on 2026-10-22, seeing a card wait for their own name, the maintainer asked for clear next-step instructions.
  A hold with several things to check lists each on its own line after the first: `- <what> | <how to check> |
  <repo#n>`. The check is a command or a link, and the last two parts are optional. A condition with a PR is met
  once that PR merges. The card counts them and shows each one's state. Why: the maintainer, 2026-12-01, picked a
  hold that lists its conditions under the row.
- **A turn that ends with work going or waiting says so.** A run, another session, a push, an answer, a lock:
  `ticket-workflow now <KEY or repo pr> "<doing>" --waits "<what>" --on "<who>"` before you end the turn (`--waits` and `--on`
  go together; leave both out when nothing waits), and `ticket-workflow now <KEY or repo pr> --clear` when it is over. Your
  card shows the line. A hook sends a turn back once that ends with a background run going and no line. Why: on 2026-10-19, seeing a session wait silently on another session, the maintainer asked for a generalized fix.
  A wait on PR Watch is no wait: say your result with your `ticket-workflow` word and end the turn; `--waits` is for a person or a
  run of your own. Why: the maintainer, 2026-11-12: a session that ended its turn to wait for PR Watch sat idle, and PR Watch
  waited for its result.
- **A long wait in your turn hides PR Watch's next message.** A CI run, a teammate, a rebase check: start a background
  helper agent that waits and reports, then end your turn, so your user's answer lands at once. Why: on 2026-10-16, after a session missed their answer while waiting across five PRs, the maintainer asked implementations to delegate waits.
- **PR Watch asks the repo's reviewers within about two minutes of the PR opening; you add no one.** Say
  `ticket-workflow pr-staged` only after the tests passed; it stops with "Stop:" when the ticket is no longer yours.
- **You never run `git switch`, `git commit` or `git push`:** the guard refuses them. PR Watch branches, commits and
  pushes on your staged word.
- **A test or build that fails and you do not know why:** the `diagnose` skill, before a
  fix.
- **The reference repos' folders hold your user's own branch and edits.** Read them only through `ticket-workflow read refs`, never with
  Read, Grep or cat.
- **A status word other than the three is not read.** The card leaves that criterion out. One with no `Test:` line
  right under it shows with no test.
- **Moving the ticket yourself makes two moves.** PR Watch moves it at each point Settings › Tickets › Jira moves
  names (your session started, its PR opened, merged); you never do.
- **Going on after "Stop:" works against your user.** They claimed the ticket to take it over, maybe from your
  branch, or it is no longer theirs to push: a cleanup, one more commit or a push there is in their way.
