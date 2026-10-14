// What the reader (reader/progress.ts) gives the board and /progress: the runners' state, typed. A field a read from
// an older board may lack is optional here.

export type Tone = 'success' | 'error' | 'warning' | 'permission' | 'inactive' | 'subtle' | 'inverseText'
  | 'diffAdded' | 'diffRemoved'

// held: waits for the maintainer (the tools' Merge and Live)
export type StageState = 'done' | 'running' | 'waits' | 'failed' | 'held'

// One stage of an item's journey: Build, Check, Push, Release
export type Stage = {
  name: string
  state: StageState
  value: string
  unit: string
  detail: string
  weight?: number
  fraction?: number
  failed?: number               // tests failed so far, on a running check
  stuck?: boolean                // running far past its usual time (reader/hang.ts): amber, the watchdog's
}

// What comes after the item in flight: the next build running, built and waiting to ship, or held
export type NextBuild = {
  state: 'building' | 'built' | 'held'
  item: string
  minutes?: number
  expected?: number | null
}

// `units`: what its build session cost so far on its own, M units (reader/owncost.ts); `usual`: what a build like it
// costs on its own (reader/expected.ts)
export type Flight = {
  item: string
  commit?: string
  units?: number | null
  usual?: number | null
  release_eta?: string
  pushed?: string               // the hash it went to main as (a replay over main gives a new one): its chip's link
  size?: string
  kind?: string
  stages: Stage[]
  next?: NextBuild | null
}

// The build session of a runner: its item, how long it runs, its last note, its label and cost so far; the usual
// build's minutes and the item's size and kind
export type Building = {
  item: string; minutes: number; seconds: number; note: string; label: string; cost?: number | null
  expected?: number | null; size?: string; kind?: string
}

// The item handed to its check: the check, the push and the release, each waits, running, done or failed
export type Ship = {
  commit: string; title: string; check: StageState; push: StageState; release: StageState; version: string; checked: string
  checked_at: string; later?: boolean; parked?: boolean
  running_secs?: number                            // its ship runs (node cli.mjs ship): for how long
  pushed?: string                                  // the hash it went to main as, once pushed
}

// An item's own full suite (the runner before 2026-10-06), a rerun of failed tests alone, a release being cut
export type Testing = {
  commit: string; title: string; minutes: number; seconds: number; expected: number | null; ends: string; failed: FailedTest[]
}
export type Rerun = { what: string; minutes: number }
export type Releasing = { version: string; minutes: number; seconds: number }

export type Stopped = { item?: string; why?: string; said?: string; time?: string }
export type GatePause = { until?: string; next_look: string }
// What a runner waits for at the ship lock (reader/lockwait.ts): whose step ("the bug runner's release v1.154.3"), what
// it does then ("pushes the queue change"), since when ("13:25")
export type LockWait = { holder: string; then: string; since: string }

export type Runner = {
  running: boolean
  last?: string
  paused?: GatePause | null
  stopped?: Stopped | null
  stopping?: boolean
  restarting?: boolean
  unstuck?: string                                 // "unstuck at 02:31 (Check ran 4 h)", for an hour after the watchdog
  waits?: LockWait | null                          // it waits for the ship lock now
}

// The bug runner's state: building, shipping, running, waiting, paused, stopping, stopped, off
export type BugRunner = Runner & { state: string }

export type QueueItem = {
  n: number; title: string; size: string; kind: string; building: boolean
  parts?: { total: number; shipped: number }          // an item built in parts: how many, how many shipped (reader/parts.ts)
  spec?: string                                       // the spec its text names, its full path (reader/spec.ts)
  cost?: number                                       // what it is expected to cost, M units (reader/expected.ts)
  window_pct?: number                                 // the same in ≈ % of the 5-hour window
  spent?: number                                      // the item being built: what its build spent so far, M units
  minutes?: number                                    // how long its build is expected to take, each part (reader/buildtime.ts)
  ran?: number                                        // the item being built: how long its build ran so far, minutes
}
export type Flaky = { time: string; commit: string; test: string }

