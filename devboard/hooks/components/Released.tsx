// Released: what shipped, newest first, `rows` at a time from `top` (a list like Queue: it scrolls once selected; wide,
// as many as fill the side column, fit.ts; else three); the new ones since you last looked in green, each with what it
// cost. No blank rows: the card is as tall as what it shows. Each version opens its GitHub release page on ⌘Click
import type { BoardData } from '../model.ts'
import { releaseLink } from '../links.ts'
import { clampTop, LISTS } from '../lists.ts'
import { buttonsWidth, width as textWidth } from '../text.ts'
import { Eyebrow, inside } from '../ui/Card.tsx'
import { Line } from '../ui/Line.tsx'
import { BoardCard } from '../ui/layers.tsx'
import { units } from '../ui/segs.ts'
import { scrollButtons, type ListProps } from './QueueList.tsx'

const TITLE = 'RELEASED'
// Its title's words, the first that fits: in full; "1 new" where the side column has no room; then where it is in the
// list alone (the new ones still show green)
const NEW = [' new since you last looked', ' new']

export function Released({ data: d, width, top, selected, onScroll, rows = LISTS.released.rows }: ListProps & { data: BoardData; rows?: number }) {
  const iw = inside(width)
  const fresh = new Set((d.released || []).map((x) => x.tag))
  const all = LISTS.released.items(d)
  const from = clampTop(top, all.length, rows)
  const shown = all.slice(from, from + rows)
  const scrolls = all.length > rows
  const buttons = scrolls ? scrollButtons('released', onScroll) : []
  const range = scrolls ? (from + 1) + '–' + (from + shown.length) + ' of ' + all.length : ''
  const extras = [...NEW.map((words) => [fresh.size ? fresh.size + words : '', range].filter(Boolean).join(' · ')), range].filter(Boolean)
  const room = iw - textWidth(TITLE + '  ') - buttonsWidth(buttons.map((b) => b.label))
  return (
    <BoardCard key="released" width={width} selected={selected}>
      <Eyebrow key="rel-h" width={iw} title={TITLE} extra={extras.find((t) => textWidth(t) <= room) ?? extras.at(-1)} buttons={buttons} />
      {shown.length ? shown.flatMap((x, k) => {
        const i = from + k
        return [
          <Line key={'r' + k} width={iw} right={x.cost != null ? [{ t: units(x.cost), c: 'inactive' }] : undefined}
            segs={[{ t: i ? '○ ' : '● ', c: 'success' }, { t: x.tag, b: true, href: releaseLink(d.web, x.tag), ...(fresh.has(x.tag) ? { c: 'success' as const } : {}) },
              { t: '  ' + x.when, d: true }]} />,
          <Line key={'r' + k + 't'} width={iw} segs={[{ t: i === all.length - 1 ? '  ' : '│ ', d: true }, { t: x.titles.join('; ') }]} />,
        ]
      }) : <Line key="r0" width={iw} segs={[{ t: 'Nothing released yet.', d: true }]} />}
    </BoardCard>
  )
}
