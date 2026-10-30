// A made-up world for the switches, the restart, Stop and the watchdog (control.ts, restart.ts, stop.ts, watchdog.ts):
// state/'s files in a Map, the tmux sessions that run in a Set, what it started, killed, said and printed in lists.
import { holdsRead } from '../../../devboard/hooks/reader/holds.ts'
import { laneName } from '../../../devboard/hooks/reader/lanestate.ts'
import { laneBy } from '../../../devboard/hooks/reader/lanetable.ts'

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
    update: (name, change) => {
      let record = {}
      try {
        record = JSON.parse(w.files.get(name) ?? '{}')
      } catch { /* none yet */ }
      change(record)
      w.files.set(name, JSON.stringify(record))
    },
    markHere: (lane, title) => w.setLaneMark(lane, 'pause-here', title),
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

// The holds and the restart marks, by the names the files had before holds.json (STOP, STOP-<env>, PAUSED, PAUSED-<id>,
// .restart-<tmux>), in order: the holds are read as the runners read them (holds.ts)
export const marks = (w) => {
  const { holds } = holdsRead((name) => (w.files.has(name) ? w.files.get(name) : null))
  const stops = Object.keys(holds.stopped).map((id) => (id === 'app' ? 'STOP' : `STOP-${laneBy('id', id).env}`))
  const pauses = Object.keys(holds.paused).map((id) => (id === 'all' ? 'PAUSED' : `PAUSED-${id}`))
  const restarts = [...w.files.keys()].filter((n) => n.startsWith('.restart'))
  return [...stops, ...pauses, ...restarts].sort((a, b) => Number(a > b) - Number(a < b))
}
