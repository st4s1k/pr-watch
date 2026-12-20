## The status comment

With Finish in Jira on, the story keeps one comment in Jira, the status of its work: a task with no story is its own
story. PR Watch posts it at your first ready PR, with the table, Waiting on and For QA. You add Summary, Differs from the
ticket and Not changed when PR Watch says your PR is ready for review: write them to `$WORK/status-comment.md`, which starts
with `#### Status`, and run `ticket-workflow jira comment <story> $WORK/status-comment.md`. PR Watch puts them into the one comment, never a
second, and prints its id. A story with subtasks in several repos has one session per repo: all edit this one comment. A section
you send replaces the one that is there, so read it first and keep the other session's lines. Keep the
id in `$WORK/notes.md` ("Status comment: <id>"). Edit it with `--update <id>`. A Jira file is Markdown: `ticket-workflow jira` refuses Jira wiki markup (`# ` lists, `{{code}}`, `[text|url]`) and names the Markdown to write. Without an id in your notes, find it
among the story's comments (`ticket-workflow jira text <story>` prints each comment's id): the one headed "Status" posted by
your user.

It starts with the heading `#### Status`, then its parts, each a `####` heading:

- **Summary**: what the story delivers, in two or three lines.
- **Pull requests**, PR Watch's: a table, Subtask | What | Pull request | State ("Open", "Merged (<sha>)"). One row per PR. The
  Pull request cell holds the PR's `<repo>#<number>` as its text, linked to the PR:
  `[orders#207](https://github.com/acme/orders/pull/207)`.
- **Differs from the ticket**: each acceptance criterion built otherwise: what the ticket says, what was built, who
  asked for it: the ticket, the story, the spec only, or nobody. A decision is cited by its link (the Slack thread,
  the Jira comment), never a name and a date alone. "Nothing" when it does not differ.
- **Not changed**: what the ticket names and you left alone, and why.
- **Waiting on**: what must happen first that PR Watch cannot see: another team, an environment, a decision. PR Watch
  writes the rest by itself: the reviews, the open subtasks, main's run. "Nothing." when you have none.
- **For QA**, PR Watch's until the last merge: always there. At the first PR it is exactly "No: not yet": PR Watch reads that line as "not written yet"
  and asks your user, so the session of the story's last merge replaces it ("After the merge"); an earlier session leaves it as it is. Then the steps once something can be tested.

Two rules: read it again just before each edit, as another session may have changed it; edit only your PR's row and
the lines about your change, and leave another session's row as it is. Your row: write it as one markdown table row to
`$WORK/row.md` and run `ticket-workflow jira row <story> <repo#number> $WORK/row.md`: PR Watch changes only that PR's row in
place (smart links, mentions and other rows stay; no row for the PR adds one). A line about your change: write the new line to
`$WORK/line.md` and run `ticket-workflow jira line <story> "<heading>" "<words of the old line>" $WORK/line.md`: PR Watch changes the one
line under that heading that holds the words (none or several: it refuses, give more of the line); a line that is no
longer true goes with `ticket-workflow jira line <story> "<heading>" "<words of the old line>" --remove` (a section left with no line
reads "Nothing."). A row that is no longer true goes with
`ticket-workflow jira row <story> <repo#number> --remove`. PR Watch keeps the State of each row true by itself, and the reviews,
subtasks and main's run under Waiting on: leave them. With words of your own in a State cell, it leaves that cell. Never rebuild the comment from an export. Write it by the writing-std skill: every PR and ticket named
in it is a link, at each mention. With Finish in Jira off, post and edit nothing.

When PR Watch tells you "<NEW> is created" for your ask, put it in the status comment's Waiting on, and go on.

## After the merge

PR Watch's message "<KEY>'s PR #<n> merged" starts this, only with Finish in Jira on. Do the steps in order, then say
done. A story has one QA note, and only the session of its last merge writes it: step 2 runs only
when the message says "the last merge of the story". Any other merge says the note is not yours: edit no row,
leave For QA as it is, run no `ticket-workflow jira qa` and give `step $KEY done` no `--words` (both refuse). Why: on 2026-11-12, the maintainer kept one QA note per story.

1. **The PR's description made true.** `ticket-workflow pr-edit <repo#number> --body-file <file>`: no line left waiting on something done
   (such as "CI runs once #197 merges"), and the tests line names the PR's own CI run. Do the same for each of your
   PRs of the ticket that merged. Write the file with the Write tool or a quoted heredoc (`<<'EOF'`), never `echo -e`
   or `printf`: they turn `\u0000` into a real NUL. If PR Watch's answer says the description differs at a line, fix it.
2. **The QA call** (only when the message says this merge is the story's last). The note covers every subtask the
   message lists, not only your change. Can a tester see anything? Test code, build or docs only: nothing, so the note is "No: <why>", and the why is never "not yet". Else
   numbered steps, with real values, what to expect at each step, and where it runs: dev, once the run on main for the
   merge commit passed. Write it to `$WORK/qa.md`. A query you cannot run in dev here still goes in the steps, as
   written from the code, with "Not run in dev" on its step. Never write "No steps yet" in its place, and never values you did not see.
3. **No move.** PR Watch moves the ticket itself (Settings › Tickets › Jira moves): you move nothing in Jira.
4. **A question** someone left in a Jira comment on your ticket: answer it in the thread (rule 6's reply), by the
   writing-std skill.
5. **Done.** At the story's last merge `ticket-workflow step $KEY done --words $WORK/qa.md`: PR Watch puts the note
   under For QA in the story's one status comment, replacing that whole part, leaves the rest as it is, and prints its
   link. A subtask's steps go into the story's comment, never a comment of their own. Without the file it is refused
   while For QA says "No: not yet"; `--words none` says you changed nothing there. Any other merge: `ticket-workflow step $KEY done`. To
   change the note later: `ticket-workflow jira qa $KEY <file>`. PR Watch's row then says what its move did ("Moved to Closed", or the question
   to move it), and the story's next subtask may start. Your last message names each query marked "Not run in dev",
   so your user can run it.
