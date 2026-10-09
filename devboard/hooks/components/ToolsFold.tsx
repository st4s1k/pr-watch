// The dev tools, in one fold at the very bottom of the board, below Sessions and the log (the maintainer: "hide all
// the tool stuff ... into a spoiler", "tools should be at the bottom, below sessions"): folded at first, one line, what
// is built now and how many wait ("▸ DEV TOOLS  building: Watch as its own card…    1 parked · 3 waiting", the counts at
// the edge, the title cut first; "devboard updated to 1.6.0" first, after the board loaded a newer version, until the
// read after the next); a click on it opens it (folds.ts): their lane (lanes.ts's TOOLS_LANE), as the lanes above:
// their In flight over their Queue, each as wide as the fold (the maintainer, 2026-10-09: "you can move the queue for
// dev tools below the in flight dev tools and get rid of the fit option, make it as any other queue"), then their Done
// (ToolsDone.tsx). Folded or open, the head counts what went live today ("2 done today"; the maintainer, 2026-10-12: "I
// don't see what was delivered by the dev tool runner").
// All of it in one card ("would be nice to have the spoiler in a card"): an EdgeCard, so it lays no hit layer over the
// cards inside it; its title line has one of its own, and one lies under all of it, for its border
import type { RenderElement } from 'claude-code'
import type { BoardData } from '../model.ts'
import { STAGE_WORDS, TOOLS_LANE, type LaneDef } from '../lanes.ts'
import { LISTS } from '../lists.ts'
import { foldMark, inside, shut } from '../ui/Card.tsx'
import { drawing } from '../ui/context.ts'
import { EdgeCard, HitLayer } from '../ui/layers.tsx'
import { Line } from '../ui/Line.tsx'
import type { ListProps, PickProps } from '../ui/List.tsx'
import { ToolsDone } from './ToolsDone.tsx'

// `lane` places a lane `width` wide, as the board places its own (Board.tsx); `done` is their Done's scroll and pick
type ToolsFoldProps = { data: BoardData; width: number; updated?: string
  lane: (l: LaneDef, width: number) => RenderElement[]; done: Omit<ListProps, 'width'> & PickProps }

export function ToolsFold({ data: d, width, updated, lane, done }: ToolsFoldProps) {
  const { Box } = drawing().el
  const f = d.tools?.flight
  const waiting = LISTS.tools.items(d).filter((i) => !i.building).length
  const parked = d.tools?.waiting?.length || 0
  const live = LISTS.done.items(d).length
  const iw = inside(width)
  const head = (
    <Box key="devtools-words" flexDirection="column" width={iw}>
      <Line key="devtools-h" width={iw}
        segs={[foldMark('devtools'), { t: 'DEV TOOLS', d: true, b: true }, { t: '  ' },
          ...(updated ? [{ t: 'devboard updated to ' + updated, c: 'success' as const }, { t: ' · ', c: 'inactive' as const }] : []),
          ...(f ? [{ t: (STAGE_WORDS[f.stage] || f.stage) + ': ', c: 'inactive' as const }, { t: f.item }] : [{ t: 'nothing builds', c: 'inactive' as const }])]}
        right={[...(live ? [{ t: live + ' done today', c: 'success' as const }, { t: ' · ', c: 'inactive' as const }] : []),
          ...(parked ? [{ t: parked + ' parked', c: 'warning' as const }, { t: ' · ', c: 'inactive' as const }] : []), { t: waiting + ' waiting', c: 'inactive' }]} />
      <HitLayer key="devtools-title" />
    </Box>
  )
  const open = !shut('devtools')                  // folded, its lane is not made: its In flight's edge would pulse unseen
  return (
    <EdgeCard key="devtools" width={width} head={head}>
      {open ? [...lane(TOOLS_LANE, iw), <ToolsDone data={d} width={iw} {...done} />] : null}
    </EdgeCard>
  )
}
