# PR Watch's plugin architecture: a small core, features as plugins, tests per feature

Queued 2026-10-06 (the foundation, step 1 below; the maintainer: "yes").

The maintainer, 2026-10-06: "my goal is to improve development speed, remove coupling, independent components can be
tested and developed independently and in parallel, like legos, and decrease testing time", "and make the code
readable, with a beautifully simple and clear topology".

## Today

- `bin/`: 80 Python modules side by side, no folders; the big ones mix many jobs: prwatch.py 2,994 lines,
  background.py 2,415, setup.py 1,592, watch-prs.py 1,306, update.py 1,177. `dashboard/server.py` 3,333,
  `dashboard/index.html` 4,495; 28 components in `dashboard/ui/`.
- `tests/`: 63 files; a full run 13 min at 4 jobs. The slow parts start real things: the app build (85 s a part),
  pages in Chrome (30–50 s a part, about 20 parts), installs (49 a run), dashboard starts (281 a run).
- Guard tests already: the big files only shrink, new files ≤ 400 lines, gh only through prwatch.gh_run.

## The topology: three layers, arrows down only

```
   watcher            dashboard            app shell
   (pr-watchd,        (pages, routes,      (install, update,
    watch-prs)         components)          setup, phone)
        \                  |                  /
         ---------------- features ---------------
   reviews · my-prs · rebase · channels · cards · errors · health · settings · updates
                           |
         ----------------- core -------------------
   config · clock · files · github (gh) · claude (sessions, tmux) · log
```

- **core**: the only place that touches the outside world. Each adapter has a fake beside it (fake GitHub, clock,
  files, Claude/tmux) that tests use.
