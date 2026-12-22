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

## In short

Four findings change the work most.

| # | Finding | What it means | Who must act |
|---|---|---|---|
| 1 | A runner stage on agy runs with no guard today. It skips every permission. | Only git's own hooks stand between an agy stage and a bad command. | The dev chat queues part D3 first (size M). |
| 2 | With Antigravity picked, the app sends the job's code and tickets to Google. `crates/` has no check for this. | The devboard keeps company work off agy. The app would not. | The maintainer answers question 1 before the pick is used on a job repo. |
| 3 | One folder passed with `--add-dir` gives an agy session its own skills, hooks and rules (tested). | This is the mechanism for the app's sessions and for runner stages. Nothing is written into a user's repo or into `~/.gemini/`. | The app item's build (parts A1 to A3). |
| 4 | Four things have no agy form. | The ticketboard and the two mods. The list of your own live sessions. Messages between sessions. The plan's week and 5-hour read. | Nobody. They stay Claude Code only (section 5.7), or get a stand-in (questions 5, 6 and 11). |

The plan is section 5. The way to go on by hand in agy is section 6.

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

Dates that matter: the end of the Claude plan's period and the start of the Google plan.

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
| Rules | My pick is AGENTS.md as the rules file wherever one text fits both CLIs, with a CLAUDE.md that imports it. | agy never reads CLAUDE.md. Claude Code reads an import. One text, no drift. | The root keeps two files, because its AGENTS.md holds hand rules that a Claude session must not load (section 3.2). |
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
| Ask or do not ask | `--permission-mode dontAsk` or `bypassPermissions` | `--settings` `permissions` rules, `--mode`, or `--dangerously-skip-permissions` (help). The guard still refuses (tested with an allow rule). Question 3 has the pick. |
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
| Tool names | `Bash`, `Read`, `Edit`, `Write`, `Glob`, `Grep` | `run_command` (`CommandLine`), `read_file` or `view_file`, `edit_file`, `write_file` (`Path`). The runners' stream shows more names (section 2.5). Check C4 settles the list. |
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
| The devboard's recorded agy stream names other tools than the hooks page: `view_file`, `list_dir`, `replace_file_content`, `multi_replace_file_content`, `write_to_file`, `sed_file`, `grep_search` and `find_by_name`. Its argument keys are `CommandLine`, `Path`, `AbsolutePath`, `TargetFile`, `File` and `Query`. | `dev/board-window/src/cmds/livestream.rs:26` (`AGY_KIND`, `AGY_WHAT`) | from real runs of the runners |
| So a guard that matches only `edit_file` and `write_file` may miss a write. Check C4 records the names PreToolUse sends. Until then the guard treats both lists as writes. | this plan | no |
| Sidecars are for the Antigravity App only. Out of scope. | sidecars | - |
| C1: `agy` commits without any co-author or "generated with" attribution line. | build check | tested by the build, 2026-12-05 (`git log -1 --format=%B`) |
| C3: `.agents/AGENTS.md` in an `--add-dir` folder loads as rules. | discovery, rules | tested by the build, 2026-12-05 |
| C7: `agy -i "<prompt>" --add-dir <folder>` keeps the screen open in tmux and fires flat `SessionStart` and `Stop` hooks. `--conversation <id>` resumes the same session and fires the folder's hooks. | hooks, reference | tested by the build, 2026-12-05 |
| C8: Without `trustedWorkspaces`, agy asks "Do you trust the contents of this project?" (`> Yes, I trust this folder` / `No, exit`). Passing `--settings '{"trustedWorkspaces":[...]}'` skips the prompt. | reference | tested by the build, 2026-12-05 |
| M1: `agy -p "say ok" --model gemini-4-neon` with no `--effort` answers cleanly. | reference | tested by the build, 2026-12-05 |
| C2: agy does NOT discover a symlinked skill folder in `.agents/skills/`; a copied folder IS listed in Available skills. SessionFolder copies skill folders. All five hooks (`SessionStart`, `PreInvocation`, `Stop` as flat arrays; `PreToolUse`, `PostToolUse` as matcher groups) fired in one run. | discovery, hooks | tested by the build, 2026-12-05 |
| C4: PreToolUse sends `read_file` (`Path`), `edit_file` (`Path`, `Target`, `Replacement`), `write_file` (`Path`, `Content`), and `run_command` (`CommandLine`, `toolSummary`). | hooks | tested by the build, 2026-12-05 |
| C5: A PreToolUse hook that exits 1 blocks the tool on agy 1.5.24 (`write_file` did not run). The guard also prints `{"decision":"deny"}` and exits 0 on errors or panics. | hooks | tested by the build, 2026-12-05 |
| C6: `--settings '{"permissions":{"deny":["command(...)"]}}'` blocks matching shell commands even under `--dangerously-skip-permissions`. | permissions | tested by the build, 2026-12-05 |
| Orchestrator guard run: `gemini-pro-orchestrator-neon` fired PreToolUse for `exit_plan_mode`, the executor's `write_file` (blocked), and `enter_plan_mode`. Both Orchestrator rows stay in `Models`, and `Call::Helper` allows `exit_plan_mode` and `enter_plan_mode` when `orchestrator: true`. | hooks, orchestrator | tested by the build, 2026-12-05 |
| Telemetry check: On agy 1.5.24, `--settings '{"telemetryEnabled":false}'` (inline or file) fails with `Error: --settings: unknown setting "telemetryEnabled"`. `telemetryEnabled` is accepted only in `~/.gemini/antigravity-cli/settings.json` (which PR Watch never writes). `--settings` overlays only the keys it passes, so the user's `telemetryEnabled: false` stays in force. | settings | tested by the build, 2026-12-05 |
| C9: `statusLine` in `--settings` receives Claude Code's payload (`cwd`, `session_id`, `conversation_id`, `transcript_path`, `model`, `workspace`, `context_window`) plus `product: "antigravity"` and `agent_state`. | settings | tested by the build, 2026-12-05 |
| C11: `transcript_full.jsonl` writes `USER_INPUT` (`content` wrapped in `<USER_REQUEST>...</USER_REQUEST>`), `PLANNER_RESPONSE` (`model`, `input_tokens`, `cache_read_tokens`, `output_tokens`, `content`, `tool_calls: [{"name","args"}]`), and one `GENERIC` step per tool call in order (`status: "DONE"|"ERROR"`, `error`, `content`). | logs | tested by the build, 2026-12-05 |
| C12: `ask_question` PreToolUse payload has `toolCall.name: "ask_question"` and `toolCall.args.questions: [{"question","options":[...],"is_multi_select":bool}]`. Its screen uses Down + Enter (`\x1b[B`, `\r`), the same keys as Claude Code. | hooks, tmux | tested by the build, 2026-12-05 |
| M2: `agy -p "<prompt>" --output-format json --print-timeout 60s --disable-slash-commands --settings '{"trustedWorkspaces":[...],"permissions":{"deny":["command(*)"]}}'` returns JSON with `"response"` and obeys the command deny list. | reference, permissions | tested by the build, 2026-12-05 |
| `agentapi`: When `ANTIGRAVITY_LS_ADDRESS` is set and `agentapi` is on `PATH`, `Agy::send_message` runs `agentapi send-message <conversationId> <text>`, falling back to the session host otherwise. | messaging | tested by the build, 2026-12-05 |
| C10: `agy usage --json` returns `{"command":{"data":{"groups":[{"name","description","buckets":[{"id","name","window","remaining_fraction","reset_time"}]}]}}}`. Usage reads these groups into Antigravity meter rows. | usage | tested by the build, 2026-12-05 |
| C15: Whether a running agy session breaks on `agy update` was not tested (no agy update arrived during the build). No update restart was built for agy. | update | not tested, 2026-12-05 |
| Compaction: agy's `SessionStart` hook fires only on a new conversation and carries no `source` field or compaction event, so PR Watch does not add a compaction line for agy sessions. | hooks | docs, 2026-12-12 |
| `SessionStart` comes with the first message of a new conversation, not before it. A resumed conversation (`--conversation <id>`) never sends it, not even with a message. | hooks | tested, agy 1.5.32, 2026-12-17 |
| `PreInvocation` comes before each model call, on new and resumed conversations: 4 times in a turn with 3 tool calls. Its `injectSteps: [{"userMessage": "..."}]` gives the model a whole user message in the same turn: 25,651 bytes on a new conversation, 8,184 bytes on a resumed one, with line breaks and a leading `/`. | hooks | tested, agy 1.5.32, 2026-12-17 |
| Hooks are on or off for each turn, by a switch agy reads at its start. A first turn that starts before the switch is read sends no hook word, and the guard, a hook too, does not refuse there. The next turn has both. So the opening line holds no task, and `prw event <id> prompt` hands it over. No flag, setting or environment variable for the switch was found. | hooks | tested, agy 1.5.32, 2026-12-17 |
| An opening line typed during a turn waits for the end of that turn, then makes a turn of its own with its own hook words. `lastUserInput` names it there, so the app leaves those words out. The opening line and the empty answer to it stand in `transcript_full.jsonl`. `parse_log` in `crates/core/src/cli/agy.rs` leaves them out for every reader. Antigravity's own list of conversations may still show that line as the title. | transcript | build, 2026-12-17 |
| In headless `-p` mode, `PreInvocation` fires on both fresh runs and resumed `--conversation` runs. Its `injectSteps: [{"userMessage": "..."}]` reply is worked on in the same run, and the stream's `result` is its answer. A second `.agents/hooks.json` in the working folder returning `systemMessage` arrives alongside the task. | hooks, reference | tested, agy 1.6.1, 2026-12-20 |
| In headless `-p` mode with a 45 s network hold or two failed connects, `agy` still waited for hooks. The `PreToolUse` guard refused the command. Runner stages still hand over the task only through `PreInvocation`, because `agy` gives no promise that it always waits. | hooks, reference | tested, agy 1.6.1, 2026-12-20 |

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