// The daily groom (runner/groom.py): when it looked, how many items it dropped, what it asks you about
export type Groom = { when: string; dropped: number; asks: { list: string; title: string; why: string }[] }

// An item waiting for the maintainer, as written (its bold words), and what it asks (reader/parked.ts)
export type Parked = { title: string; question: string }

// `questions`: what each parked item asks, for /progress
export type Queue = { next: QueueItem[]; count: number; parked: string[]; flaky: Flaky[]; groom?: Groom | null; questions?: Parked[] }

export type Bugs = {
  runner: BugRunner
  building?: Building | null
  ship?: Ship | null
  waiting?: string | null
  inbox?: string[]
  queue?: { next: QueueItem[]; count: number }
  flight?: Flight | null
}

// A lane that used all its doctors in 12 h (reader/doctors.ts): its key (runner, bugs, tools, tests, errors, health),
// its name, how many, when one is free again ("17:09": its oldest try in the 12 h plus 12 h), and whether that lane is
// down: stopped or stuck
export type DoctorLane = { lane: string; name: string; used: number; free: string; down: boolean }

// The watchdog: whether it runs, the doctors it used in 12 h (the lane with most), what it said last, since you last
// looked, and each lane that used them all
export type Watchdog = { running: boolean; doctors: number; doctors_max: number; last: string; since?: string[]; full?: DoctorLane[] }

// The pace line, this Mac's ISO times: where it starts (the week's start, or a refill: the calendar at 0 %), where it
// ends (the week's reset: 100 %), and when it was read (reader/weekstart.ts)
export type PaceLine = { from: string; to: string; now: string }

export type Usage = {
  window: number
  window_resets: string
  week: number
  week_resets: string
  calendar: number | null
  pace: string
  gate_points: number                              // the slack above the pace line (gate.json, 0 by default)
  gate_on?: boolean
  gate_back?: string                               // usage.py: "Thu 14:20", when the week is on pace again ('' when not ahead)
  gate_opens?: string                              // "Sun 20:00", where the week's last 12 h start: no pause from then
  gate_free?: boolean                              // in the week's last 12 h now: no pause
  gate_gap?: number                                // the resume line under the pause line, in points (gate.json, 5 by default)
  gate_resume?: boolean                            // the resume line's switch (gate.json "resume", on unless false)
  gate_held?: boolean                              // a wait holds: builds go on only under the resume line (state/gate-held.json)
  gate_budget?: number                             // the builds' own budget, % of the week (gate.json "budget"; none: the pause line)
  gate_builds?: number                             // the builds' own use so far, % of the week (usage.py, with a budget)
  gate_next?: { at: number; free: boolean }        // the board's, with a budget: when the next build's room comes, ms (dayroom.ts
  // nextOn; free: only as the week's last 12 h start), the one go-on every view says
  estimated?: boolean
  week_used?: number                               // the live week with its tenths, as the gate reads it (usage.py)
  week_unit?: number                               // M units in 1 % of the week (usage.py's calibration)
  window_unit?: number                             // M units in 1 % of the 5-hour window
  pace_line?: PaceLine                             // where the calendar is 0 % and 100 %, and the read's time
  series?: WeekSeries                              // the week hour by hour, read while the pane is open
}

// What each runner used of the week so far by its own sessions (builds, fixes, rebases and their agents), M units;
// `others` the rest of the runners' sessions (the watchdog's doctors, the errors triage, the groom)
export type Shares = { runner: number; bugs: number; tools: number; others: number }

