// "Build now" (the maintainer, 2026-10-27, by hand): one queue item built next, once, past the usage gate, the lane's Pause
// and the Bugs wait. `run-queue.sh build-now <lane> <item name or title start>` writes state/build-now-<lane>.json (the
// item's file, who, when) and one queue.log line. The lane's loop (buildloop.ts; toolsloop.ts for tools) takes that item before its order; one build
// per lane still, so a building lane takes it after that build. While it builds, the lane's Pause does not hold its
// sessions (waitsworld.mjs reads `started`) and its ship is not held for Bugs (env BUILD_NOW in the ship's node). After the
// build ends (shipped, parked or failed) the request is gone and the lane is as it was; so it is when the item leaves the
// queue. A build cut off (usage limit, network) is the same build again: the request stays. Pure: the world comes in.
import { isoSeconds } from '../../devboard/hooks/reader/clock.ts'
import { BUGS, QUEUE, TESTFIX, TOOLS } from '../../devboard/hooks/reader/watchlanes.ts'
import { noDots, titleOf } from './queuedir.ts'

export type NowRequest = { item: string; title: string; who: string; at: string; started?: boolean }

// The lanes that have a build loop (queue, bugs, testfix and tools): the queue folder, the tmux session, the queue.log tag, who runs it
export const NOW_LANES: Record<string, { folder: string; session: string; tag: string; runner: string }> = {
  queue: { folder: 'app', session: QUEUE, tag: '', runner: 'the runner' },
  bugs: { folder: 'bugs', session: BUGS, tag: '[bugs] ', runner: 'the bug runner' },
  testfix: { folder: 'tests', session: TESTFIX, tag: '[testfix] ', runner: 'the tests runner' },
  tools: { folder: 'tools', session: TOOLS, tag: '[tools] ', runner: 'the tools runner' },
}
const ALIAS: Record<string, string> = { app: 'queue', features: 'queue', tests: 'testfix' }

export const nowFile = (lane: string) => `build-now-${lane}.json`

export function parseNow(text: string): NowRequest | null {
  try {
    const r = JSON.parse(text)
    return r && typeof r.item === 'string' && typeof r.title === 'string' ? r : null
  } catch {
    return null
  }
}

export type NowWorld = {
  read(name: string): string                        // state/<name>, '' when none
  write(name: string, text: string): void
  remove(name: string): void
  say(line: string): void                           // a queue.log line
  print(line: string): void
  running(session: string): boolean                 // that runner's loop (its tmux session) runs
  items(folder: string): { name: string; text: string }[]   // the queue folder's item files
  now(): Date
}

const plainName = (n: string) => n.replace(/\.item$/, '')
const plain = (t: string) => noDots(t.replace(/\s+/g, ' ').trim()).toLowerCase()

// run-queue.sh build-now <lane> <item name or title start>: 0 recorded; 2 a wrong call, no such item or no loop running
export function buildNow(w: NowWorld, laneWord: string, start: string): number {
  const lane = ALIAS[laneWord] ?? laneWord
  const def = NOW_LANES[lane]
  if (!def) {
    w.print(`no build loop ${laneWord}: ${Object.keys(NOW_LANES).join(', ')}`)
    return 2
  }
  if (!w.running(def.session)) {
    w.print(`${def.runner}'s loop is not running: nothing started (run-queue.sh start-${lane} starts it)`)
    return 2
  }
  const want = plain(start)
  const all = w.items(def.folder).map((i) => ({ name: i.name, title: titleOf(i.text) }))
  const exact = all.filter((i) => plainName(i.name) === plainName(start.trim()) || plain(i.title) === want)
  const hits = exact.length ? exact : want ? all.filter((i) => plain(i.title).startsWith(want)) : []
  if (hits.length !== 1) {
    w.print(hits.length ? `more than one item starts "${start}": ${hits.map((h) => h.name).join(', ')}` : `no item called "${start}" in ${def.runner}'s queue`)
    return 2
  }
  const [hit] = hits as [{ name: string; title: string }]
  const request: NowRequest = { item: hit.name, title: hit.title, who: 'you', at: isoSeconds(w.now()) }
  w.write(nowFile(lane), JSON.stringify(request) + '\n')
  w.say(`${def.tag}build now: ${hit.title} (by you)`)
  w.print(`${def.runner} builds "${hit.title}" next, past the gate, Pause and Bugs`)
  return 0
}

// The lane's request as the loop sees it: null when none, or when its item left the queue (the file goes) or is being shipped
export function liveRequest(w: Pick<NowWorld, 'read' | 'remove'>, lane: string, names: string[], shipping: (title: string) => boolean): NowRequest | null {
  const r = parseNow(w.read(nowFile(lane)))
  if (!r) return null
  if (!names.includes(r.item)) {
    w.remove(nowFile(lane))
    return null
  }
  return shipping(r.title) ? null : r
}
