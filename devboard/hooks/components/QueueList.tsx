// A queue as a list card (Next up, Bugs): QUEUE_ROWS items at a time from `top`; once a click selects it, the wheel
// and the keys move it, and so do its ▲ ▼. The item its runner builds now is in the running blue with a light that
// moves along it
import type { QueueItem } from '../model.ts'
import { clampTop, LISTS, QUEUE_ROWS, type ListKey } from '../lists.ts'
import { cut, pad, padStart, width as textWidth, type Seg } from '../text.ts'
import { Eyebrow, inside } from '../ui/Card.tsx'
import { Line } from '../ui/Line.tsx'
import { BoardCard } from '../ui/layers.tsx'
import { kindSeg } from '../ui/segs.ts'

export type ListProps = { width: number; top: number; selected: boolean; onScroll: (dir: -1 | 1) => void }
type QueueListProps = ListProps & { list: Exclude<ListKey, 'released'>; title: string; items: QueueItem[]; count: string; empty: string }

// The ▲ ▼ of a list that holds more than it shows
export const scrollButtons = (list: ListKey, onScroll: ListProps['onScroll']) =>
  [{ key: LISTS[list].up, label: '▲', onPress: () => onScroll(-1) }, { key: LISTS[list].down, label: '▼', onPress: () => onScroll(1) }]

function itemLine(list: string, i: QueueItem, k: number, iw: number, kindW: number) {
  const kind = kindSeg(i.size, i.kind)
  const n = { t: padStart(String(i.n), 2) + '  ', ...(i.building ? { c: 'permission' as const, b: true } : { d: true }) }
  const text = cut(i.title, Math.max(1, iw - kindW - 2 - textWidth(n.t)))
  const name: Seg = i.building ? { key: 'shine-' + list, columns: textWidth(text), draw: { kind: 'shimmer', text, live: true } } : { t: i.title }
  return <Line key={list + k} width={iw} segs={[n, name]} right={[{ ...kind, t: pad(kind.t, kindW) }]} />
}

export function QueueList({ list, title, items, count, empty, width, top, selected, onScroll }: QueueListProps) {
  const iw = inside(width)
  const from = clampTop(top, items.length)
  const shown = items.slice(from, from + QUEUE_ROWS)
  const kindW = Math.max(0, ...items.map((i) => textWidth(i.size + ' · ' + i.kind)))   // all of them: no jump as it scrolls
  const scrolls = items.length > QUEUE_ROWS
  return (
    <BoardCard key={list} width={width} selected={selected}>
      <Eyebrow key={list + '-h'} width={iw} title={title} extra={scrolls ? (from + 1) + '–' + (from + shown.length) + ' of ' + items.length : count}
        buttons={scrolls ? scrollButtons(list, onScroll) : undefined} />
      {shown.length ? shown.map((i, k) => itemLine(list, i, k, iw, kindW)) : <Line key={list + '0'} width={iw} segs={[{ t: empty, d: true }]} />}
    </BoardCard>
  )
}
