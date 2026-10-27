// A lane (lanes.ts): its In flight card over its queue, as wide as each other, the same for every lane; narrow, its
// Watch card between them when open. The In flight card draws any lane's definition: its title, its runner's state
// beside it, Pause (that runner only) and Watch (where the lane has one); what its runner says (why it stopped, how to
// start it); then its item: its title, its kind, commit and cost, a "now" over its journey bar with a blank line above
// and under (the maintainer, 2026-10-12: "lack of spacing around"), and its stages in the lane's order, as cards where
// wide (none stuck) and as lines where narrow or with a stage stuck (its words need a whole line), what comes after
// it; nothing in flight, what the lane says then; under either, what it says there (the tools': "Last done"). A stuck
// stage is amber, "unstuck at …" for an hour after (reader/hang.ts). Its edge is the lane's: pulsing green while that
// runner works (working.ts)
import type { BoardData, RunnerSession, Stage } from '../model.ts'
import { journeyShape, nowAt } from '../journey.ts'
import type { LaneDef, LaneState, Said } from '../lanes.ts'
import { filled } from '../stages.ts'
import { LISTS } from '../lists.ts'
import { cut, fitBefore, isText, width as textWidth, type Seg } from '../text.ts'
import { inside } from '../ui/Card.tsx'
import { Gap, Line, type Press } from '../ui/Line.tsx'
import { BoardCard } from '../ui/layers.tsx'
import type { ListProps, PickProps } from '../ui/List.tsx'
import { drawing } from '../ui/context.ts'
import { NOT_READ, spinner } from '../ui/segs.ts'
import { CutLine } from './rowhover.tsx'
import { After, Journey, meta, OwnPause, pauseButton, sessionButton, StageCard, StageLine, Unstuck, value } from './Flight.tsx'
import { LaneQueue } from './QueueList.tsx'
import { Watch } from './Watch.tsx'

type FlightProps = { lane: LaneDef; data: BoardData; width: number; wide: boolean; watching: boolean; onWatch: () => void; onPause: () => void
  onSession: (s: RunnerSession) => void }

// The "now" word over the bar: its middle letter over now's column (journey.ts nowAt), never past the card's edge
export const nowWord = (now: number, iw: number) => ' '.repeat(Math.max(0, Math.min(iw - 3, now - 1))) + 'now'

const lines = (said: Said[], short: string, iw: number) => said.flatMap((s) => [
  <Line key={short + '-' + s.key} width={iw} segs={s.end ? fitBefore(s.segs, s.end, iw) : s.segs} />,
  ...(s.bar != null ? [<Journey key={short + '-' + s.key + '-bar'} stages={[{ state: 'running', fraction: s.bar, weight: 1 }]} width={iw} />] : [])])

// Its title line while folded: the stage that is stuck (amber), runs or failed, with its number, then the item
// (a stage running shows the painted spinner); else the lane's `status` (the tools': "waits to merge since 01:02"); with none in
// flight, what its runner says ("waiting for work", "stopped by you") or the first line it says then
export function laneStatus(s: LaneState, stages: Stage[], card = 'lane'): Seg[] {
  const f = s.flight
  const idle = s.idle?.[0]?.segs.filter(isText).map((x) => x.t).join('') ?? ''
  if (!f) return s.word && s.word !== 'dev/queue/tools' ? [{ t: s.word, c: s.tone ?? 'inactive' }] : idle ? [{ t: idle, d: true }] : []
  const x = s.halted ? undefined : stages.find((st) => st.stuck) ?? stages.find((st) => st.state === 'running') ?? stages.find((st) => st.state === 'failed')
  const mark: Seg | null = !x ? null : x.stuck ? { t: '◷', c: 'warning' } : x.state === 'running' ? spinner(card + '-status-spin')
    : { t: '✕', c: 'error' }
  const lead: Seg[] = x ? [mark!, { t: ' ' + x.name + ' ' }, ...value(x), { t: ' · ' }]
    : [...(s.status ?? []).slice(0, 2), ...(s.status?.length ? [{ t: ' · ' }] : [])]       // the stage word and since when
  return [...lead, { t: f.item, d: true }]
}

