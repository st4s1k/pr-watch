// The runner's state: amber when you stopped everything (Stop), red when it stopped, amber when it is paused (by you,
// or by the health check: no network), stops after this item or the gate holds it; else one line of the runners' (the
// runner, the bug runner, the tools runner) and the watchdog's states
import type { BoardData, Tone } from '../model.ts'
import { heldByYou, type PauseLane } from '../reader/watchlanes.ts'
import { pad, segsWidth, type Seg, type TextSeg } from '../text.ts'
import { inside } from '../ui/Card.tsx'
import { Line } from '../ui/Line.tsx'
import { BoardCard, BoardLine } from '../ui/layers.tsx'
import { chip, startWith } from '../ui/segs.ts'
import { toolsState } from '../toolsrunner.ts'
import { bugState } from '../lanes.ts'

type BannerProps = { data: BoardData; width: number }

// A runner's state in the row: its word, and its dot's tone (green when none)
type RowState = { word: string; tone?: Tone }

const BY_YOU: RowState = { word: 'paused by you', tone: 'warning' }
const DOWN = ['stopped', 'off']   // a runner that stopped or is not running says so, paused or not

// Paused by you: by the top line's Pause (state/PAUSED) or its In flight card's (state/PAUSED-<lane>). The maintainer,
// 2026-10-10, on the row saying "running" while two runners were paused: "maybe here should be displayed as paused"
const byYou = (d: BoardData, lane: PauseLane, s: RowState, down: boolean): RowState => (!down && heldByYou(d, lane) ? BY_YOU : s)

// The runner (main): stopped, restarts, paused by the gate, stopping or running
function runner(d: BoardData): RowState {
  const r = d.runner
  const s: RowState = !r.running ? (d.stop ? { word: 'stopped by you', tone: 'warning' } : { word: 'stopped', tone: 'error' })
    : r.restarting ? { word: 'restarts after this item', tone: 'inactive' }
    : r.paused ? { word: 'paused', tone: 'warning' }
    : r.stopping ? { word: 'stopping', tone: 'warning' } : { word: 'running' }
  return byYou(d, 'queue', s, !r.running)
}

// One runner in the row: its dot and its name and state
const dot = (name: string, s: RowState): TextSeg[] =>
  [{ t: '●', c: s.tone || 'success' }, { t: ' ' + name + ': ' + s.word, c: 'inactive' }, { t: '   ' }]

// The runner, the bug runner, the tools runner and the watchdog, each a dot and a word
function states(d: BoardData): TextSeg[] {
  const w = d.watchdog
  const b = d.bugs?.runner
  const tr = d.tools?.runner
  return [...dot('runner', runner(d)),
    ...(b ? dot('bug runner', byYou(d, 'bugs', bugState(b.state), DOWN.includes(b.state))) : []),
    ...(tr ? dot('tools runner', byYou(d, 'tools', toolsState(tr.state), DOWN.includes(tr.state))) : []),
    { t: '●', c: w.running ? 'success' : 'warning' },
    { t: ' watchdog ' + (w.running ? 'on' : 'off') + ' · doctors ' + w.doctors + ' of ' + w.doctors_max + ' in 12 h', c: 'inactive' }]
}

function Stopped({ data: d, width }: BannerProps) {
  const iw = inside(width)
  const s = d.runner.stopped || {}
  const say = (key: string, name: string, segs: Seg[]) => <Line key={key} width={iw} segs={[{ t: pad(name, 6), c: 'inactive' }, ...segs]} />
  return (
    <BoardCard key="banner" width={width} edge="error">
      <Line key="b1" width={iw} segs={[chip('✕', 'error'), { t: ' ' }, { t: 'The runner stopped' + (s.time ? ' at ' + s.time : '') + '.', b: true },
        { t: ' ' }, ...startWith('Start it again')]} />
      {s.why ? say('b-why', 'why', [{ t: s.why, b: true }]) : null}
      {s.item ? say('b-on', 'on', [{ t: s.item }]) : null}
      {s.said ? say('b-said', 'said', [{ t: s.said }]) : null}
      <Line key="b-side" width={iw} segs={states(d)} />
      {d.watchdog.last ? <Line key="b-wd" width={iw} segs={[{ t: d.watchdog.last, c: 'inactive' }]} /> : null}
    </BoardCard>
  )
}

