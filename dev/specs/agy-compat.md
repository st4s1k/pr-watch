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
| Plugins | One folder that carries skills, hooks, agents and MCP servers | `--plugin-dir`, `.claude-plugin/plugin.json` | `agy plugin install <folder>`, `agy plugin validate` (help). `agy plugin import claude` (help, not run). | No shared spec. No per-session plugin flag on agy. A folder passed with `--add-dir` does that job (tested). |
| Hooks | A command the CLI runs at an event | settings JSON, per session through `--settings` | `.agents/hooks.json` in a workspace folder, `~/.gemini/config/hooks.json` or a plugin (tested). Not through `--settings`. | No shared spec. Events and payloads differ. |
| Settings and permissions | What a session may do without asking | `--settings`, `--permission-mode` | `--settings` (`permissions`, `statusLine`, `title`, `orchestrator`), `--mode`, `--dangerously-skip-permissions` (tested, help) | No shared spec. Rule words differ. |

### 2.2 The picks

| Topic | My pick | Because | The downside of my pick |
|---|---|---|---|
| Skills | My pick is one `SKILL.md` source in the Agent Skills format, with CLI-neutral text. | Both CLIs read it. It is the one real shared spec here. | Claude-only keys move out of the skill and into a small side table. Some skills lose a shortcut on Claude Code. |
| Rules | My pick is AGENTS.md as the one rules file, and a CLAUDE.md that imports it and adds Claude-only lines. | agy never reads CLAUDE.md. Claude Code reads an import. One text, no drift. | The root AGENTS.md is written for a hand session today. Its text must be split first (part R1). |
| Tools for a session | My pick is MCP only where a session needs a tool no shell command gives. Everything else stays a `prw` or `prw-dev` command. | A shell command works the same on both CLIs. The guard already reads commands. | The ticketboard's one tool needs a real MCP server, or becomes a command. |
| Session protocol | My pick is no ACP for sessions. Keep tmux and the CLI's own screen. | See 2.3. | Two adapter rows to keep right, one per CLI. |
| Hooks, settings, permissions, agents, plugins | My pick is one adapter table in code, one row per CLI. | No shared spec exists. The app item already says "each CLI is a row of one table". | Every new Claude Code or agy version can break one row. Each row needs its own test with a real payload. |
| Skills, hooks and rules for one session | My pick is one folder per session, with `.agents/` inside, passed with `--add-dir`. | The dev chat tested it on 2026-12-04. agy read the folder's skill and ran its hooks. It writes nothing into the user's repo and nothing into `~/.gemini/config/`. It is agy's form of `--plugin-dir` plus hooks in `--settings`. | The folder is a workspace folder, so the agent can read and write there. The guard must refuse writes to it. Each session leaves a folder to clean up. |
| An agy plugin for the app | My pick is no plugin. | A plugin is on for every agy session on the Mac, the maintainer's own too (plugins.md). The session folder is on for one session. | A session started by hand in agy gets none of the app's skills. That is the same as Claude Code today. |
| `agy plugin import claude` | My pick is not to use it. | It is not tested. It copies whole Claude Code plugins from `~/.claude/plugins/` (plugins.md). We must control what goes in. | The maintainer's own Claude Code plugins stay unknown to agy until they import them by hand. |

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
| Skills for this session only | `--plugin-dir <folder>` | `--add-dir <session folder>` with `.agents/skills/<name>/SKILL.md` inside (tested). See section 4. |
| Hooks for this session only | `--settings` with `hooks` | The same folder's `.agents/hooks.json`. SessionStart and Stop fired (tested). Hooks also get the process's environment (tested). |
| Rules for this session only | The appended system text | The same folder's `.agents/AGENTS.md` or `.agents/rules/*.md` (rules-web.md, not run), or the SessionStart text (tested). |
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

### 2.5 More agy facts, with the page each one comes from

The pages are Google's docs at `antigravity.google/docs/`, read on 2026-12-04. "help" is `agy --help` on 1.5.24.
A fact is not run unless the last column says tested.

| Fact | Page | Tested |
|---|---|---|
| A folder passed with `--add-dir` is a workspace folder. agy reads that folder's `.agents/skills/` and `.agents/hooks.json`. | discovery | tested by the dev chat, 2026-12-04, one `agy -p` run |
| Personal customizations live in `~/.gemini/config/`. The layout is `skills/<name>/SKILL.md`, `agents/<name>.md`, `plugins/<folder>/`, `hooks.json`, `mcp_config.json` and `rules/*.md`. | discovery | no |
| A repo's customizations live in `.agents/` with the same layout. agy reads every level from the start folder up to the repo root. It never reads below the start folder. | discovery | hooks tested |
| The scan is one level deep. A manifest `skills.json`, `agents.json`, `rules.json` or `plugins.json` names folders elsewhere. Each entry has `path`, `include_only` and `exclude`. No wildcards. `~` is not expanded. | discovery | no |
| agy also reads skills from `~/.gemini/antigravity-cli/skills/` and `~/.gemini/skills/`. They win over every other place. | discovery | no |
| A skill's keys are `name` (the folder name when left out) and `description` (required). Every skill is also a `/<name>` command. | skills | no |
| One read of a skill file returns 800 lines or 45 KiB at most. A preloaded body is cut at 24 KB. | skills | no |
| All skills, agents and MCP tools share 20,000 tokens for names and descriptions. The largest are dropped first. Rules have 20,000 tokens of their own. | skills, rules | no |
| AGENTS.md and GEMINI.md take no frontmatter and are always on. A file in `.agents/rules/` needs a `trigger` key (`always_on`, `glob`, `model_decision`, `manual`), or agy drops the file without a word. | rules | no |
| Personal rules files are `~/.gemini/AGENTS.md`, `~/.gemini/GEMINI.md` and `~/.gemini/config/rules/*.md`. | rules | no |
| A plugin is a folder with `plugin.json` (or `.antigravity-plugin/plugin.json`), `skills/`, `agents/`, `rules/`, `hooks.json` and `mcp_config.json`. An installed plugin is on for every session. | plugins, build-plugins | no |
| `agy plugin install <folder>`, `agy plugin validate <folder> --strict`, `agy plugin import claude` | plugins, help | no |
| A plugin's skill is named `<plugin>:<skill>`. | discovery | no |
| An agent file's keys are `name`, `description`, `tools`, `mainAgent`, `subagent`, `model` (`inherit`, `flash_lite`, `flash`, `pro`), `commandExecutionPolicy`, `skills`, `mcpServers`, `inheritMcp` and `inheritCustomizations`. The text below the keys is the system prompt. | subagents, build-plugins | no |
| Agent files live in `.agents/agents/<name>.md`, `~/.gemini/config/agents/` or a plugin. `agy --agent <name>` starts a session as that agent. `agy agents` lists them. | subagents, help | no |
| A wrong tool name in an agent file's `tools` can hang the agent. Google lists this as a known fault. | subagents | no |
| A hook command must exit 0 and print JSON. Any other exit code is logged and ignored, so the tool runs. | build-plugins | no |
| A hook's timeout is 30 seconds unless `timeout` says otherwise. | hooks | no |
| PreToolUse gets `toolCall.name` and `toolCall.args`. Its answers are `allow`, `auto_approve`, `deny`, `ask`, `force_ask` and `deny_unless_prior_grant`. `overwrite` changes the arguments. | hooks | deny tested |
| The tools are `read_file`, `write_file`, `edit_file`, `search_web`, `run_command`, `manage_task`, `schedule`, `call_mcp_tool`, `list_resources`, `read_resource`, `invoke_subagent`, `define_subagent`, `send_message`, `manage_subagents`, `ask_question` and `generate_image`. | hooks | the first five seen in a payload |
| Every hook gets `conversationId`, `workspacePaths`, `transcriptPath`, `artifactDirectoryPath`, `modelName`, `lastUserInput`, `hookEventName` and `cwd`. | hooks | tested |
| Stop gets `terminationReason`, `fullyIdle` and `continuationActive`. The answer `{"decision":"continue"}` keeps the agent going. | hooks | payload tested |
| Hooks in `~/.gemini/antigravity-cli/settings.json` are not loaded. | hooks | no |
| The flags are `--agent`, `--mode` (`accept-edits`, `auto`, `plan`), `-i` (a first prompt, then the screen stays), `--json-schema`, `--print-timeout` and `--sandbox`. | reference, help | no |
| `agy usage --json` prints the account's quota. `agy conversations list` lists saved conversations. | help | no |
| The setting `notifications: true` rings the terminal bell when agy needs an approval or an answer, or ends a turn. | reference | no |
| The setting `queuedMessages` holds a typed message until the turn ends (`queue`, the default). | reference | no |
| agy has its own Remote Control: `/remote-control`, `--remote-control` and `agy remote-control start`. A browser page drives the session through Google's servers. | remote-control | no |
| Sidecars are for the Antigravity App only. Out of scope. | sidecars | - |

