// What the reader (reader/progress.ts) gives the board and /progress: the runners' state, typed. A field a read from
// an older board may lack is optional here.
import type { Versions } from './models.ts'
import type { AppLane } from './reader/lanedone.ts'
import type { LaterRows, ParkRows } from './reader/lanepark.ts'
import type { RunnerState } from './reader/lanetable.ts'
import type { DocsSweep, Flaky, Groom, Queue, QueueItem } from './queuemodel.ts'
import type { GateMode, GatePiece, PaceLine, Usage, WeekSeries } from './usagemodel.ts'

export type { DocsSweep, Flaky, Groom, Queue, QueueItem, GateMode, GatePiece, PaceLine, Usage, WeekSeries }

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
  stage?: 'plan' | 'build'                         // the runner's plan session, or its build (no stage: a build)
  expected?: number | null; size?: string; kind?: string
}

// The item handed to its check: the check, the push and the release, each waits, running, done or failed
export type Ship = {
  commit: string; title: string; check: StageState; push: StageState; release: StageState; version: string; checked: string
  checked_at: string; later?: boolean; parked?: boolean
  nothing?: boolean; shipped_in?: string           // the build changed nothing to ship (WORK.md only); the version it already shipped in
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
  holds?: string                                   // it holds for a ticket session's wait for the Mac: "API-4817 waits for the Mac"
  bugs_wait?: number                               // the feature runner waits for Bugs: how many are queued (its own count)
}

// The bug runner's state (the tests runner's too): building, shipping, running, waiting, paused, stopping, stopped, off
export type BugRunner = Runner & { state: string }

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

// What each runner used of the week so far by its own sessions (builds, fixes, rebases and their agents), M units;
// `others` the rest of the runners' sessions (the watchdog's doctors, the errors triage, the groom)
export type Shares = { runner: number; bugs: number; testfix: number; tools: number; rust: number; others: number }

// Paused by you (Pause, until Resume) or by the health check (no network, until it is green)
export type Pause = { by: string; since: string; waiting_for: string[] }

// Each runner paused by you on its own (its In flight card's Pause), and the tests job (its card's): since when
// ("21:04"), by its name (queue, bugs, testfix, tools, rust, tests: reader/watchlanes.ts's PAUSE_LANES); one not in it is not
export type LanePauses = { queue?: string; bugs?: string; testfix?: string; tools?: string; rust?: string; tests?: string }
// Each runner's "pause here" (the board's ‖ on a queue's row; runner/ts/pauseat.ts): the item's title it pauses before
export type PauseAts = Partial<Record<RunnerState, string>>
// Stopped by you (Stop, until Start; runner/ts/stop.ts): how ("now" or "after" the current items), when it was pressed,
// what it waits for while it stops, and when everything ended ("" while it stops)
export type Stop = { how: string; since: string; waits: string; ended: string }

export type FailedTest = { test: string; error: string; queued?: boolean; already?: boolean }

export type TestsJob = {
  state: string                 // running, idle, passed, failed, paused, off
  tag: string
  kind?: string                 // the shown run's: changed (its files' tests), nightly (the full suite); '' before kinds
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
  sonar?: string                // the SonarQube scan after the last run, "3 new queued, 412 maintainability"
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

// A runner's session settings (run-queue.sh settings, state/sessions.json): a plan and a build line (model, effort: "by-size"
// is S medium, else high), workflows. "" the runner's, bugs the bug runner's, testfix the tests runner's, tools the tools
// runner's, rust the Rust runner's
export type StageSetting = { model: string; effort: string }
export type RunStage = 'plan' | 'build'
// what a runner's sessions run on: its subscription, the API credit, a cloud session or Antigravity; each source but the
// subscription has a master switch (state/api-key.on, state/cloud.on, state/antigravity.on), off for every runner
export type Source = 'subscription' | 'api' | 'cloud' | 'antigravity'
export type SessionSetting = { plan: StageSetting; build: StageSetting; workflows: boolean; source: Source }
export type Settings = { '': SessionSetting; bugs: SessionSetting; testfix: SessionSetting; tools: SessionSetting; rust: SessionSetting }
export type Defaults = { '': string; bugs: string; testfix?: string; tools?: string; rust?: string }   // which model or effort "default" is, a lane each

// A session followed in a window of its own (register.tsx openSession): its pid and the name the window shows
export type Followed = { pid: string; label: string }

export type OtherSession = {
  name: string
  folder: string
  kind?: string                 // interactive, or how else Claude Code started it
  state: string                 // busy, idle, blocked
  pid: string
  minutes: number
  detail?: string
  sid?: string                  // its session id: End and Clean up end it only while its record still names it
  byHand?: boolean              // its name was given by hand (/rename, --name): Clean up never ends it
}

// `elsewhere` counts the Claude sessions outside pr-watch's development folders, `away` lists them
export type Sessions = { runner: RunnerSession[]; other: OtherSession[]; elsewhere?: number; away?: OtherSession[] }

// A release: PR Watch's (no kind: its tag), or a board's or the tools' own (reader/boardreleases.ts: its name and
// version as its tag, its commit); `at` when it landed, `minutes` how long ago at the read
export type Release = { tag: string; time?: string; when: string; titles: string[]; cost?: number | null
  kind?: 'devboard' | 'ticketboard' | 'tools'; sha?: string; at?: number; minutes?: number }

export type StuckRow = { key: string; tone: Tone; what: string; since: string; minutes: number | null }

// One of PR Watch's error records the runner's errors loop took (runner/ts/errorstore.ts), what its triage decided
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
  lane?: string                 // a runner's own error: tools (its bug is a tools item)
  queuedAs?: string             // its item dropped and queued again under a new title: that title
}
// came_back: how many came back after their fix shipped, decided in the last 7 days
export type ErrorCounts = { handled_today: number; in_progress: number; done: number; came_back: number }

