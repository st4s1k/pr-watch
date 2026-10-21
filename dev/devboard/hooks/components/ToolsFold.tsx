// The dev tools, in one fold at the very bottom of the board, below Sessions and the log (the maintainer: "hide all
// the tool stuff ... into a spoiler", "tools should be at the bottom, below sessions"): folded at first, one line, what
// is built now and how many wait ("▸ DEV TOOLS  building since 14:02 · 3 waiting · 1 parked", then "2 done": new in Done;
// "devboard updated to 1.6.0" first, after the board loaded a newer version, until the read after the next); a click on
// it opens it (folds.ts): their lane (lanes.ts's TOOLS_LANE), as the lanes above: their In flight over their Queue,
// each as wide as the fold (the maintainer, 2026-10-09: "you can move the queue for dev tools below the in flight dev
// tools and get rid of the fit option, make it as any other queue"), then their Done (ToolsDone.tsx). Open, the title
// line says no status; the first line under it holds the devboard update and the parked ones.
// All of it in one card ("would be nice to have the spoiler in a card"): an EdgeCard, so it lays no hit layer over the
// cards inside it; its title line has one of its own, and one lies under all of it, for its border
import type { RenderElement } from 'claude-code'
import type { BoardData } from '../model.ts'
import { STAGE_WORDS, TOOLS_LANE, type LaneDef } from '../lanes.ts'
import { LISTS } from '../lists.ts'
import { inside, shut } from '../ui/Card.tsx'
import { EdgeCard } from '../ui/layers.tsx'
import { Line } from '../ui/Line.tsx'
import type { ListProps, PickProps } from '../ui/List.tsx'
import type { TextSeg } from '../text.ts'
import { ToolsDone } from './ToolsDone.tsx'

// `lane` places a lane `width` wide, as the board places its own (Board.tsx); `done` is their Done's scroll and pick
type ToolsFoldProps = { data: BoardData; width: number; updated?: string
  lane: (l: LaneDef, width: number) => RenderElement[]; done: Omit<ListProps, 'width'> & PickProps & { onSeen: () => void } }

const dot: TextSeg = { t: ' · ', c: 'inactive' }
const joined = (parts: TextSeg[][]) => parts.flatMap((p, i) => (i ? [dot, ...p] : p))

export function ToolsFold({ data: d, width, updated, lane, done }: ToolsFoldProps) {
  const f = d.tools?.flight
  const waiting = LISTS.tools.items(d).filter((i) => !i.building).length
  const parked = d.tools?.waiting?.length || 0
  const live = LISTS.done.items(d).length
  const iw = inside(width)
  const update: TextSeg[] = updated ? [{ t: 'devboard updated to ' + updated, c: 'success' }] : []
  const park: TextSeg[] = parked ? [{ t: parked + ' parked', c: 'warning' }] : []
  const parts: TextSeg[][] = [update,
    !f ? [{ t: 'nothing builds', c: 'inactive' }]
      : f.built != null ? [{ t: 'paused · ' + f.built + ' min built', c: 'warning' }]           // the clock stops while paused
      : [{ t: (STAGE_WORDS[f.stage] || f.stage) + (f.since ? ' since ' + f.since : '') }],
    waiting ? [{ t: waiting + ' waiting', c: 'inactive' }] : [], park, live ? [{ t: live + ' done', c: 'success' }] : []]
  const status = joined(parts.filter((p) => p.length))
  const above = joined([update, park].filter((p) => p.length))
  const open = !shut('devtools')              // folded, its lane is not made: its In flight's edge would pulse unseen
  return (
    <EdgeCard key="devtools" width={width} title="Dev tools" status={status}>
      {open && above.length ? <Line key="devtools-above" width={iw} segs={above} /> : null}
      {open ? [...lane(TOOLS_LANE, iw), <ToolsDone data={d} width={iw} {...done} />] : null}
    </EdgeCard>
  )
}
