# Antigravity (agy) guide: measured facts, word table, and working by hand

This file holds the measured facts about the Antigravity CLI, the word table between Claude Code and agy, what is left
to build, and how to work on this repo by hand in agy.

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

PR Watch and the devboard support both Claude Code and agy, from one shared source of skills and rules, so work can
continue in agy when the Claude week runs out.

The limits:

| Limit | Why |
|---|---|
| Claude Code stays the default. | Both CLIs are supported without forcing a switch. |
| With Claude Code picked, nothing changes. | Every part has a test that pins today's command. |
| No third CLI now. | The design leaves room: a CLI is one row of one table. Nobody builds a third row yet. |
| A session keeps the CLI it started on. | A resume, an update restart and a Build it restart read the CLI from the session's record. |
| The maintainer's own agy settings are never written. | `~/.gemini/antigravity-cli/settings.json` is theirs. |
| No hook file goes into a tracked path of a user's repo. | The app works in other people's repos. |

## 2. The shared specs and measured facts

### 2.1 What each spec covers

| Spec | Covers | Claude Code | agy | Gap |
|---|---|---|---|---|
| Agent Skills (agentskills.io) | A skill folder with `SKILL.md`. It says when to load the skill and what to do. | Yes, plus its own frontmatter keys | Yes (docs). `name` must equal the folder name. `description` is required. | Claude-only keys and tool names inside the text |
| AGENTS.md | The rules file of a repo | Only when no CLAUDE.md is there, or when CLAUDE.md imports it with `@AGENTS.md` (2.1.277 and later) | Yes, and GEMINI.md. It walks up to the repo root. Never CLAUDE.md. | Two files today, with different text |
| MCP | Tools a session can call | Yes | Yes: `agy mcp add`, `mcp_config.json` in `~/.gemini/config/`, or a plugin (help) | The ticketboard's tool comes from a mod, not from a real MCP server |
| ACP (Agent Client Protocol) | One client drives a session over stdio. It carries prompts, tool calls and approvals. | No flag in 2.1.336. Only a third-party adapter. | `agy acp` (help). The devboard reads agy's model list through it. | An implementation may drive a terminal or speak a protocol such as ACP (DECISIONS, 2026-12-05). |
| Custom agents | An agent file with a role, tools and skills | `.claude/agents/<name>.md`, `--agents` | `.agents/agents/<name>.md`, `~/.gemini/config/agents/`, or a plugin; `agy --agent <name>` (docs, help) | No shared spec. The keys differ. |
| Plugins | One folder that carries skills, hooks, agents and MCP servers | `--plugin-dir`, `.claude-plugin/plugin.json` | `agy plugin install <folder>`, `agy plugin validate` (help). `agy plugin import claude` (help, not run). | No shared spec. No per-session plugin flag on agy. A folder passed with `--add-dir` does that job (tested). |
| Hooks | A command the CLI runs at an event | settings JSON, per session through `--settings` | `.agents/hooks.json` in a workspace folder, `~/.gemini/config/hooks.json` or a plugin (tested). Not through `--settings`. | No shared spec. Events and payloads differ. |
| Settings and permissions | What a session may do without asking | `--settings`, `--permission-mode` | `--settings` (`permissions`, `statusLine`, `title`, `orchestrator`), `--mode`, `--dangerously-skip-permissions` (tested, help) | No shared spec. Rule words differ. |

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
| Hooks and shell commands inherit the process's environment variables. `ANTIGRAVITY_CONVERSATION_ID` is set in shell commands. | hooks | tested |
| Stop gets `terminationReason`, `fullyIdle` and `continuationActive`. The answer `{"decision":"continue"}` keeps the agent going. | hooks | payload tested |
| Hooks in `~/.gemini/antigravity-cli/settings.json` are not loaded. | hooks | no |
| The flags are `--agent`, `--mode` (`accept-edits`, `auto`, `plan`), `-i` (a first prompt, then the screen stays), `--json-schema`, `--print-timeout` and `--sandbox`. | reference, help | no |
| `agy -p` with `--output-format json` returns a JSON result. `agy models` prints model ids that carry the effort. An Orchestrator model takes planner and executor through `--settings`. | reference, help | tested |
| Transcript files live at `~/.gemini/antigravity-cli/brain/<id>/.system_generated/logs/transcript_full.jsonl`. `/usage` in the screen shows two meters: Claude models and Gemini models. | logs, usage | tested |
| `agy usage --json` prints the account's quota. `agy conversations list` lists saved conversations. | help | no |
| The setting `notifications: true` rings the terminal bell when agy needs an approval or an answer, or ends a turn. | reference | no |
| The setting `queuedMessages` holds a typed message until the turn ends (`queue`, the default). | reference | no |
| agy has its own Remote Control: `/remote-control`, `--remote-control` and `agy remote-control start`. A browser page drives the session through Google's servers. | remote-control | no |
| The devboard's recorded agy stream names other tools than the hooks page: `view_file`, `list_dir`, `replace_file_content`, `multi_replace_file_content`, `write_to_file`, `sed_file`, `grep_search` and `find_by_name`. Its argument keys are `CommandLine`, `Path`, `AbsolutePath`, `TargetFile`, `File` and `Query`. | `dev/board-window/src/cmds/livestream.rs:26` (`AGY_KIND`, `AGY_WHAT`) | from real runs of the runners |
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

