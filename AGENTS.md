# PR Watch: rules for an agent that is not Claude Code (Antigravity, Gemini, Codex…)

## A session a runner started

A prompt that says "You are a ... session, started by ..." (a runner's build, plan, doctor or triage session, run as
`agy -p`) follows its task only. Do what the prompt says, end with its one last line, and stop. Nothing below is for you:
no reading first, no taking an item, no hand-over note, no release. The rest of this file is for a session the
maintainer opened by hand.

## A session the maintainer opened

PR Watch is a macOS app that watches GitHub pull requests and runs Claude reviews. `dev/` holds its development tools
(the queue runners, the dev board, specs, notes); it never ships.

Claude Code sessions ("runners") build the queues day and night. You work beside them, by hand, so the first rule is:
never build what a runner is building, and never push while one ships.
How to build, commit, push and release: BUILDING.md's Rules for building.

## Read first, every session

1. `dev/runner/charter.md`: the five principles ("What we build toward").
2. `BUILDING.md`: the rules for building.
3. `~/.pr-watch-dev/topics/`: one file per open topic, what is going on now.
4. `DECISIONS.md`: the settled choices, one file each in `decisions/`. List the titles in force with
   `sed -n '/\[(Retired/!s/^- \*\*\[\(.*\)\](decisions.*/\1/p' DECISIONS.md`. A title's file:
   `grep -lF "<some words of the title>" decisions/*.md`. Open the files your item touches. Never reopen one; a new decision needs the maintainer's yes.
5. `dev/memory/MEMORY.md`, then the notes it lists that touch your item: how the maintainer wants the work done,
   learned over many sessions (one note per file, a Why and a How to apply in each). They were written for Claude
   Code: where a note names a Claude-only tool (agents, SendMessage, skills, /commands), follow its intent with
   what you have. A note can be out of date: when it and `DECISIONS.md` disagree, `DECISIONS.md` wins. You may add or update notes in `dev/memory/` (and its index `dev/memory/MEMORY.md`) when the maintainer corrects you or teaches a rule; follow `dev/memory/notes-in-my-words.md`.
6. `docs/development/dev-tools.md` for anything under `dev/`; `docs/` for what users see.
7. `dev/specs/agy-compat.md` for the work that makes PR Watch run on Antigravity too. Start at its section 6.
8. `~/.pr-watch-dev/topics/handover-agy.md` when the dev chat (Claude Code) is out of usage. It holds the rules and says where the open work is: the topic files.

## When the maintainer says resume

When the maintainer starts a chat or clears it with `/clear` and sends `resume`:

1. Check `~/.pr-watch-dev/state/settle-handover.md`. If it exists and was not already shown by the `SessionStart` hook,
   read it, act on its carried message and points first, and remove the file once read.
2. Read `~/.pr-watch-dev/topics/handover-agy.md` and every open topic file in `~/.pr-watch-dev/topics/` (skip
   `away.md` and `handover-agy.md`).
3. Check `prw-dev run mode` (if `away`, or back to `normal` with an unread away section, check the newest section of
   `~/.pr-watch-dev/topics/away.md`), `prw-dev run status`, and `~/.pr-watch-dev/queue/parked/`.
4. Reply in a few short lines with where things stand, then continue any unblocked open work.

## When you may take an item

- Only while `prw-dev run status` says every runner is stopped and `~/.pr-watch-dev/state/.ship.lock` does not exist. Check
  before each item and before each push. If one starts, finish or drop your commit and stop.
