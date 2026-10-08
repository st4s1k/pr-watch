// The dev tools' In flight: their item being built (state/tools-flight.json, which whoever builds writes at each stage with
// runner/tools-flight.py): who builds it (the tools runner, or by hand), its journey and its stages a line each: Build,
// Check (tests and the type check), Merge (into the live folder) and Live (the runners after their restart; the board
// reloads by itself); Merge and Live are held while they wait; its edge pulses green while it is built or checked. It
// names the work.md item (its title, size and kind, its stage), never the branch it is built on. Nothing in flight:
// one line. Pause pauses the tools runner only (Flight.tsx's pauseButton). In the Tools fold (ToolsFold.tsx)
import type { BoardData } from '../model.ts'
import type { TextSeg } from '../text.ts'
import { Eyebrow, inside } from '../ui/Card.tsx'
import { Line } from '../ui/Line.tsx'
import { BoardCard, BoardLine } from '../ui/layers.tsx'
import { kindSeg } from '../ui/segs.ts'
import { toolsEdge } from '../working.ts'
import { Journey, OwnPause, pauseButton, StageLine } from './Flight.tsx'
import { STAGE_WORDS } from './ToolsFold.tsx'

export function ToolsFlight({ data: d, width, onPause }: { data: BoardData; width: number; onPause: () => void }) {
  const f = d.tools?.flight
  const pause = [pauseButton(d, 'tools', onPause)]
  const since = d.lane_pauses?.tools
  if (!f) {
    return <BoardLine key="tools-flight" width={width} buttons={pause} segs={[{ t: 'IN FLIGHT', d: true, b: true },
      since ? { t: '  paused by you since ' + since, c: 'warning' } : { t: '  nothing builds now', c: 'inactive' }]} />
  }
  const iw = inside(width)
  const meta: TextSeg[] = [...(f.size && f.kind ? [kindSeg(f.size, f.kind), { t: '   ' }] : []),
    { t: STAGE_WORDS[f.stage] || f.stage, b: true }, ...(f.since ? [{ t: ' since ' + f.since, c: 'inactive' as const }] : [])]
  return (
    <BoardCard key="tools-flight" width={width} edge={toolsEdge(d)}>
      <Eyebrow key="tf-h" width={iw} title="In flight" extra={'work.md, built ' + (f.by === 'hand' ? 'by hand' : 'by the tools runner')}
        buttons={pause} />
      <OwnPause key="tf-paused" d={d} lane="tools" width={iw} />
      <Line key="tf-title" width={iw} segs={[{ t: f.item, b: true }]} />
      <Line key="tf-meta" width={iw} segs={meta} />
      <Journey key="journey-tools" stages={f.stages} width={iw} />
      {f.stages.map((x) => <StageLine stage={x} width={iw} lane="tools-" />)}
    </BoardCard>
  )
}
