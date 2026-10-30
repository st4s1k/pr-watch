// The watchdog's doctors (runner/ts/doctor.ts): at most 3 a lane in 12 h, its tries in the lane's file in state/
// (lane-queue.json, lane-bugs.json, ..., lanestate.ts). The most any lane used, for the NOW card and Waiting; and each lane that used
// them all, for Stuck: "tests job: 3 of 3 doctors used, next free at 17:09", red only while that lane is down. The
// maintainer, 2026-10-08: "yes, queue it", amber while nothing is stuck, red only when that part is stuck.
import type { BoardData, DoctorLane } from '../model.ts'
import { planned } from './building.ts'
import { hm } from './clock.ts'
import type { Io } from './io.ts'
import { laneName, markIn } from './lanestate.ts'
import { OFF_WHY } from './holds.ts'
import { readHolds } from './holdsread.ts'
import { LANE_IDS, laneBy } from './lanetable.ts'
import { ended, lookOf, lifeFiles, stopIn, stuckIn, type Seen } from './lanehang.ts'
import type { Files } from './paths.ts'
import { procs, sessionsIn, treeOf, type Proc } from './procs.ts'
import type { Note } from './sleep.ts'
import { freeAt, MOST, recent } from './tries.ts'
import { HAND, laneLines, LANES, leftToYou } from './watchlanes.ts'

const LANE_FILE = /^lane-(\w+)\.json$/              // a lane's that is not in LANES (yet): named by its key

// The most doctors a lane used in 12 h, and each lane that used them all (none down yet: down() says)
export async function doctors(io: Io, f: Files): Promise<{ most: number; full: DoctorLane[] }> {
  const now = io.now.getTime() / 1000
  let most = 0
  const full: DoctorLane[] = []
  const entries = await io.list(f.state)
  const moved = entries.some((e) => e.name === LANE_IDS)   // the files are named by the ids
  for (const e of entries) {
    const named = LANE_FILE.exec(e.name)?.[1]
    if (!named) continue
    const lane = LANES.find((l) => laneName(l.key, moved) === named)
    const key = lane?.key ?? named
    const times = recent(markIn(await io.read(f.at(e.name)), 'tries'), now)
    most = Math.max(most, times.length)
    if (times.length < MOST) continue
    full.push({ lane: key, name: lane ? lane.name.replace(/^the /, '') : key, used: times.length,
      free: hm(new Date(freeAt(times, MOST) * 1000)), down: false })
  }
  return { most, full }
}

// Each lane that used all its doctors is down as the watchdog would see it (runner/ts/watchdog.ts): gone (its tmux
// session ended, not turned off by you; for a runner, not on your STOP or an empty queue, no step by hand running)
// or stuck (lanehang.ts's rule). Neither in a planned restart, nor while stopped by you (the board's Stop), nor a
// runner paused by you (the RUNNERS card's Pause or its own). <asleep>: the Mac's sleep, no run time
export async function down(io: Io, f: Files, d: BoardData, table: Proc[], log: string[], asleep: Note[]) {
  const full = d.watchdog.full ?? []
  if (d.stop || !full.length) return
  const trees = new Map<string, Set<string>>()
  for (const l of LANES) trees.set(l.key, await treeOf(io, table, l.tmux))
  const pid = ((await io.read(f.at('.ship.lock/pid'))) ?? '').trim()
  const seen: Seen = { log, own: laneLines(log), table, held: !!d.pause, now: io.now, pid, lock: '', asleep }
  const hand = procs(table, new RegExp(HAND)).length > 0
  for (const x of full) {
    const l = LANES.find((o) => o.key === x.lane)
    if (!l || (await planned(io, l.tmux))) continue
    if (leftToYou(l, d.pause?.by === 'you', (lane) => !!d.lane_pauses?.[lane])) continue   // paused by you: no doctor comes
    const tree = trees.get(l.key)!
    if (!tree.size) {
      const own = seen.own[l.key] ?? []
      const yours = l.runner && ended(own) && !stopIn(own, 0)   // it ended on your STOP or an empty queue
      x.down = !yours && !(l.runner && hand) && (await readHolds(io, f)).holds.waiting[laneBy('tmux', l.tmux)?.id ?? ''] !== OFF_WHY
      continue
    }
    const steps = new Map<string, string>()          // its sessions' steps, as live writes them
    for (const s of sessionsIn(table, tree)) steps.set(s.answer, (await io.read(s.answer + '.live')) ?? '')
    const times = new Map<string, number | null>()   // a running suite's report file and a ship's tests logs, when it was written to
    for (const path of lifeFiles(table, tree)) times.set(path, (await io.stat(path))?.mtimeMs ?? null)
    x.down = !!stuckIn(l, lookOf(l, seen, (o) => trees.get(o.key)!, (answer) => steps.get(answer) ?? '',
      (path) => times.get(path) ?? null))
  }
}
