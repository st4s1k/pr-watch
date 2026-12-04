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

- Every chain skips an Antigravity model that agy does not list, and the Sources card shows it red as stored. An unread catalog keeps all stored Gemini model names. The catalog holds the models the way of signing in offers. On the sign-in (the default) that is an id that starts with `gemini-` or `claude-` and holds no `orchestrator`. On the key (`state/antigravity-key`, `prw-dev run antigravity key`) it is only the `gemini-` ones. An old file's step the catalog does not offer is skipped by each chain, never rewritten in the file.
- Antigravity runs on the Google AI Pro sign-in by default (since 2026-12-04). `agy` starts with no key and no `--settings`. A log with `authMethod=consumer` stops nothing. On the key it runs on the Gemini API key in the keychain (`prw-gemini-api-key`) as before. On the key a chain drops its Antigravity steps when the keychain holds no key (queue.log says so). Either way a chain drops them when the prompt names company data (`session/company.rs`, read from `~/.pr-watch/config.json`; an unreadable config counts as company). On the key with no key, Antigravity counts as off for the board and the usage gate too. The gate asks the keychain, and the board reads the last model list read. The default Plan order has no Antigravity step. The default Build order has one, Neon.
- Each source keeps excluded models in `state/sources.json` under `excluded`. Antigravity starts with `gemini-4-hydrogen` excluded. A missing `excluded` field uses that seed. An invalid `excluded` field returns defaults and shows a red line on the Sources card.
- Model dropdowns hide models excluded on that source. Every session chain skips an excluded step and logs one line in `queue.log`. A docs sweep or triage job held to an excluded Gemini model runs the next step instead.
- `state/sources.json` also keeps equal levels under `equal`. A missing `equal` field uses the ten seeded rows mapping Sonnet, Opus, and Fable to `gemini-4-neon`. An empty list stays empty. An invalid entry returns defaults and shows a red line on the Sources card.
- When a session falls back to another step, `Chain::step_level` maps its model and effort from `equal`. A Claude side matches API credit and Subscription alike, and normalizes `claude-*` ids. Pairs match in either direction. A Claude step on a Gemini model runs the stage's own Claude model (Sonnet for a build, Opus for a plan), never Fable, on the effort of the first row that pairs them. Exclusions check each step's mapped model. When no row matches, the step keeps the row's effort.
- `Agy::effort` passes any effort that `AgyCatalog::efforts_of` lists for the model, such as `xhigh` for `gemini-4-neon`. Any other effort falls back to `low`, `medium`, or `high`, or `high`.
- Since 2026-10-25 a lane holds its "source" (Order, subscription, API credit or, since 2026-10-30, Antigravity; Order is the default and is stored as no key, since 2026-11-20, and follows the Sources table's order for the stage;
  each but the subscription has a master switch in the Sources card; README "The API credit" and "Antigravity"). The
  cloud was a source until 2026-10-30 (cloud builds are gone): a stored "cloud", or the older cloud on, reads as the
  subscription.
- The Gemini key has one rest, with its wait file `state/antigravity-key-until`. Every Antigravity step waits for it. A refusal rests it an hour, or until the time it names, and `state/antigravity-key-why` holds why. It is billing, rate limit or nothing. The wait files of Google's plan are no longer read. The default Build order has no Argon step; Plan has no Antigravity step.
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
  as its effort can; each then takes the cell's value for the item's size.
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