#### More places in the app, found by the agy sweep and confirmed in the code

| Path | What assumes Claude Code | The agy way | Size | Part |
|---|---|---|---|---|
| `crates/features/sessions/src/trust.rs:1`, `end.rs:142` | Reads Claude Code's screen for "Is this a project you created or one you trust?" and presses the keys for "Yes, I trust this folder". | agy also asks to trust a folder. Its setting `trustedWorkspaces` holds the answers (reference). The words and keys of its question are unknown. Check C8. | M | A1 |
| `crates/features/sessions/src/netstop.rs:5`, `crates/features/reviews/src/netcut.rs:31`, `crates/features/fix/src/stalled.rs:69` | Read Claude Code's screen for "Can't reach the API server" and "unable to connect to api", past its box signs. | agy's own words for a network error. Unknown until one is seen. Without them a cut-off agy session shows as stalled, not as "network". | M | A6 |
| `crates/features/sessions/src/doing.rs:17`, `did.rs:14` | The card's "what it does now" line maps `Bash`, `Edit`, `Write`, `Read`, `Grep`, `Glob`, `Agent`, `WebFetch` and their input keys. | The same map for agy's tool names and keys, from the `Cli` table. | S | A4 |
| `crates/features/sessions/src/worked.rs`, `history.rs`, `pulse.rs`, `crates/features/tickets/src/onbase.rs`, `crates/features/activity/src/turn.rs`, `sessionlog.rs`, `crates/features/serve/src/exportpress.rs`, `reports.rs` | More readers of Claude Code's log. They give worked time for Jira, the session's history, a task left in the background, the Activity page and the export. | One reader type that gives turns, tool calls and times for either CLI. Every place calls that type. Do not write a second reader in each place. | L | A4 |
| `crates/features/guard/src/limits.rs:160`, `:224` | The guard lets a session write its own scratchpad and read its `tool-results` under Claude Code's temp folder. | agy gives each session `artifactDirectoryPath`, the folder `brain/<id>` (tested payload). The guard allows that folder on the agy row. | S | A3 |
| All of `crates/` | No check keeps the job's code off agy. `git grep` finds no "agy" and no "antigravity" in `crates/`. The devboard has such a check (`dev/board-window/src/session/company.rs`). | Question 1 decides whether the app gets one. | S | A1 |
| `crates/features/install/src/uninstall.rs` | Uninstall removes what the app put into `~/.claude/`. | Under the session folder pick the app puts nothing into `~/.gemini/`. Uninstall removes `<state>/session-agents/`. | S | A2 |
| `crates/features/serve/src/terminal.rs:133` | The header `x-terminal-claude` carries the session's id. | The name stays. The value is agy's conversation id. | - | - |
| `.config/nextest.toml:21`, `crates/testkit/src/bin/warm-fakes.rs` | The fakes are built and warmed once before the tests. | The fake `agy` joins that list. | S | A1 |
| `crates/prw/tests/testsuite/shapes/pr_review_rules.txt` | Pins lines of the review skill's rules, such as "one plain command per Bash call" and "the Write tool". | The lines change when K1 puts the skill into plain words. Say so in that commit. | S | K1 |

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
| `dev/agents/{build,dig,item,mockup,work}.md`, linked into `.claude/agents/` | The dev chat's agent types. Keys `name`, `description`, `model` (`sonnet`, `opus`), `effort` and `maxTurns`. | agy agent files in `.agents/agents/` with agy's keys (subagents). `model` takes only `inherit`, `flash_lite`, `flash` or `pro`. No effort key. | M | new (D5) |
| `dev/agents/mockup.md:10` | Loads the skill `frontend-design`, a Claude Code plugin skill that is not in the repo. | Not on agy. The agent goes on with `ux-check` and `egui`. | - | none |
| `dev/agents/item.md:12`, `dev/agents/build.md:13`, `:24`, `:33` | "An Agent call with model and effort", the Edit and Write tools, auto mode, a run in the background | The word table of section 4.4. | S | new (D5) |
| `dev/runner/prompt.md` (12 KB), lines 19, 35 to 41, 82, 87 | The build prompt names the Skill tool, `create-skill`, `~/.claude/skills/update-skill`, the Agent tool with Explore, and CLAUDE.md. | `dev/runner/prompt-agy.md` already corrects this for an agy session. It says no Agent tool, a skill is a file, read BUILDING.md first. | - | done |
| `dev/runner/prompt-plan.md:14` | "The Agent tool, model haiku, subagent type Explore" | The same note covers it. agy's built-in `research` subagent is the nearest tool (subagents). | S | done (D3) |
| `dev/runner/prompt-agy.md` (10 lines) | The note every fresh agy runner session gets | It grows by the word table of section 4.4. | S | done (D3) |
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

### 3.3 The devboard and the runners (`dev/board-window`)

The devboard is ahead of the app. One source already runs `agy -p`. The six sources build is changing these files now.
The lines below are from main at 29c024db9, before that build landed. Read the files again after it lands.

#### What the agy path already does

| What | Where | Note |
|---|---|---|
| Starts `agy -p <prompt>` with `--conversation <id>` on a resume, `--dangerously-skip-permissions`, `--disable-slash-commands`, `--output-format stream-json`, `--model` and `--effort` | `src/session/agy.rs:53` (`Agy::args`) | `--settings {"modelProvider":"gemini"}` only with a Gemini key |
| Reads agy's stream: `init`, `step_update` and `result` events, the conversation id and the tokens | `src/cmds/livestream.rs:300` | Tokens only. No cost in dollars. |
| Reads agy's models and efforts through `agy acp` and keeps them in `state/agy-models.json` | `src/reader/agy.rs:250`, `:427` | `agy models` is not used. |
| Sees a refusal in the run's output and rests the source for an hour, or until the time the text names | `src/session/agy.rs:15`, `:141`, `src/session/pool.rs` | Billing and rate limit are told apart. |
| Gives a fresh agy session the note `dev/runner/prompt-agy.md` | `src/session/world.rs` (`agy_note`) | Skills are files, no Agent tool. |
| Keeps company work off agy | `src/session/company.rs`, `src/session/chain.rs` | A task that names a company repo never gets an agy step. |
| Finds the Google sign-in in agy's own log | `src/session/agylog.rs` | Reads `~/.gemini/antigravity-cli/log/`. |
| Counts an `agy -p` process as a session | `src/reader/sessions.rs:276`, `src/control/stopworld.rs:33` | Stop and pause see it. |
| Tests with a fake `agy` | `tests/sessionreal.rs:10`, `tests/agy.rs:398`, `fixtures/agy-*.json` | About 30 test files name agy. |

