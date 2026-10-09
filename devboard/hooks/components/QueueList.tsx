// A lane's queue (lanes.ts: Queue, Bugs, the tools' Queue) as a list card: its counts in its title ("1 building · 29
// waiting"), then how many items it shows, a dropdown ("4 ▾": 4, 6, 8, 10, all; lists.ts), its ▲ ▼ only when items are hidden
// (agreed, 2026-10-09: "QUEUE  1 building · 29 waiting          4 ▾  [ ▲ ] [ ▼ ]"). It shows that many from `top`, no
// blank rows; once a click selects it, the wheel and the keys move it by them, and so do its ▲ ▼. The item its runner
// builds now is its first row: a spinner, its title in the running blue with a light along it, "building"; the rest
// are numbered from 1. An item built in parts ends with them, grey: "5 parts · 1 shipped" (the maintainer, 2026-10-08:
// "how am I supposed to know 1 queue item is 5 builds?"). An item's title opens its spec on ⌘Click, when it has one.
// The build Queue draws a dim line where the week runs out (forecast.ts), the items under it dimmed; the line is a row
// of the list, so it scrolls with them
import { weekCut, type Cut } from '../forecast.ts'
import type { BoardData, QueueItem } from '../model.ts'
import type { LaneDef } from '../lanes.ts'
import { asNode, natural } from '../layout.ts'
import { fileLink } from '../links.ts'
import { CHOICES, clampTop, LISTS, rowsFor, type ListKey, type QueueKey } from '../lists.ts'
import { buttonsWidth, cut, pad, padStart, width as textWidth, type Seg, type TextSeg } from '../text.ts'
import { drawing } from '../ui/context.ts'
import { Eyebrow, inside } from '../ui/Card.tsx'
import { Line, type Press } from '../ui/Line.tsx'
import { HitLayer, ListCard } from '../ui/layers.tsx'
import { kindSeg, spinner } from '../ui/segs.ts'

export type ListProps = { width: number; top: number; selected: boolean; onScroll: (dir: -1 | 1) => void }
// A queue card's dropdown: the pick, and what a new one does
export type PickProps = { pick: string; onPick: (pick: string) => void }
type QueueListProps = ListProps & PickProps & { list: QueueKey; title: string; items: QueueItem[]; empty: string; cut?: Cut | null }
// A row of the list: an item (its place in the queue) or the week's line
type Entry = { item: QueueItem; at: number } | { line: string }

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

function itemLine(list: string, i: QueueItem, k: number, n: number, iw: number, kindW: number, faded = false) {
  const kindSegment: TextSeg = i.building ? { t: pad(BUILDING, kindW), c: 'permission' }
    : faded ? { t: pad(i.size + ' · ' + i.kind, kindW), d: true } : { ...kindSeg(i.size, i.kind), t: pad(i.size + ' · ' + i.kind, kindW) }
  const note = partsNote(i)
  const right: TextSeg[] = note ? [{ t: note + '  ', d: true }, kindSegment] : [kindSegment]
  const lead: Seg[] = i.building ? [{ t: ' ' }, spinner('spin-' + list), { t: '  ' }] : [{ t: padStart(String(n), 2) + '  ', d: true }]
  const text = cut(i.title, Math.max(1, iw - kindW - 2 - 4 - (note ? textWidth(note) + 2 : 0)))
  const name: Seg = i.building ? { key: 'shine-' + list, columns: textWidth(text), draw: { kind: 'shimmer', text, live: true } }
    : { t: i.title, href: fileLink(i.spec), ...(faded ? { d: true } : {}) }
  return <Line key={list + k} width={iw} segs={[...lead, name]} right={right} />
}

// "── the week runs out here · resets Mon 08:00 ─────", dim, the card's width
function weekLine(list: string, words: string, k: number, iw: number) {
  const text = '── ' + words + ' '
  return <Line key={list + k} width={iw} segs={[{ t: cut(text + '─'.repeat(Math.max(0, iw - textWidth(text))), iw), d: true }]} />
}

// Its title line: the words (a hit layer over them: a click selects the list), the dropdown, two spaces, the ▲ ▼
function head(list: QueueKey, title: string, extra: string, iw: number, pick: PickProps, buttons: Press[]) {
  const { Box, Button, Select } = drawing().el
  const select = <Select key={'rows-' + list} options={CHOICES.map((value) => ({ value }))} value={pick.pick} onSelect={pick.onPick} />
  const words = iw - natural(asNode(select)) - 1 - (buttons.length ? 1 + buttonsWidth(buttons.map((b) => b.label)) : 0)
  return (
    <Box key={list + '-head'} flexDirection="row" columnGap={1}>
      <Box key={list + '-words'} flexDirection="column" width={words}>
        <Eyebrow key={list + '-h'} width={words} title={title} extra={extra} />
        <HitLayer key={list + '-title'} />
      </Box>
      {select}
      {buttons.length ? <Box key={list + '-gap'} width={0} /> : null}
      {buttons.map((b) => <Button key={b.key} label={b.label} onPress={b.onPress} />)}
    </Box>
  )
}

function QueueList({ list, title, items, empty, cut: week, width, top, selected, onScroll, pick, onPick }: QueueListProps) {
  const iw = inside(width)
  const entries: Entry[] = items.map((item, at) => ({ item, at }))
  if (week) entries.splice(week.at, 0, { line: week.words })
  const rows = rowsFor(pick, entries.length)
  const from = clampTop(top, entries.length, rows)
  const shown = entries.slice(from, from + rows)
  let n = 0
  const numbers = items.map((i) => (i.building ? 0 : ++n))           // the item being built is not numbered
  const kindW = Math.max(0, ...items.map((i) => textWidth(i.building ? BUILDING : i.size + ' · ' + i.kind)))   // all: no jump as it scrolls
  const scrolls = entries.length > rows
  return (
    <ListCard key={list} width={width} selected={selected}
      head={head(list, title, counts(items), iw, { pick, onPick }, scrolls ? scrollButtons(list, onScroll) : [])}>
      {shown.length ? shown.map((e, k) => 'line' in e ? weekLine(list, e.line, k, iw)
        : itemLine(list, e.item, k, numbers[e.at] || 0, iw, kindW, !!week && e.at >= week.at))
        : <Line key={list + '0'} width={iw} segs={[{ t: empty, d: true }]} />}
    </ListCard>
  )
}

// A lane's queue: its list, its title, what it says when empty
export function LaneQueue({ lane, data, ...list }: ListProps & PickProps & { lane: LaneDef; data: BoardData }) {
  const q = lane.queue
  return <QueueList list={q.list} title={q.title} items={LISTS[q.list].items(data)} empty={q.empty}
    cut={q.list === 'queue' ? weekCut(data) : null} {...list} />
}
