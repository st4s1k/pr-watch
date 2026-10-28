// What an In flight card says with nothing in flight: what its runner waits for, in place of "Nothing builds or ships
// now." (the maintainer, 2026-10-12, on that line while the runner waited for the bug runner's release: "would be nice
// to know why"). The runner's: stopped and why, the ship lock, a pause by you or by the health check, the usage gate
// (gateSaid); the line stays only when it has nothing to do. The bug runner's card says its lock waits the same way.
// The tools' card says in one line why their runner builds nothing. Pure, no $.
import { byYou, byYouWords, finished } from './finished.ts'
import type { BoardData, GatePause, LockWait } from './model.ts'
import type { Said } from './lanes.ts'
import { toolsState } from './toolsrunner.ts'

export const NOTHING: Said = { key: 'none', segs: [{ t: 'Nothing builds or ships now.', c: 'inactive' }] }

// A wait in amber, and what follows on a line of its own: each line whole on a card 60 columns wide
const say = (key: string, t: string, more = ''): Said[] =>
  [{ key, segs: [{ t, c: 'warning' }] }, ...(more ? [{ key: key + '-more', segs: [{ t: more, c: 'inactive' as const }] }] : [])]

// The usage gate's pause, alike on all three cards (the maintainer, 2026-10-20: "same wording on all three cards"):
// "Paused by the usage gate · room about 12:43" (its time whole on a narrow card) over "Looks again 12:44."
export const gateSaid = (p: GatePause): Said[] => [
  { key: 'gate', segs: [{ t: 'Paused by the usage gate', c: 'warning' }], end: p.until ? [{ t: ' · room about ' + p.until, c: 'warning' }] : [] },
  ...(p.next_look ? [{ key: 'gate-look', segs: [{ t: 'Looks again ' + p.next_look + '.', c: 'inactive' as const }] }] : []),
]

// "Waits for the bug runner's release v1.154.3." over "Since 13:25. Then it pushes the queue change."
export const lockSaid = (w: LockWait): Said[] => [
  { key: 'lock', segs: [{ t: 'Waits for ', c: 'inactive' }, { t: w.holder, b: true }, { t: '.', c: 'inactive' }] },
  { key: 'lock-then', segs: [{ t: 'Since ' + w.since + '. Then it ' + w.then + '.', c: 'inactive' }] },
]

// Not running: stopped by you, stopped and why, or never started; none while it runs
function down(d: BoardData): Said[] {
  const r = d.runner
  if (r.running) return []
  if (d.stop) return say('stop', 'Stopped by you.')
  const s = r.stopped
  if (!s) return say('off', 'Not running.')
  if (byYou(s)) return [{ key: 'stopped', segs: [{ t: byYouWords(s) + '.', c: 'warning' }] }]
  if (finished(s)) return [{ key: 'stopped', segs: [{ t: 'Done' + (s.time ? ' at ' + s.time : '') + ': the queue is empty.', c: 'inactive' }] }]
  return [{ key: 'stopped', segs: [{ t: 'Stopped' + (s.time ? ' at ' + s.time : '') + (s.why ? ': ' + s.why : '') + '.', c: 'error' }] }]
}

// The runner's latest wait, the line under its card's title; none where its own Pause line says it already
export function buildWait(d: BoardData): Said[] {
  const r = d.runner
  const p = d.pause
  const stopped = down(d)
  if (stopped.length) return stopped
  if (r.waits) return lockSaid(r.waits)
  if (d.lane_pauses?.queue) return []
  if (p?.by === 'you') return say('pause', 'Paused by you.', 'No build starts until Resume.')
  if (p) return say('pause', 'Paused: no network.', 'It goes on by itself when the health check is green.')
  if (r.paused) return gateSaid(r.paused)
  if (r.bugs_wait) return say('bugs', 'Waits for Bugs (' + r.bugs_wait + ')', 'No new item starts until the Bugs queue is empty.')
  return [NOTHING]
}

// The tools runner's, with nothing in flight: paused by the gate (gateSaid), stopped and why,
// or its state ("not running", "waiting for an item"); the line kept while it runs, none where its own Pause line says
// it already
export function toolsWait(d: BoardData): Said[] {
  const r = d.tools?.runner
  if (d.lane_pauses?.tools) return []
  if (!r || r.state === 'running' || r.state === 'building') return [{ key: 'none', segs: [{ t: 'Nothing builds now.', c: 'inactive' }] }]
  if (r.state === 'paused') return gateSaid(r.paused ?? { next_look: '' })
  const s = r.state === 'stopped' ? r.stopped : null
  if (byYou(s)) return [{ key: r.state, segs: [{ t: 'Tools runner ' + byYouWords(s), c: 'warning' }] }]
  const { word, tone } = toolsState(r.state)
  const why = s ? (s.time ? ' at ' + s.time : '') + (s.why ? ': ' + s.why : '') : ''
  return [{ key: r.state, segs: [{ t: 'Tools runner ' + word + why, c: tone ?? 'inactive' }] }]
}
