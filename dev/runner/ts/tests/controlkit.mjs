// A made-up world for the switches, the restart, Stop and the watchdog (control.ts, restart.ts, stop.ts, watchdog.ts):
// state/'s files in a Map, the tmux sessions that run in a Set, what it started, killed, said and printed in lists.
import { laneName } from '../../../devboard/hooks/reader/lanestate.ts'

// <alive>: the tmux sessions that run; <files>: state/'s files and their text; pidsOf: the runners' sessions' pids,
// laneOf: the runner each one's own Pause holds; <marks>: the lanes' marks, { runner: { seen: '…' } } (lanestate.ts).
export function controlWorld({ alive = [], files = {}, marks = {}, board = false, now = new Date(2026, 9, 7, 18, 2, 0) } = {}) {
  const w = {
    t: '/t',
    log: '/t/state/queue.log',
    tmux: new Set(alive),
    files: new Map(Object.entries(files)),
    lanes: new Map(Object.entries(marks).map(([key, kinds]) => [laneName(key), { ...kinds }])),
    started: [], killed: [], said: [], printed: [], slept: [], ended: [], pidsOf: [], laneOf: {},
    has: (name) => w.tmux.has(name),
    start: (name, command) => {
      w.started.push(`${name} ${command}`)
      w.tmux.add(name)
    },
    kill: (name) => {
      w.killed.push(name)
      w.tmux.delete(name)
    },
    running: () => false,
    there: (name) => w.files.has(name),
    touch: (name) => w.files.set(name, w.files.get(name) ?? ''),
    remove: (name) => w.files.delete(name),
    read: (name) => w.files.get(name) ?? '',
    write: (name, text) => w.files.set(name, text),
    append: (name, line) => w.files.set(name, (w.files.get(name) ?? '') + line + '\n'),
    laneMark: (key, kind) => w.lanes.get(laneName(key))?.[kind] ?? '',
    setLaneMark: (key, kind, text) => w.lanes.set(laneName(key), { ...w.lanes.get(laneName(key)), [kind]: text }),
    forgetSeen: () => w.lanes.forEach((kinds) => delete kinds.seen),
    named: (start) => [...w.files.keys()].filter((n) => n.startsWith(start)).sort((a, b) => Number(a > b) - Number(a < b)),
    pids: (lane = '') => w.pidsOf.filter((pid) => !lane || w.laneOf[pid] === lane),   // laneOf: each pid's runner
    end: (pid) => w.ended.push(pid),
    tail: (n) => ['line one', 'line two'].slice(-n),
    say: (line) => w.said.push(line),
    print: (line) => w.printed.push(line),
    now: () => now,
    board,
    sleep: (s) => w.slept.push(s),
  }
  return w
}

// The STOP files and marks in state/: their names, in order
export const marks = (w) => [...w.files.keys()].filter((n) => /^(STOP(-[a-z]+)?$|\.restart|PAUSED(-[a-z]+)?$)/.test(n)).sort((a, b) => Number(a > b) - Number(a < b))
