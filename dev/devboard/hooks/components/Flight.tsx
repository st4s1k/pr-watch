// The parts of a lane's In flight card (Lane.tsx) for its item: its kind, commit, cost and release time; its journey;
// each stage, as a card or a line; and what comes after it. And each card's own Pause, with its runner paused by you
import type { BoardData, Flight, NextBuild, RunnerSession, Stage, Usage } from '../model.ts'
import { journeyShape, type Weighed } from '../journey.ts'
import { commitLink } from '../links.ts'
import type { PauseLane } from '../reader/watchlanes.ts'
import { pack, segsWidth, span, type Seg, type TextSeg } from '../text.ts'
import { Card, inside } from '../ui/Card.tsx'
import { Line, type Press } from '../ui/Line.tsx'
import { Painted } from '../ui/Painted.tsx'
import { chip, kindSeg, spinner, units } from '../ui/segs.ts'
import { weekShare } from '../weekshare.ts'

const MARK: Record<Stage['state'], (name: string, lane?: string) => Seg[]> = {
  done: (name) => [{ t: '✓', c: 'success', b: true }, { t: ' ' + name, c: 'success', b: true }],
  running: (name, lane = '') => [spinner('spin-' + lane + name.toLowerCase()), { t: ' ' + name, b: true }],
  waits: (name) => [{ t: '◌', d: true }, { t: ' ' + name, d: true }],
  failed: (name) => [{ t: '✕', c: 'error', b: true }, { t: ' ' + name, c: 'error', b: true }],
  held: (name) => [{ t: '‖', c: 'inactive', b: true }, { t: ' ' + name, b: true }],
}

// A stuck stage (reader/stuckstage.ts) is amber: the watchdog's, never red
const STUCK = (name: string): Seg[] => [{ t: '◷', c: 'warning', b: true }, { t: ' ' + name, c: 'warning', b: true }]
const markOf = (x: Stage, lane = '') => (x.stuck ? STUCK(x.name) : MARK[x.state](x.name, lane))

export const value = (x: Stage): TextSeg[] => [{ t: x.value, ...(x.stuck ? { c: 'warning' as const, b: true }
  : x.state === 'waits' || x.state === 'held' ? { d: true } : { b: true }) },
...(x.unit ? [{ t: ' ' + x.unit, c: x.stuck ? 'warning' as const : 'inactive' as const }] : [])]
const detailTone = (x: Stage): Partial<TextSeg> => (x.stuck ? { c: 'warning' }
  : x.failed || x.state === 'failed' ? { c: 'error' } : x.state === 'held' ? { c: 'inactive' } : { d: true })

// A stage as a small card, for a wide pane: mark and name, its number, what it does on up to two lines
export function StageCard({ stage: x, width, lane = '' }: { stage: Stage; width: number; lane?: string }) {
  const iw = inside(width)
  return (
    <Card key={'st-' + lane + x.name} width={width} edge={x.stuck ? 'warning' : x.state === 'running' ? 'permission' : x.state === 'failed' ? 'error' : 'dim'}>
      <Line key="m" width={iw} segs={markOf(x, lane)} />
      <Line key="v" width={iw} segs={value(x)} />
      {pack(x.detail.split(' · '), iw).map((t, i) => <Line key={'x' + i} width={iw} segs={[{ t, ...detailTone(x) }]} />)}
    </Card>
  )
}

// A stage on one line, for a narrow pane (or a stage stuck): mark and name, its number, what it does
export function StageLine({ stage: x, width, lane = '' }: { stage: Stage; width: number; lane?: string }) {
  const name = markOf(x, lane)
  const nameGap = Math.max(1, 10 - segsWidth(name))
  const v = value(x)
  return <Line key={'st-' + lane + x.name} width={width} segs={[...name, { t: ' '.repeat(nameGap) }, ...v,
    { t: ' '.repeat(Math.max(2, 26 - segsWidth(name) - nameGap - segsWidth(v))) }, { t: x.detail, ...detailTone(x) }]} />
}

// What its build cost on its own, in % of the week as the Usage card counts it: "this build ≈ 2.1 %, usual ≈ 0.8 %"
// (the maintainer, 2026-10-10: "I want token consumption percentages on all 3 runners"), amber at twice the usual or
// more; in M units while the week is not calibrated: so far against the usual build, a done build's total
function cost(f: Flight, usage?: Usage | null): TextSeg[] {
  if (f.units == null) return []
  const usual = f.usual
  const big = usual && f.units >= 2 * usual ? { c: 'warning' as const } : { c: 'inactive' as const }
  const pct = weekShare(f.units, usage, 1)
  if (pct) {
    const was = usual ? weekShare(usual, usage, 1) : null
    return [{ t: 'this build ' + pct + (was ? ', usual ' + was : ''), ...big }, { t: '   ' }]
  }
  const building = f.stages[0] && f.stages[0].state === 'running'
  if (building) return [{ t: f.units.toFixed(2) + ' M' + (usual ? ' of a usual ' + usual.toFixed(1) + ' M' : ' units so far'), ...big }, { t: '   ' }]
  return [{ t: units(f.units), ...big },
    ...(usual && f.units >= 2 * usual ? [{ t: ' (usual ' + usual.toFixed(1) + ' M)', c: 'warning' as const }] : []), { t: '   ' }]
}

