// The dev tools' In flight: their item being built (state/tools-flight.json, which whoever builds writes at each stage with
// runner/tools-flight.py): its journey and its stages a line each: Build, Check (tests and the type check), Merge (into
// the live folder) and Live (the board after /reload-plugins, the runner after its next restart); Merge and Live wait
// for the maintainer; its edge pulses green while it is built or checked. It names the work.md item (its title, size
// and kind, its stage), never the branch it is built on. Nothing in flight: one line. In the Tools fold (ToolsFold.tsx)
import type { BoardData } from '../model.ts'
import type { TextSeg } from '../text.ts'
import { Eyebrow, inside } from '../ui/Card.tsx'
import { Line } from '../ui/Line.tsx'
import { BoardCard, BoardLine } from '../ui/layers.tsx'
import { kindSeg } from '../ui/segs.ts'
import { toolsEdge } from '../working.ts'
import { Journey, StageLine } from './Flight.tsx'
import { STAGE_WORDS } from './ToolsFold.tsx'

export function ToolsFlight({ data: d, width }: { data: BoardData; width: number }) {
  const f = d.tools?.flight
  if (!f) return <BoardLine key="tools-flight" width={width} segs={[{ t: 'IN FLIGHT', d: true, b: true }, { t: '  nothing builds now', c: 'inactive' }]} />
  const iw = inside(width)
  const meta: TextSeg[] = [...(f.size && f.kind ? [kindSeg(f.size, f.kind), { t: '   ' }] : []),
    { t: STAGE_WORDS[f.stage] || f.stage, b: true }, ...(f.since ? [{ t: ' since ' + f.since, c: 'inactive' as const }] : [])]
  return (
    <BoardCard key="tools-flight" width={width} edge={toolsEdge(d)}>
      <Eyebrow key="tf-h" width={iw} title="In flight" extra="work.md, built by hand" />
      <Line key="tf-title" width={iw} segs={[{ t: f.item, b: true }]} />
      <Line key="tf-meta" width={iw} segs={meta} />
      <Journey key="journey-tools" stages={f.stages} width={iw} />
      {f.stages.map((x) => <StageLine stage={x} width={iw} lane="tools-" />)}
    </BoardCard>
  )
}
