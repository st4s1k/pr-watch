// A made-up world for the watchdog (runner/ts/watchdog.ts, doctor.ts, trouble.ts): the switches' world (controlkit.mjs)
// with queue.log's lines, the processes and the tmux panes, the doctors' results one a session, Stop at a given look,
// its code's stamp, its sessions' steps, the Mac's sleep, and what it started and said in lists.
import { hm, ymdhm } from '../../../devboard/hooks/reader/clock.ts'
import { NO_RESET } from '../limitwait.ts'
import { controlWorld } from './controlkit.mjs'
import { asked } from './mackit.mjs'

export const NOW = 1_800_000_000                    // seconds since 1970: the watchdog's clock
const LINE_AT = (secondsAgo) => ymdhm(new Date((NOW - secondsAgo) * 1000))

// A queue.log line written <minutes> before now
export const ago = (minutes, words) => `${LINE_AT(minutes * 60)} ${words}`

// A session's step, as live writes it in <answer>.live, <minutes> before now
export const step = (minutes, words) => `${hm(new Date((NOW - minutes * 60) * 1000))} ${words}`

// A process: its pid, its parent, how long it runs (minutes), its command
export const proc = (pid, ppid, minutes, command) => ({ pid, ppid, secs: minutes * 60, command })

// <results>: the doctors' ends, one a session ({ result, limited, login, limitWait }, or a function of the world); <stopAt>:
// Stop at that look; <panes>: each tmux session's pane pids; <steps>: each session's <answer>.live text, by its answer
// file; <tests>: false: the tests job is gone; <asleep>: the seconds the Mac's clocks slept since it started;
// <claude>: the newest Claude transcript write, seconds (null: not read); <dark>: the Mac is in dark wake; <macs>: the
// ticket sessions that wait for the Mac at each look (mackit.mjs). The three systems' daily run and the finder pass were started just now
// (state/.watchdog-systems, .watchdog-finder), so only a test of them sees them due
export function watchWorld({ lines = [], results = [], stopAt = 0, procs = [], panes = {}, held = false, steps = {}, mtimes = {}, asleep = 0,
  claude = null, dark = false, tests = true, alive = [], macs = [], ...opts } = {}) {
  const w = controlWorld({ ...opts, files: { '.watchdog-systems': `${NOW}\n`, '.watchdog-finder': `${NOW}\n`, ...opts.files },
    alive: tests ? [...new Set([...alive, 'pr-watch-tests'])] : alive })   // tests: false: the tests job is gone
  return Object.assign(w, {
    logLines: lines, tagTime: 0, unreleasedNow: false, taggedNow: [], procs, results, codeNow: 'v1', looks: 0, tasks: [], prompts: [], napped: [], restarts: 0,
    lines: () => w.logLines,
    stopped: () => stopAt > 0 && w.looks >= stopAt,
    seconds: () => NOW,
    tagAt: () => w.tagTime,
    unreleased: () => w.unreleasedNow,
    tagged: (version) => w.taggedNow.includes(version),
    sleep: (s) => {
      w.slept.push(s)
      w.looks++
    },
    nap: (s) => w.napped.push(s),
    session: async (task, label) => {
      w.tasks.push(label)
      w.prompts.push(task)
      const next = w.results.shift() ?? { result: '' }
      const end = typeof next === 'function' ? next(w) : next
      return { result: end.result ?? '', answer: '/a', limited: end.limited ?? false, offline: false, login: end.login ?? false,
        limitWait: end.limitWait ?? NO_RESET }
    },
    table: () => w.procs,
    panes: (name) => panes[name] ?? [],
    held: () => held,
    macWaits: () => asked(macs),
    steps: (answer) => steps[answer] ?? '',
    mtime: (path) => mtimes[path] ?? null,
    asleep: () => asleep,
    claudeAt: () => claude,
    dark: () => dark,
    code: () => w.codeNow,
    again: () => w.restarts++,
    manualChecks: () => false,
    tables: () => ({ json: { version: 1, tables: [] } }),
    moves: () => ({ json: { version: 1, moves: [] } }),
    groomTick: () => '',
    targetNet: () => {},
    sweptAgo: () => 0,
    told: [],
    tell: (name, text) => {
      w.told.push({ name, text })
      return { status: 'sent', why: '' }
    },
  })
}
