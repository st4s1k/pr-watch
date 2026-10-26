// What the two runners that wait for an item say on their In flight card (the bug runner's and the tests runner's): its
// state in words beside the title, why it stopped and how to start it again, the usage gate's pause, what it waits for.
// Pure, no $.
import { byYou, finished } from './finished.ts'
import type { BoardData, Bugs, Tone } from './model.ts'
import type { LaneState, Said } from './lanes.ts'
import { heldByYou, type PauseLane } from './reader/watchlanes.ts'
import { gateSaid, lockSaid, NOTHING } from './runnerwait.ts'
import { pad, type Seg } from './text.ts'
import { startWith } from './ui/segs.ts'

// The state words of a runner that works one <noun> at a time (a bug, a test), and the tone of the ones that are not calm
const states = (noun: string): Record<string, [string, Tone?]> => ({
  building: ['building'], shipping: ['shipping'], running: ['running'], waiting: ['waiting for a ' + noun],
  paused: ['waits for room', 'warning'], stopping: ['stops after this ' + noun, 'warning'],
  stopped: ['stopped', 'error'], off: ['not running', 'warning'], restarting: ['restarts after this ' + noun],
})
// The bug runner's state in words, and its tone where it is not a calm one
export const bugState = (state: string, noun = 'bug') => {
  const [word, tone] = states(noun)[state] || [state]
  return { word, tone }
}

// <lane>'s runner: its state beside its title, "paused" while you hold it (its loop still runs: the maintainer,
// 2026-10-15, over "running" and "Paused by you": "so running or paused"); stopped, why, on what and how to start it
// again; with nothing in flight, what it waits for at the ship lock (runnerwait.ts); <more>: what else it says before
// its item
export function readWaiter(d: BoardData, b: Bugs | null | undefined, lane: PauseLane, noun: string, more: Said[] = []): LaneState | null {
  if (!b) return null
  const r = b.runner
  const s = r.stopped || {}
  const stopped = r.state === 'stopped'
  const done = stopped && finished(r.stopped)                      // its queue ran out: no fault
  const you = stopped && byYou(r.stopped)                          // you stopped it: amber, no fault
  const held = heldByYou(d, lane) && !stopped && r.state !== 'off'
  const gate = r.state === 'paused' && r.paused && !held ? r.paused : null          // said as on the other cards
  const { word, tone } = held ? { word: 'paused', tone: 'warning' as Tone } : you ? { word: 'stopped by you', tone: 'warning' as Tone } : done ? { word: 'done', tone: undefined } : gate ? { word: '', tone: undefined } : bugState(r.state, noun)
  const say = (key: string, name: string, segs: Seg[]): Said => ({ key, segs: [{ t: pad(name, 6), c: 'inactive' }, ...segs] })
  const notes = [
    ...(stopped && s.why && !you ? [say('why', 'why', [{ t: s.why, c: done ? 'inactive' : 'error' }])] : []),
    ...(stopped && s.item && !you ? [say('on', 'on', [{ t: s.item }])] : []),
    ...(stopped && s.said && !you ? [say('said', 'said', [{ t: s.said, d: true }])] : []),
    ...(stopped || r.state === 'off' ? [{ key: 'start', segs: startWith(stopped ? 'Start it again' : 'Start it') }] : []),
    ...(gate ? gateSaid(gate) : []),
    ...(held || stopped || r.state === 'off' ? [] : more),
  ]
  const quiet = stopped || r.state === 'off' || (r.state === 'paused' && !!r.paused)   // its notes say it all
  const idle = quiet ? [] : r.waits ? lockSaid(r.waits)
    : r.state === 'waiting' ? [{ key: 'wait', segs: [{ t: 'No ' + noun + ' queued. It looks at main every 5 min.', d: true }] }] : [NOTHING]
  return { flight: b.flight || null, word: word + (stopped && s.time ? ' at ' + s.time : ''), tone, notes, idle, unstuck: r.unstuck,
    web: d.web }
}