// The week hour by hour (usage.py --series): each point's x in % of the week's time from its start (Monday to Monday)
// and y in % of the week used, the last one now; where the pace line starts (a refill, else 0) and the week's last
// 12 h, in the same %; each day's name from the start; when the week started (ISO), for the Day view's hours; the
// builds' own use at the same x, and PR Watch's so far, in % (usage/builds.py)
export type WeekSeries = { points: [number, number][]; from: number; opens: number; days: string[]; start?: string
  builds?: [number, number][]; prwatch?: number }

// Paused by you (Pause, until Resume) or by the health check (no network, until it is green)
export type Pause = { by: string; since: string; waiting_for: string[] }

// Each runner paused by you on its own (its In flight card's Pause): since when ("21:04"), by its name (queue, bugs,
// tools: reader/watchlanes.ts's PAUSE_LANES); a runner not in it is not
export type LanePauses = { queue?: string; bugs?: string; tools?: string }
// Each runner's "pause here" (the board's ‖ on a queue's row; runner/ts/pauseat.ts): the item's title it pauses before
export type PauseAts = Partial<Record<'queue' | 'bugs' | 'tools', string>>
// Stopped by you (Stop, until Start; runner/ts/stop.ts): how ("now" or "after" the current items), when it was pressed,
// what it waits for while it stops, and when everything ended ("" while it stops)
export type Stop = { how: string; since: string; waits: string; ended: string }

export type FailedTest = { test: string; error: string; queued?: boolean; already?: boolean }

export type TestsJob = {
  state: string                 // running, idle, passed, failed, paused, off
  tag: string
  minutes: number | null
  expected: number | null
  fraction: number | null
  ends: string
  since?: string                // running: when it began
  at: string
  result: string | null         // passed, failed
  failed: FailedTest[]
  queued?: number               // of the failed, how many it queued as bug items
  flaky: number
  tests: number | null
  rerunning: number | null
  failing_now: number
  stopped: boolean
  next: string
}

// The tests job's suite log of a release (reader/suitelog.ts), for its own pane: what failed first (each failed test or
// check, its first error lines), then the whole log, its first `cut` lines left out; `missing` says why there is none
export type SuiteLog = { tag: string; path: string; failed: { name: string; lines: string[] }[]; log: string[]; cut: number; missing: string }

export type RunnerSession = {
  label: string
  pid: string
  minutes: number
  cost?: number | null
  lane?: string
  steps?: string[]
  how?: string                  // what it runs on: "opus · xhigh · workflows off"
}

// A runner's session settings (runner/settings.py, state/sessions.json): the model (Claude Code's own name; "default"),
// the effort (low to max), workflows (on: the build's review as one workflow). "" the runner's, bugs the bug runner's,
// tools the tools runner's (a read from before it may lack them: the defaults)
export type SessionSetting = { model: string; effort: string; workflows: boolean }
export type Settings = { '': SessionSetting; bugs: SessionSetting; tools: SessionSetting }
// Which model or effort "default" is, a lane each, in words; "" not known yet
export type Defaults = { '': string; bugs: string; tools?: string }

export type OtherSession = {
  name: string
  folder: string
  kind?: string                 // interactive, or how else Claude Code started it
  state: string                 // busy, idle, blocked
  pid: string
  minutes: number
  detail?: string
}

export type Sessions = { runner: RunnerSession[]; other: OtherSession[]; elsewhere?: number }

// A release: PR Watch's (no kind: its tag), or a board's or the tools' own (reader/boardreleases.ts: its name and
// version as its tag, its commit); `at` when it landed, `minutes` how long ago at the read
export type Release = { tag: string; time?: string; when: string; titles: string[]; cost?: number | null
  kind?: 'devboard' | 'ticketboard' | 'tools'; sha?: string; at?: number; minutes?: number }

export type StuckRow = { key: string; tone: Tone; what: string; since: string; minutes: number | null }