## 3. The blast radius

One table per area. Columns: the path, what assumes Claude Code, the agy way, the size, and the owner.

Sizes are S (under an hour of a session), M (one session), L (an item built in parts), XL (several items).

Owners:

| Word | Meaning |
|---|---|
| app item | `item-pr-watchs-sessions-run-on` in the app lane, urgent, queued 2026-12-04 |
| six sources | The devboard item in flight, brief `~/.pr-watch-dev/topics/agy-four-sources.brief.md` |
| new | No item yet. Section 5 names the part that needs one. |
| none | Stays Claude Code only. The table says why. |

Areas 3.1, 3.2, 3.3 and 3.5 follow in the next commits.

### 3.4 The ticketboard (`dev/ticketboard`, `plugins/ticket-settle`)

The ticketboard is a Claude Code mod. A mod is TypeScript that runs inside Claude Code's own screen. agy has no mods.

| Path | What assumes Claude Code | The agy way | Size | Owner |
|---|---|---|---|---|
| `dev/ticketboard/CLAUDE.md` | The folder's rules, 47 lines. agy does not read this file. | An AGENTS.md beside the file with the same rules, and a CLAUDE.md that imports the AGENTS.md. | S | new (R1) |
| `dev/ticketboard/ticketboard/hooks/hooks.json`, `register.tsx` and about 36 `.ts` and `.tsx` files | `"modules"` loads a mod. The code calls `$.ui`, `$.command`, `$.tool`, `$.session`, `$.store`, `$.clock` and `$.prompt`. It draws a pane and a status line. | None. agy has no pane, no band and no code inside its screen. | XL to replace | none |
| `dev/ticketboard/ticketboard/.claude-plugin/plugin.json`, `dev/ticketboard/.claude-plugin/marketplace.json` | A Claude Code plugin and its marketplace `ticket-tools` | None needed while the board stays a mod. | - | none |
| `hooks/register.tsx:251`, `hooks/tool.ts` | The tool `mcp__ticketboard__open`, made with `$.tool.register`. The ticket-workflow skill calls the tool. | The skill's text must treat the tool as optional. A real MCP server could give the same tool to both CLIs, but the pane behind the tool is still missing. | S for the skill text | new (K2) |
| `hooks/register.tsx:257` | The command `/ticketboard` | None. | - | none |
| `hooks/rename.ts:57`, `hooks/start.ts:39` | The mod runs `/rename` to name the session `<title number>-<repo>`. | agy has `/rename` (reference), but nothing can run it for the user. The app names its own tmux windows. A hand session keeps agy's own name. | - | none |
| `hooks/start.ts:51` | The mod runs `/ticket-workflow start <key>`. | On agy the person types `/prw-ticket-workflow` or names the skill (skills). | - | none |
| `hooks/talk.ts` | `$.session.send` and `$.session.receive`, and Claude Code's SendMessage between sessions | No known way between two agy sessions. `send_message` works inside one agent tree (subagents). | unknown | none |
| `crates/ticketboard/src/real.rs:320` (`sessions_dir`), `src/sessions.rs`, `src/peers.rs` | The reader finds live sessions in `~/.claude/sessions/<pid>.json`, or under `CLAUDE_CONFIG_DIR`. | `agy conversations list` (help) or the `brain/` folders. The shape is unknown. Only needed if the board ever lists agy sessions. | M | none now |
| `crates/ticketboard/src/names.rs:11` | The name rule `<id>-<repo>` | CLI-neutral. Nothing to do. | - | - |
| `ticketboard/check.sh`, `tsconfig.json`, `tests/*.test.ts` | `claude plugin test`, `claude plugin validate`, the types from `claude-code/testing` | None. The mod's checks stay Claude Code checks. | - | none |
| `hooks/paint.ts:2` | Colours copied from Claude Code's theme tables | None. | - | none |
| `plugins/ticket-settle/hooks/register.ts` | A mod. The tool `mcp__ticket-settle__clear` clears the chat and sends the resume text with `$.prompt.submit`. It also adds `/settle`. | None. No agy tool clears its own chat. On agy the settle steps end with "ask the person to type `/clear`". | S for the skill text | new (K2) |
| `plugins/ticket-settle/README.md:16` | Install by a link in `~/.claude/skills/` and an allow rule in `~/.claude/settings.json` | None. | - | none |
| `dev/board-window/src/cmds/devsetup/` (`TicketBoard::ensure`) | `prw-dev run setup ticketboard` links `~/.claude/skills/ticketboard` and sets the marketplace. | Nothing to add while the board stays a mod. | - | none |
| `dev/devboard/.claude-plugin/plugin.json` | A plugin that only holds the dev tools' version | None needed. | - | none |
| The memory note "Session names" and `dev/ticketboard/CLAUDE.md:47` | Sessions are found with ListAgents. | None on agy. | - | none |

What this means on agy:

- The ticket work still runs, because the steps are in the skill `prw-ticket-workflow`.
- The pane, the status line, the auto name and the clear-and-resume are gone.
- The app's My tickets page shows the same progress for both CLIs. It is the board for an agy session.

My pick is to leave the ticketboard on Claude Code only, because a mod has no agy form. The app's My tickets covers the need.
The downside of my pick is that a ticket session opened by hand in agy has no board beside the chat.

### 3.6 Memory (`dev/memory`)

