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
