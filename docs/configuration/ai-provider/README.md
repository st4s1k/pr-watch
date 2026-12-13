# Settings → AI provider

Which assistant runs PR Watch's sessions, which one each kind of work goes to, and its skills. Also holds your
instructions for PR Watch's sessions on your tickets. PR Watch's own sessions need only Review skills. Back to
[Configuration](../README.md) or the [README](../../../README.md).

Open Settings from the top bar gear button and pick **AI provider**.

The top of the section shows **Claude Code** and, when `agy` is installed, **Antigravity**. When signed in, Claude
Code shows your account email and plan, and Antigravity shows **Signed in**. When signed out, a row shows the
reason and **Sign in**, which runs the sign-in flow under the row (or **Try again** if it fails).

### Sessions run on

Picks the default CLI for new sessions (**Claude Code** or **Antigravity**). When only one provider is signed in,
that provider runs new sessions without a pick. A running session keeps the program it started on.

Key `sessions.cli`, default `claude` (`claude` or `agy`).

### Rules

Shown when both providers are signed in, or once a rule exists. Each rule picks one session kind, then the provider,
model, and effort to use.

The nine kinds PR Watch starts are `review`, `fix`, `conflict`, `check`, `plan`, `build`, `local`, `chat`, and `watch`.
Each kind has at most one rule. Any kind without a rule runs on the default provider.

Key `sessions.provider_rules`.

### When usage runs out, go on with the other provider

Shown when both providers are signed in, on by default. When one provider hits a usage limit, new sessions start on the
other signed-in provider. Running sessions hand over with the task, where the work stands, and the last turns.

Key `sessions.usage_fallback`, default `true`.

When Claude Code is not an active provider, PR Watch hides the Claude-only rows and **Start in my session**.
Those rows are **Show waiting PRs when you start Claude**, **Ticket-workflow skill**, and **Permission rules**.

### Review skills

The skills Claude reviews, fixes and rebases with, such as `prw-pr-review`. **How it works** shows each one's steps.
On puts them in `~/.claude/skills` as your copy. Your edits stay, and an update merges them with the release's. Off
takes them out of `~/.claude/skills` and keeps your copy with its edits.

PR Watch's own sessions load them too, so keep this on while it reviews, fixes or builds for you
([Reviews](../reviews/README.md)). In a terminal: `ticket-workflow install --skills`.

### Show waiting PRs when you start Claude

A Claude session you open in a clone of a watched repo starts with the list of PRs waiting for you, so you can say
"review the first one". On the branch of a PR of yours whose own Auto-fix is on, it is told the PR's open findings
once, at its start or its next prompt, unless pr-watch told it already or another session is the PR's ticket's
([My PRs](../../using/my-prs/README.md#findings-reach-your-session-by-themselves-pr-by-pr)).
Nothing is written in the repo: one hook in `~/.claude/settings.json`, at a session's start and at each prompt, finds
the repo by its GitHub address and the PR by the branch. More in [Reviews](../../reviews/README.md#the-list-of-waiting-prs-in-your-sessions).

Key `session_list`, default `false`.

### Ticket-workflow skill

Claude takes a Jira ticket from plan to merge in your own session. On installs PR Watch's `prw-ticket-workflow` as
your copy. Your own `ticket-workflow` skill holds the team rules (`TEAM.md`); PR Watch writes a small one when you
have none, then never changes it. Off removes `prw-ticket-workflow`. More in
[The ticket-workflow skill](../../using/ticket-workflow/README.md).

### Your instructions

In the **Advanced** fold. Your own rules on top of PR Watch's own skill, `prw-pr-implement`, which always runs when
PR Watch's session plans and builds one of your tickets. A plain list: where it applies (**Every repo**, or one
repo), its kind, what it is, **Edit** and **Remove**. Each change counts at once, so there is no **Save**. **Remove** asks
first. It cannot be undone, and a text instruction's file is deleted.

- **Add a file**: a path on your Mac, from `/` or `~/`, such as `~/Notes/coding-rules.md`. It is read again at each
  start, so an edit counts from the next one.
- **Add a skill**: one installed in `~/.claude/skills`, such as `ticket-workflow`. The session uses it only as
  checks, such as code and test style, scope and one commit. Its own steps, folders and other sessions do not apply.
  Where it says otherwise, `prw-pr-implement`'s step holds: the plan and its stop, the questions to you, the branch, the
  push, the PR and Jira. So a skill that says "never push" still gets you a PR.
- **Add text**: rules you write here. Each text is kept as a file of its own in `<state folder>/instructions/`, never
  in `config.json`. A text says who reads it: every session that reads your instructions, or only the story's session
  (the private reviews and fix sessions then leave it out).

The order: every repo's come first, then the repo's own, each in the list's order. Where two differ, the later one
wins, so a repo's own rules win. All three win over `prw-pr-implement` where they differ: the branch's name, the
commits, the PR's title and description, the scope, the order of the work and what to check. A skill you add is in
the session's context from its first message, with the code and test skills it points to; no session has to
remember to call it. One exception: where a skill says to ask or wait for your word and a switch of PR Watch's is
on for that step (Build by itself, Merge, a Jira move set to by itself), the switch wins. With the switch off, the
session asks on the ticket's row. At each start PR Watch writes your instructions to `instructions.md` in the
ticket's folder, and the session reads that file first.

A repo you no longer watch shows grey: its instructions apply to no start until you watch it again. A file or
skill that is gone shows red on the list. It also stops the start: the ticket's row says *"Could not start:
your rules file is gone: ~/Notes/coding-rules.md"*, with **Start** to try again.

Only PR Watch's limits stand above them. Whatever they say, a guard refuses a merge, a push to main or to another
branch, a write in your own checkout and a write to Jira; a step it refuses is left out.

Kept in `<state folder>/instructions/list.json`.
Each change is a line in `logs/settings.log`, shown in Activity.

### Permission rules

In the **Advanced** fold. Only for Claude in auto mode (it acts without asking you). The rule names PR Watch's `prw`
by its full path. A command that starts with that path runs without a question, so Claude can install PR Watch or
change its switches for you. The PR Watch window and the reviews do not need it.
**Add them for me** puts the rule in `permissions.allow` in `~/.claude/settings.json`, after a backup of the file in
PR Watch's state folder. The rule's line is shown, so you can select and copy it. A second press adds nothing.

Not in `config.json`: they go to Claude Code's own settings.
