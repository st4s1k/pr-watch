// The runner's state: amber when you stopped everything (Stop), red when it stopped, amber when it is paused (by you,
// or by the health check: no network), stops after this item or the gate holds it; else one line of the runners' (the
// runner, the bug runner, the tools runner) and the watchdog's states
import type { BoardData } from '../model.ts'
import { pad, segsWidth, type Seg, type TextSeg } from '../text.ts'
import { inside } from '../ui/Card.tsx'
import { Line } from '../ui/Line.tsx'
import { BoardCard, BoardLine } from '../ui/layers.tsx'
import { chip } from '../ui/segs.ts'
import { toolsState } from '../toolsrunner.ts'
import { bugState } from './BugFlight.tsx'

type BannerProps = { data: BoardData; width: number }

// The runner, the bug runner, the tools runner and the watchdog, each a dot and a word
function states(d: BoardData): TextSeg[] {
  const r = d.runner
  const w = d.watchdog
  const runner: TextSeg = !r.running ? (d.stop ? { c: 'warning', t: ' runner: stopped by you' } : { c: 'error', t: ' runner: stopped' })
    : r.restarting ? { c: 'inactive', t: ' runner: restarts after this item' }
    : r.paused ? { c: 'warning', t: ' runner: paused' }
    : r.stopping ? { c: 'warning', t: ' runner: stopping' } : { c: 'success', t: ' runner: running' }
  const b = d.bugs?.runner
  const bug: TextSeg[] = !b ? [] : [{ t: '●', c: bugState(b.state).tone || 'success' },
    { t: ' bug runner: ' + bugState(b.state).word, c: 'inactive' }, { t: '   ' }]
  const tr = d.tools?.runner
  const tools: TextSeg[] = !tr ? [] : [{ t: '●', c: toolsState(tr.state).tone || 'success' },
    { t: ' tools runner: ' + toolsState(tr.state).word, c: 'inactive' }, { t: '   ' }]
  return [{ t: '●', c: runner.c }, { t: runner.t, c: 'inactive' }, { t: '   ' }, ...bug, ...tools, { t: '●', c: w.running ? 'success' : 'warning' },
    { t: ' watchdog ' + (w.running ? 'on' : 'off') + ' · doctors ' + w.doctors + ' of ' + w.doctors_max + ' in 12 h', c: 'inactive' }]
}

function Stopped({ data: d, width }: BannerProps) {
  const iw = inside(width)
  const s = d.runner.stopped || {}
  const say = (key: string, name: string, segs: Seg[]) => <Line key={key} width={iw} segs={[{ t: pad(name, 6), c: 'inactive' }, ...segs]} />
  return (
    <BoardCard key="banner" width={width} edge="error">
      <Line key="b1" width={iw} segs={[chip('✕', 'error'), { t: ' ' }, { t: 'The runner stopped' + (s.time ? ' at ' + s.time : '') + '.', b: true },
        { t: ' Nothing builds until ', c: 'inactive' }, { t: 'run-queue.sh start' }, { t: '.', c: 'inactive' }]} />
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
          { t: ' Nothing runs until ', c: 'inactive' }, { t: 'Start' }, { t: '.', c: 'inactive' }]} />,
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
    return [chip('◐', 'warning'), { t: ' ' }, { t: 'Builds are paused by the usage gate', c: 'warning', b: true },
      { t: (r.paused.until ? ' until about ' + r.paused.until : '') + ' · looks again ' + r.paused.next_look, c: 'inactive' }]
  }
  if (r.stopping) {
    return [chip('‖', 'warning'), { t: ' ' }, { t: 'The runner stops after this item.', c: 'warning', b: true },
      { t: ' Nothing new starts until ', c: 'inactive' }, { t: 'run-queue.sh start' }, { t: '.', c: 'inactive' }]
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