| Path | What assumes Claude Code | The agy way | Size | Owner |
|---|---|---|---|---|
| `dev/memory/` (33 files, 142 KB) | Claude Code's own memory folder. Claude Code loads `MEMORY.md` at every start and writes notes there by itself. | agy reads the folder only because the root AGENTS.md tells it to (line 26, and the import on the last line). | - | done |
| `dev/board-window/src/cmds/devsetup/folders.rs:257` (`Folders::memory`) | `prw-dev run setup memory` links `~/.claude/projects/<clone path>/memory` to `dev/memory`. | Nothing to link. agy has no project memory folder that a file can point at. | - | none |
| Root `AGENTS.md:94` | `@[MEMORY.md](dev/memory/MEMORY.md)` is Claude Code's import form. | Unknown whether agy expands it. Line 26 already tells agy to read the file, so the index still loads by a read. | S to test | new (R1) |
| `dev/memory/MEMORY.md` (5 KB, 32 lines) | One line per note | Fits agy's rules budget of 20,000 tokens (rules). | - | - |
| `dev/memory/checks.md` (43 KB) | One big note | Just under agy's 45 KiB per read (skills). The file must not grow, or agy reads it in two parts. | S | new (R1) |
| Seven notes: `usage.md`, `settle-reminder.md`, `fable-role.md`, `flag-max-effort.md`, `live-after-setup.md`, `machine-and-tools.md`, `dev-chat-role.md` | They name the Agent tool, SendMessage, ListAgents, `/settle`, `/handover`, `/effort`, mods and Claude's model names. | Root AGENTS.md line 27 already says to follow the intent. A small table "Claude Code word, agy word" in AGENTS.md makes that exact (section 4.4). | S | new (R1) |
| Three notes in part: `checks.md`, `queuing.md`, `session-names.md` | Some rows name Claude-only tools. | The same table. | - | new (R1) |
| Note frontmatter (`name`, `description`, `metadata` with `type`) | Claude Code's memory format | agy reads the notes as plain files. The keys do no harm. | - | - |
| `~/.claude/CLAUDE.md` (the maintainer's own, not in the repo) | How to talk to the maintainer, the other-repo rule, the privacy rules | agy's personal rules file is `~/.gemini/AGENTS.md` (rules). It is the maintainer's file. No tool here writes it. | S, by the maintainer | question 9 |
| `~/.gemini/antigravity-cli/knowledge/` and agy's `/learn` | agy's own memory. `/learn` proposes a rule or a skill from a correction (reference). | Not used. A lesson learned in agy goes into `dev/memory/` as a note, as AGENTS.md line 29 says. | - | - |
| `crates/features/guard/src/limits.rs:168` (`memory_folder`, `is_own_memory`) | The app's guard lets a session write Claude Code's memory folder of the repo (under `CLAUDE_CONFIG_DIR` or `~/.claude`). | An agy session of the app has no such folder. The rule is skipped on the agy row. | S | app item |

My pick is that `dev/memory` stays the one memory for both CLIs, in git, because both can read plain files and one copy cannot drift.
The downside of my pick is that agy never loads a note by itself. It reads what AGENTS.md lists, and that costs a read at each start.

### 3.5 Docs, decisions, specs and tests

#### User docs (`docs/`)

A feature's docs page follows the feature (BUILDING.md). So the app item owns each page that its part changes.

| Path | What assumes Claude Code | The agy way | Size | Owner |
|---|---|---|---|---|
| `docs/reviews/README.md` (37 hits, title "Reviews with Claude Code") | `claude "<prompt>"`, `claude --resume <id>`, `--model` and `--effort`, the hook in `~/.claude/settings.json`, `claude auth login` | One more section, "On Antigravity". It names the program, the resume command, the sign-in and what is missing. | M | app item |
| `docs/configuration/claude-code/README.md` (15) | The whole page is Settings › Claude Code. It covers hooks, permission rules and skills in `~/.claude/skills`. | The pick "Sessions run on" at the top. A line per row that works only on Claude Code. | M | app item |
| `docs/configuration/reviews/README.md` (10) | The model list is Claude's. `CLAUDE_CODE_EFFORT_LEVEL`. "As Claude Code picks it". | The list follows the picked CLI. Default is the CLI's own model. | S | app item |
| `docs/configuration/usage/README.md` (6) | "How much of your Claude plan". The keychain entry `Claude Code-credentials`. | Antigravity's two meters (Gemini models, Claude models), read with `agy usage --json`. | S | new (A6) |
| `docs/install/README.md` (5) | The "Install Claude Code" button, `brew install --cask claude-code` | A line on installing agy and signing in, shown only when Antigravity is picked. | S | app item |
| `docs/using/ticket-workflow/README.md` (6), `docs/configuration/tickets/README.md` (7) | A skill for "your own Claude session" in `~/.claude/skills`. "Uses your Claude plan". | Your own agy session finds the skill only after question 7 is answered. | S | new (K3) |
| `docs/using/my-prs/README.md` (14), `docs/using/README.md` (8), `docs/using/activity/README.md` (3) | "The ticket's Claude session", Claude Code's messages between sessions, Claude Code's question dialog | "The ticket's session". A line on what agy lacks (messages between sessions go through the terminal). | S | app item |
| `docs/how-it-works/README.md` (3), `docs/how-it-works/ticket-states/README.md` and `states.svg` (1 each) | `~/.claude/settings.json` backups, `~/.claude/skills` links, a label "Claude session" | The per-session folder for agy. The label becomes "session". | S | app item |
| `docs/development/architecture.md` (5), `docs/development/README.md` (2) | Core touches "Claude". The testkit fakes `claude`. | Core has a `Cli` table. The testkit also fakes `agy`. | S | app item |
| `docs/development/dev-tools.md` (22) | "Continue on another Mac" names Claude Code's login. The runners start `claude`. The Antigravity section (lines 388 to 448) says "Google AI Pro" and `antigravity key\|signin`. | The six sources. "Google AI Ultra". A line on running the dev chat in agy. | M | six sources, then new (D5) |
| Twelve more pages with 1 or 2 passing hits (`docs/README.md`, `docs/configuration/README.md`, `automation`, `repos-and-rules`, `jira`, `docs/using/repos`, `errors`, `cards`, `header`) | "Claude session" as a common word | "Session", where the sentence is true for both CLIs. | S | app item |
| `README.md` (5), `config.example.json` (1) | "Lets Claude Code review and fix". "Claude Code is optional". | "Claude Code or Antigravity". | S | app item |
| `CHANGELOG.md` | Nothing under `## Unreleased` names Claude Code. | Each app part adds its own lines. | - | each part |

#### Decisions (`DECISIONS.md`, `decisions/`)

Nobody reopens a decision without the maintainer. A part that changes a rule below needs their words for a Then first.

| Decision (line in `DECISIONS.md`) | What a second CLI changes | Then needed |
|---|---|---|
| 24 "PR Watch knows only the tools it runs on" | Done. The Then of 2026-12-04 adds agy and the one table. | no |
| 168 "Each kind of session has its own model and effort" | Done. The Then of 2026-12-04 says the lists follow the CLI. | no |
| 435 "Each runner picks one source" | The six sources. Its Then of 2026-12-04, 16:00. | no |
| 334 "Every session PR Watch starts runs with Claude Code's attribution off" | agy has no known attribution setting. Whether agy adds lines is unknown. | yes, after the check (A2) |
| 238 "A session PR Watch restarts for a Claude Code update keeps its record" | The rule covers only Claude Code updates. Whether `agy update` needs a restart is unknown. | yes, if agy needs one (A7) |
| 327 "Claude Code is logged out only when it says so" | agy has its own sign-in state and no check command. | yes (A5) |
| 491 "Claude's own files have one writer" | agy's files need the same rule. The app writes none of them under my pick. | yes, one line (A1) |
| 498 "Settings › Jira and Claude Code act at once" | The page gets the CLI pick. Its name stays, by the app item's text. | no |
| "PR Watch's session-only skills load only in its sessions" (near the list's end) | True on agy through the session folder. | no |
| 247 "Your instructions: your own files, skills and texts", 175 "The installed skills are your copy" | The user's skills live in `~/.claude/skills`. agy does not read that folder. | yes (K3, question 7) |
| 239 "PR Watch's own sessions run under a guard", 271 "Hooks only stop damage" | agy runs the tool when a hook fails. The guard is weaker there. | yes, one line (A3, question 4) |
| 460 "A session says what it does through its hooks" | agy has no approval, idle or end event. | yes (A4, question 5) |
| 456 "Every message to a session goes through one door" | The door is `claude -p` with SendMessage. agy needs another door. | yes (A5, question 6) |
| 346, 347, 80 (the plan's usage, the limits, the pass that meets the plan's limit) | The limit is per CLI. agy has two meters. | yes (A6) |
| 114 "pr-watch never depends on a Claude Code mod" | Still true. agy has no mods. | no |
| 537 "The dev chat's agents run on Sonnet" | In agy the dev chat's agents are agy agent files with Gemini models. | yes (D4, question 10) |
| 454 "Background Claude jobs are jobs, not runners" | The jobs keep their own model and source (the six sources brief). | no |
| 108, 448 (titles say "the Claude session", "your own Claude") | Wording only. | no |
| 337 "PR Watch's Opus sessions that run alone end their turn" | Claude models only. Not used on a Gemini model. | no |

#### Specs (`dev/specs/`)

These files are history and design notes. Only the ones a part must read are listed.

| Path | What assumes Claude Code | Who must read it |
|---|---|---|
| `session-settings.md` (13 hits) | The model and effort chain. It reads Claude Code's `/model` list, `.claude.json` and `ANTHROPIC_MODEL`. Also the "Claude week" gate. | A1 (the model list), D3 (the gate) |
| `chat-sessions.md` (7) | The chat is "your own Claude session". Claude Code holds messages between sessions. | A5 |
| `usage-tab.md` (6), `usage.md` (2) | The plan's % comes from Claude Code's keychain login and Anthropic's usage address. | A6 |
| `watchdog.md` (4) | The devboard reads `~/.claude/projects/*/*.jsonl` to see a stalled service. | D3 |
| `state-machine.md` (1), `stop-start.md` (3) | `claude --resume`, `claude -p` pids | A1, D2 |
| `controls-list.md` (lines 205, 211, 212) | Three controls sit under "Claude Code". The routes are `/api/settings/claude/...`. | A1. The new pick adds one line and a scene (BUILDING.md, Tests). |
| `plugin-architecture.md` (7), `devboard.md` (14), `tools-runner.md` (2), `plan-build-split.md` (1) | Runner and board design in Claude Code words | D2 |
| `rust-parity.md` (39), `rust-migration.md` (14) | The old Python app's parity list | nobody. History. |

#### Tests

The rule for every part is one line. A test with Claude Code picked must give today's command, byte for byte.

| Path | What it pins | What a second CLI needs | Size | Owner |
|---|---|---|---|---|
| `crates/testkit/src/bin/fake-claude.rs`, `crates/testkit/src/sandbox.rs:58` and `:218` | The fake `claude` program and `CLAUDE_CONFIG_DIR` | A fake `agy` beside it. It records its arguments and plays hook payloads. | M | app item |
| `crates/prw/tests/testsuite/code.rs:1288` (`the_only_claude_a_sandbox_finds_is_the_fake_one`) | A sandbox finds only the fake `claude`. | The same test for `agy`. | S | app item |
| `crates/features/sessions/src/tests/launch.rs` | The launch command and the hook shape in `--settings` | The app item's launch tests (its Tests list) | M | app item |
| `crates/prw/tests/testsuite/sessions.rs` (43 hits), `tickets.rs` (45), `push.rs`, `reviews.rs`, `chat.rs`, `common/mod.rs` | `--session-id`, `--resume`, `--plugin-dir`, the PreToolUse guard in `--settings` | They stay as the Claude Code row's proof. One end-to-end test per kind on the agy row. | L | app item |
| `crates/prw/tests/testsuite/shapes/session_surface.txt` (365 lines) | Every `prw` word a running session may call | Nothing. The words are the same on both CLIs. | - | - |
| `crates/prw/tests/testsuite/guard.rs` (18) | The guard over `~/.claude/skills` and the session's folders | The same cases with an agy payload (`toolCall.name`, `toolCall.args`). | M | app item |
| `crates/core/tests/adapters/claudecli.rs` | The one-shot call through the fake `claude` | The agy door (question 6) | S | app item |
| `crates/prw/tests/testsuite/check_loop.rs`, `health.rs` | A logged-out or broken `claude`, the text "paused: can't reach Claude" | The same for `agy` when it is picked | S | app item |
| `crates/features/install/src/tests/skills.rs`, `crates/prw/tests/testsuite/updates.rs` | `~/.claude/skills` links and backups | Nothing, unless question 7 picks a link for agy. | - | K3 |
| `crates/window/tests/settingstools.rs`, `crates/window/tests/controls/` | The Settings › Claude Code page and its controls | A scene for the pick, and its line in `controls-list.md` | S | app item |
| `crates/prw/tests/testsuite/code.rs` (shape and count baselines) | Counts of Rust shapes per crate. No test names a CLI. | New files move the counts. The build updates the baselines as BUILDING.md says. | S | app item |
| `dev/board-window/tests/session.rs`, `sessionreal.rs`, `held.rs`, `devsetup.rs`, `replycheck.rs`, `sessionview.rs`, `devchat.rs` | The source "claude", a fake `claude` script, `.claude/settings.local.json`, `transcript_path` in a hook payload, `~/.claude/projects` | About 30 test files already name agy. New agy stages add cases there. | M | six sources, then new (D2, D3) |
| `prw-dev run strings` | Words from `~/.pr-watch-dev/strings.txt`, a file outside the repo | Nothing, unless that file lists a Google word. | - | - |

### 3.1 The PR Watch app (`crates/`)

Every row's owner is the app item, unless the row says "new". The part names (A1 to A7) are from section 5.

#### Session start

| Path | What assumes Claude Code | The agy way | Size | Part |
|---|---|---|---|---|
| `crates/features/sessions/src/launch.rs:218` (`Launcher::run`) | The command is `claude`, then `--session-id <uuid>` or `--resume <uuid>`, `--name`, `--permission-mode`, `--model`, `--effort`, `--append-system-prompt-file`, `--add-dir`, `--plugin-dir`, `--settings`, then the prompt. | `agy`, then `--conversation <id>` on a resume, `--model`, `--effort`, `--add-dir` for each folder and for the session folder, `--settings`, then `-i <prompt>` (help). No id, no name, no plugin flag. | L | A1 |
| `launch.rs:304` (`permission_mode`) | `dontAsk`, and `bypassPermissions` for the chat | `permissions` rules in `--settings` plus the guard. For the chat, `--dangerously-skip-permissions` (help). Question 3. | S | A1 |
| `launch.rs:427` (`settings_json`) | Hooks for UserPromptSubmit, Stop, Notification (two matchers), SessionEnd, PostToolUse and PreToolUse. Also `permissions.allow`, `attribution`, `promptSuggestionEnabled`, `skipDangerousModePermissionPrompt` and `statusLine`. | The hooks go into the session folder's `.agents/hooks.json`. `permissions` and `statusLine` go into `--settings`. Attribution is unknown. The two other keys have no agy form and need none. | L | A1, A2 |
| `launch.rs:463` (`guard_command`) | The PreToolUse command `"<prw>" guard '<limits>'` | The same command in `.agents/hooks.json`, with a word that names the CLI, so `prw guard` reads the right payload. | S | A3 |
| `launch.rs:486` (`allowed`), `crates/features/guard/src/words.rs:35` (`permissions`) | Allow rules in Claude Code's words: `Read`, `Write`, `Edit`, `Glob`, `Grep`, `Bash`, `Skill(<name>)`, `Bash(prw <word>:*)`, `WebFetch(domain:...)` | agy's rule words: `command(...)` for shell commands (tested). The words for files, skills and web are in agy's permissions page, not read yet. | M | A3 |
| `launch.rs:320` (`first_skill_loads`, `session_skills`), `crates/core/src/statedir.rs:59`, `crates/core/src/paths.rs:160` (`SESSION_ONLY`) | The six session-only skills load from a plugin folder passed with `--plugin-dir`. Their names get the plugin's prefix `prw:`. | The session folder's `.agents/skills/`. No prefix on agy. | M | A2 |
| `launch.rs:391` (`read_folders`) | The guard lets a session read `~/.claude/skills/<skill>` and the plugin folder. | The same list, plus the session folder. | S | A2 |
| `crates/features/sessions/src/options.rs:101`, `:140`, `:165` | The prompt says "Use the {skill} skill." and names the Read and Glob tools. The watch kind falls back to the model `sonnet`. | The skill sentence works on both. The tool names come from the table. The fallback model comes from the table. | S | A1 |
| `crates/core/src/session/env.rs:74` (`claude()`), `:14` | Finds `claude` on PATH and in four known folders. | Finds `agy` on PATH and in `~/.local/bin`. | S | A1 |
| `env.rs:19` (`MARKS`) | Unsets `CLAUDECODE` and eleven more `CLAUDE_*` names, so a session does not look like a child of another. | Also unset `ANTIGRAVITY_CONVERSATION_ID` (tested as set in shell commands). Other agy names are unknown. | S | A1 |
| `env.rs:36` (`QUIET`) | Telemetry and survey switches for Claude Code | agy keeps its telemetry choice with the account (reference). No switch to set. | - | - |
| `env.rs:55` (`new_claude_id`) | PR Watch makes the session's id before the start. | agy makes the id. The SessionStart hook reports it. The record has no id until then. | M | A1, A4 |
| `env.rs:182` (`trust`) | Writes `~/.claude.json` so Claude Code does not ask to trust the folder. | agy keeps `trustedWorkspaces` in the maintainer's own settings file, which nobody writes. Whether `--settings` takes the key for one run is unknown. Question 8. | S | A1 |
| `crates/core/src/store.rs:38`, `crates/features/sessions/src/record.rs:26` | The `sessions` table has a column `claude` for the uuid. | One more column for the CLI. The `claude` column holds agy's conversation id for an agy session. | M | A1 |

#### One-shot calls and messages

| Path | What assumes Claude Code | The agy way | Size | Part |
|---|---|---|---|---|
| `crates/core/src/turn.rs:19` (`ask`), called by `crates/features/tickets/src/triage.rs:197` | `claude -p` with `--tools Read,Glob,Grep,Skill`, `--allowedTools`, `--permission-mode dontAsk`, `--strict-mcp-config` | `agy -p` with `--output-format json`, a `permissions` rule set in `--settings`, `--print-timeout` (help) | M | A5 |
| `crates/core/src/claudecli.rs:15` (`ClaudeCli::message`), `crates/core/src/claudelink.rs:8` | `claude -p` with only the tools SendMessage and ToolSearch, and `--safe-mode` | See the next row. | - | A5 |
| `crates/features/sessions/src/messenger.rs:20` | The prompt tells a small Claude session to send the text with SendMessage to another session's socket. The door for every message to a session. | No such door on agy. A session the app started gets the text pasted into its tmux window. agy holds a typed message until the turn ends (reference). The user's own agy session gets nothing. Question 6. | M | A5 |
| `crates/features/fix/src/holder.rs:158`, `crates/features/rebase/src/told.rs:86`, `crates/features/reviews/src/start.rs:142`, `crates/features/usage/src/answer.rs`, `hold.rs` | Callers of the door above | They call the table's door and do not change. | S | A5 |
| `crates/features/sessions/src/listed.rs:23` | Reads `~/.claude/sessions/*.json` to list the user's own live sessions. Each has an id, folder, name, status and message socket. | None known. `agy conversations list` (help) lists saved ones, not live ones. "Your session" features stay Claude Code only. | L if ever | none |
| `crates/features/sessions/src/yours.rs:127`, `crates/features/install/src/hook.rs:10` | The switch "Show waiting PRs when you start Claude" writes SessionStart and UserPromptSubmit hooks into `~/.claude/settings.json`. | The same for agy would write `~/.gemini/config/hooks.json`. My pick is not to, for the trial. | M if ever | none |

#### Hooks, events and the guard

| Path | What assumes Claude Code | The agy way | Size | Part |
|---|---|---|---|---|
| `crates/features/sessions/src/event.rs:74` (`Event::apply`) | The words `prompt`, `stop`, `approval`, `idle`, `end`, `tool` and `status`, one per Claude Code hook | `prompt` from PreInvocation, `stop` from Stop when `fullyIdle` is true, `tool` from PostToolUse. A new word `start` from SessionStart. No `approval`, `idle` or `end`. | M | A4 |
| `event.rs:54`, `:67` | Reads `tool_name`, `tool_input.description`, `last_assistant_message` and `transcript_path`. | Reads `toolCall.name`, `toolCall.args.toolSummary` and `transcriptPath`. The last reply comes from the transcript. | M | A4 |
| `event.rs:101` | The stop word answers with an error when a reply is owed, and Claude Code goes on. | The answer `{"decision":"continue","reason":"..."}`, after a look at `continuationActive` (hooks). | S | A4 |
| The approval and idle states (`Notification`) | A card shows "waits for approval" and "idle". | No event. Under `permissions` rules plus the guard, an agy session should never ask. A session that asks anyway shows as working until its watchdog fires. Question 5. | M | A4 |
| The end state (`SessionEnd`) | A card learns that the session ended. | The tmux window closing. The app already watches its windows. | S | A4 |
| `crates/features/sessions/src/now.rs:23`, `tail.rs:33`, `did.rs:14`, `unanswered.rs:24`, `skillcheck.rs:10` | Read Claude Code's transcript: `type`, `message.content[].type` `tool_use`, `tool_result.is_error`, `stop_hook_active`, the text "Unknown skill". | A second reader for agy's `transcript_full.jsonl`. Its line shape is only known for the token fields. Read a real file first. | L | A4 |
| `crates/features/tickets/src/dialog.rs:12`, `crates/features/sessions/src/pulse.rs:137` | Finds an open `AskUserQuestion` in the transcript and answers by key presses in the terminal. | agy's tool is `ask_question` (hooks). The keys of its dialog are unknown. | M | A4 |
| `crates/features/guard/src/tools.rs:49` (`ToolCall::of`), `:64` | Reads `cwd`, `tool_name`, `tool_input`, `session_id`. Matches `Bash`, `Monitor`, `Read`, `Glob`, `Grep`, `LS`, `Write`, `Edit`, `MultiEdit`, `NotebookEdit` and `mcp__*`. Every other tool passes. | Reads `cwd`, `toolCall.name`, `toolCall.args`, `conversationId`. Matches `run_command` (`CommandLine`), `read_file` (`Path`), `write_file` and `edit_file` (`Path`), `call_mcp_tool` (`ServerName`, `ToolName`) and `mcp_*`. | M | A3 |
| `tools.rs:71` | An unknown tool passes. | On agy an unknown tool must be looked at: `invoke_subagent`, `schedule`, `manage_task` and `search_web` are new doors. Question 4. | S | A3 |
| `crates/features/guard/src/pass.rs:24`, `:52` | A refusal is a line on stderr and exit 2. A lent pass prints Claude Code's `hookSpecificOutput` JSON. | A refusal is `{"decision":"deny","reason":"..."}` and exit 0. A lent pass is `{"decision":"allow"}`. | S | A3 |
| The guard's safety on a crash | Claude Code blocks on exit 2. A crash with another code does not block there either. | agy runs the tool on every non-zero exit (build-plugins). A deny rule in `--settings` `permissions` is the second line. | S | A3 |
| `crates/features/guard/src/kinds.rs:253` to `:587`, `words.rs` | Each kind's skills, `prw` words, git and gh words | CLI-neutral. They stay. Only the rule words in `permissions()` get an agy form. | - | - |
| `launch.rs:458` (`statusLine`) | A ticket session's status line runs `prw event <id> status`. | The same key in `--settings` (tested as a key). What agy sends on stdin is unknown. | S | A4 |
| `crates/features/sessions/src/keepgoing.rs:59`, `crates/core/src/fable.rs`, `launch.rs:181` | Opus sessions are told to go on. A Fable limit falls back to Opus. They read `ANTHROPIC_MODEL` and the `model` key of Claude Code's settings. | Skipped on agy. The model in the record says whether the rule applies. | S | A1 |

#### Install, first run, health and login

| Path | What assumes Claude Code | The agy way | Size | Part |
|---|---|---|---|---|
| `crates/features/install/src/check.rs:126`, `crates/core/src/programs/host.rs:181`, `:194` | Finds `claude`, runs `claude --version`, links to Claude Code's setup page, knows the brew cask. | The same for `agy` when it is picked: `agy --version` (run by this plan, prints the version), the download page. | S | A5 |
| `crates/features/firstrun/src/before.rs:14` | "Claude Code is not installed", "Install Claude Code" | A row for agy when it is picked. | S | A5 |
| `crates/core/src/claudenet.rs:41` (`ClaudeNet::ask`), `:15`, `crates/features/loop/src/net.rs:9` | `claude auth status` with `"loggedIn":false`. A probe of `https://api.anthropic.com/` to see an outage. | No check command is known. A cheap call that needs the sign-in, such as `agy usage --json` (help, not run). No outage address is known. | M | A5 |
| `crates/features/health/src/local.rs:192`, `health.rs:36`, `crates/window/src/settings.rs:951`, `crates/features/settings/src/accounts.rs:41` | "Claude Code cannot be used", "Run claude auth login in a terminal." | "Run agy in a terminal and sign in." | S | A5 |
| `crates/features/install/src/skills.rs`, `skill.rs:186`, `:202`, `crates/core/src/claude.rs:11` | Installs the review skills as links in `~/.claude/skills`. Writes the plugin manifest in `<state>/session-skills/.claude-plugin/plugin.json`. | Nothing at install. The session folder is built at each start from the same copies. | - | A2 |
| `crates/features/install/src/rules.rs:17`, `crates/features/settings/src/permissions.rs:13` | The switch "Permission rules" adds `Bash(<prw>:*)` to `~/.claude/settings.json`. | For the user's own agy sessions the same would go into the maintainer's own agy file. Not done. | - | none |
| `crates/features/sessions/src/end.rs:142`, `crates/core/src/store.rs:49` (`restarted`) | Restarts a session after a Claude Code update or a trust question that stayed. | Unknown whether agy needs either. Check after the first real runs. | S | A7 |

#### Usage

| Path | What assumes Claude Code | The agy way | Size | Part |
|---|---|---|---|---|
| `crates/core/src/plan.rs:10` to `:215` | Reads the plan's week and 5-hour window from Anthropic's usage address. The token comes from the keychain item `Claude Code-credentials`. | `agy usage --json` (help, not run). Two meters, Gemini models and Claude models. No token to read. | M | A6, new |
| `crates/features/usage/src/units.rs:17`, `:28`, `:103` | Units per session from `~/.claude/projects/<folder>/<uuid>.jsonl`. Weights for `opus`, `fable`, `sonnet` and `haiku`, and for the cache token kinds. | Units from agy's transcript: `model`, `input_tokens`, `cache_read_tokens`, `output_tokens` (tested). Weights for the Gemini models need the maintainer's numbers. | M | A6 |
| `crates/features/reviews/src/plan.rs:58`, `:74`, `:100` | Sees a plan limit by Claude Code's words on screen and in the log ("hit your limit", `rate_limit`). | agy's refusal words. The devboard's `Agy` already has a pattern for them (`dev/board-window/src/session/agy.rs`). Read it, do not import it. | M | A6, new |
| `crates/features/usage/src/reading.rs:27`, `crates/window/src/usagepane.rs:152`, `crates/features/settings/src/table.rs:291` | "Can't read your Claude plan's usage", "the numbers /usage shows" | The text names the picked CLI. | S | A6 |

#### Settings and words on screen

| Path | What assumes Claude Code | The agy way | Size | Part |
|---|---|---|---|---|
| `crates/features/settings/src/table.rs:139` (`MODELS`), `:146` (`EFFORTS`) | The lists Default, Opus, Fable, Sonnet, Haiku, and Default to max. "Default (Claude Code's)". | The lists come from the table. For agy they come from `agy models` (tested), where an id carries the effort. | M | A1 |
| `table.rs:157`, `:280` | The keys `auto_review.models.<kind>.model` and `.effort` hold a Claude model. | A saved value the picked CLI does not list reads as Default and is kept (the app item's Settings test). | S | A1 |
| `crates/window/src/settings.rs:40`, `crates/window/src/claudesection.rs`, `claudetool.rs:168`, `crates/features/settings/src/labels.rs:16` | The section "Claude Code" and its routes `/api/settings/claude/...` | The pick "Sessions run on" at the top of the section. The routes keep their names. | M | A1 |
| `table.rs:378` | The rows Review skills, Show waiting PRs, Ticket-workflow skill, Your instructions and Permission rules act on `~/.claude/`. | With agy picked, each row says "Claude Code only" where that is true. | S | A1 |
| About 25 texts: `crates/features/cards/src/minefacts.rs:8`, `reviewcard.rs:13`, `reviewqueue.rs:331`, `crates/features/reviews/src/act.rs:267`, `plan.rs:251`, `crates/features/fix/src/stalled.rs:77`, `crates/window/src/cardbar.rs:94`, `foldbody.rs:216`, `crates/features/serve/data/switch_help.json`, `crates/features/loop/src/net.rs:16` | "Claude session", "your Claude plan", "Claude's network error", "can't reach GitHub or Claude" | "Session", or the picked CLI's name from the table. | M | A7 |
| `crates/features/chat/src/context.rs:17` | The chat's first text says "You are your user's own Claude session here". | The text takes the CLI's name from the table. | S | A7 |
| `crates/features/activity/src/turn.rs:42` | The speaker of a turn is "Claude". | The model's name from the record. | S | A7 |

#### The chat and the ticket sessions

| Path | What assumes Claude Code | The agy way | Size | Part |
|---|---|---|---|---|
| `crates/features/chat/src/session.rs:111` | The chat starts through the launcher with `bypassPermissions` and no guard. | The launcher's agy row. Question 3 covers the no-ask mode. | S | A1 |
| `crates/features/tickets/src/ticket.rs:709`, `parts.rs`, `work.rs`, `repomove.rs` | Every ticket kind starts through the launcher. A build resumes the plan's session by its uuid. | They do not change. The record holds the CLI and the id. | - | A1 |
| `crates/features/tickets/src/instructions.rs:25`, `:41` | "Open the skill ... with the Skill tool". The user's own skill file is `~/.claude/skills/<name>/SKILL.md`. | "Read the skill's file". The path is the same file on disk, which agy can read when the guard allows it. | S | A2 |

What the app sets for every session, and what agy needs:

| Name | Today | On agy |
|---|---|---|
| `PR_WATCH_BACKGROUND`, `PRW_STATE_DIR`, `PRW_SESSION_KIND`, `GH_BROWSER`, `GH_HOST`, `PATH`, `DOCKER_CONFIG`, `DOCKER_HOST` | Set at the start (`launch.rs:361`). | The same. Hooks and shell commands inherit them (tested for hooks). |
| The `prw` words a session may call (`shapes/session_surface.txt`) | Pinned by a test. | The same words. A session on either CLI calls the same `prw`. |

### 3.2 Skills, rules and agent files

#### The app's skills (`skills-prw/`, 15 skills)

Every skill's `name` equals its folder name. No skill uses `$ARGUMENTS`, `${CLAUDE_SKILL_DIR}` or an `@` import.

| Path | What assumes Claude Code | The agy way | Size | Owner |
|---|---|---|---|---|
| `prw-ticket-workflow/SKILL.md` (85 KB, 1092 lines) | Far over agy's 800 lines and 45 KiB per read (skills). agy would read the file in three parts and may miss one. | Split the file. The steps stay in `SKILL.md`, under 500 lines. The long parts move to `references/`. | L | new (K1) |
| The same file, lines 39, 63, 144, 428, 1051 and 1001, 1039 | The tools `mcp__ticketboard__open` and `mcp__ticket-settle__clear`, the commands `/ticketboard` and `/settle`, "the pane", "the mod" | "When the tool is there, call it. When not, go on." On agy the tool is never there. | S | new (K2) |
| The same file, lines 87, 351 to 378, 435 | ListAgents, ToolSearch and SendMessage find and message another session. `cd <repo> && claude` | No agy form for a message between two sessions. The text says "ask your user to tell that session". | S | new (K2) |
| `prw-pr-implement/SKILL.md` (42 KB, 462 lines) | Just under the 45 KiB read. Over the 24 KB cut of a preloaded body (skills). | Move the long examples to `references/`, as the folder already does for some. | M | new (K1) |
| `prw-writing-std/SKILL.md` (34 KB), `prw-pr-fix/SKILL.md` (28 KB) | Over the 24 KB cut of a preloaded body | Fine for a read on demand. Check that the app's sessions never preload them. | S | new (K1) |
| `prw-pr-fix/SKILL.md:56`, `prw-pr-implement/SKILL.md:446` | "The Agent tool" for a sub-search | "A subagent, when your CLI has one." On agy the tool is `invoke_subagent` (hooks). | S | new (K1) |
| `prw-pr-fix/SKILL.md:57` | "Monitor", and a Bash timeout of 600000 | "Wait for the command to end." The build wait is already a `prw` word (`prw wait build`). | S | new (K1) |
| `prw-pr-fix/SKILL.md:129`, `:252`, `prw-pr-implement/SKILL.md:456`, `prw-check-reference/SKILL.md:40`, `prw-pr-review/SKILL.md:33` | The Grep, Glob and Read tools by name. The Bash tool's `description` field. | "Search" and "read the file". On agy the guard reads `toolSummary` in place of `description`. | S | new (K1) |
| `prw-pr-fix/SKILL.md:77`, `prw-pr-implement/SKILL.md:439` | "A hook sends a turn back." | True on agy through the Stop hook's `continue` answer (hooks). The text stays. | - | - |
| `prw-pr-fix/SKILL.md:151`, `:172`, `prw-pr-implement/SKILL.md:197` | "The repo's CLAUDE.md" is read as loaded rules. | agy never loads a CLAUDE.md. The session's rules file says "read the repo's CLAUDE.md and AGENTS.md first". | S | A2 |
| `prw-pr-fix/SKILL.md:195`, `prw-pr-implement/SKILL.md:271` | "Claude Code's own default" attribution lines are banned. | The ban names every agent's lines. Needed whatever the answer to the attribution check is. | S | new (K1) |
| `prw-verify-changes/SKILL.md:46`, `:148` | The folder `CLAUDE_JOB_DIR`, with `/tmp` as the fallback | The fallback works on agy. Nothing to do. | - | - |
| Six skills with `when_to_use` (`prw-local-work`, `prw-pr-check`, `prw-pr-conflict`, `prw-pr-fix`, `prw-pr-implement`, `prw-session-watch`) | A Claude Code key. agy reads only `name` and `description` (skills). | Fold the text into `description`, within 1,024 characters. | S | new (K1) |
| Six skills with `allowed-tools` in Claude Code's words (`Read Edit Grep Glob`, `Bash(prw read refs *)`) | A portable key with Claude-only values | agy ignores the key (skills lists two keys only). The app's `permissions` rules do this job for a session. The key stays for Claude Code. | - | - |
| Six footers "Claude should edit it" | A word only | "Your agent should edit it." | S | new (K1) |
| `THIN-SKILL.example.md` in eight folders, `TEAM.example.md` | The user's own small skill in `~/.claude/skills/<plain name>` loads the `prw-` skill. | agy never sees `~/.claude/skills`. Question 7. | S | new (K3) |

#### Which skills each kind of app session loads today

The source is `crates/features/guard/src/kinds.rs` (`spec(kind).skills`).

| Kind | Skills | Session-only (from the plugin folder) |
|---|---|---|
| review | `prw-pr-review`, `prw-check-reference`, `prw-jira-ticket`, `code-style-rules`, `prw-writing-std` | none |
| fix | `prw-pr-fix`, `prw-tests`, `prw-diagnose`, `prw-check-reference`, `prw-jira-ticket`, `code-style-rules`, `prw-verify-changes`, `prw-writing-std` | `prw-pr-fix` |
| conflict | `prw-pr-conflict`, `prw-writing-std` | `prw-pr-conflict` |
| check | `prw-pr-check`, `prw-tests`, `prw-diagnose`, `prw-verify-changes`, `prw-writing-std` | `prw-pr-check` |
| plan | `prw-pr-implement`, `prw-tests`, `prw-jira-ticket`, `prw-check-reference`, `prw-ticket-workflow`, `prw-writing-std` | `prw-pr-implement` |
| local | `prw-local-work`, `prw-jira-ticket`, `prw-check-reference`, `prw-writing-std` | `prw-local-work` |
| build | `prw-pr-implement`, `prw-pr-fix`, `prw-tests`, `prw-diagnose`, `prw-jira-ticket`, `prw-check-reference`, `prw-ticket-workflow`, `code-style-rules`, `prw-verify-changes`, `prw-writing-std` | `prw-pr-implement`, `prw-pr-fix` |
| watch | `prw-session-watch` | `prw-session-watch` |
| chat, mine | none | none |

`code-style-rules` is the user's own skill in `~/.claude/skills`. The app does not ship it.

A step inside a session names its skill in the prompt, for example "Use the prw:prw-pr-implement skill."
The places are `crates/features/sessions/src/options.rs:146` and `crates/features/tickets/src/back.rs:33`, `parts.rs:29`, `round.rs:175`, `ticket.rs:665`.

#### The dev tools' skills, agent files and prompts

| Path | What assumes Claude Code | The agy way | Size | Owner |
|---|---|---|---|---|
| `dev/skills/{devboard,egui,handover,progress,settle,ux-check}/SKILL.md`, linked into `.claude/skills/` by `prw-dev run setup board` | Claude Code finds skills in `.claude/skills/`. agy does not look there. | One tracked file, `.agents/skills.json`, that names `dev/skills` and a few of `skills-prw` (discovery). No links, no copies. | S | new (R2) |
| `dev/skills/settle/SKILL.md`, `dev/skills/handover/SKILL.md` | `/settle` and `/handover` end by a clear and a resume. A Stop hook and the settle mod do the clear. | The steps up to the hand-over note work on agy. The clear is the person's `/clear`. The resume is the note pasted as the next prompt. | S | new (D5) |
| `dev/skills/devboard/SKILL.md`, `dev/skills/progress/SKILL.md` | `disable-model-invocation`, so only `/devboard` runs the skill | No such key on agy. The description must say "only when asked". | S | new (R2) |
| Four dev skills with `when_to_use` (`devboard`, `egui`, `progress`, `ux-check`) | A Claude Code key | Fold into `description`. | S | new (R2) |
| `dev/skills/egui/SKILL.md:22` | A line that starts with `!` runs a command when the skill loads. | agy shows the line as text. Write "run this command first" above the line. | S | new (R2) |
| `dev/skills/ux-check/SKILL.md:94`, `dev/skills/progress/SKILL.md:31` | The path `.claude/skills/<name>/...` | The path `dev/skills/<name>/...`, which is true for both. | S | new (R2) |
| `.claude/skills/mode/SKILL.md` (in the main checkout only, not in git) | `argument-hint`, CronList, CronDelete, TaskStop, `/clear`, a file in `~/.pr-watch/` | Out of this plan. The file is local and its watch part is being removed by `setup hooks`. | - | none |
| `dev/agents/{build,dig,item,mockup}.md`, linked into `.claude/agents/` | The dev chat's agent types. Keys `name`, `description`, `model` (`sonnet`, `opus`) and `effort`. | agy agent files in `.agents/agents/` with agy's keys (subagents). `model` takes only `inherit`, `flash_lite`, `flash` or `pro`. No effort key. | M | new (D5) |
| `dev/agents/mockup.md:10` | Loads the skill `frontend-design`, a Claude Code plugin skill that is not in the repo. | Not on agy. The agent goes on with `ux-check` and `egui`. | - | none |
| `dev/agents/item.md:12`, `dev/agents/build.md:13`, `:24`, `:33` | "An Agent call with model and effort", the Edit and Write tools, auto mode, a run in the background | The word table of section 4.4. | S | new (D5) |
| `dev/runner/prompt.md` (12 KB), lines 19, 35 to 41, 82, 87 | The build prompt names the Skill tool, `create-skill`, `~/.claude/skills/update-skill`, the Agent tool with Explore, and CLAUDE.md. | `dev/runner/prompt-agy.md` already corrects this for an agy session. It says no Agent tool, a skill is a file, read BUILDING.md first. | - | done |
| `dev/runner/prompt-plan.md:14` | "The Agent tool, model haiku, subagent type Explore" | The same note covers it. agy's built-in `research` subagent is the nearest tool (subagents). | S | new (D3) |
| `dev/runner/prompt-agy.md` (10 lines) | The note every fresh agy runner session gets | It grows by the word table of section 4.4. | S | new (D3) |
| `dev/runner/charter.md`, `prompt-review.md`, `prompt-cloud.md`, `prompt-tools.md` | Mostly CLI-neutral. `prompt-tools.md:42` runs `prw-dev run check`, which runs `claude plugin test`. | See 3.3: the check's plugin parts need `claude` on the Mac. | - | D3 |

#### Rules files

| Path | What assumes Claude Code | The agy way | Size | Owner |
|---|---|---|---|---|
| `CLAUDE.md` (root, 869 bytes) | Claude Code loads the file. The file points at BUILDING.md and DECISIONS.md. | agy loads the root `AGENTS.md` (7.5 KB), which already holds the same pointers and the hand rules. | - | done |
| Root `AGENTS.md` | Written for "an agent that is not Claude Code". Claude Code never loads the file, because a CLAUDE.md exists. | The file stays agy's. The root CLAUDE.md does not import it, or the hand rules would load into every Claude session. | - | - |
| Root `AGENTS.md` | No line about this plan, no word table | One line that points at this file, and the table of section 4.4. | S | this plan, then new (R1) |
| `dev/ticketboard/CLAUDE.md` (3.7 KB) | No AGENTS.md beside the file. agy working in that folder gets no rules. | Move the text to `dev/ticketboard/AGENTS.md`. The CLAUDE.md becomes one line, `@AGENTS.md`. | S | new (R1) |
| A user's repo: its own `CLAUDE.md` files | Claude Code loads them in the app's sessions. | agy does not. The session's rules file tells the session to read them. | S | A2 |
| `~/.claude/CLAUDE.md` | The maintainer's own rules for every project | `~/.gemini/AGENTS.md` (rules). The maintainer's file. Question 9. | - | question 9 |
| `.claude/rules/`, `GEMINI.md`, `.agents/` | None of them exists in the repo today. | `.agents/` is new with part R2. | - | - |

## 4. Skills per stage and step

The maintainer asked: "how do we adapt skills per stage / step? currently we use claude skills".

The short answer has three lines.

- The skills stay the same files. Both CLIs read `SKILL.md` folders.
- What changes is how a session gets its set. Claude Code gets a plugin folder. agy gets a session folder with `.agents/` inside.
- A step still names its skill in the prompt. That works on both.

### 4.1 Today's map

| Who | Stage or step | How the skills get there | Which skills |
|---|---|---|---|
| The app | Each kind of session (review, fix, conflict, check, plan, local, build, watch) | Links in `~/.claude/skills/` for the shared ones. `--plugin-dir <state>/session-skills` for the six session-only ones. Allow rules `Skill(<name>)`. | The table in 3.2 |
| The app | A step inside a session (a fix round, a build part, a move back to planning) | The prompt says "Use the prw:<skill> skill." | One skill per step |
| The app | A one-shot question (ticket triage) | `claude -p --tools Read,Glob,Grep,Skill` | Whatever the prompt names |
| The devboard | The runner stages plan, build and review | The work folder is a worktree, so Claude Code finds `.claude/skills/` only where setup linked it. The prompts name skills by word. | plan: `prw-writing-std`. build: `prw-writing-std`, `create-skill`, `update-skill`. review: none. |
| The devboard | doctor, triage, docsweep, docsfull, groom | A prompt built in Rust. No skill. | none |
| The devboard | check, sonar fix, release | No session of their own. | none |
| The devboard | A runner stage on agy (today, the Antigravity source) | `dev/runner/prompt-agy.md` says "a skill your task names is a file, read it". | The same names, read as files |
| The dev chat | Its agent types build, dig, item, mockup | `.claude/agents/<name>.md`, linked from `dev/agents/`. Each file names its skills in its text. | dig: `prw-writing-std`. mockup: `ux-check`, `frontend-design`, `egui`. build, item: none. |
| The dev chat | Its own flow | `.claude/skills/` linked from `dev/skills/`. `/settle`, `/handover`, `/devboard`. | `settle`, `handover`, `devboard`, `egui`, `progress`, `ux-check` |
| The ticketboard | The ticket steps | The user's own `ticket-workflow` skill loads `prw-ticket-workflow`. The mod shows the steps. | `prw-ticket-workflow` |

### 4.2 The agy mechanism for the app: one folder per session

The dev chat tested this on 2026-12-04. agy reads `.agents/` in a folder passed with `--add-dir`.

At each start of an agy session the launcher builds this folder under the app's state folder:

```text
<state>/session-agents/<session id>/
└── .agents/
    ├── AGENTS.md            the kind's rules and the word table (4.4)
    ├── hooks.json           the five hooks, each a `prw` command with the session's id
    └── skills/
        ├── prw-pr-fix/      one folder per skill of the kind
        ├── prw-tests/
        └── code-style-rules/
```

Then it runs `agy --add-dir <that folder> ...`.

| Need | Claude Code today | agy with the session folder |
|---|---|---|
| Only this kind's skills | `--plugin-dir` and `Skill(<name>)` allow rules | Only this kind's skill folders are in `.agents/skills/`. |
| The source of a skill | `<state>/skills/<name>`, the user's copy with their edits | The same copy, by a link. A copy when agy does not follow links (not tested). |
| The user's own skill (`code-style-rules`) | `~/.claude/skills/<name>` | A link to the same folder. |
| The session-only skills | Named `prw:<skill>` by the plugin | Named `<skill>`. The prompt's skill name comes from the `Cli` table. |
| A step names its skill | "Use the prw:<skill> skill." | "Use the <skill> skill." agy lists every skill's name and description at each turn and reads the file (skills). |
| The rules of the kind | `--append-system-prompt-file` | `.agents/AGENTS.md`, always on (rules). The SessionStart hook's `injectSteps` is the second way (tested). |
| The hooks of the session | `--settings` | `.agents/hooks.json` (tested) |
| A missing skill stops the start | `skillcheck::Plugin::has` reads the plugin folder. | The same check on the session folder. |
| "Unknown skill" in the transcript | `skillcheck::refused_in` | agy has no Skill tool, so no such text. The check is skipped on the agy row. |
| The end of the session | Nothing to remove. | The folder is removed with the session's record. |

Limits to keep (skills):

- A build session gets ten skills. Their names and descriptions fit agy's 20,000-token budget.
- `prw-ticket-workflow` is too long for one read. Part K1 splits the file before a plan or build session runs on agy.

Two more ways were weighed.

| Way | Why not |
|---|---|
| An agent file per kind, started with `agy --agent prw-<kind>` and a `skills` list | From the docs only. A wrong tool name in the file can hang the agent. Nothing is gained over the session folder. |
| One installed plugin for the app | On for every agy session on the Mac. No way to give a kind only its own skills. |

My pick is the session folder, because it is the only way that was tested and it touches nothing outside the app's state folder.
The downside of my pick is one more folder per session, and a guard rule that keeps the session from editing its own hooks.

### 4.3 The agy mechanism for the dev tools: files in the repo

The pr-watch repo is our own, so tracked files in `.agents/` are fine here.

| Need | Claude Code today | agy |
|---|---|---|
| The dev skills in a hand session or the dev chat | Links in `.claude/skills/`, made by `prw-dev run setup board` | One tracked file `.agents/skills.json` (discovery). No links. |
| The dev chat's agent types | Links in `.claude/agents/` | Tracked files `.agents/agents/<name>.md` with agy's keys. The text is the same as `dev/agents/<name>.md`. |
| A runner stage's skills | Named in the prompt | Named in the prompt, and found through the same `.agents/skills.json`, because a worktree has the file too. |
| A runner stage's guard | `--settings` with a PreToolUse hook | A stage folder with `.agents/hooks.json`, passed with `--add-dir`, as the app does. |
| The dev session's hooks | `.claude/settings.local.json`, written by `prw-dev run setup hooks` | `.agents/hooks.json` in the clone, written by the same command and kept out of git. |

The `.agents/skills.json` file:

```json
{
  "entries": [
    { "path": "dev/skills" },
    { "path": "skills-prw", "include_only": ["prw-writing-std", "prw-tests", "prw-verify-changes", "prw-diagnose"] }
  ]
}
```

Not tested. Check the file with `/skills` in agy before relying on it.

An agy agent file for the dev chat, with made-up text:

```markdown
---
name: dig
description: Digs into one waiting topic, read only, and writes its facts in the topic's file.
mainAgent: false
subagent: true
model: pro
---

(the same text as dev/agents/dig.md)
```

Leave `tools` out. Then the agent gets every tool, and no wrong name can hang it.

What agy cannot do here:

| Claude Code | agy |
|---|---|
| The dev chat picks an agent's model and effort for each call. | An agent file picks a tier only: `inherit`, `flash_lite`, `flash` or `pro` (subagents). |
| An agent runs in its own worktree (`isolation: worktree`). | `invoke_subagent` has a `Workspace` choice: `inherit`, `branch` (its own worktree) or `share` (subagents). |
| A skill runs only on its `/command` (`disable-model-invocation`). | Every skill is a command and may also load by itself. |

### 4.4 The word table

This table goes into the root AGENTS.md, into `dev/runner/prompt-agy.md` and into the app's session rules for agy.
A skill's text then stays in plain words, and the table says which tool that is.

| In a skill or a note | Claude Code | agy (hooks, reference) |
|---|---|---|
| Run a command | Bash | `run_command` |
| Read a file | Read | `read_file` |
| Change a file | Edit, MultiEdit | `edit_file` |
| Write a file | Write | `write_file` |
| Search the code | Grep, Glob | A search command through `run_command`. No tool of its own is listed. |
| Start a helper agent | Agent, with a type such as Explore | `invoke_subagent`. The built-in `research` agent is the read-only one. |
| Ask the person a question with choices | AskUserQuestion | `ask_question` |
| Message another agent | SendMessage | `send_message`, inside one agent tree only |
| Find another session | ListAgents | None. Ask the person. |
| Stop or watch a background task | TaskStop, Monitor | `manage_task` |
| A timer or a repeat | CronCreate, CronList, CronDelete, ScheduleWakeup | `schedule` |
| Load a skill | The Skill tool, or `/<name>` | Read the skill's `SKILL.md`, or `/<name>` |
| Load a tool that is not loaded yet | ToolSearch | Not needed. `call_mcp_tool` loads an MCP tool on its first call. |
| An MCP tool | `mcp__<server>__<tool>` | `call_mcp_tool`, or `mcp_<server>_<tool>` |
| Search the web | WebSearch, WebFetch | `search_web` |
| Clear the chat | `/clear`, or the settle mod's tool | `/clear`, typed by the person |
| Change model or effort | `/model`, `/effort` | `/model`, `/effort` |
| Reload skills | `/reload-plugins` | `/skills reload` |
| The repo's rules | CLAUDE.md | AGENTS.md. Read a CLAUDE.md as a file when the repo has one. |
| Memory | The memory folder, loaded by itself | `dev/memory/MEMORY.md`, read as AGENTS.md says |

### 4.5 What a skill's text must follow from now on

| Rule | Why |
|---|---|
| Frontmatter holds `name`, `description`, `metadata`, and `allowed-tools` only where Claude Code needs it. | agy reads two keys. The Agent Skills spec lists six. |
| `description` says when to use the skill. No `when_to_use`. | One text for both CLIs. |
| `SKILL.md` stays under 500 lines and 24 KB. Longer parts go to `references/`, one level deep. | agy's read limits, and the spec's own advice. |
| The text names an action, not a tool. "Read the file", not "the Read tool". | The word table maps it. |
| A tool only one CLI has is written as "when you have it". | The same skill runs on both. |
| No line that runs a command at load (`!` and a backtick). | agy shows it as text. |
| A path to a skill's own file starts at the skill's folder, never at `.claude/skills/`. | The folder differs per CLI. |

`prw writing check` can hold the first three rules for skill files. That is part K1's last step.