// One of PR Watch's error records the runner's errors loop took (runner/errorstore.py), what its triage decided
// (kind: bug, already, back, network, known, other, or gone: closed in PR Watch first; for bug, already and back, text
// is the item's title; back: it came back after a fix shipped, the fix's title, version and commit) and where it is
// now: being looked at, again in the next batch, done, or for a bug or a back queued, building, shipping, pushed, fixed
// in vX.Y.Z or parked. `done`: finished, × may clear it
export type ErrorOutcome = {
  kind: string; text: string; title?: string | null; at: string; fix?: string | null; fixedIn?: string | null; commit?: string | null
}
export type ErrorRow = {
  id: string; time: string; severity: string; source: string; message: string; link?: string | null
  outcome: ErrorOutcome | null; status: string; done: boolean
  queuedAs?: string             // its item dropped and queued again under a new title: that title
}
// came_back: how many came back after their fix shipped, decided in the last 7 days
export type ErrorCounts = { handled_today: number; in_progress: number; done: number; came_back: number }

// The tools' own queue (work.md) and the item in flight there (state/tools-flight.json, which whoever builds writes
// with runner/tools-flight.py): its stages Build, Check, Merge, Live; `since` says when the stage began ("00:14 · 12
// min"), `branch` what it is built on, `by` who builds it (runner: the tools runner; hand)
export type ToolsFlight = Flight & { stage: string; since: string; note: string; branch: string; by?: string }
// The tools runner (tmux pr-watch-tools-runner): building, waiting, paused, stopping, restarting, stopped, off, running
export type ToolsRunner = { running: boolean; state: string; last?: string; stopped?: Stopped | null; item?: string }
// An item that went live: its title, when ("15:30") and its commit
export type ToolsDone = { title: string; time: string; sha: string }
// `waiting`: the items it parked, under work.md's "Waiting for the maintainer"; `questions`: what each asks; `done`:
// today's items gone live, newest first
export type Tools = { queue: { next: QueueItem[]; count: number }; flight: ToolsFlight | null; waiting?: string[]; runner?: ToolsRunner | null
  questions?: Parked[]; done?: ToolsDone[] }

// An inbox file a runner could not put in WORK.md: "not queued: <file>: <why>", "not dropped: ...", lane "bugs" or ""
export type NotApplied = { time: string; lane: string; text: string }

export type BoardData = {
  now: string
  runner: Runner
  watchdog: Watchdog
  inbox: string[]
  released?: Release[]          // the board: new since you last looked; /progress: today's (or since --since, --all)
  releases?: Release[]          // every release, newest first
  web?: string | null           // pr-watch's web address, from its origin: where a release's and a commit's links go
  settled?: string[]            // parked or shipped past a flaky test, since you last looked
  building?: Building | null
  waiting?: string | null       // built, next to ship
  ship?: Ship | null
  testing?: Testing | null
  rerunning?: Rerun | null
  releasing?: Releasing | null
  suite_minutes?: number | null
  failing?: FailedTest[]
  not_applied?: NotApplied[]    // the last day's, oldest first
  usage?: Usage | null
  shares?: Shares | null        // each runner's own use of the week so far (reader/shares.ts)
  pause?: Pause | null
  lane_pauses?: LanePauses
  pause_at?: PauseAts                 // each runner's "pause here": the title it pauses before (state/PAUSE-AT-<lane>)
  stop?: Stop | null
  origin_lock?: string          // why no build starts here: another Mac holds the lock on origin (reader/originlock.ts)
  bugs?: Bugs | null
  queue?: Queue
  sessions?: Sessions
  log?: string[]
  stuck?: StuckRow[]
  flight?: Flight | null
  tests_job?: TestsJob | null
  errors?: ErrorRow[]           // newest first
  errors_counts?: ErrorCounts | null
  tools?: Tools | null
  settings?: Partial<Settings> | null
  default_model?: Defaults | null    // which model "default" is, in words ("Opus 5.5"); "" not known yet
  default_effort?: Defaults | null   // which effort "default" is ("xhigh"), for the lane's model; "" not known yet
}