#### The hole to close first

A runner stage on agy runs with no guard today. This plan read the code and confirms the agy sweep's finding.

| Fact | Where |
|---|---|
| `Agy::args` passes `--dangerously-skip-permissions` and no hook, no `--add-dir`, no deny list. | `src/session/agy.rs:53` |
| A Claude stage gets the `screenguard` hook and a deny on timers through `--settings` and `--disallowedTools`. | `src/session/mod.rs:737`, `src/session/texts.rs:17`, `:45` |
| The repo has no `.agents/` folder, and this Mac has no `~/.gemini/config/hooks.json`. So no hook reaches an agy stage from elsewhere. | `git ls-files`, a look at the folder on 2026-12-04 |
| The pre-push and commit hooks of git still run. They are the only check on an agy stage. | `src/githooks.rs` |

The fix is part D3, size M. It is the first new devboard part. Section 5.6 has its files and tests.

#### What the agy path lacks, and what still assumes Claude Code

| Path | What assumes Claude Code | The agy way | Size | Owner |
|---|---|---|---|---|
| `src/session/mod.rs:737` (`claude_args`), `src/session/texts.rs:45` | A Claude runner session gets a PreToolUse hook through `--settings`. The hook runs `prw-dev run screenguard`. An agy session gets no hook and skips every permission. | A stage folder with `.agents/hooks.json`, passed with `--add-dir`. The hook runs the same `screenguard`, which must read agy's payload. | M | done (D3) |
| `src/cmds/screenguard.rs:90` | Reads `tool_input.command`. Blocks with exit 2. | Reads `toolCall.args.CommandLine`. Answers `{"decision":"deny"}` with exit 0. | S | done (D3) |
| `src/session/texts.rs:17` (`--disallowedTools ScheduleWakeup,CronCreate,CronDelete`) | A runner session must not set timers. | A PreToolUse deny on agy's `schedule` tool, in the same stage hook. | S | done (D3) |
| `src/session/mod.rs:737`, `src/session/world.rs:411` (`--strict-mcp-config`, `--mcp-config`) | A runner session gets the MCP servers of `~/.claude.json` without the sonar ones. | agy loads its own `mcp_config.json`. No flag narrows it for one run. Check what the maintainer's file holds. | S | new (D3) |
| `src/session/mod.rs` (the `!on_agy` branches), `src/session/goeson.rs:20`, `src/session/ends.rs` | A cut-off turn, a background task left running, a failed login, the Fable limit and the weekly limit are handled for Claude only. | agy's Stop payload has `terminationReason` and `fullyIdle` (hooks). The stream's `result` event already ends a run. Add only what a real run shows is missing. | M | new (D3) |
| `src/session/chain.rs:97` to `:111` | Every stage's step list ends with the Claude subscription. Claude is the fallback for every stage. | It stays. "Both, Claude Code the default" is this rule. With no Claude plan the last step fails and the stage waits. | S | new (D6) |
| `src/session/agy.rs:34` (`Agy::offered`) | Orchestrator models are filtered out. | The six sources build adds them for the Gemini subscription source, with planner and executor in `--settings`. | M | six sources |
| `src/reader/settings.rs:31` (the By size table), `src/session/chain.rs:209`, `src/session/equals.rs`, `src/reader/models.rs:5` | Cells hold Claude model names. Plan defaults to `opus`, build to `sonnet`. | One table per source. The Equal levels table goes. | L | six sources |
| `src/reader/settings.rs:70`, `src/cmds/setsetting.rs:205`, `src/ship/shipping.rs:136`, `src/toolsland/mod.rs:579`, `src/guard.rs:110`, `src/cmds/queuepropose.rs:124` | Rules keyed on a Claude model name. No Sonnet on review. One retry on Opus. The dev chat's agent model rules. The fold question on Sonnet low. | Each rule gets a word per source, or stays Claude-only and says so. The retry on Opus has no Gemini twin yet. | M | new (D3) |
| `src/cmds/usage/plan.rs:6` to `:85`, `src/cmds/usage/week.rs`, `src/cmds/usage/gate.rs`, `src/loops/gatewait.rs`, `state/gate.json` | The usage gate reads the Claude week and the 5-hour window from Anthropic's usage address, with the token of the keychain item `Claude Code-credentials`. | The usage gate claims Claude week room only for Claude subscription builds, and `agy -p "/usage"` reads Antigravity sign-in quota on need. | L | done (D4) |
| `src/cmds/limitalert.rs`, `src/cmds/healthcheck.rs:122`, `src/session/world.rs:358` | A notice titled "Claude usage". A health check with `claude auth status` and a ping of Anthropic's address. A login probe `claude -p "Say ok" --model haiku`. | The same three for agy, only while an agy source is on. | M | new (D4) |
| `src/reader/transcripts.rs:14`, `:100`, `src/reader/buildcosts.rs:24`, `src/cmds/buildcost.rs:128`, `src/reader/itemcosts.rs:303`, `src/cmds/usage/logs.rs:102` | Units and prices from `~/.claude/projects/<folder>/<id>.jsonl`. Weights and prices for Fable, Opus, Sonnet and Haiku. | Cost entries and estimates are per source in each source's own unit. They read agy `transcript_full.jsonl` tokens at weight `1.0`, API dollars, and bracketed sign-in quota `%`. | L | done (D4) |
| `src/reader/claudes.rs`, `src/reader/transcripts.rs` (`record_of`), `src/reader/models.rs:154` | The Sessions card lists live Claude sessions from `~/.claude/sessions/<pid>.json` and model names from `~/.claude.json`. | A hand agy session shows as a process only. No name, no first ask. | M | new (D5) |
| `src/cmds/livestream.rs:26` (`AGY_KIND`) | The list of agy tool names for the Live view. It lacks `edit_file` and `write_file`, the names of the hooks page. | Add both names. One list of agy tool names for the Live view and the guards, in one place. | S | done (D3) |
| `src/steps.rs`, `src/sessionview.rs:37` | An ended session opens only from Claude Code's log ("it is no Claude session"). The steps view reads only that shape. | Read agy's `brain/<id>` log, or the `.live` file the runner already keeps. | M | new (D4) |
| `src/reader/shares.rs` | Each lane's share of the week comes from Claude Code's logs. An agy build counts as nothing. | agy's tokens, shown apart (question 11). | M | new (D4) |
| `src/watchdog/world.rs:317` (`claude_at`), `src/watchdog/trouble.rs:193` | The watchdog sees a living session by the newest file in `~/.claude/projects`. A stuck agy session is ended with "it goes on as Claude". | The newest file under agy's `brain/` counts too. The line names the next source in the order, not always Claude. | M | new (D4) |
| `src/cmds/healthcheck.rs:19` | Three checks: GitHub, "Claude's servers", "Claude's login". The agy sweep says a red check pauses the runners even when agy works (not read here). | A red Claude check rests only the Claude sources. | M | new (D4) |
| `src/cmds/targetsweep/mod.rs:248` | The `SubagentStop` hook gives an `agent_id`, and the sweep cleans `.claude/worktrees/agent-<id>`. | No such event on agy. The timed sweep still cleans idle folders. | S | none |
| `src/workertab.rs:10`, `:46` | Worker tasks arrive as Claude Code's cross-session message and are answered with SendMessage. | None. | - | none |
| `src/cmds/endsession.rs` | Ending a session that is no runner checks its pid in `~/.claude/sessions/<pid>.json`. | A hand agy session cannot be ended from the devboard. | S | new (D5) |
| `src/cmds/sonarscan.rs`, `dev/sonar-project.properties:4` | The scan copies the mod's types and leaves `.claude/**` out. | Leave `.agents/**` out too, once the folder exists. | S | new (R2) |
| `src/ship/release.rs` (`APP_PATHS`, `NOT_SHIPPED`) | The release lists `AGENTS.md`, `CLAUDE.md` and `.claude-plugin/` as not shipped. | Add `.agents/` once it is tracked. | S | new (R2) |
| `src/cmds/devsetup/hooks.rs:88` to `:190` | `prw-dev run setup hooks` writes eight hooks into `.claude/settings.local.json`. They are the usage gate, `dev-guard`, the size reminder, the chat's room, the topics start, `dev-live-state`, `reply-check` and the target sweep. It also turns the settle mod on. | The same command also writes `.agents/hooks.json` in the clone. Four events map (SessionStart, PreInvocation, PreToolUse, Stop). `SubagentStop` has no agy event. | L | new (D5) |
| `src/bin/dev-guard.rs`, `src/guard.rs` | Reads `tool_name` and `tool_input` for Bash, Glob, Edit, Write, Agent and SendMessage. Blocks with exit 2. | Reads `toolCall`. Maps `run_command`, `edit_file`, `write_file`, `invoke_subagent` and `send_message`. Answers in agy's shape. | M | new (D5) |
| `src/cmds/sizereminder.rs`, `src/cmds/usage/chatroom.rs`, `src/topics.rs:205`, `src/cmds/replycheck.rs:120`, `src/bin/dev-live-state.rs` | Each reads Claude Code's hook payload (`transcript_path`, `session_id`, `source`) and answers in its shape (`additionalContext`, a block on Stop). | Each reads `transcriptPath` and `conversationId`. Added text goes out as `injectSteps`. A Stop block is `{"decision":"continue"}`. | M | new (D5) |
| `src/devchat.rs` | Knows the dev chat by its session title `pr-watch-dev` in Claude Code's transcript. | agy has no title in a hook payload. The tmux session's name, or a variable set at the start, must say so. | S | new (D5) |
| `src/chatdock.rs`, `src/chatprw.rs:19` | The chat dock hosts a session named `pr-watch-dev` through the app's own session host and chat (`prw-core`, `prw-chat`). | The dock gets agy when the app's launcher has its agy row. No work in the devboard beyond a pick. | S | A1, then new (D5) |
| `dev/settle-mod/` (`hooks/register.ts`, `plugin-types/`) | A Claude Code mod. It runs `/clear`, `/settle` and `/effort` for the chat, and hands tasks to worker tabs. | None. On agy the person types `/clear`. The settle steps up to the hand-over note are plain commands (`prw-dev settle save`). | - | none |
| `src/settle.rs:210`, `src/topics.rs` | `/settle` saves the hand-over, appends lessons to `dev/memory/checks.md`, moves the topic and marks a clear. A SessionStart hook after the clear reads the hand-over back. | The save works as a command. The read-back is the agy SessionStart hook's `injectSteps`. agy's SessionStart has no `clear` source, so the hook looks for the saved file. | M | new (D5) |
| `src/cmds/check/mod.rs:260` | `prw-dev run check` runs `claude plugin test` and `claude plugin validate` on the settle mod. | The `tests` and `plugin` parts need `claude` on the Mac. On a Mac with only agy, run the other parts: `prw-dev run check types readers window strings`. | S | new (D6) |
| `src/session/cloud.rs`, `src/session/cloudstart.rs` | The cloud build is `claude --cloud`. | None. Claude Code only. | - | none |
| `src/githooks.rs:15` | The commit hook strips "Co-Authored-By", "Claude-session" and "Generated with Claude Code". | The same hook strips agy's lines, once we know what they are. | S | new (D3) |
| `src/cmds/devsetup/machine.rs:161`, `mod.rs:36`, `board.rs:14` | Setup checks Claude Code's login, links `.claude/skills/` and `.claude/agents/`, and says "open Claude Code in the repo". | Setup also checks `agy`. The skills need no link (4.3). | S | new (D6) |
| About 30 texts: `src/session/mod.rs:313`, `src/session/waits.rs:8`, `src/control/pause.rs:104`, `src/tips.rs:25`, `src/watchdog/trouble.rs:173`, `src/side.rs:150`, `src/sessionview.rs:37`, `src/status.rs:24`, `src/cmds/mod.rs:116` | "The Claude week is full", "no Claude session starts", "Claude is not answering" | The source's name where the line is about one source. "Session" where it is about all. | M | new (D6) |

