# Settings → AI provider

Which assistant runs PR Watch's sessions, which one each kind of work goes to, and its skills. Also holds your
instructions for PR Watch's sessions on your tickets. PR Watch's own sessions need only Review skills. Back to
[Configuration](../README.md) or the [README](../../../README.md).

Open Settings from the top bar gear button and pick **AI provider**.

The top of the section shows **Claude Code** and **Antigravity** (which says `agy is not installed` when `agy` is missing). When signed in, Claude
Code shows your account email and plan, and Antigravity shows **Signed in**. When signed out, a row shows the
reason and **Sign in**, which runs the sign-in flow under the row (or **Try again** if it fails).

### Sessions run on

Picks the default CLI for new sessions (**Claude Code** or **Antigravity**). When only one provider is signed in,
that provider runs new sessions without a pick. A running session keeps the program it started on.

Key `sessions.cli`, default `claude` (`claude` or `agy`).

### Rules

Shown when both providers are signed in, or once a rule exists. Each rule picks one session kind, then the provider,
model, and effort to use. When a rule uses Antigravity with an Orchestrator model, an **Executor** column lets you pick
the executor model. It defaults to Gemini Hydrogen.

The nine kinds PR Watch starts are `review`, `fix`, `conflict`, `check`, `plan`, `build`, `local`, `chat`, and `watch`.
Each kind has at most one rule. Any kind without a rule runs on the default provider.

A rule in `config.json` that PR Watch cannot read is not used. An amber line says how many there are, and your next
change to the rules takes them out of the file.

Key `sessions.provider_rules`.

### When usage runs out, go on with the other provider

Shown when both providers are signed in, on by default. When one provider hits a usage limit, new sessions start on the
other signed-in provider. Running sessions hand over with the task, where the work stands, and the last turns.

Key `sessions.usage_fallback`, default `true`.

### Use Google AI credits when quota runs out

Shown when Antigravity is available or used, off by default. Turn it on to let Antigravity sessions spend your Google
AI credits after subscription quota ends. PR Watch passes this per session and never edits
`~/.gemini/antigravity-cli/settings.json`.

Key `sessions.agy_use_credits`, default `false` (off).

When Claude Code is not an active provider, PR Watch hides the Claude-only rows and **Start in my session**.
Those rows are **Show waiting PRs when you start Claude**, **Ticket-workflow skill**, and **Permission rules**.

### Review skills

The skills Claude reviews, fixes and rebases with, such as `prw-pr-review`. **How it works** shows each one's steps.
On puts them in `~/.claude/skills` as your copy. Your edits stay, and an update merges them with the release's. Off
takes them out of `~/.claude/skills` and keeps your copy with its edits.

PR Watch's own sessions load them too, so keep this on while it reviews, fixes, or builds for you ([Reviews](../../reviews/README.md)).

If `CLAUDE_CONFIG_DIR` is set, PR Watch writes skills, the waiting-PRs hook, and permission rules there instead of `~/.claude`. An app opened from the Dock does not read variables from your shell's start file, so it still uses `~/.claude`.

### Show waiting PRs when you start Claude

