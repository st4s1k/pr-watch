# PR Watch runs on Claude Code and on Antigravity: the blast radius and the plan

Written 2026-12-04 by a planning agent of the dev chat. This file is a plan, not a build. Nothing in it is built
until an item says so.

It is written to stand alone. A person or an agent with only this file and the repo can go on with the work.

Words: "Claude Code" is the `claude` CLI. "agy" is the Antigravity CLI. "The app" is PR Watch (`crates/`).
"The devboard" is `dev/board-window` (the window and the queue runners, program `prw-dev`). "The ticketboard" is
`dev/ticketboard`.

How sure each fact is:

| Mark | Meaning |
|---|---|
| tested | The dev chat ran it on agy 1.5.24 on 2026-12-04. |
| help | It is in `agy --help` or a subcommand's help on agy 1.5.24. Not run. |
| docs | It is in Google's docs page for agy. Not run. |
| unknown | Nobody checked. Check it before a build relies on it. |

## 1. Goal and limits

The maintainer, 2026-12-04:

- "I want to be able to choose main model, as it is claude now, I want to be able to use antigravity, so not model but the cli, I wanna try gemini subdscription and see how well it works with the new models neon and so on"
- "that's just to see how it works, not sure it's permanent switch to antigravity, just want to support both"
- "make sure devboard and prwatch app both support new provider"
- "how do we adapt skills per stage / step? currently we use claude skills" and "and also there's ticketboard"
- "is there a specification that can be used by both?"
- "document all the blast radius of the compatibility migration as possible in case you run out of usage so that I'll be able to continue on agy, but you will have a good plan as well"

The goal:

| # | Goal |
|---|---|
| 1 | Every session the app starts can run on Claude Code or on agy. One pick in Settings chooses. |
| 2 | Every devboard job can run on either CLI. That means the runner stages, the background jobs and the dev chat. |
| 3 | The ticketboard's sessions can run on either CLI. |
| 4 | Skills, rules and agent files have one source. Each CLI gets its own copy, made by a command. |
| 5 | The maintainer can go on with this work by hand in agy when the Claude week runs out. |

The limits:

| Limit | Why |
|---|---|
| Claude Code stays the default. | The Google plan is a trial. The maintainer may not switch for good. |
| With Claude Code picked, nothing changes. | A trial must not break the daily work. Every part has a test that pins today's command. |
| No third CLI now. | The design leaves room: a CLI is one row of one table. Nobody builds a third row yet. |
| A session keeps the CLI it started on. | A resume, an update restart and a Build it restart read the CLI from the session's record. |
| The maintainer's own agy settings are never written. | `~/.gemini/antigravity-cli/settings.json` is theirs. |
| No hook file goes into a tracked path of a user's repo. | The app works in other people's repos. |
| Company data never goes to a model that trains on it. | Memory note "Training: company data only". The app's agy pick needs this answered first (question 1 in section 7). |
| No script drives agy on the maintainer's sign-in without their word. | Root AGENTS.md, 2026-12-04, names Google's terms. The runners' agy source already runs on their word. The app's pick is the same kind of yes (question 2). |

Dates that matter: the Claude plan's period ends 2026-12-22. Google AI Ultra 20x started 2026-12-04.

## 2. The shared specs and the per-CLI adapter

The rule is the memory note "Reuse tested designs". Name the tested design first, and build our own only when none fits.

### 2.1 What each spec covers

| Spec | Covers | Claude Code | agy | Gap |
|---|---|---|---|---|
| Agent Skills (agentskills.io) | A skill folder with `SKILL.md`. It says when to load the skill and what to do. | Yes, plus its own frontmatter keys | Yes (docs). `name` must equal the folder name. `description` is required. | Claude-only keys and tool names inside the text |
| AGENTS.md | The rules file of a repo | Only when no CLAUDE.md is there, or when CLAUDE.md imports it with `@AGENTS.md` (2.1.277 and later) | Yes, and GEMINI.md. It walks up to the repo root. Never CLAUDE.md. | Two files today, with different text |
| MCP | Tools a session can call | Yes | Yes: `agy mcp add`, `mcp_config.json` in `~/.gemini/config/`, or a plugin (help) | The ticketboard's tool comes from a mod, not from a real MCP server |
| ACP (Agent Client Protocol) | One client drives a session over stdio. It carries prompts, tool calls and approvals. | No flag in 2.1.336. Only a third-party adapter. | `agy acp` (help). The devboard reads agy's model list through it. | See 2.3 |
| Custom agents | An agent file with a role, tools and skills | `.claude/agents/<name>.md`, `--agents` | `.agents/agents/<name>.md`, `~/.gemini/config/agents/`, or a plugin; `agy --agent <name>` (docs, help) | No shared spec. The keys differ. |
| Plugins | One folder that carries skills, hooks, agents and MCP servers | `--plugin-dir`, `.claude-plugin/plugin.json` | `agy plugin install <folder>`, `agy plugin validate` (help). `agy plugin import claude` (help, not run). | No shared spec. No per-session plugin flag on agy. |
| Hooks | A command the CLI runs at an event | settings JSON, per session through `--settings` | `.agents/hooks.json`, `~/.gemini/config/` or a plugin (tested). Not through `--settings`. | No shared spec. Events and payloads differ. |
| Settings and permissions | What a session may do without asking | `--settings`, `--permission-mode` | `--settings` (`permissions`, `statusLine`, `title`, `orchestrator`), `--mode`, `--dangerously-skip-permissions` (tested, help) | No shared spec. Rule words differ. |

### 2.2 The picks

