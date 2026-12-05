# The runners' session settings on the dev board: model, effort, workflows

The maintainer, 2026-10-06: "I want to configure the claude model and effort from the devboard, for the sessions",
"it's the model and effort for the spawned sessions for build test and so on", "all available models, known not
guessed", then on the parallel review: "yes and it should be a part of the dashboard session configuration alonside
model, effort, and workflows toggle". To build after the night's merges (the new layout and the runner's error
triage).

> Since 2026-10-15 each runner has a plan line and a build line (specs/plan-build-split.md); the text below is the
> one-line version it grew from.

## What you see

One line in the RUNNERS card's SETTINGS card (since 2026-10-13; under the board's top before), per runner (the runner, the bug runner, the tools runner: specs/tools-runner.md): "runner … model: default (Opus 5.5) ▾ effort: default (xhigh) ▾
[ workflows off ]", the model and the effort dropdowns (the board's own since 2026-10-10, specs/devboard.md: a click
opens the list over the board, a click on an option picks it; 2026-10-07, the maintainer: "I hoped the pickers for
the model and effor would be dropdowns"), workflows a button. Model: what /model shows (the
maintainer, 2026-10-15): five rows, Default, Opus, Fable, Sonnet, Haiku, each with its version and its line ("Fable
5.2 · Most capable for your hardest and longest-running tasks"; shut, "model: Fable · Fable 5.2 ▾"); the version and the
line from the newest session that ran on the alias, then from Claude Code's cache of /model in `.claude.json`, then
from the board's own table (`hooks/models.ts`). best, opusplan and the [1m] ones are gone; a value set by hand shows as
it is. Effort: default, low, medium, high, xhigh, max (`claude --help`; "default":
no --effort, Claude Code's own, "why isn't the effort showing default as well?"). "default" names which, known, not
guessed: what the latest such session's init event said, else Claude Code's settings (modelSettings.<model>.effortLevel,
then effortLevel). Workflows: on or off. Watch's header names what the
running session runs on.

## What happens by itself

- Every chain skips an Antigravity model that agy does not list, and the Sources card shows it red as stored. An unread catalog keeps all stored Gemini model names. The catalog holds the ids agy offers: `gemini-` and `claude-` ids, and the two Orchestrators (`gemini-pro-orchestrator-neon` and `gemini-pro-orchestrator`); `gemini-pro-orchestrator-argon` is dropped. A step offers only the ids of its own pool (`claude-` on the two Claude sources, `gemini-` on the two Gemini sources), and the Orchestrators only on the Gemini subscription source, never on the Gemini API. The model list is read with no key, since `agy acp` lists the models without `authenticate` (an assumption, not yet checked against a real agy). An old file's step the catalog does not offer is skipped by each chain, never rewritten in the file.
- Antigravity is four sources next to Claude subscription and Claude API credit, six in all. In order they are Antigravity Claude subscription, Antigravity Gemini subscription, Claude subscription, Claude API credit, Antigravity Claude API and Antigravity Gemini API (since 2026-12-04). The default Plan order and the default Build order are these six, and a saved order moves to them once (`order_version` 2 in `state/sources.json`). The subscription steps run on the maintainer's Google AI Ultra sign-in, and `agy` starts with no key and no `--settings`. The Gemini API step runs on the Gemini key in the keychain (`prw-gemini-api-key`), given to `agy` in that process only with `--settings '{"modelProvider":"gemini"}'`. The Claude API step cannot run because agy takes no Anthropic key (`AGY_TAKES_CLAUDE_KEY` is false, and `prw-agy-claude-api-key` stays reserved). A chain drops any step with no key and logs why in `queue.log`. Every source runs company work under the same terms, so there is no company check (`session/company.rs` was deleted).
- There is no Excluded list and no `set-order exclude` command (removed 2026-12-04). `sources.json` ignores any old `excluded` key on read and writes without it. Every session picks its model and effort per source. If a step's cell model is not in agy's model list, the chain skips that step and logs why in `queue.log`.
- There is no Equal levels table and `state/sources.json` keeps no `equal` (the dev chat removed it on 2026-12-04; the maintainer said "this is bad, no need for this"). The ten seeded pairs stay as `DEFAULT_EQUAL` in `reader/sources.rs`, only to seed the Gemini API By size table and to move an old table once.
- Every session reads the cell of its own source. `Chain::step_level` takes the model and effort from the step's cell for stages, fixes, jobs, Retry, and Queue proposal (`LaneSet::cells` and `JobSet::cells`). A Claude agy step maps a Claude alias in the cell to the id agy lists. No provider conversion runs between Claude and Gemini. Each job, Retry, and Queue proposal stores its per-source cells under `sources` in `state/sessions.json`. Until saved, the four Claude sources take each job's current setting (`opus` at `high` for Retry, `sonnet` at `low` for Queue proposal). The two Gemini sources take the By size M cell of the job's stage.
- Health checks `~/.gemini/antigravity-cli/settings.json` for `"telemetryEnabled": false`. If the file is missing or does not set `telemetryEnabled` to `false`, Health shows a red row owned by the maintainer. That row tells you to set it back by hand. Never pass `telemetryEnabled` on `agy --settings`, because agy 1.5.24 rejects it.
- An Orchestrator cell (Gemini subscription only) passes `--model <id>`, no `--effort`, and one `--settings` JSON `{"orchestrator":{"planner":"Gemini 4 Neon (<E>)","executor":"Gemini 4 Hydrogen (<E>)"}}`, with E one of Low, Medium, High, XHigh. The Carbon planner is "Gemini 4 Carbon", and XHigh maps to High there. The JSON is merged into any other `--settings`.
- `Agy::effort` passes any effort that `AgyCatalog::efforts_of` lists for the model, such as `xhigh` for `gemini-4-neon`. Any other effort falls back to `low`, `medium`, or `high`, or `high`.
- Since 2026-10-25 a lane holds its "source" (Order, subscription, API credit or, since 2026-10-30, Antigravity; Order is the default and is stored as no key, since 2026-11-20, and follows the Sources table's order for the stage;
  each but the subscription has a master switch in the Sources card; README "The API credit" and "Antigravity"). The
  cloud was a source until 2026-10-30 (cloud builds are gone): a stored "cloud", or the older cloud on, reads as the
  subscription.
- Each Antigravity source has one rest of its own, in `state/antigravity-<claude|gemini>-<subscription|api>-until`, with `-why` and `-misses` beside it. A refusal rests only its source, an hour, or until the time it names, and `-why` holds why. It is billing, rate limit or nothing. A step goes on to the next ready source, and the others keep running. The ten wait and key files of the one-rest days are deleted at the first start.
- The usage gate judges each Antigravity step of a lane's chain by one rule, `KeyRest::ready`. The step is ready when the switch is on
  and the key does not rest. The session and the board read the same rule. When the gate has no room in the
  Claude week, a session whose chain has an Antigravity step never takes the subscription: it says so once with the earliest refill, waits, and starts
  again on the first ready step (also after a refusal mid-way). With room, the subscription runs as before (2026-11-21, the dev chat added this).
- Since 2026-11-22 (the dev chat added this) the gate asks before a session only when the first source of the step's order that can run now is the
  subscription (Plan order for plan and review, Build order for the rest). A lane whose first runnable source is the API credit or an Antigravity
  step starts at once, whatever the Claude week says; a wait is looked at again at each look, so a source that opens ends it. A session that stops
  partway (a refusal from the key, two empty results, the credit used up) goes on by the same walk from the top of its chain, not from the next step: the
  first source not yet tried that can run now, the subscription only with room in the Claude week. When none can run it waits and goes on at the first that opens.
- The board writes state/sessions.json, press by press, through `prw-dev run set-setting` (one writer, under a lock) ({"": {model, effort, workflows}, "bugs": {...}, "tools": {...}}); the runner
  reads it before each session it starts (build, fix, rebase, doctor, triage by its lane; the tools runner its builds
  and fixes, `settings.py tools`) and passes --model and --effort (none for default); a session already running keeps
  its settings.
- Workflows on: the build prompt allows one workflow. The review step left the prompt (2026-11-13): the runner runs the review
  itself, so this switch changes nothing for it now.
- By size: each Plan and Build cell holds a model over an effort too. A runner's Plan or Build model can be "By size",
  as its effort can; each then takes the cell's value for the item's size. Every source has its own By size table in
  `sessions.json`: `bySize` is `{<source word>: {plan, build, review}}` for the six words (`antigravity-claude-subscription`,
  `antigravity-gemini-subscription`, `subscription`, `api`, `antigravity-claude-api`, `antigravity-gemini-api`), and a
  step runs the cell of its own source. The four Claude sources start from the Claude defaults. The Gemini subscription
  starts from these cells. Plan: M `gemini-4-neon` medium, L neon high, XL neon xhigh, S neon low.
  Build: S `gemini-4-neon` low, M neon medium, L `gemini-pro-orchestrator-neon` high, XL neon high.
  Review: M neon medium, L neon high, XL neon xhigh. The
  Gemini API starts from the Claude defaults mapped through `DEFAULT_EQUAL`, and offers no Orchestrator. A lane that pins
  its Plan or Build model pins the four Claude sources only, never the Gemini ones, and never the review. A `bySize` of the
  old shape (`plan`, `build`, `review` on top) reads as the Subscription table, and the first start moves it to six
  tables once: the Claude sources copy it, and the Gemini sources map it through the saved `equal` pairs, else Neon at the
  cell's effort. `set-setting by-size <source word> <plan|build|review> <S|M|L|XL> <model|effort> <value>` writes one cell
  and checks an agy model against the source's list.
- Review row (By size): the model and effort of the review the runner starts after an M, L or XL build, a model over an
  effort for M, L and XL (till set, M Opus medium. L Opus high. XL Fable high. S has none: its tests, written first, are its check). Floor: a
  review never runs on Sonnet or Haiku (`set-setting by-size review` refuses both and saves nothing; a saved one reads as
  unknown). No floor under the build's model. An M review on Opus under a Fable build stays on Opus. A review
  runs as set, whatever model built (the maintainer, 2026-11-26: "I don't want any under the hood model switching").
  "Runs on" names the review after its build.
- The Groom job defaults to Fable at high till set (`reader/settings.rs`).
- A session that meets Fable's limit stops and says "Fable's limit is reached; it runs again after the reset"; its item
  waits. No other model takes its place.
- Each build's queue.log line says model, effort and workflows, so the board's costs compare like with like.

## Built (tools-batch1, 2026-10-07)

Each part is a button that moves it to its next value (a dropdown's drawn width in the terminal cannot be measured to
fit the line, the board's rule); the lines sit right under the board's top. `runner/settings.py` reads the file for
`session()`; a bad or missing value is the default. The errors loop's triage and the watchdog's doctors take the
runner's line. Live at the runner's next restart (session() is in the runner); the board at /reload-plugins.
"default" says which model it is (the maintainer: "devboard default should mention which default"): "default (Opus
5.5)", from the model the lane's latest session on the default ran on (live.py keeps it from Claude Code's init event
in <answer>.model), else Claude Code's own setting (ANTHROPIC_MODEL in settings.json's env or the environment, else
its "model"), else "default (not known yet)".

Then 2026-11-11: the settings tool runs in Rust: `prw-dev run settings`, in
`board-window/src/session/settingsline.rs`. A session reads its line there as it starts (`board-window/src/session/world.rs`).
Its tests are `board-window/tests/settingsline.rs`.

## The trial

Workflows on for the feature runner's next L item; its minutes and units against the last L items' (Channels retire:
about 60 min, 15 M units). Kept on when the time saved is worth the units; the maintainer decides.

## Stays

Defaults: Claude Code's own model and effort (xhigh for Opus 5.5 in its settings on 2026-10-07), workflows off. Usage gate as today.