#### Files outside the repo that the devboard reads or writes for a CLI

| Place | Claude Code | agy |
|---|---|---|
| Session logs | `~/.claude/projects/<folder>/<id>.jsonl` (read) | `~/.gemini/antigravity-cli/brain/<id>/.system_generated/logs/transcript_full.jsonl` (not read yet) |
| Live sessions | `~/.claude/sessions/<pid>.json` (read) | none known |
| Settings | `.claude/settings.local.json` in the clone (written), `~/.claude/settings.json` (the ticketboard part writes the marketplace) | `.agents/hooks.json` in the clone (to write). `~/.gemini/antigravity-cli/settings.json` is never written. |
| MCP list and model names | `~/.claude.json` (read) | `~/.gemini/config/mcp_config.json` (not read) |
| Memory | `~/.claude/projects/<clone>/memory`, a link to `dev/memory` (written) | none |
| Keychain | `Claude Code-credentials`, `pr-watch-api-key` (read) | `prw-gemini-api-key` (read) |
| Sign-in | `claude auth status` | `~/.gemini/antigravity-cli/log/` (read) |
| Network | Anthropic's usage address and a ping | none |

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
| `crates/ticketboard/src/names.rs:97`, `src/locate.rs` | Finds the ticket in the session's first prompt, by `/ticket-workflow start <key>` or by the app's "let's work on <key>". | The app's prompt reads the same on agy. | - | - |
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
| `docs/development/dev-tools.md` (22) | "Continue on another Mac" names Claude Code's login. The runners start `claude`. The Antigravity section (lines 388 to 448) says "Google AI" and `antigravity key\|signin`. | The six sources. "Google AI". A line on running the dev chat in agy. | M | six sources, then new (D6) |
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
| `session-settings.md` (13 hits) | The model and effort chain. It reads Claude Code's `/model` list, `.claude.json` and `ANTHROPIC_MODEL`. Also the "Claude week" gate. | A1 (the model list), D4 (the gate) |
| `chat-sessions.md` (7) | The chat is "your own Claude session". Claude Code holds messages between sessions. | A5 |
| `usage-tab.md` (6), `usage.md` (2) | The plan's % comes from Claude Code's keychain login and Anthropic's usage address. | A6 |
| `watchdog.md` (4) | The devboard reads `~/.claude/projects/*/*.jsonl` to see a stalled service. | D4 |
| `state-machine.md` (1), `stop-start.md` (3) | `claude --resume`, `claude -p` pids | A1, D3 |
| `controls-list.md` (lines 205, 211, 212) | Three controls sit under "Claude Code". The routes are `/api/settings/claude/...`. | A1. The new pick adds one line and a scene (BUILDING.md, Tests). |
| `plugin-architecture.md` (7), `devboard.md` (14), `tools-runner.md` (2), `plan-build-split.md` (1) | Runner and board design in Claude Code words | D3 |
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
| `dev/board-window/tests/session.rs`, `sessionreal.rs`, `held.rs`, `devsetup.rs`, `replycheck.rs`, `sessionview.rs`, `devchat.rs` | The source "claude", a fake `claude` script, `.claude/settings.local.json`, `transcript_path` in a hook payload, `~/.claude/projects` | About 30 test files already name agy. New agy stages add cases there. | M | six sources, then new (D3, D4) |
| `prw-dev run strings` | Words from `~/.pr-watch-dev/strings.txt`, a file outside the repo | Nothing, unless that file lists a Google word. | - | - |

### 3.6 Memory (`dev/memory`)

| Path | What assumes Claude Code | The agy way | Size | Owner |
|---|---|---|---|---|
| `dev/memory/` (33 files, 142 KB) | Claude Code's own memory folder. Claude Code loads `MEMORY.md` at every start and writes notes there by itself. | agy reads the folder only because the root AGENTS.md tells it to (item 5 of "Read first", and the import on the last line). | - | done |
| `dev/board-window/src/cmds/devsetup/folders.rs:257` (`Folders::memory`) | `prw-dev run setup memory` links `~/.claude/projects/<clone path>/memory` to `dev/memory`. | Nothing to link. agy has no project memory folder that a file can point at. | - | none |
| Root `AGENTS.md`, the last line | `@[MEMORY.md](dev/memory/MEMORY.md)` is Claude Code's import form. | Unknown whether agy expands it. Line 26 already tells agy to read the file, so the index still loads by a read. | S to test | new (R1) |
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

## 4. Skills per stage and step