- **features**: one folder each, `bin/<feature>/`: `api.py` (its public functions, few), its modules, `README.md`
  (what it takes, what it gives, which state files it owns), `tests/` (fast, with core's fakes). A feature uses core
  and other features' `api.py` only, never their insides; no cycles.
- **top**: the watcher, the dashboard and the app shell only wire features together. `server.py` becomes a router
  that mounts each feature's `routes.py`; `index.html` a shell; `dashboard/ui/<feature>/` the feature's components.
- A guard test fails a build whose imports go up, sideways into a feature's insides, or round in a cycle.

## Features are plugins, the host is small (the dev board's model; the textbook name: a plugin, or microkernel, architecture; core's adapters: ports and adapters)

The maintainer: "you see that we don't have to retest the whole terminal code to test the dashboard? even though the
dashboard is a part of the terminal, its modular, component, plugin". The dev board plugs into Claude Code through
`on(event, hook)` and a typed `$`; its tests use Claude Code's test kit (stubs for `$`), never Claude Code itself.
PR Watch the same way:

- **The host** (core + the watcher's cycle + the dashboard's shell) is small and offers hook points, each a written
  contract: `check` (each cycle, with the PRs read), `pr.changed`, `card.parts` (what a card shows), `routes`
  (the dashboard's URLs), `settings` (a feature's switches and their help), `errors`.
- **A feature is a plugin**: `register(host)` in its `api.py` hooks what it needs; it never imports the watcher, the
  server or another feature's insides. Turning a feature off is not registering it.
- **A test kit** (`tests/kit.py`): a fake host that fires the hooks with fixture data and records what the feature
  did (GitHub calls, files, messages). A feature's tests use only the kit: seconds, no install, no Chrome, no other
  feature. The host's own tests check the hook points once.

## Add-ons: plugins on top of a plugin (2026-10-15)

The maintainer, 2026-10-15: "should we have plugins within plugins? given that some of them like review consist of
multiple parts, coming back to that lego analogy, composable features", then "yes" to: compose them, keep the folders
flat. A big plugin such as reviews becomes a small base plus add-ons, each one job, each on or off on its own.

- **A plugin may offer hook points of its own.** Its `api.py` has `POINTS`, each a written contract as core's are,
  named after it (`reviews.step`). The host takes them when the plugin registers. Core's `POINTS` keeps only the
  host's own: `rebase.done` moves to `bin/rebase/api.py`.
- **An add-on is a plugin like any other**, in its own folder `bin/<name>/`, never inside another (`bin/reviewlock/`,
  not `bin/reviews/lock/`). Its `api.py` names what it needs: `NEEDS = ("reviews",)`. It hooks only core's points
  and those of what it needs, and imports only their `api`.
- **Off goes down the line.** The host registers plugins in need order. One whose need is off is not registered:
  Reviews off turns its add-ons off. An add-on with a switch of its own shows in Settings under what it needs,
  greyed with "needs Reviews" while that is off; the reviews split adds no switches (none asked for).
- **Shallow:** an add-on may need another add-on, two levels at most. Deeper fails the layers test.
- **The layers test** (`tests/test_layers.py`) also fails a hook on a point of a plugin not in `NEEDS`, an import of a
  plugin not in `NEEDS`, and a circle of needs.
- **Tests stay alone:** an add-on's tests fire its need's points with fixture data on the kit
  (`kit.fire("reviews.step", …)`); they never run reviews itself.

Reviews, the first split (after the move-out's parts land, so nothing moves twice):

- `reviews`, the base: a pass and its six steps, its loop, a PR's mark, the records, the switches that take PRs off
  the queue, the queue itself. Offers `reviews.step` (a pass moved to a step), `reviews.end` (a pass ended, and how).
- `reviewlock`, add-on: the "reviewing" lock on GitHub, its body, stepper and workflow tables (`lockbody.py`,
  `stepper.py`, `workflows.py`). Hooks `reviews.step` and `reviews.end`.
- `reviewcard`, add-on: what the reviewing card shows and what the review did (`passcard.py`, `actions.py`). Hooks
  `card.parts` and `reviews.step`.
- `sessions`, a plugin of its own, not an add-on: what every Claude session PR Watch starts shares, the model per
  kind, Claude Code's defaults, `sessions.log`, memory, the tool-call checks (`models.py`, `claudedefaults.py`,
  `history.py`, `memory.py`, `calls.py`). Reviews, the fix sessions and the ticket sessions all need it.

Order: the build in flight ("Move-out: reviews, part 2: the sessions") goes on as specced. Then one item gives the
host offered points, `NEEDS`, the layers test's rules and the kit's `fire`; "Move-out: reviews, the rest" lands in
`bin/reviews/` as queued; then the reviews split moves the add-ons' modules out of it.

## Tests

- Each feature's tests run alone in seconds: no install, no dashboard start, no Chrome (fakes from core).
- A few end-to-end smoke tests keep install, the app, the pages in Chrome.
- `tests/run.sh --changed <paths>`: the tests of the features those paths belong to, and of the features that use
  their api; a builder runs that (target under 1 min), the tests job runs everything (target under 5 min).

## Order

1. Foundation (ahead of its size, DECISIONS "A foundation item may go ahead of its size"): `ARCHITECTURE.md` with
   this map and its rules (DECISIONS line); `bin/core/` with the adapters moved out of prwatch.py and their fakes;
   the host's hook points and the test kit; the import guard test; `run.sh --changed`; one small feature moved whole
   as a plugin, the pattern (errors).
2. Then one move-out item per feature, largest first: reviews, my-prs, channels, rebase, cards, settings, updates,
   health; then the watcher, server.py's routes and index.html per feature.

Every step: no visible change; the tour, docs and the suite stay green; each item says the time its tests take.

## Words (2026-10-06, the maintainer: "is there a better terminology than lego? a more proffessional one?", then "yes")

Plugin architecture: the core, its hook points, features as plugins. Not "lego" in specs, items, ARCHITECTURE.md or
DECISIONS from now on (the shipped v1.90.0 "Lego foundation" keeps its name in the changelog).

## Typed contracts (the maintainer: "yes to all")

- Each move-out types its feature's contract as it moves: type hints on its api.py and its hook payloads; the first
  move-out sets up pyright (a fast Python type checker, run in the tests on this Mac only, never shipped).
- The dashboard's JavaScript gets types through JSDoc comments that `tsc` (TypeScript 7, the native compiler) checks
  in the tests; still no build step and no Node in what ships.
- The data the dashboard gets from the server is described once; a test checks both sides against it.

## The long run, per part (the maintainer: "for PR watch and for devboard and for dev tools I mean, in the long run")

- PR Watch: stays Python (it runs on the Mac's own Python with nothing to install; TypeScript would mean shipping
  Node). Types come with the move-outs, as above.
- The dev board: TypeScript; its readers (board/*.py) move into it, so the board reads the runner's state typed and
  without a Python process every 5 s; /progress becomes a board command that runs without a Claude turn. Done
  2026-10-07: `devboard/hooks/reader/` (specs/devboard.md, "One reader, in the board"); only `board/progress.py` is
  left, a few lines that hand the progress skill's call to the same read in node (`devboard/progress.mjs`).
- The dev tools: the runner (run-queue.sh, about 550 lines of bash) moves to TypeScript in steps while it runs, sharing
  one typed description of its state with the board. Begun 2026-10-07: specs/runner-typescript.md (the steps, the
  first done: tests-job.json written in TypeScript, its fields in `devboard/hooks/statefiles.ts`).
- Order: the PR Watch types with each move-out; the board's readers after 2026-10-06's merges; the runner last.
