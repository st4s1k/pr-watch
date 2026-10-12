// A lane's queue (lanes.ts: Queue, Bugs, the tools' Queue) as a list card: its counts in its title ("1 building · 29
// waiting"), then how many items it shows, a dropdown ("4 ▾": 4, 6, 8, 10, all; lists.ts; its list opens over the
// card: ui/Dropdown.tsx), its ▲ ▼ only when items are hidden
// (agreed, 2026-10-09: "QUEUE  1 building · 29 waiting          4 ▾  [ ▲ ] [ ▼ ]"). It shows that many from `top`, no
// blank rows; once a click selects it, the wheel and the keys move it by them, and so do its ▲ ▼. The item its runner
// builds now is its first row: a spinner, its title in the running blue with a light along it, "building"; the rest
// are numbered from 1. An item built in parts ends with them, grey: "5 parts · 1 shipped" (the maintainer, 2026-10-08:
// "how am I supposed to know 1 queue item is 5 builds?"). An item's title opens its spec on ⌘Click, when it has one.
// Each queue draws a dim line over the first item the 5-hour window will not reach, the items under it dim, and one
// over the first the week will not reach, the items under it fainter (forecast.ts; never amber: amber is waiting or
// blocked); each line is a row of the list, so it scrolls with them
import { faintAt, type Cut } from '../forecast.ts'
import type { BoardData, QueueItem } from '../model.ts'
import type { LaneDef } from '../lanes.ts'
import { asNode, natural } from '../layout.ts'
import { fileLink } from '../links.ts'
import { CHOICES, clampTop, LISTS, queueCuts, rowsFor, type ListKey, type QueueKey } from '../lists.ts'
import { buttonsWidth, cut, pad, padStart, width as textWidth, type Seg, type TextSeg } from '../text.ts'
import { drawing } from '../ui/context.ts'
import { Eyebrow, inside } from '../ui/Card.tsx'
import { Dropdown } from '../ui/Dropdown.tsx'
import { Line, type Press } from '../ui/Line.tsx'
import { HitLayer, ListCard } from '../ui/layers.tsx'
import { kindSeg, spinner } from '../ui/segs.ts'

export type ListProps = { width: number; top: number; selected: boolean; onScroll: (dir: -1 | 1) => void }
// A queue card's dropdown: the pick, and what a new one does
export type PickProps = { pick: string; onPick: (pick: string) => void }
type QueueListProps = ListProps & PickProps & { list: QueueKey; title: string; items: QueueItem[]; empty: string; lines?: Cut[] }
// A row of the list: an item (its place in the queue) or a line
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

// How an item under a line looks: dim under the window's, dim grey (fainter) under the week's
const FADE: Record<Cut['faint'], Partial<TextSeg>> = { window: { d: true }, week: { d: true, c: 'inactive' } }

function itemLine(list: string, i: QueueItem, k: number, n: number, iw: number, kindW: number, faint: Cut['faint'] | null) {
  const fade = faint ? FADE[faint] : null
  const kindSegment: TextSeg = i.building ? { t: pad(BUILDING, kindW), c: 'permission' }
    : fade ? { t: pad(i.size + ' · ' + i.kind, kindW), ...fade } : { ...kindSeg(i.size, i.kind), t: pad(i.size + ' · ' + i.kind, kindW) }
  const note = partsNote(i)
  const right: TextSeg[] = note ? [{ t: note + '  ', d: true }, kindSegment] : [kindSegment]
  const lead: Seg[] = i.building ? [{ t: ' ' }, spinner('spin-' + list), { t: '  ' }] : [{ t: padStart(String(n), 2) + '  ', d: true }]
  const text = cut(i.title, Math.max(1, iw - kindW - 2 - 4 - (note ? textWidth(note) + 2 : 0)))
  const name: Seg = i.building ? { key: 'shine-' + list, columns: textWidth(text), draw: { kind: 'shimmer', text, live: true } }
    : { t: i.title, href: fileLink(i.spec), ...fade }
  return <Line key={list + k} width={iw} segs={[...lead, name]} right={right} />
}

// "── window resets 03:50 · ≈ 6 % left ─────", "── the week runs out here · resets Mon 08:00 ─────": dim, the card's width;
// too narrow, it drops its last parts
function cutLine(list: string, words: string, k: number, iw: number) {
  const parts = words.split(' · ')
  while (parts.length > 1 && textWidth('── ' + parts.join(' · ') + ' ─') > iw) parts.pop()
  const text = '── ' + parts.join(' · ') + ' '
  return <Line key={list + k} width={iw} segs={[{ t: cut(text + '─'.repeat(Math.max(0, iw - textWidth(text))), iw), d: true }]} />
}

// Its title line: the words (a hit layer over them: a click selects the list), the dropdown, two spaces, the ▲ ▼
function head(list: QueueKey, title: string, extra: string, iw: number, pick: PickProps, buttons: Press[]) {
  const { Box, Button } = drawing().el
  const select = <Dropdown key={'rows-' + list} options={CHOICES.map((value) => ({ value }))} value={pick.pick} onPick={pick.onPick} />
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

function QueueList({ list, title, items, empty, lines = [], width, top, selected, onScroll, pick, onPick }: QueueListProps) {
  const iw = inside(width)
  const entries: Entry[] = items.map((item, at) => ({ item, at }))
  for (const c of [...lines].reverse()) entries.splice(c.at, 0, { line: c.words })   // the later first: places stay right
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
      {shown.length ? shown.map((e, k) => 'line' in e ? cutLine(list, e.line, k, iw)
        : itemLine(list, e.item, k, numbers[e.at] || 0, iw, kindW, faintAt(lines, e.at)))
        : <Line key={list + '0'} width={iw} segs={[{ t: empty, d: true }]} />}
    </ListCard>
  )
}

// A lane's queue: its list, its title, what it says when empty
export function LaneQueue({ lane, data, ...list }: ListProps & PickProps & { lane: LaneDef; data: BoardData }) {
  const q = lane.queue
  return <QueueList list={q.list} title={q.title} items={LISTS[q.list].items(data)} empty={q.empty}
    lines={queueCuts(data)[q.list]} {...list} />
}