- Or an item the maintainer names to you.
- Each item is a queued item. A request with no item gets one first, through `prw-dev run queue-add`.
- Or a lane the maintainer hands to you ("work the bugs lane"). Then you are that lane's runner, by hand:
  - At the start, run `prw-dev run pause <lane> "worked by hand"`, so the dev board's runner does
    not build beside you. At the end, run `... run resume <lane>`. These commands (`pause`, `resume`, `say`), and
    `plan` and `queuedir` below, are the only writes to `~/.pr-watch-dev/state/` you make.
  - At each step, run `prw-dev run say <lane> --by agy "<step>"`. The steps: item started (its id and title), test red, built, checks green, pushed (the sha), parked (why).
  - The order: the items in `~/.pr-watch-dev/state/vip-<lane>.json` first, then by the `queued` time in each item's
    JSON, oldest first. The item's text is its `content` field.
  - Per item: plan, build with tests first, review your own diff, check, push. Do all of it in this session. Start no
    `agy -p` session of your own. Nobody watches such a run. It refuses nothing and shows no card on the dev board,
    so its quota use goes unseen. agy's own subagents inside this session are fine (the maintainer, 2026-12-05).
  - The plan is `prw-dev run plan <id> <your folder>`, never your own. Wait for it, then build from what it prints
    (an S item has no plan). If a plan step cannot work, run it once more with `--wrong "<why>"`.
    The plan holds the item for your folder, so no runner builds it. `done`, `park`, a failed plan or a removed folder
    ends the hold. It also ends by itself after 12 hours; running the plan again starts the 12 hours again.
  - The plan prints `lane <first> <second>`. `say`, `pause` and `resume` take the second word (queue, testfix ...).
    `queuedir done` and `park` take the first (app, tests ...). Never name the lane you happen to work by hand.
  - Before a push: `prw-dev run check`, `cargo fmt --check`, `prw-dev run lints <changed workspace folder>` and
    `cargo nextest run -p codeguard -E 'test(/^code::/)'` (the board check does not run the code-shape ratchets).
  - Done: `prw-dev run queuedir done <lane> <id> <pushed sha>`. Not done after two tries:
    `prw-dev run queuedir park <lane> <id> "<why>"`, and go on to the next item.
  - The maintainer watches the session. Start no loop, timer, cron or background job, and nothing that runs after
    you stop. Stop when the maintainer says so or your quota ends, after you finish or drop the item in hand.
- Or the dev board's Claude jobs, when the maintainer says Claude sessions are paused to save usage (the lane
  runners and groom show "paused by you" in `prw-dev run status`). Work a lane as above. The docs sweep, which a
  release waits for, by hand:
  - `prw-dev run docsweep begin` prints `{"from", "upto"}`. Equal: nothing to read, go to the last step.
  - Read `sweep_prompt` in `dev/board-window/src/cmds/docsweep/sweep.rs` and do what it asks: read the pages the
    changes `from..upto` touched, on origin/main, and record each finding with `docsweep drift`.
    Edit nothing.
  - `prw-dev run docsweep queue` marks the sweep finished and queues the fix items.
  - Then `prw-dev run release again`, only when the maintainer allowed the release.
  These commands are the only other writes to `~/.pr-watch-dev/state/` you make.
- One item at a time, the first by the queue's order unless named. Queues: files in `~/.pr-watch-dev/queue/{app,bugs,tests,tools}/`
  on the `queue` branch.
- Never an item a runner has in flight (the dev board's In flight cards, `~/.pr-watch-dev/state/*flight*.json`).

## Never

- Touch the runners' folders (`../pr-watch-work*/`), their tmux sessions, or write to `~/.pr-watch-dev/state/` (other than through `pause`, `resume`, `say`, `plan`, `queuedir` and `docsweep` above).
- Act for PR Watch on GitHub or Jira (reviews, comments, merges, ticket moves).
- Delete anything without the maintainer's word; then delete outright, git is the backup.
- Edit `DECISIONS.md` or `decisions/` except to record a decision the maintainer just made, the same day, with a Why
  line that gives the essence of their words, never a quote: a new file `decisions/<name>.md` and its line in `DECISIONS.md`, as that file's top says.

## When you stop

Write `~/.pr-watch-dev/topics/<name>.md`, so the Claude Code dev session knows what changed: "# name", one line, "State: open. Opened: <date>", then "<agent>
<date time>:" then one short line per item built (its commit), each release (its version), each decision the
maintainer made with you (its `DECISIONS.md` title), and what you left unfinished and why. Commit and push it as BUILDING.md's Commit and push says.

## Project memory index

@[MEMORY.md](dev/memory/MEMORY.md)

## Word table

See `dev/specs/agy-compat.md` section 4.4. When a skill or a note names a Claude Code tool or command, use the agy form below:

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
