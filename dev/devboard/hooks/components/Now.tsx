// The NOW card, first in the RUNNERS card (Runners.tsx): each runner's state a line, in columns, then the others' use
// of the week and the watchdog's line (runnerrows.ts). The maintainer, 2026-10-13: "can the runners be stacked
// vertically? so that their indicators line up", "yes" to the mockup
import type { BoardData } from '../model.ts'
import { rowLines, runnerRows, watchdogLine } from '../runnerrows.ts'
import { Eyebrow, inside } from '../ui/Card.tsx'
import { Line } from '../ui/Line.tsx'
import { BoardCard } from '../ui/layers.tsx'

export function Now({ data: d, width }: { data: BoardData; width: number }) {
  const iw = inside(width)
  return (
    <BoardCard key="now" width={width} head={<Eyebrow key="now-h" width={iw} title="now" fold="now" />}>
      {rowLines(runnerRows(d), iw).map((l) => <Line key={'now-' + l.key} width={iw} segs={l.segs} />)}
      <Line key="now-watchdog" width={iw} segs={watchdogLine(d)} />
    </BoardCard>
  )
}