The maintainer asked how we adapt per-stage skills when moving beyond Claude Code skills.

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
| Search the code | Grep, Glob | `grep_search` and `find_by_name` (seen in the runners' agy stream), or a search command through `run_command` |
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

## 5. The plan

### 5.1 The parts at a glance

"By hand in agy" says whether a hand session in agy can build the part safely.
"Yes" means words and small files. "With care" means Rust with tests, one part per session.

| Part | What | Size | Needs first | Item | By hand in agy |
|---|---|---|---|---|---|
| C | The checks: fifteen small agy runs that turn "unknown" into "tested" | S | nothing | none. A hand job. | yes, the maintainer runs them |
| R1 | Rules files: the ticketboard's AGENTS.md, the word table, the memory limits | S | nothing | new, tools lane, docs | yes |
| R2 | `.agents/skills.json` and the dev skills' frontmatter | S | C13, C14 | new, tools lane, docs | yes |
| D1 | The six sources, with the Orchestrator and the Gemini By size table | L | nothing | six sources, in flight | no, a build agent has it |
| A1 | The `Cli` table, the pick in Settings, the record's CLI, the agy launch | L | C3, C7, C8 | app item, part 1 (done, 2026-12-05) | with care |
| A2 | The session folder: skills, rules, hooks file | M | A1, C2, C3 | app item, part 2 (done, 2026-12-05) | with care |
| A3 | The guard on agy | M | A1, C4, C5, C6 | app item, part 3 (done, 2026-12-05) | with care |
| A4 | Events, card states and the agy transcript | L | A2, C9, C11, C12 | app item, part 4 (done, 2026-12-05) | with care |
| K1 | The skills in CLI-neutral words, and the two long skills split | L | nothing | new, app lane, docs | yes |
| K2 | The ticket skill treats the board's tools as optional | S | nothing | new, app lane, docs. Folds into K1. | yes |
| D3 | A runner stage on agy gets a guard, no timers, and the right ends | M | C4, C5 | guard, timers, tool list and prompt note done; commit hook strip waits for C1, ends and model rules remain | with care |
| A5 | Messages, one-shot calls, install and login checks | M | A1, question 6 | app item, part 5 (done, 2026-12-05) | with care |
| A6 | Usage: units from agy's transcript, the plan's meters, the limit words | M | A4, C10, question 11 | app item, part 6 (done, 2026-12-05) | with care |
| D4 | The devboard's gate, costs and health for agy | L | C10, question 11 | per-source costs, gate claims and `/usage` quota reads done; health, limit alert and shares remain | with care |
| D5 | The dev chat in agy, with hooks, dev-guard, agent files and settle without the mod | L | R2, D3, question 10 | new, tools lane | no. It changes the hooks of the session that builds it. |
| A7 | Words on screen, the update restart, the docs pages | M | A1 to A6 | app item, part 7 (done, 2026-12-05; C15 not tested, no restart) | yes for the docs |
| D6 | The devboard's words, setup, check and `dev-tools.md` | M | D1 | new, tools lane | yes for the docs |
| K3 | The user's own skills for their own agy sessions | S | question 7 | new, app lane | with care |

The ticketboard has no part. Section 3.4 says why.

### 5.2 The order

| Step | Parts | Why here |
|---|---|---|
| 1 | D1 | In flight. It gives the dev runners the Gemini subscription, which is the trial the maintainer asked for. |
| 2 | C | Half a day by hand. Every later part builds on a tested fact and not on a docs page. |
| 3 | R1, R2 | Small and safe. They make every hand session in agy better, which matters most if the Claude week runs out. |
| 4 | D3 | A safety hole today, confirmed in the code. A runner stage on agy skips every permission and has no guard. Do this before any other new devboard part. |
| 5 | A1, A2, A3 | The app starts a guarded agy session with its skills. This is the urgent app item. |
| 6 | A4 | The cards show the right state. Before this an agy session runs but its card is blind. |
| 7 | K1, K2 | Needed before a plan or build session runs on agy. Review and fix sessions work without them. |
| 8 | A5, A6 | Messages, checks and usage. The trial works without them, with rough edges. |
| 9 | D4 | The gate knows agy's meters. Until then a refused run is the signal, as today. |
| 10 | D5 | Only if the dev chat itself must run in agy, for example after the Claude plan. |
| 11 | A7, D6, K3 | Words, docs, leftovers. |

### 5.3 Part C: the checks

Each check is one agy run in a scratch git repo. Write the result into section 2.5 of this file and mark it tested.
The app item allows its build to ask agy (`agy -p`). A hand session never starts `agy -p` (root AGENTS.md).

| # | The question | How to check |
|---|---|---|
| C1 | Does agy add a co-author or "generated with" line to a commit or a PR text? | Ask agy to commit a small change. Read `git log -1 --format=%B`. |
| C2 | Does agy read a skill whose folder is a link? | Put a link in `.agents/skills/` of an `--add-dir` folder. Run `/skills`. |
| C3 | Does `.agents/AGENTS.md` in an `--add-dir` folder load as rules? | Write a rule with an odd word in it. Ask a question the rule changes. |
| C4 | Which tool names and argument keys does PreToolUse send for a read, an edit, a new file and a search? The hooks page and the runners' stream disagree (section 2.5). | A hook that appends stdin to a file. The dev chat's hook in the scratchpad did this for `run_command`. |
| C5 | Does a hook that exits 1 let the tool run? | A PreToolUse hook `exit 1`. Ask for a file write. |
| C6 | Which `permissions` rule words cover file reads, file writes and skills? Does a session with allow rules ever stop to ask? | Read the permissions page. Then run a session that tries a command no rule allows. |
| C7 | Does `agy -i "<prompt>" --add-dir <folder>` keep the screen open in a tmux window, and does `--conversation <id>` bring the same folder's hooks back? | Start it in tmux. End it. Resume it. |
| C8 | What does agy's trust question say, which keys answer it, and does `--settings '{"trustedWorkspaces":[...]}'` stop the question? | Start agy in a folder it never saw. |
| C9 | What does agy send to a `statusLine` command? | A status line command that appends stdin to a file. |
| C10 | What does `agy usage --json` print? | Run it once. It reads the account's quota. |
| C11 | How does `transcript_full.jsonl` write a tool call, a tool result, a user turn and the last reply? | Read one file from the `brain/` folder after a short session. |
| C12 | Which keys answer agy's `ask_question` dialog? | Make agy ask a question with choices. Press the keys by hand. |
| C13 | Does `--disable-slash-commands` also stop a skill from loading in `-p`? | Run `agy -p` with and without the flag on a prompt that needs a skill. |
| C14 | Does `.agents/skills.json` at the repo root load `dev/skills`? Does agy expand `@[MEMORY.md](...)` in AGENTS.md? | Run `/skills` in the clone. Ask agy what its rules say about memory. |
| C15 | Does a running agy session break when `agy update` installs a new version? | Wait for the next update with a session open. |

### 5.4 The app parts

#### A1: the table, the pick, the record, the launch

| | |
|---|---|
| Builds | A type `Cli` in `crates/core` with the rows `Claude` and `Agy` (section 2.4). The setting "Sessions run on". The record's CLI. The agy command. The trust question (C8). The line of question 1 beside the pick. |
| Files | New `crates/core/src/cli/`. `crates/core/src/session/env.rs`, `crates/core/src/store.rs`, `crates/features/sessions/src/launch.rs`, `record.rs`, `options.rs`, `mine.rs`, `crates/features/settings/src/table.rs`, `labels.rs`, `crates/window/src/settings.rs`, `claudesection.rs`, `crates/testkit/` (a fake `agy`), `dev/specs/controls-list.md` |
| Tests first | The app item's launch tests and Settings test. With Claude Code picked, the command equals today's. A session started on one CLI resumes on that CLI after the pick changes. |
| Leaves out | Hooks and skills (A2), the guard (A3). A session started by A1 alone runs with agy's own asking, so A1 ships behind the pick only together with A2 and A3. |
| Remove first | Nothing. `claude()` and `new_claude_id()` move behind the table. |

#### A2: the session folder

| | |
|---|---|
| Builds | The folder of section 4.2, built at each agy start and removed with the record. |
| Files | `crates/core/src/statedir.rs` (the folder's path), `crates/features/sessions/src/launch.rs` (`session_skills`, `read_folders`, `settings_json`), `skillcheck.rs`, a new type for the folder in `crates/features/sessions/src/` |
| Tests first | A review session's folder holds exactly the five skills of its kind. `hooks.json` holds the five events with the session's id. The rules file tells the session to read the repo's CLAUDE.md. With Claude Code picked, no folder is made. |
| Guard | The session may read its folder and may never write there. |

#### A3: the guard on agy

| | |
|---|---|
| Builds | `prw guard` reads agy's PreToolUse payload and answers in agy's shape. The allow rules in agy's words. A deny rule set as the second line. |
| Files | `crates/features/guard/src/tools.rs`, `pass.rs`, `refused.rs`, `words.rs`, `crates/prw/src/main.rs` |
| Tests first | The app item's guard tests. Every case of `crates/prw/tests/testsuite/guard.rs` once more with an agy payload. A tool the guard does not know is refused on agy, except a short allowed list. |
| Decide first | Question 4. |

#### A4: events, states, transcript

| | |
|---|---|
| Builds | First, one reader type for a session's log, with a row per CLI. Every place of 3.1 that reads the log calls that type. Then `prw event` for agy's payloads, the id recorded at SessionStart, Stop only when `fullyIdle`, and the question dialog. |
| Files | `crates/features/sessions/src/event.rs`, `now.rs`, `tail.rs`, `did.rs`, `doing.rs`, `history.rs`, `worked.rs`, `unanswered.rs`, `pulse.rs`, `crates/features/tickets/src/dialog.rs`, `onbase.rs`, `crates/features/activity/src/turn.rs`, `sessionlog.rs`, `crates/features/serve/src/exportpress.rs`, `crates/prw/src/sessions.rs` |
| Tests first | The app item's hook test. A reply owed keeps the session going through `{"decision":"continue"}`. A window that closes ends the session. |
| Decide first | Question 5. |

#### A5: messages, one-shot calls, checks

| | |
|---|---|
| Builds | The message door for a session on agy. `turn::ask` on agy. The install, first-run, health and login checks for `agy`. |
| Files | `crates/core/src/claudecli.rs`, `claudelink.rs`, `turn.rs`, `claudenet.rs`, `crates/features/sessions/src/messenger.rs`, `crates/features/install/src/check.rs`, `crates/features/firstrun/src/before.rs`, `crates/features/health/src/local.rs`, `crates/core/src/programs/host.rs` |
| Tests first | The app item's short-message test. A missing `agy` shows in the checks only when Antigravity is picked. |
| Decide first | Question 6. |

#### A6: usage

| | |
|---|---|
| Builds | Units from agy's transcript. The plan's two meters. agy's limit words. |
| Files | `crates/features/usage/src/units.rs`, `reading.rs`, `crates/core/src/plan.rs`, `crates/features/reviews/src/plan.rs`, `crates/window/src/usagepane.rs` |
| Tests first | The app item's units test. A refused agy run shows as a plan limit on the card. |
| Decide first | Question 11. |

#### A7: words, restarts, docs

| | |
|---|---|
| Builds | The texts of section 3.1's last tables. The update restart, if C15 shows a need. The docs pages of section 3.5. |
| Files | The about 25 text places in 3.1, `docs/reviews/README.md`, `docs/configuration/claude-code/README.md` and the other pages of 3.5 |
| Tests first | None for words (BUILDING.md). A restart gets a test. |

### 5.5 The skills and rules parts

| Part | Builds | Files | Check |
|---|---|---|---|
| R1 | `dev/ticketboard/AGENTS.md` with the rules, and `dev/ticketboard/CLAUDE.md` as one import line. The word table in the root AGENTS.md. A line that `checks.md` must stay under 45 KiB. | `dev/ticketboard/CLAUDE.md`, `dev/ticketboard/AGENTS.md`, `AGENTS.md`, `dev/memory/checks.md` | `prw writing check <file>`. Start Claude Code in `dev/ticketboard` and ask what its rules say. |
| R2 | `.agents/skills.json`. `when_to_use` folded into `description` in four dev skills. The `!` line in the egui skill. The two `.claude/skills/` paths. | `.agents/skills.json`, `dev/skills/*/SKILL.md` | `/skills` in agy lists the six dev skills. Claude Code still loads each one. |
| K1 | The rules of section 4.5 applied to `skills-prw/`. `prw-ticket-workflow` and `prw-pr-implement` split into `SKILL.md` and `references/`. A check that holds the size and the keys. | `skills-prw/*/SKILL.md`, `crates/prw/tests/testsuite/shapes/session_surface.txt` only if a word moves, `crates/features/writing/` for the check | `prw writing check`. The session surface test. A review on Claude Code still loads its skills. |
| K2 | The board's tools, `/settle`, ListAgents and SendMessage as "when you have it" | `skills-prw/prw-ticket-workflow/SKILL.md` | The same |
| K3 | By question 7's answer | `crates/features/install/src/skill.rs`, Settings › Claude Code | A test in `crates/features/install/src/tests/skills.rs` |

A shipped skill is the user's copy. An update merges the user's edits (DECISIONS "The installed skills are your copy").
A split of a skill moves text between files. So K1's build must check what the merge does with a user's edit in a moved part.

### 5.6 The devboard parts

| Part | Builds | Files | Tests first |
|---|---|---|---|
| D1 | In flight. Read its brief, not this row. | `src/session/agy.rs`, `chain.rs`, `pool.rs`, `src/reader/sources.rs`, `settings.rs`, `src/sources.rs` | The brief's tests |
| D3 | First of the new devboard parts. The agy stage guard, `--add-dir` hooks, `schedule` deny, `AGY_KIND` edits and `prompt-agy.md` word table are done. The commit hook strip waits for C1. MCP narrowing, stage ends and model rules remain. | `src/session/agy.rs`, `world.rs`, `texts.rs`, `src/cmds/screenguard.rs`, `src/cmds/livestream.rs` (the tool names), `src/githooks.rs`, `dev/runner/prompt-agy.md` | An agy stage's arguments hold `--add-dir <stage folder>`. A refused command gets agy's deny answer. A Claude stage's arguments do not change. |
| D4 | Per-source costs, gate claims and on-need `/usage` quota reads are done. The limit notice, health check, shares and session view for agy remain. | `src/cmds/usage/`, `src/reader/transcripts.rs`, `buildcosts.rs`, `itemcosts.rs`, `quota.rs`, `src/quota_read.rs`, `src/cmds/limitalert.rs`, `healthcheck.rs` | A full Gemini meter rests only the Gemini sources. An agy build's cost shows on its item. |
| D5 | `prw-dev run setup hooks` also writes `.agents/hooks.json`. `dev-guard` and the five hook commands read both payloads. `.agents/agents/` from `dev/agents/`. The settle read-back at SessionStart. The dev chat known without a title. | `src/cmds/devsetup/hooks.rs`, `board.rs`, `src/bin/dev-guard.rs`, `src/guard.rs`, `src/cmds/sizereminder.rs`, `replycheck.rs`, `src/topics.rs`, `src/settle.rs`, `src/devchat.rs`, `.agents/agents/*.md` | Setup twice gives the same `.agents/hooks.json`. Each guard rule refuses the same call in both shapes. |
| D6 | The about 30 texts. Setup checks `agy`. The check's parts on a Mac without `claude`. `docs/development/dev-tools.md`. | `src/cmds/devsetup/machine.rs`, `src/cmds/check/mod.rs`, the text places in 3.3, `docs/development/dev-tools.md` | Setup on a Mac with only agy says what is missing and fails nothing else. |

### 5.7 What stays Claude Code only

| What | Why |
|---|---|
| The ticketboard and the ticket-settle mod | A mod has no agy form. |
| The settle mod of the dev chat | The same. |
| "Your session" features: the list of your own live sessions, "Show waiting PRs when you start Claude" | agy has no list of live sessions. Messages use `agentapi send-message` when `ANTIGRAVITY_LS_ADDRESS` is set, with terminal typing as fallback. |
| The cloud build (`claude --cloud`) | A Claude Code feature. |
| Fable, the Opus keep-going rule, the retry on Opus | Claude models only. |
| The switch "Permission rules" for your own sessions | It would write the maintainer's own agy file. |

## 6. Continue on agy

This section is for the day the Claude week is used up. It needs nothing but this repo and agy.

### 6.1 Start agy in the repo

```text
cd <the clone of pr-watch>
agy models
agy --model gemini-4-neon-high
```

- Start `agy` by hand, in the clone, never in a runner's folder.
- `agy models` prints the ids. An id carries its effort.
- Inside agy, `/model` and `/effort` change them, and `/usage` shows the two meters.
- agy reads the root AGENTS.md by itself. It reads no CLAUDE.md.
- Check what loaded with `/skills` and `/hooks`.

### 6.2 Read first

| # | File | Why |
|---|---|---|
| 1 | `AGENTS.md` (loaded already) | The rules for a hand session. They say when you may take an item and what you never do. |
| 2 | `dev/runner/charter.md` | The five principles |
| 3 | `BUILDING.md` | The rules for building, tests, commit and push |
| 4 | This file, sections 5 and 7 | The parts, their order, the open questions |
| 5 | `~/.pr-watch-dev/topics/watch-followups.md`, the lines tagged [agy-cli] and [agy-by-size] | Where the dev chat stopped |
| 6 | `~/.pr-watch-dev/topics/agy-four-sources.brief.md` | The six sources build, in flight on 2026-12-04 |
| 7 | `sed -n '/\[(Retired/!s/^- \*\*\[\(.*\)\](decisions.*/\1/p' DECISIONS.md`, then the files your part touches (`grep -lF "<some words of the title>" decisions/*.md` names a title's file) | The settled choices |
| 8 | `dev/memory/MEMORY.md`, then the notes your part touches | How the maintainer wants the work done |

### 6.3 Before each item and each push

```text
./dev/board-window/target/release/prw-dev run status
ls ~/.pr-watch-dev/state/.ship.lock
```

- Take an item only when every runner is stopped and the lock file is not there, or when the maintainer names the item.
- The program is missing on a fresh clone. Build it once.

```text
~/.cargo/bin/cargo build --release --manifest-path dev/board-window/Cargo.toml
```

### 6.4 The order of work

Follow section 5.2. In short:

1. Part C, the checks. Write each result into section 2.5.
2. R1 and R2. Words and small files.
3. Whatever the maintainer names next. The Rust parts go one per session.

### 6.5 Queue an item

An item is a Markdown file. `queue-add` refuses hand-made JSON.

```markdown
**<the title, a full sentence>** *(S · docs)*

Why: <plain words, with the date>

What you'll see:
- <one line per thing>

Expected:
- <one line per check>

Follows: DECISIONS "PR Watch knows only the tools it runs on: Git, GitHub, Jira, Claude Code or Antigravity, tmux and macOS."
Confirmed: the maintainer, <date>, "<their words, on one line>"
```

- The size is S, M, L or XL. The kind is bug, parity, behaviour, feature, docs or polish.
- A need on another item is a line `Needs: item <id> done`.
- The Confirmed line holds the maintainer's own words. Ask for them. Never write them yourself.

```text
./dev/board-window/target/release/prw-dev run queue-add <item file> --dry-run
./dev/board-window/target/release/prw-dev run queue-add <item file> --lane tools
./dev/board-window/target/release/prw-dev run overlap <id>
```

The lanes are `app`, `bugs`, `tools`, `tests` and `refactor`. An app part of this plan goes to `app`. A devboard part goes to `tools`.

### 6.6 Build an item by hand

The full rules are in AGENTS.md, "When you may take an item". The commands, in order:

```text
./dev/board-window/target/release/prw-dev run pause <lane>
./dev/board-window/target/release/prw-dev run plan <id> <your folder>
git worktree add ../pr-watch-work.noindex/<item> -b <item> origin/main
./dev/board-window/target/release/prw-dev run say <lane> --by agy "item started: <id> <title>"
```

- `plan` prints `lane <first> <second>`. `say`, `pause` and `resume` take the second word. `queuedir` takes the first.
- An S item has no plan. Build from the item's text.
- Write the test first. See the test fail for the right reason. Then build.
- One commit per item. No attribution line of any agent in the message.

```text
./dev/board-window/target/release/prw-dev run hand-push
./dev/board-window/target/release/prw-dev run queuedir done <lane> <id> <pushed sha>
./dev/board-window/target/release/prw-dev run resume <lane>
```

After two failed tries, park the item with `prw-dev run queuedir park <lane> <id> "<why>"`.

### 6.7 Check a build

| What changed | The check |
|---|---|
| Any text people read | `prw writing check <file>`. Read its exit code. Never pipe it into `head` or `tail`. |
| The devboard or the ticketboard | `./dev/board-window/target/release/prw-dev run check` |
| The same, on a Mac without `claude` | `./dev/board-window/target/release/prw-dev run check types readers window strings` |
| A test you wrote in the devboard | `cargo nextest run --manifest-path dev/board-window/Cargo.toml -E 'test(<name>)'` |
| A test you wrote in the app | `cargo nextest run -p <crate> -E 'test(<name>)'` |
| A new `prw` word in a prompt or a skill | `PRW_SURFACE_WRITE=1 cargo nextest run -p ticket-workflow -E 'test(session_surface)'` |
| Before every push | `cargo fmt --check`, `prw-dev run lints <changed workspace folder>`, `cargo nextest run -p ticket-workflow code::` |

Never run the whole suite by hand. The runner's check runs it.

### 6.8 What a hand session in agy does not have yet

| Missing until | What | Do this by hand |
|---|---|---|
| D5 | The dev guard (`dev-guard`) | Never a bare `git stash`. Never a check piped into `head` or `tail`. Never `rm` with a wildcard. Never a forced worktree removal. Never an edit of a queue file. |
| D5 | The usage gate | Look at `/usage` before a long part. |
| D5 | `/settle` and `/handover` | Write the topic file as AGENTS.md says, "When you stop". |
| D5 | The dev chat's agent types | Do the search yourself, or use agy's built-in `research` agent. |
| R2 | The dev skills as agy skills | Read `dev/skills/<name>/SKILL.md` as a file. |
| never | The settle mod, the ticketboard | None. |

The git hooks still run in agy, because they are git's own. They are the strings check, the commit message check and the push check.

### 6.9 When you stop

Write `~/.pr-watch-dev/topics/<name>.md` as AGENTS.md says, commit and push. The Claude Code dev chat reads the file at its next start.

## 7. Open questions, each with a pick

The maintainer was away when this was written. Each pick is this plan's own, with its reason and its downside.

| # | Question | My pick | Because | The downside of my pick | Who answers |
|---|---|---|---|---|---|
| 1 | The app's sessions work on the job's repos. With Antigravity picked, the job's code and ticket text go to Google. May they? | My pick is to build the pick, and to show one line beside it: "Sessions send this repo's code and tickets to Google." | The maintainer asked for the app to support agy. The memory note "Training: company data only" bars the job's data from a model that trains. The devboard keeps company work off agy (`session/company.rs`). `crates/` has no such check. | The trial in the app may then have no repo to run on. | the maintainer, before they flip the pick on a job repo |
| 2 | Root AGENTS.md says Google's terms bar a script that drives agy on the maintainer's sign-in. The app and the runners do that. | My pick is that the app and the runners start agy, because the maintainer asked for it in their own words. An agy session never starts another. | The maintainer took the plan to try this. The other way is the API key, which they do not fill. | Google may limit the account for scripted use. | the maintainer |
| 3 | How does an agy session of the app run without asking? | My pick is `--dangerously-skip-permissions` with the guard as the wall, plus deny rules in `--settings`. | agy has no event for "waits for approval". A session that waits for a key nobody sees is the worse failure. The devboard runs agy this way today. | One wall carries everything. Check C5 and C6 first. The hook must still fire under the flag. | the build of A3 |
| 4 | agy runs the tool when a hook fails. agy has tools the guard never saw. | My pick is a guard that refuses every tool not on a list for agy, and that answers `deny` on its own error. | The Claude Code row lets unknown tools pass. On agy that would open `invoke_subagent` and `schedule`. | No helper agents in an agy session. An Orchestrator model may need them. Check before A3 ships. | the build of A3 |
| 5 | No approval, idle or end event on agy. | My pick is three stand-ins. Stop with `fullyIdle` is "waits for you". A PreToolUse on `ask_question` is "asks you". The closed tmux window is "ended". | Each is a tested or documented signal. No screen reading. | A sign-in prompt or a trust prompt shows as "working" until the watchdog fires. | the build of A4 |
| 6 | The door for a message to a session is Claude Code's SendMessage. | My pick is to type the text into the session's own terminal through the app's session host, for sessions the app started. | agy holds a typed message until the turn ends (reference). No other door exists. | The text reads as the user's own prompt. The user's own agy sessions get no messages. | the maintainer, with a Then on "Every message to a session goes through one door" |
| 7 | The user's own skills live in `~/.claude/skills`. agy does not look there. | My pick is links in the session folder for the app's sessions, and nothing automatic for the user's own agy sessions. Settings shows the one entry for `~/.gemini/config/skills.json`. | The session folder needs no outside write. The other file is the user's. | A step by hand for their own sessions. | the maintainer |
| 8 | agy asks to trust a new folder. The app's worktrees are new folders. | My pick is to test C8 first and to use `--settings` if it takes the key. If not, `trust.rs` presses agy's keys as it presses Claude Code's. | Nobody writes the maintainer's own agy settings file. | Key presses read the screen, and agy's screen can change with any update. | the build of A1 |
| 9 | The maintainer's own rules are in `~/.claude/CLAUDE.md`. agy reads `~/.gemini/AGENTS.md`. | My pick is one link, made by the maintainer: `ln -s ~/.claude/CLAUDE.md ~/.gemini/AGENTS.md`. | One text for both. | The text names Claude Code tools that agy lacks. | the maintainer |
| 10 | The dev chat's agents have a model and an effort each. An agy agent file has a tier only. | My pick is `model: inherit` in every agy agent file. | The maintainer picks the session's model, and agy cannot pick per call. | No cheap model for searches, so more quota. Needs a Then on "The dev chat's agents run on Sonnet". | the maintainer |
| 11 | Units weigh Opus, Fable, Sonnet and Haiku. What do Gemini models weigh? | My pick is weight 1.0 for every agy model, and agy units shown apart from the Claude week. | The two plans have their own meters. A made-up weight would lie. | agy units and Claude units cannot be compared. | the maintainer |
| 12 | Where do the dev chat and its agents run after the Claude plan? | Dev chat (`pr-watch-dev`) runs in PR Watch (Dev)'s Chat pane (`crates/prw/src/devchat.rs`), picking Claude Code or Antigravity from the app's `Chat` provider rule and handing over on quota. | Built into the developer edition (2026-12-06) with no separate devboard window. | None. | resolved |
| 13 | The pick sits in a Settings section named "Claude Code". | My pick is to keep the name for the trial, as the app item says. | No rename of routes, tests and docs for a trial. | Picking Antigravity under "Claude Code" reads oddly. | the maintainer |
| 14 | One pick for all sessions, or one per kind? | My pick is one pick now. | The maintainer asked for a single CLI picker rather than per-kind models. The record holds the CLI, so a pick per kind is a small step later. | No side-by-side run of both CLIs on one day without flipping the pick. | the maintainer |
| 15 | The Orchestrator models in the app's model list | My pick is to list them as agy lists them, with agy's own planner and executor. | The devboard is trying planner and executor per size now. The app can copy what that trial finds. | No effort pick for an Orchestrator row in the app. | the build of A1 |

## 8. The cross-check with agy's own sweep

A read-only sweep by agy (Gemini 4 Neon, xhigh) ran beside this plan. Its first run failed with "backend returned an empty conversation id".
Its second run gave 90 rows in five areas and ten risks. The file is `agy-blast-radius.md` in the dev chat's scratchpad.

### 8.1 Six of its claims, checked in the code

| # | The sweep's claim | Checked | Where this plan has it |
|---|---|---|---|
| 1 | `dev/ticketboard`, `dev/settle-mod` and `plugins/ticket-settle` are Claude Code mods with no agy form. | True. Each `hooks/hooks.json` holds `"modules"`, and the code calls `$.ui`, `$.store`, `$.tool.register`, `$.command.run` and `$.prompt.submit`. | 3.3, 3.4, 5.7 |
| 2 | The devboard starts `agy -p --dangerously-skip-permissions` with no guard. | True. `Agy::args` (`src/session/agy.rs:53`) passes no hook. No `.agents/` is in the repo and no `~/.gemini/config/hooks.json` is on this Mac. | 3.3 "The hole to close first", part D3, step 4 of 5.2 |
| 3 | The list of live sessions and the messages between sessions have no agy form. | True. `listed.rs:23` reads `~/.claude/sessions/*.json`. `messenger.rs:20` sends through SendMessage to a socket from that list. | 3.1, 5.7, question 6 |
| 4 | Over a dozen readers parse Claude Code's log. | True. At least eleven files in `crates/` and thirteen in `dev/board-window/src` read that log's shape. | 3.1, 3.3, part A4's first step |
| 5 | The app reads Claude Code's screen (`trust.rs`, `dialog.rs`, `netcut.rs`, `reviews/plan.rs`) and Claude's own usage address. | True. The texts and the address are constants in those files. | 3.1, parts A1, A4, A6 |
| 6 | `crates/` has no check that keeps company data off agy. The devboard has one. | True. `git grep` finds no "agy" and no "antigravity" in `crates/`. `dev/board-window/src/session/company.rs` reads the app's watched repos as company. | 3.1, question 1 |

### 8.2 Places the sweep found that this plan had missed

Each was confirmed in the code and added to section 3.

| Place | Now in |
|---|---|
| `crates/features/sessions/src/trust.rs`, the trust question read from the screen | 3.1, C8, question 8 |
| `netstop.rs`, `netcut.rs`, the network error read from the screen | 3.1 |
| `doing.rs`, the card's "what it does now" line | 3.1 |
| `worked.rs`, `history.rs`, `onbase.rs`, `sessionlog.rs`, `exportpress.rs`, more log readers | 3.1, A4 |
| The guard's scratchpad and `tool-results` paths | 3.1 |
| `uninstall.rs`, `.config/nextest.toml`, `shapes/pr_review_rules.txt` | 3.1 |
| The devboard's agy tool names (`AGY_KIND`) | 2.5, 3.3 |
| `steps.rs`, `sessionview.rs`, `shares.rs`, the watchdog's `claude_at`, `healthcheck.rs` | 3.3 |
| `targetsweep`, `workertab.rs`, `endsession.rs`, `sonarscan.rs`, `release.rs`, `dev/sonar-project.properties` | 3.3 |

### 8.3 Where the sweep was wrong or had less

| The sweep says | This plan says |
|---|---|
| agy has no hooks or skills for one session. Hooks must look at a variable to know their session. | Wrong. A folder passed with `--add-dir` carries both (tested by the dev chat after the sweep's prompt was written). |
| agy has nothing like the plan's usage read. | `agy usage --json` is in `agy --help`. Not run yet (C10). |
| No trust question is documented for agy. | The setting `trustedWorkspaces` is in the reference page. agy does ask. |
| agy keeps scratch files in `brain/<id>/scratch/`. | Not confirmed. The tested hook payload gives `artifactDirectoryPath` as `brain/<id>`. |
| A red Claude health check pauses the runners even when agy works. | Not read here. Marked so in 3.3. |

## 9. How this file was made

| What | How |
|---|---|
| The places in section 3 | Five search agents on a small model, one per area, on 2026-12-04. Then agy's own sweep as a cross-check (section 8). |
| Checked by a direct read | In the app: `launch.rs`, `env.rs`, `turn.rs`, `claudecli.rs`, `messenger.rs`, `plan.rs`, the guard's `tools.rs` and `pass.rs`. In the devboard: `agy.rs`, `company.rs`, `livestream.rs`, `devsetup/hooks.rs` and `folders.rs`. In the ticketboard: `real.rs` and `names.rs`. Also the size of every skill. |
| Not checked by a direct read | Most line numbers in 3.1, 3.3 and 3.5. Treat a line number as "near here". |
| The agy facts | Section 2.5 names the page for each. The docs pages are copies the maintainer sent on 2026-12-04. |
| Finding a docs page | `https://antigravity.google/llms.txt` and `https://platform.claude.com/llms.txt` list every page. Add `.md` to a page's address to read it as markdown (the maintainer, 2026-12-05). |
| Main moved since | The six sources build changes `dev/board-window/src/session/` and `reader/`. Section 3.3 is from before it. |