| Topic | My pick | Because | The downside of my pick |
|---|---|---|---|
| Skills | My pick is one `SKILL.md` source in the Agent Skills format, with CLI-neutral text. | Both CLIs read it. It is the one real shared spec here. | Claude-only keys move out of the skill and into a small side table. Some skills lose a shortcut on Claude Code. |
| Rules | My pick is AGENTS.md as the one rules file, and a CLAUDE.md that imports it and adds Claude-only lines. | agy never reads CLAUDE.md. Claude Code reads an import. One text, no drift. | The root AGENTS.md is written for a hand session today. Its text must be split first (part R1). |
| Tools for a session | My pick is MCP only where a session needs a tool no shell command gives. Everything else stays a `prw` or `prw-dev` command. | A shell command works the same on both CLIs. The guard already reads commands. | The ticketboard's one tool needs a real MCP server, or becomes a command. |
| Session protocol | My pick is no ACP for sessions. Keep tmux and the CLI's own screen. | See 2.3. | Two adapter rows to keep right, one per CLI. |
| Hooks, settings, permissions, agents, plugins | My pick is one adapter table in code, one row per CLI. | No shared spec exists. The app item already says "each CLI is a row of one table". | Every new Claude Code or agy version can break one row. Each row needs its own test with a real payload. |
| `agy plugin import claude` | My pick is not to use it. A `prw` command writes agy's plugin from our own source. | It is not tested. We must control what goes in. The hooks must act only for our sessions. | We write and keep a small generator. |

### 2.3 ACP: should it be the one session protocol?

No.

| Question | Answer |
|---|---|
| What would ACP give? | One protocol for both CLIs. Start, prompt, tool call, approval and end are messages. No hooks to adapt. |
| What does it cost the app? | The session would not be a terminal program in a tmux window. The app would have to draw the whole chat, every approval and every diff itself. Open terminal, the maintainer typing into a session, and resume in a plain terminal would all go. |
| Does Claude Code speak it? | No. Only a third-party adapter does. The default CLI would run through code we do not own. |
| What stays hard anyway? | Skills, rules, the guard's rules, usage and transcripts. ACP covers none of them. |
| Size | XL, and it removes features. |

My pick is to keep tmux and each CLI's own screen, because the app's design is "a session is a terminal you can open".
The downside of my pick is that the app reads two hook shapes for as long as it supports two CLIs.

ACP stays where it is cheap and already used. That is reading agy's model list. The app may reuse that for Settings.

### 2.4 The adapter table

One type, `Cli`, with two rows: `Claude` and `Agy`. It lives in `crates/core`, because the devboard already depends
on `prw-core` and the app never depends on dev code. Code outside the table never names `claude` or `agy`.

| What the table answers | Claude Code row | agy row |
|---|---|---|
| The program | `claude` | `agy` |
| Start with a known id | `--session-id <uuid>` | None. The SessionStart hook reports `conversationId` (tested). |
| Resume | `--resume <uuid>` | `--conversation <id>` (tested). `--resume` is an alias (help). |
| The session's name | `--name <id>` | None at start. `/rename <name>` exists inside the screen (docs). The tmux window keeps the name. |
| Ask or do not ask | `--permission-mode dontAsk` or `bypassPermissions` | `--settings` `permissions` rules, `--mode`, or `--dangerously-skip-permissions` (help). The guard still refuses (tested). |
| Model and effort | `--model`, `--effort` | `--model`, `--effort` (help). An Orchestrator model takes planner and executor through `--settings` (tested). |
| Extra system text | `--append-system-prompt-file <file>` | SessionStart hook output `injectSteps` (tested) |
| Extra folders | `--add-dir` | `--add-dir` (help) |
| Skills for this session only | `--plugin-dir <folder>` | None per session. An installed plugin, plus `--agent <kind>` to pick the kind's agent file (docs, help). See section 4. |
| Hooks for this session only | `--settings` with `hooks` | None per session. One installed hook set that acts only when the app's session variable is set. Hooks get the process's environment (tested). |
| The prompt event | `UserPromptSubmit` | `PreInvocation` |
| The turn's end | `Stop` | `Stop` with `fullyIdle` |
| Waits for approval, or idle | `Notification` (`permission_prompt`, `idle_prompt`) | None. See question 5. |
| The session's end | `SessionEnd` | None. The tmux window closing says so. |
| After a tool | `PostToolUse` | `PostToolUse` |
| The guard | `PreToolUse`, answer in Claude Code's shape | `PreToolUse`, answer `{"decision":"deny","reason":"..."}` (tested) |
| Tool names | `Bash`, `Read`, `Edit`, `Write`, `Glob`, `Grep` | `run_command` (`CommandLine`), `read_file` or `view_file`, `edit_file`, `write_file` (`Path`) |
| Status line | `statusLine` in `--settings` | `statusLine` in `--settings` (tested as a key; the payload is unknown) |
| No attribution lines | `attribution` in `--settings` | Unknown whether agy adds any. Check first. |
| A short one-shot call | `claude -p` | `agy -p`, with `--output-format json` (tested) |
| The model list | A fixed list in the app | `agy models` (tested), ids carry the effort |
| Transcript | `~/.claude/projects/<folder>/<uuid>.jsonl` | `~/.gemini/antigravity-cli/brain/<id>/.system_generated/logs/transcript_full.jsonl` (tested) |
| Plan usage | The app's plan usage reader | `agy usage --json` (help, not run). `/usage` in the screen (tested). Two meters: Claude models and Gemini models. |
| Update | `claude update`, and the app restarts sessions | `agy update` (help). Whether a running session needs a restart is unknown. |
| Signed in? | The app's login check | A refusal text from a run (the devboard's `Agy` reads it). No documented check command. |
