"""The words PR Watch's message to a ticket's session adds for a teammate's comment, a comment after the merge and a
change handed over (bin/devtell.py builds the message from them and the other templates)."""

TEAMMATE = ("A message \"on GitHub\" is a teammate's comment on the PR, not one of the review's findings: do what it "
            "asks in this checkout, run the repo's tests and stage what you changed (git add); {ends} Then say what "
            "you did with each comment, one command each: {command} <c-id> fixed|\"your call\"|\"not changed\" "
            "\"<why, one line>\" [--reply \"<your reply to the teammate>\"]. fixed: changed and staged; say where it "
            "is with --folder <your worktree> or --diff <file> (with neither: the folder the command runs in), the "
            "only place the review reads; your call: only your user can decide it (say why); not changed: say why. A "
            "--reply shows under the comment on the My PRs card, with Post, until a reply of yours is on GitHub. "
            "{threads}{post}")
# a comment that came after the PR merged (ABC-1, 2026-10-29): ask your user first, change nothing
AFTER_MERGE = ("\n{branch} is merged: this comment came after the merge. Inside the ticket: change nothing, ask for no "
               "ticket and reply in no thread yet; run `$CTL question <KEY>` naming the comments, with the choices "
               "\"New PR on <KEY>\" and \"New ticket\". Outside the ticket: `$CTL ticket-needed`, no question.")
# a change the ticket's session handed you (bin/handed/): what to do with it and the command that says it is done
HANDED = ("A message that \"hands you a change\" comes from the ticket's session through PR Watch, not from the review: "
          "make the change in this checkout, run the repo's tests and stage it (git add); {ends} Then say it is done, "
          "one command each: {command} <h-id> \"<what you did, one line>\" [--folder <your worktree> | --diff "
          "<file>]: the review reads it there, and it shows as done on the My PRs card.")
# the replies you drafted; True: the PR's Auto-push on, PR Watch posts a fix's right after its own push
POSTS = {False: "",
         True: " PR Watch posts the replies you drafted to the comments it fixed once its push is made."}