// While a build runs, the item asked for with Build now: "then: <title> · by you" (the maintainer, 2026-10-27)
const THEN = 'then: '
const BY_YOU = ' · by you'
const thenLine = (k: string, title: string | undefined, iw: number) => title
  ? [<Line key={k + '-then'} width={iw} segs={[{ t: THEN, c: 'permission' }, { t: cut(title, Math.max(1, iw - textWidth(THEN + BY_YOU))) }, { t: BY_YOU, d: true }]} />] : []

export function LaneFlight({ lane, data: d, width, wide, onWatch, onPause, onSession }: FlightProps) {
  const iw = inside(width)
  const k = lane.keys.short
  const s = lane.read(d)
  const buttons: Press[] = [pauseButton(d, lane.pause, onPause), ...sessionButton(d, lane.pause, onSession),
    ...(lane.watch ? [{ key: 'watch' + (lane.watch.lane ? '-' + lane.watch.lane : ''), label: 'Watch', onPress: onWatch }] : [])]
  if (!s) {
    return <BoardCard key={lane.keys.card} width={width} edge={lane.edge(d)} title={lane.title} status={[NOT_READ]}>
      <Line key={k + '-none'} width={iw} segs={[NOT_READ]} /></BoardCard>
  }
  const f = s.flight
  const stages = f ? filled(lane.stages, f.stages) : []
  const now = f ? nowAt(journeyShape(stages, iw)) : null
  const cards = wide && !stages.some((x) => x.stuck)
  const n = stages.length
  const stageWidth = Math.floor((iw - (n - 1)) / Math.max(1, n))
  const { Box } = drawing().el
  return (
    <BoardCard key={lane.keys.card} width={width} edge={lane.edge(d)} title={lane.title} status={laneStatus(s, stages, lane.keys.card)} buttons={buttons}>
      {s.word ? <Line key={k + '-word'} width={iw} segs={[{ t: s.word, c: s.tone ?? 'inactive' }]} /> : null}
      <OwnPause key={k + '-paused'} d={d} lane={lane.pause} width={iw} />
      {lines(s.notes || [], k, iw)}
      {f ? [
        <CutLine key={k + '-title'} width={iw} text={{ t: f.item, b: true }} />,
        <Line key={k + '-meta'} width={iw} segs={[...meta(f, d.usage, s.web), ...(s.status || [])]} />,
        <Gap key={k + '-gap'} />,
        ...(now != null ? [<Line key={k + '-now'} width={iw} segs={[{ t: nowWord(now, iw), d: true }]} />] : []),
        <Journey key={lane.keys.journey} stages={stages} width={iw} />,
        <Gap key={k + '-gap2'} />,
        ...(cards ? [<Box key={k + '-stages'} flexDirection="row" columnGap={1}>
          {stages.map((x) => <StageCard stage={x} width={stageWidth} lane={lane.keys.stage} />)}</Box>]
          : stages.map((x) => <StageLine stage={x} width={iw} lane={lane.keys.stage} />)),
        <After key={k + '-next'} next={f.next} width={iw} noun={lane.noun} />,
        ...thenLine(k, LISTS[lane.queue.list].items(d).find((i) => i.next)?.title, iw),
      ] : lines(s.idle || [], k, iw)}
      {lines(s.foot || [], k, iw)}
      <Unstuck key={k + '-unstuck'} words={s.unstuck} width={iw} />
    </BoardCard>
  )
}

// A lane's place on the board: its In flight card, its Watch card under it when open and `watchHere` (narrow), its
// queue; `list` is its queue's scroll and dropdown, and its pause here under the pointer
export type LaneProps = FlightProps & { list: Omit<ListProps, 'width'> & PickProps & { preview?: string; hover?: string; asking?: string }; watchHere: boolean }
export function lane({ list, watchHere, ...p }: LaneProps) {
  const w = p.lane.watch
  return [
    <LaneFlight {...p} />,
    ...(w && watchHere && p.watching ? [<Watch sessions={p.data.sessions?.runner || []} lane={w.lane} width={p.width} />] : []),
    <LaneQueue lane={p.lane} data={p.data} width={p.width} {...list} />,
  ]
}