// Stopped by you (Stop, runner/ts/stop.ts): amber, never red. While it stops, how and what it waits for, and the
// states; once everything ended, what Start does and what was kept
function ByYou({ data: d, width }: BannerProps) {
  const iw = inside(width)
  const s = d.stop!
  const how = s.how === 'now' ? 'now' : 'after the current items'
  return (
    <BoardCard key="banner" width={width} edge="warning">
      {s.ended ? [
        <Line key="b1" width={iw} segs={[chip('■', 'warning'), { t: ' ' }, { t: 'Stopped by you at ' + s.ended + '.', c: 'warning', b: true },
          { t: ' Press ', c: 'inactive' }, { t: 'Start' }, { t: ' to go on.', c: 'inactive' }]} />,
        <Line key="b-start" width={iw} segs={[{ t: 'Start builds the interrupted items again from scratch.', c: 'inactive' }]} />,
        <Line key="b-kept" width={iw} segs={[{ t: 'Kept: the queues, the inbox, the logs, the branches of interrupted builds.', c: 'inactive' }]} />,
      ] : [
        <Line key="b1" width={iw} segs={[chip('■', 'warning'), { t: ' ' }, { t: 'Stopping ' + how + ' (pressed at ' + s.since + ').', c: 'warning', b: true },
          ...(s.waits ? [{ t: ' Waits for ', c: 'inactive' as const }, { t: s.waits }, { t: '.', c: 'inactive' as const }] : [])]} />,
        <Line key="b-side" width={iw} segs={states(d)} />,
      ]}
    </BoardCard>
  )
}

// run-queue.sh ready: no Claude session starts; tests and git steps go on
function Paused({ data: d, width }: BannerProps) {
  const iw = inside(width)
  const p = d.pause!
  const mine = p.by === 'you'
  return (
    <BoardCard key="banner" width={width} edge="warning">
      <Line key="b1" width={iw} segs={[chip('‖', 'warning'), { t: ' ' },
        { t: (mine ? 'Paused by you' : 'Paused: no network') + (p.since ? ' since ' + p.since : '') + '.', c: 'warning', b: true },
        ...(mine ? [{ t: ' No Claude session starts until ', c: 'inactive' as const }, { t: 'Resume' }, { t: '.', c: 'inactive' as const }]
          : [{ t: ' Goes on when the health check is green.', c: 'inactive' as const }])]} />
      {p.waiting_for?.length ? <Line key="b-waits" width={iw} segs={[{ t: 'Not answering: ' + p.waiting_for.join(', ') + '.' }]} /> : null}
      <Line key="b2" width={iw} segs={[{ t: 'Tests and git steps go on; a cut-off session goes on where it stopped.', c: 'inactive' }]} />
      <Line key="b-side" width={iw} segs={states(d)} />
    </BoardCard>
  )
}

// Paused by the usage gate, or stopping after this item: what holds it, on one line with the states when they fit
function held(d: BoardData): TextSeg[] | null {
  const r = d.runner
  if (r.paused) {
    return [chip('◐', 'warning'), { t: ' ' }, { t: 'The usage gate pauses builds', c: 'warning', b: true },
      { t: (r.paused.until ? ' until about ' + r.paused.until : '') + ' · looks again ' + r.paused.next_look, c: 'inactive' }]
  }
  if (r.stopping) {
    return [chip('‖', 'warning'), { t: ' ' }, { t: 'The runner stops after this item.', c: 'warning', b: true },
      { t: ' ' }, ...startWith('Then start it')]
  }
  return null
}

export function Banner({ data: d, width }: BannerProps) {
  if (d.stop) return <ByYou data={d} width={width} />
  if (!d.runner.running) return <Stopped data={d} width={width} />
  if (d.pause) return <Paused data={d} width={width} />
  const side = states(d)
  const amber = held(d)
  if (!amber) return <BoardLine key="states" width={width} segs={side} />
  const iw = inside(width)
  const one = segsWidth(amber) + segsWidth(side) + 2 <= iw
  return (
    <BoardCard key="banner" width={width} edge="warning">
      {one ? <Line key="b1" width={iw} segs={amber} right={side} />
        : [<Line key="b1" width={iw} segs={amber} />, <Line key="b-side" width={iw} segs={side} />]}
    </BoardCard>
  )
}
