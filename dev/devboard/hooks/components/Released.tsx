// Released: what shipped, newest first, on the one list card (ui/List.tsx): it scrolls once selected; it shows three
// until more are picked from its dropdown. The new ones since you last looked in green, each with what it cost. Each
// version opens its GitHub release page on ⌘Click; a board's or the tools' own (reader/boardreleases.ts: "Dev board
// 1.27.3", "Tools") opens its commit
import type { BoardData, Release } from '../model.ts'
import { commitLink, releaseLink } from '../links.ts'
import { LISTS } from '../lists.ts'
import type { TextSeg } from '../text.ts'
import { inside } from '../ui/Card.tsx'
import { Line } from '../ui/Line.tsx'
import { List, type ListProps, type PickProps } from '../ui/List.tsx'
import { units } from '../ui/segs.ts'
import { hitLayer, hitRows, titleLines } from './rowhover.tsx'

// Its words under the title when open, the first that fits: in full; "1 new"; then where it is in the list alone (the
// new ones still show green)
const NEW = [' new since you last looked', ' new']

// Its title line while folded: "1 new · v1.80.0 yesterday 22:00 · <its first title>"
export function releasedStatus(all: Release[], fresh: number): TextSeg[] {
  const x = all[0]
  if (!x) return [{ t: 'nothing yet', d: true }]
  return [...(fresh ? [{ t: fresh + ' new', c: 'success' as const }, { t: ' · ', d: true }] : []), { t: x.tag, b: true }, { t: ' ' + x.when, d: true },
    ...(x.titles[0] ? [{ t: ' · ' + x.titles[0], d: true }] : [])]
}

export function Released({ data: d, hover, ...card }: ListProps & PickProps & { data: BoardData; hover?: string }) {
  const iw = inside(card.width)
  const fresh = new Set((d.released || []).map((x) => x.tag))
  const all = LISTS.released.items(d)
  const words = (range: string) => [...NEW.map((w) => [fresh.size ? fresh.size + w : '', range].filter(Boolean).join(' · ')), range, all.length + ' releases']
    .filter(Boolean)       // never none: the line under the title is always drawn
  const lines = (x: Release) => titleLines(x.titles.join('; '), iw - 2, x.tag === hover)       // under its tree line's "│ "
  const bar = (i: number) => (i === all.length - 1 ? '  ' : '│ ')
  const row = (x: Release, i: number, k: number) => [
    <Line key={'r' + k} width={iw} right={x.cost != null ? [{ t: units(x.cost), c: 'inactive' }] : undefined}
      segs={[{ t: i ? '○ ' : '● ', c: 'success' }, { t: x.tag, b: true, href: x.kind ? commitLink(d.web, x.sha || '') : releaseLink(d.web, x.tag),
          ...(!x.kind && fresh.has(x.tag) ? { c: 'success' as const } : {}) },
        { t: '  ' + x.when, d: true }]} />,
    ...lines(x).map((t, m) => <Line key={'r' + k + 't' + (m || '')} width={iw} segs={[{ t: bar(i), d: true }, { t }]} />),
  ]
  return <List list="released" title="Released" items={all} empty="Nothing released yet." words={words} status={releasedStatus(all, fresh.size)} lead={[{ t: fresh.size ? fresh.size + ' new' : all.length + ' releases', ...(fresh.size ? { c: 'success' as const } : { d: true }) }]} row={row} fill={LISTS.released.rows} {...card}
    hit={(shown) => hitLayer('released', shown.flatMap((x) => [{ title: x.tag }, ...hitRows(x.tag, lines(x)).map((r) => ({ ...r, more: true as const }))]), hover)} />
}