A Claude session you open in a clone of a watched repo starts with the list of PRs waiting for you, so you can say
"review the first one". On the branch of a PR of yours whose own Auto-fix is on, it is told the PR's open findings
once, at its start or its next prompt, unless pr-watch told it already or another session is the PR's ticket's
([My PRs](../../using/my-prs/README.md#findings-reach-your-session-by-themselves-pr-by-pr)).
Nothing is written in the repo: one hook in `~/.claude/settings.json`, at a session's start and at each prompt, finds
the repo by its GitHub address and the PR by the branch. More in [Reviews](../../reviews/README.md#the-list-of-waiting-prs-in-your-sessions).

Key `session_list`, default `false`.

### Ticket-workflow skill

PR Watch Plus only (hidden in base PR Watch). Claude takes a Jira ticket from plan to merge in your own session. On installs PR Watch's `prw-ticket-workflow` as
your copy. Your own `ticket-workflow` skill holds the team rules (`TEAM.md`); PR Watch writes a small one when you
have none, then never changes it. Off removes `prw-ticket-workflow`. More in
[The ticket-workflow skill](../../using/ticket-workflow/README.md).

### Your instructions

PR Watch Plus only (hidden in base PR Watch). On top of **AI provider**. Your own rules on top of PR Watch's own rules for planning and building one of your
tickets. Each row is an append of the plan and build step. A plain list: where it applies (**Every repo**, or one
repo), its kind, what it is, **Edit** and **Remove**. Adding or editing an instruction saves when you press **Save** in the editor. **Remove** asks
first. It cannot be undone, and a text instruction's file is deleted.

Text that is not saved yet, because the save failed or you opened another row, waits until you quit PR Watch. Its row says
**Not saved**, and **Edit** opens it again. A new instruction waits behind the link that adds its kind.

- **Add a file**: a path on your Mac, from `/` or `~/`, such as `~/Notes/coding-rules.md`. It is read again at each
  start, so an edit counts from the next one.
- **Add a skill**: one installed in `~/.claude/skills`, such as `ticket-workflow`. Its whole text is in the session
  from its first message. What a step must leave behind stays PR Watch's: the plan and its stop, the push, the PR and
  Jira. So a skill that says "never push" still gets you a PR.
- **Add text**: rules you write here. Each text is kept as a file of its own in `<state folder>/instructions/`, never
  in `config.json`. You pick where it applies and write the text.

The order: every repo's come first, then the repo's own, each in the list's order. Where two differ, the later one
wins, so a repo's own rules win. All three win over PR Watch's default where they differ: the branch's name, the
commits, the PR's title and description, the scope, the order of the work and what to check. Each session gets one
page at its start: PR Watch's start and end of its step, the step's main rules, then your pieces. No session has
to remember to call one. One exception: where a skill says to ask or wait for your word and a switch of PR Watch's is
on for that step (Build by itself, Merge, a Jira move set to by itself), the switch wins. With the switch off, the
session asks on the ticket's row.

A repo you no longer watch shows grey: its instructions apply to no start until you watch it again. A file or
skill that is gone shows red on the list. It also stops the start: the ticket's row says *"Could not start:
your layer is gone: file ~/Notes/coding-rules.md"*, with **Start** to try again.

When the list itself cannot be read, for example after an edit by hand that broke it, no session starts either. The
reason names the file. Add, Edit and Remove change nothing until the file is mended.

Only PR Watch's limits stand above them. Whatever they say, a guard refuses a merge, a push to main or to another
branch, a write in your own checkout and a write to Jira; a step it refuses is left out.

Kept in `<state folder>/instructions/list.json`.
Each change is a line in `logs/settings.log`, shown in Activity.

#### Learned rules

When a PR of yours merges or settles a fixed reviewer comment, PR Watch checks if the comment yields a reusable rule. It saves repo rules into `<state folder>/instructions/learned/` and loads them for Plan and build, Private review, and Fix. You can edit or remove learned rules here, undo any change in Activity, or approve moving a repo rule to **Every repo**.

### Permission rules

In the **Skills & hooks** fold, alongside review skills, the ticket-workflow skill, and waiting PRs. Only for Claude in auto mode, where Claude acts without asking you. The rules allow read-only `pr-watch` and `ticket-workflow` subcommands by their full paths, such as `read` and `cards`. Privileged subcommands still ask you outside guarded sessions. The PR Watch window and background reviews do not need them.
Press **Add them for me** to save these rules to `permissions.allow` in `~/.claude/settings.json`. It backs up the file in PR Watch's state folder first and removes older wildcard rules. You can also select and copy the rule lines. A second press adds nothing.

Not in `config.json`: they go to Claude Code's own settings.

### Model per kind

Folded under **AI provider**, showing 6 review and chat rows in base PR Watch and all 13 session kinds in PR Watch Plus (the other 7 rows are hidden in base PR Watch). Each provider keeps its own model and effort for every kind, and each row lists only the models and efforts that its provider can run. Antigravity rows set to an Orchestrator model also show an **Executor** pick beside **Effort**. It lists non-orchestrator Antigravity models and defaults to Gemini Hydrogen.

Press **Auto-pick** in the **Model per kind** header to fill suitable models and efforts for your active signed-in provider. PR Watch runs one short tool-less session against the provider's live model list and checks every pick before saving. It never changes your sign-ins, tokens, default provider, or fallback switch. After it updates your slots, a summary line shows an **Undo** button that puts your previous choices back in one click.

When you switch a kind to another provider, its saved values for the first provider stay and return when you switch back.

<details>
<summary>Default models, effort levels, and config keys</summary>

- **Full reviews, private first reviews, and ticket planning** use a strong model at high effort.
- **Rechecks, conflict passes, answering your session, local work, and chats** use a mid-tier model at medium effort.
- **Fixes** use a mid-tier model: `sonnet` at high effort on Claude Code, and medium effort on Antigravity.
- **Building a ticket** uses high effort. **Failing-check passes** use high effort on Claude Code, and `gemini-4-neon` at medium effort on Antigravity. **Description-only passes** use a light model at low effort.
- On Claude Code, defaults use `opus`, `sonnet`, and `haiku` at `high`, `medium`, or `low` effort. On Antigravity, defaults use `gemini-4-neon`, `gemini-4-hydrogen`, and `gemini-pro-orchestrator-neon` (for building a ticket).
- A recheck that turns into a full review keeps the recheck row's model and effort. **Chat (default for new chats)** sets what a new chat starts with before you pick a model in its message box.
- Key `auto_review.models.<provider>.<kind>` holds `{"model", "effort"}` for providers `claude` and `agy`, plus optional `"executor"` for Antigravity Orchestrator rows. The 13 kinds are `full`, `recheck`, `mine_first`, `mine_recheck`, `description`, `conflict`, `checks`, `channel`, `planning`, `building`, `local`, `chat`, and `fix`. An empty value falls back to that provider's default. Older keys `auto_review.model` and `auto_review.effort` stay for compatibility.

</details>