// The item's size and kind, its commit on a grey chip (once pushed, its page on GitHub on ⌘Click, `web` being the
// repo's: before the push GitHub has no such page), its cost, when it releases
export const meta = (f: Flight, usage?: Usage | null, web?: string | null): TextSeg[] => [
  ...(f.size && f.kind ? [kindSeg(f.size, f.kind), { t: '   ' }] : []),
  ...(f.commit ? [{ t: ' ' + f.commit + ' ', bg: 'subtle' as const, href: commitLink(web, f.pushed || '') }, { t: '   ' }] : []),
  ...cost(f, usage),
  ...(f.release_eta ? [{ t: 'release ~' + f.release_eta, c: 'inactive' as const }] : []),
]

// The journey as a bar the width of the card, a light along its running stage
export const Journey = ({ key, stages, width }: { key: string; stages: Weighed[]; width: number }) =>
  <Painted key={key} columns={width} draw={{ kind: 'journey', shape: journeyShape(stages, width), live: stages.some((x) => x.state === 'running') }} />

// What comes after the item in flight: the next build running, built and waiting to ship, or held
export function After({ key, next: n, width, noun }: { key: string; next?: NextBuild | null; width: number; noun: string }) {
  if (!n) return null
  if (n.state === 'held') return <Line key={key} width={width} segs={[chip('‖', 'warning'), { t: ' Next ' + noun + ' held: ', c: 'warning' }, { t: n.item }]} />
  if (n.state === 'building') {
    return <Line key={key} width={width} segs={[{ t: '◐', c: 'permission' }, { t: ' Next ' + noun + ': ', c: 'permission' }, { t: n.item }]}
      right={[{ t: n.expected ? n.minutes + ' of ~' + n.expected + ' min' : span(n.minutes || 0) + ' in', c: 'inactive' }]} />
  }
  return <Line key={key} width={width} segs={[{ t: '●', c: 'success' }, { t: ' Built, next to ship: ', c: 'success' }, { t: n.item }]} />
}

// For an hour after the watchdog unstuck a stage of this runner: "Unstuck at 02:31 (Check ran 4 h)"
export const Unstuck = ({ key, words, width }: { key: string; words?: string; width: number }) => (words
  ? <Line key={key} width={width} segs={[{ t: '✓', c: 'success' }, { t: ' ' + words[0]!.toUpperCase() + words.slice(1), d: true }]} />
  : null)

// An In flight card's Pause (switches.ts runs it): that runner's Claude session ends now and goes on where it stopped
// at Resume; the others go on. Resume while you paused it
export const pauseButton = (d: BoardData, lane: PauseLane, onPause: () => void): Press =>
  ({ key: 'pause-' + lane, label: d.lane_pauses?.[lane] ? 'Resume' : 'Pause', onPress: onPause })

// An In flight card's Session: that runner's Claude session followed in a window of its own (the maintainer,
// 2026-10-13: "a [ Session ] button for inflight that opens a terminal window that I can watch"); none while it runs none
export function sessionButton(d: BoardData, lane: PauseLane, onSession: (s: RunnerSession) => void): Press[] {
  const own = lane === 'queue' ? '' : lane
  const s = (d.sessions?.runner || []).find((r) => (r.lane || '') === own)
  return s ? [{ key: 'session-' + lane, label: 'Session', onPress: () => onSession(s) }] : []
}

// "‖ Paused by you since 21:04": a runner or the tests job paused by you on its own (TestsJob.tsx too)
export const pausedSince = (since: string): TextSeg[] => [chip('‖', 'warning'), { t: ' Paused by you since ' + since, c: 'warning', b: true }]

// That runner paused by you on its own: "‖ Paused by you since 21:04 · goes on where it stopped at Resume"
export const OwnPause = ({ key, d, lane, width }: { key: string; d: BoardData; lane: PauseLane; width: number }) => {
  const since = d.lane_pauses?.[lane]
  return since ? <Line key={key} width={width} segs={[...pausedSince(since), { t: ' · goes on where it stopped at Resume', c: 'inactive' }]} />
    : null
}
