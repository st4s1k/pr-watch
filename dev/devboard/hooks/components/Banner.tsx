// The runner's state: amber when you stopped everything (Stop), red when it stopped, amber when it is paused (by you,
// or by the health check: no network), stops after this item or the gate holds it; else one line of the runners' (the
// runner, the bug runner, the tools runner) and the watchdog's states. Each runner's own use of the week follows its
// state, then the other sessions' (the maintainer, 2026-10-10: "I want token consumption percentages on all 3
// runners"); where one line cannot hold them all, they go on more lines, each runner whole
import { roomAbout } from '../gate.ts'
import type { BoardData, Shares, Tone } from '../model.ts'
import { heldByYou, type PauseLane } from '../reader/watchlanes.ts'
import { pad, segsWidth, type Seg, type TextSeg } from '../text.ts'
import { inside } from '../ui/Card.tsx'
import { Line } from '../ui/Line.tsx'
import { BoardCard, BoardLine } from '../ui/layers.tsx'
import { chip, startWith } from '../ui/segs.ts'
import { toolsState } from '../toolsrunner.ts'
import { bugState } from '../lanes.ts'
import { weekShare } from '../weekshare.ts'
import { drawing } from '../ui/context.ts'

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

// A runner's own use of the week, in % (weekshare.ts): "" until it is read
const share = (d: BoardData, lane: keyof Shares, before: string) => {
  const said = d.shares ? weekShare(d.shares[lane], d.usage) : null
  return said ? before + said : ''
}

// One runner in the row: its dot, its name and state, its share of the week
const dot = (name: string, s: RowState, used = ''): TextSeg[] =>
  [{ t: '●', c: s.tone || 'success' }, { t: ' ' + name + ': ' + s.word + used, c: 'inactive' }]

// The runner, the bug runner and the tools runner, each a dot and a word; the other sessions' share; the watchdog
function parts(d: BoardData): TextSeg[][] {
  const b = d.bugs?.runner
  const tr = d.tools?.runner
  const w = d.watchdog
  const others = share(d, 'others', 'others ')
  return [dot('runner', runner(d), share(d, 'runner', ' · ')),
    ...(b ? [dot('bug runner', byYou(d, 'bugs', bugState(b.state), DOWN.includes(b.state)), share(d, 'bugs', ' · '))] : []),
    ...(tr ? [dot('tools runner', byYou(d, 'tools', toolsState(tr.state), DOWN.includes(tr.state)), share(d, 'tools', ' · '))] : []),
    ...(others ? [[{ t: others, c: 'inactive' as const }]] : []),
    [{ t: '●', c: w.running ? 'success' : 'warning' },
      { t: ' watchdog ' + (w.running ? 'on' : 'off') + ' · doctors ' + w.doctors + ' of ' + w.doctors_max + ' in 12 h', c: 'inactive' }]]
}

const GAP: TextSeg = { t: '   ' }

// The parts on lines of `w`: with the shares shown, as many lines as hold each part whole; else one line, cut where
// it is too long
function states(d: BoardData, w: number): TextSeg[][] {
  const all = parts(d)
  if (!share(d, 'runner', ' ')) return [all.flatMap((p, i) => (i ? [GAP, ...p] : p))]
  const lines: TextSeg[][] = []
  for (const p of all) {
    const last = lines[lines.length - 1]
    if (last && segsWidth(last) + segsWidth([GAP, ...p]) <= w) last.push(GAP, ...p)
    else lines.push([...p])
  }
  return lines
}

// The states' lines, keyed <key>, <key>-2, …
const lineKey = (key: string, i: number) => key + (i ? '-' + (i + 1) : '')
const sideLines = (d: BoardData, iw: number, key: string) =>
  states(d, iw).map((segs, i) => <Line key={lineKey(key, i)} width={iw} segs={segs} />)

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
      {sideLines(d, iw, 'b-side')}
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
        ...sideLines(d, iw, 'b-side'),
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
      {sideLines(d, iw, 'b-side')}
    </BoardCard>
  )
}

// Waiting for room at the usage gate, or stopping after this item: what holds it, on one line with the states when they fit
function held(d: BoardData): TextSeg[] | null {
  const r = d.runner
  if (r.paused) {
    return [chip('◐', 'warning'), { t: ' ' }, { t: 'Builds wait for room', c: 'warning', b: true },
      { t: roomAbout(r.paused) + ' · looks again ' + r.paused.next_look, c: 'inactive' }]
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
  const amber = held(d)
  if (!amber) {
    const side = states(d, width)
    if (side.length === 1) return <BoardLine key="states" width={width} segs={side[0]!} />
    const { Box } = drawing().el
    return <Box key="states-lines" flexDirection="column">
      {side.map((segs, i) => <BoardLine key={lineKey('states', i)} width={width} segs={segs} />)}</Box>
  }
  const iw = inside(width)
  const side = states(d, iw)
  const one = side.length === 1 && segsWidth(amber) + segsWidth(side[0]!) + 2 <= iw
  return (
    <BoardCard key="banner" width={width} edge="warning">
      {one ? <Line key="b1" width={iw} segs={amber} right={side[0]!} />
        : [<Line key="b1" width={iw} segs={amber} />, ...sideLines(d, iw, 'b-side')]}
    </BoardCard>
  )
}
