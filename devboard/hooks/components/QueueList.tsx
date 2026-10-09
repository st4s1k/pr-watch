// A queue as a list card (Queue, Bugs, Tools): its counts in its title ("1 building · 29 waiting"), QUEUE_ROWS items at
// a time from `top`; once a click selects it, the wheel and the keys move it, and so do its ▲ ▼. The item its runner
// builds now is its first row: a spinner, its title in the running blue with a light along it, "building"; the rest
// are numbered from 1. An item built in parts ends with them, grey: "5 parts · 1 shipped" (the maintainer, 2026-10-08:
// "how am I supposed to know 1 queue item is 5 builds?")
import type { QueueItem } from '../model.ts'
import { clampTop, LISTS, QUEUE_ROWS, type ListKey } from '../lists.ts'
import { cut, pad, padStart, width as textWidth, type Seg, type TextSeg } from '../text.ts'
import { Eyebrow, inside } from '../ui/Card.tsx'
import { Line } from '../ui/Line.tsx'
import { BoardCard } from '../ui/layers.tsx'
import { kindSeg, spinner } from '../ui/segs.ts'

export type ListProps = { width: number; top: number; selected: boolean; onScroll: (dir: -1 | 1) => void }
type QueueListProps = ListProps & { list: Exclude<ListKey, 'released'>; title: string; items: QueueItem[]; empty: string }

// The ▲ ▼ of a list that holds more than it shows
export const scrollButtons = (list: ListKey, onScroll: ListProps['onScroll']) =>
  [{ key: LISTS[list].up, label: '▲', onPress: () => onScroll(-1) }, { key: LISTS[list].down, label: '▼', onPress: () => onScroll(1) }]

// "1 building · 29 waiting", "29 waiting", "1 building"; none: nothing (the empty line says so)
export function counts(items: QueueItem[]) {
  const building = items.filter((i) => i.building).length
  const waiting = items.length - building
  return [building ? building + ' building' : '', waiting ? waiting + ' waiting' : ''].filter(Boolean).join(' · ')
}

const BUILDING = 'building'

// "5 parts · 1 shipped", "5 parts" before the first ships; "" for an item not built in parts
export const partsNote = (i: QueueItem) =>
  i.parts ? i.parts.total + ' parts' + (i.parts.shipped ? ' · ' + i.parts.shipped + ' shipped' : '') : ''

function itemLine(list: string, i: QueueItem, k: number, n: number, iw: number, kindW: number) {
  const kindSegment: TextSeg = i.building ? { t: pad(BUILDING, kindW), c: 'permission' } : { ...kindSeg(i.size, i.kind), t: pad(i.size + ' · ' + i.kind, kindW) }
  const note = partsNote(i)
  const right: TextSeg[] = note ? [{ t: note + '  ', d: true }, kindSegment] : [kindSegment]
  const lead: Seg[] = i.building ? [{ t: ' ' }, spinner('spin-' + list), { t: '  ' }] : [{ t: padStart(String(n), 2) + '  ', d: true }]
  const text = cut(i.title, Math.max(1, iw - kindW - 2 - 4 - (note ? textWidth(note) + 2 : 0)))
  const name: Seg = i.building ? { key: 'shine-' + list, columns: textWidth(text), draw: { kind: 'shimmer', text, live: true } } : { t: i.title }
  return <Line key={list + k} width={iw} segs={[...lead, name]} right={right} />
}

export function QueueList({ list, title, items, empty, width, top, selected, onScroll }: QueueListProps) {
  const iw = inside(width)
  const from = clampTop(top, items.length)
  const shown = items.slice(from, from + QUEUE_ROWS)
  let n = 0
  const numbers = items.map((i) => (i.building ? 0 : ++n))           // the item being built is not numbered
  const kindW = Math.max(0, ...items.map((i) => textWidth(i.building ? BUILDING : i.size + ' · ' + i.kind)))   // all: no jump as it scrolls
  const scrolls = items.length > QUEUE_ROWS
  return (
    <BoardCard key={list} width={width} selected={selected}>
      <Eyebrow key={list + '-h'} width={iw} title={title} extra={counts(items)} buttons={scrolls ? scrollButtons(list, onScroll) : undefined} />
      {shown.length ? shown.map((i, k) => itemLine(list, i, k, numbers[from + k] || 0, iw, kindW))
        : <Line key={list + '0'} width={iw} segs={[{ t: empty, d: true }]} />}
    </BoardCard>
  )
}