## 4. Word table and skill rules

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

`prw writing check` enforces the size, frontmatter key, and `!` command rules for skill files (`crates/features/writing/src/skill.rs`).

## 5. What is left

| Part | What is left | Files |
|---|---|---|
| C13, C14, C15 | Unchecked agy questions: whether `--disable-slash-commands` blocks skills in `-p` (C13), whether `.agents/skills.json` loads `dev/skills` and whether agy expands `@[MEMORY.md](...)` (C14), and whether `agy update` breaks a running session (C15). | Record results in section 2.5. |
| D3 | MCP narrowing, stage ends, and model rules for agy runner stages. | `dev/board-window/src/session/agy.rs`, `world.rs` |
| D5 | `dev-guard` and the five devboard hook commands reading agy `toolCall` and `hookEventName` payloads. `.agents/hooks.json` and `.agents/agents/` setup is already built. | `dev/board-window/src/bin/dev-guard.rs`, `src/guard.rs`, `src/cmds/sizereminder.rs`, `src/cmds/replycheck.rs` |
| D6 | Devboard texts and `docs/development/dev-tools.md` updates for a Mac with only agy. Setup already checks both CLIs in `dev/board-window/src/cmds/devsetup/machine.rs`. | `docs/development/dev-tools.md`, `dev/board-window/src/` |
| K3 | Supporting the user's own skills for their own agy sessions (`~/.gemini/config/skills.json`). | `crates/features/install/src/skill.rs` |

### 5.7 What stays Claude Code only

| What | Why |
|---|---|
| The ticketboard and the ticket-settle mod | A mod has no agy form. |
| The settle mod of the dev chat | The same. |
| "Your session" features: the list of your own live sessions, "Show waiting PRs when you start Claude" | agy has no list of live sessions. Messages to an agy session go through its session host terminal. |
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

The lanes are `app`, `bugs`, `tools`, `tests` and `refactor`. An app part goes to `app`. A devboard part goes to `tools`.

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
| Before every push | `cargo fmt --check`, `prw-dev run lints <changed workspace folder>`, `cargo nextest run -p codeguard -E 'test(/^code::/)'` |

Never run the whole suite by hand. The runner's check runs it.

### 6.8 What a hand session in agy does not have yet

| Missing until | What | Do this by hand |
|---|---|---|
| D5 | The dev guard (`dev-guard`) | Never a bare `git stash`. Never a check piped into `head` or `tail`. Never `rm` with a wildcard. Never a forced worktree removal. Never an edit of a queue file. |
| D5 | The usage gate | Look at `/usage` before a long part. |
| D5 | `/settle` and `/handover` | Write the topic file as AGENTS.md says, "When you stop". |
| never | The settle mod, the ticketboard | None. |

The git hooks still run in agy, because they are git's own. They are the strings check, the commit message check and the push check.

### 6.9 When you stop

Write `~/.pr-watch-dev/topics/<name>.md` as AGENTS.md says, commit and push. The Claude Code dev chat reads the file at its next start.