// The tools' own queue (dev/queue/tools/) and the item in flight there (state/tools-flight.json, which whoever builds writes
// with run-queue.sh tools-flight): its stages Build, Check, Merge, Live; `since` says when the stage began ("00:14 · 12
// min"; held at Merge or Live, "00:14"), `branch` what it is built on, `by` who builds it (runner: the tools runner;
// hand); `built`: set while it is paused, the minutes built so far
// `failed`: its check failed and a fix session is on it (what failed, when "23:05", minutes since)
export type ToolsFlight = Flight & { built?: number; failed?: { what: string; time: string; min: number }; stage: string; since: string; note: string; branch: string; by?: string; link?: string }
// The tools runner (tmux pr-watch-tools-runner): building, waiting, paused, stopping, restarting, stopped, off, running;
// `paused`: the usage gate's pause, as the runner's (reader/lanes.ts)
export type ToolsRunner = { running: boolean; state: string; last?: string; stopped?: Stopped | null; item?: string; paused?: GatePause | null
  holds?: string }                                  // as the runner's
// An item that went live: its title, when ("15:30", "yesterday 15:30"), its day and time ("10-24 15:30", a Done row's)
// and its commit
export type ToolsDone = { title: string; time: string; sha: string; day?: string; sonar?: string; md?: string }   // sonar: its commit's "Sonar:" word; md: the item's own text
// `done`: the items gone live since Mark all seen was last pressed (never: today's), newest first; `last`: the newest
// today, seen or not; `seen`: when it was pressed ("11:42"), '' never
export type Tools = { queue: { next: QueueItem[]; count: number }; flight: ToolsFlight | null; runner?: ToolsRunner | null
  done?: ToolsDone[]; last?: ToolsDone; seen?: string }

// An inbox file a runner could not put in the queue: "not queued: <file>: <why>", "not dropped: ...", lane "bugs" or ""
export type NotApplied = { time: string; lane: string; text: string }

// A system the daily run of the three systems found red on main's head (reader/redsystems.ts): "windows", "linux" or "macos",
// the sha's first 7 characters, and the time of the queue.log line that says so ("2026-10-30 04:12")
export type RedSystem = { system: string; sha: string; time: string }

// The clone cannot take main (state/live-wait.json): its reason, the commits it is behind, since when (HH:MM)
export type CloneWait = { why: string; behind: number; since: string }

// state/api-credit.json as read: the dollars spent on the key, when it ran out (HH:MM, or ''), each keyed session's time
// (ms) and cost of the last 8 days (the Usage card's $ bars); no balance, no limit, no end date
export type ApiCredit = { spent: number; used_up: string; sessions: { at: number; usd: number }[] }

export type BoardData = {
  now: string
  runner: Runner
  watchdog: Watchdog
  clone_wait?: CloneWait | null  // the clone waits for main (reader/clonewait.ts); none when it has main
  api_credit?: boolean          // the runners' sessions run on the API credit (state/api-key.on), not on the subscription
  credit?: ApiCredit            // its dollars (state/api-credit.json), for the Settings card's switch
  cloud_on?: boolean            // the cloud master switch (state/cloud.on)
  antigravity_on?: boolean      // the Antigravity master switch (state/antigravity.on)
  antigravity_until?: number | null   // seconds since 1970 Antigravity rests until after a refusal (state/antigravity-until)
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
  systems?: RedSystem[]         // the systems the daily run found red in the last day, oldest first (the Notifications card)
  usage?: Usage | null
  shares?: Shares | null        // each runner's own use of the week so far (reader/shares.ts)
  pause?: Pause | null
  lane_pauses?: LanePauses
  pause_at?: PauseAts                 // each runner's "pause here": the title it waits before (the lane's "pause-here" mark)
  stop?: Stop | null
  origin_lock?: string          // why no build starts here: another Mac holds the lock on origin (reader/originlock.ts)
  bugs?: Bugs | null
  testfix?: Bugs | null         // the tests runner's: the same block as the bug runner's, its queue dev/queue/tests/
  rust?: Bugs | null            // the Rust runner's: the same block, its queue dev/queue/rust/
  queue?: Queue
  sessions?: Sessions
  log?: string[]
  stuck?: StuckRow[]
  flight?: Flight | null
  tests_job?: TestsJob | null
  errors?: ErrorRow[]           // newest first
  errors_counts?: ErrorCounts | null
  tools?: Tools | null
  done?: Partial<Record<AppLane, ToolsDone[]>>   // each app lane's items gone live since its Mark all seen (reader/lanedone.ts)
  done_seen?: Partial<Record<AppLane, string>>   // when each was pressed ("11:42"), '' never
  done_release?: string                          // the newest release read: a press keeps it
  parked?: ParkRows                              // each lane's Parked part (reader/lanepark.ts)
  later?: LaterRows                              // and its later items (the board window's Later table)
  settings?: Partial<Settings> | null
  default_model?: Defaults | null    // which model "default" is, in words ("Opus 5.5"); "" not known yet
  default_effort?: Defaults | null   // which effort "default" is ("xhigh"), for the lane's model; "" not known yet
  model_versions?: Versions | null   // each alias's version and line, known not guessed (reader/defaultmodel.ts)
}
