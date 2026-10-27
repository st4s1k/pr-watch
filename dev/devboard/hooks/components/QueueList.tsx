// A lane's queue (lanes.ts: Queue, Bugs, the tools' Queue) on the one list card (ui/List.tsx): its counts in its title
// ("1 building · 29 waiting"), its items as rows. The item its runner builds now is its first row: a spinner, its
// title in the running blue with a light along it, "building"; the rest are numbered from 1. An item built in parts
// ends with them, grey: "5 parts · 1 shipped" (the maintainer, 2026-10-08: "how am I supposed to know 1 queue item is 5
// builds?"). An item's title opens its spec on ⌘Click, when it has one.
// Each queue draws a dim line over the first item the 5-hour window will not reach, the items under it dim, and one
// over the first the week will not reach, the items under it fainter (forecast.ts); the line where builds pause is
// yellow, as the pause in Usage's chart (the maintainer, 2026-10-13: "make the line saying builds pause here in the
// queues also yellow, to have a visual association of meaning"), its items faded all the same; each line is a row of
// the list, so it scrolls with them. Your "pause here" (the maintainer, 2026-10-13): over the rows lies the queue's own
// hit layer (queuehit.tsx), which shows the amber ‖ on an item's number under the pointer, with the line it would
// make as a row of its own right before that item (the maintainer, 2026-10-14: "insert the preview as a new row in the
// queue, visually, so that it doesn't overlap with a real queue item"); a click places it (input.ts), and the line
// stands right before that item as a Pause's ("‖ Paused here by you", the rest a faded amber); with the
// pointer on its ‖ it reads "✕ Remove pause" and a click takes it away. Not on the item being built: it has started.
// With the pointer on an item's title (the maintainer, 2026-10-19: "I want to see the full text on hover for an item in
// the queue, I see only ... at the end of the line"), its row unfolds to the whole title, wrapped under it, the rows
// below a line or more down; away, it folds back to one line cut with ….
// That row ends with [ Park ] where its size · kind stood (the maintainer, 2026-10-24: "park on hover from queue"); a click on
// it parks the item (queuehit.tsx, parkio.ts). The item being built opens too, with no pause here and no [ Park ]: it has started
import { faintAt, type Cut } from '../forecast.ts'
import type { BoardData, QueueItem } from '../model.ts'
import type { LaneDef } from '../lanes.ts'
import { fileLink } from '../links.ts'
import { LISTS, queueCuts, type QueueKey } from '../lists.ts'
import { hex } from '../palette.ts'
import { cut, pad, padStart, width as textWidth, wrap, type Seg, type TextSeg } from '../text.ts'
import { inside } from '../ui/Card.tsx'
import { drawing } from '../ui/context.ts'
import { LAYER } from '../ui/layers.tsx'
import { Line } from '../ui/Line.tsx'
import type { QueueRow } from '../queuehit.tsx'
import { List, type ListProps, type PickProps } from '../ui/List.tsx'
import { NO, NOW, PARK, YES } from '../parkwords.ts'
import { chip, kindSeg, spinner } from '../ui/segs.ts'

type QueueListProps = ListProps & PickProps & { list: QueueKey; title: string; items: QueueItem[]; empty: string; lines?: Cut[]
  paused?: string; preview?: string; hover?: string; asking?: string }

// Whose list: what its pause line says stops
const RUNNER: Record<QueueKey, string> = { queue: 'the runner', bugs: 'the bug runner', testfix: 'the tests runner',
  tools: 'the tools runner' }


// A row of the list: an item (its place in the queue) or a line
type Entry = { item: Shown; at: number } | { line: Cut }

// "1 building · 29 waiting", "29 waiting", "1 building"; none: nothing (the empty line says so)
export function counts(items: QueueItem[]) {
  const building = items.filter((i) => i.building).length
  const waiting = items.length - building
  return [building ? building + ' building' : '', waiting ? waiting + ' waiting' : ''].filter(Boolean).join(' · ')
}

// Its title line while folded: "1 building · 29 waiting · next: <title>"; nothing in it: "empty"
export function queueStatus(items: QueueItem[]): TextSeg[] {
  const building = items.filter((i) => i.building).length
  const waiting = items.filter((i) => !i.building)
  if (!items.length) return [{ t: 'empty', d: true }]
  return [...(building ? [{ t: building + ' building', c: 'permission' as const }] : []),
    ...(waiting.length ? [{ t: (building ? ' · ' : '') + waiting.length + ' waiting', d: true }, { t: ' · next: ' + waiting[0]!.title, d: true }] : [])]
}

const BUILDING = 'building'

// "S · bug"; "" for an item with no tag (the runner builds it all the same); "next · by you" for one asked for with Build now
const NEXT = 'next · by you'
const tagWords = (i: QueueItem) => (i.next ? NEXT : i.size && i.kind ? i.size + ' · ' + i.kind : '')

// An item as the list draws it: `noNow`, the tools' (their runner has no Build now)
type Shown = QueueItem & { noNow?: true }

// What the row under the pointer ends with in place of its tag: [ Park ] [ Build now ]; an item that is next by you already, [ Park ]
const hotWords = (i: Shown) => (i.next || i.noNow ? PARK : PARK + ' ' + NOW)

// "5 parts · 1 shipped", "5 parts" before the first ships; "" for an item not built in parts
export const partsNote = (i: QueueItem) =>
  i.parts ? i.parts.total + ' parts' + (i.parts.shipped ? ' · ' + i.parts.shipped + ' shipped' : '') : ''

// How an item under a line looks: dim under the window's, dim grey (fainter) under the week's
const FADE: Record<Cut['faint'], Partial<TextSeg>> = { window: { d: true }, week: { d: true, c: 'inactive' } }

// The columns an item's title has: the card's, less its number, its tag and its parts note
const titleRoom = (i: QueueItem, iw: number, kindW: number) =>
  Math.max(1, iw - kindW - 2 - 4 - (partsNote(i) ? textWidth(partsNote(i)) + 2 : 0))

// Its title's lines: one, cut with …; the one under the pointer (<hover>) whole, wrapped to its room
const titleLines = (i: Shown, iw: number, kindW: number, hover?: string) =>
  i.title === hover ? wrap(i.title, titleRoom(i, iw, Math.max(kindW, textWidth(hotWords(i))))) : [cut(i.title, titleRoom(i, iw, kindW))]

// The question that replaces the row once [ Build now ] is pressed (the maintainer, 2026-10-27, pick A), with the item's
// estimate when the board has one; cut short where the whole line would not fit. Where [ Yes ] and [ No ] stand (their
// columns) goes to the hit layer, which takes the press
export function askLine(i: QueueItem, iw: number) {
  const pct = i.window_pct != null ? i.window_pct.toFixed(1) + ' %' : ''
  const long = 'Build this now, past the gate and Pause?' + (pct ? ' About ' + pct : '')
  const text = 4 + textWidth(long + ' · ' + YES + ' ' + NO) <= iw ? long : 'Build now, past the gate and Pause?' + (pct ? ' ' + pct : '')
  const yes = 4 + textWidth(text + ' · ')
  return { text, yes, no: yes + YES.length + 1 }
}

function itemLine(list: string, i: Shown, k: number, n: number, iw: number, kindW: number, faint: Cut['faint'] | null, hover?: string, asking?: string) {
  const fade = faint ? FADE[faint] : null
  if (!i.building && i.title === asking) {                          // asked: one line in place of the row
    const button = (t: string): TextSeg => ({ t, bg: 'permission', c: 'inverseText', b: true })
    return <Line key={list + k} width={iw} segs={[{ t: padStart(String(n), 2) + '  ', d: true }, { t: askLine(i, iw).text, b: true }, { t: ' · ' },
      button(YES), { t: ' ' }, button(NO)]} />
  }
  const kindSegment: TextSeg = i.building ? { t: pad(BUILDING, kindW), c: 'permission' }
    : i.title === hover ? { t: padStart(hotWords(i), Math.max(kindW, textWidth(hotWords(i)))), c: 'permission' }   // under the pointer: [ Park ] [ Build now ] (queuehit.tsx)
    : i.next ? { t: pad(NEXT, kindW), c: 'success' }
    : fade ? { t: pad(tagWords(i), kindW), ...fade } : { ...kindSeg(i.size, i.kind), t: pad(tagWords(i), kindW) }
  const note = partsNote(i)
  const right: TextSeg[] = note ? [{ t: note + '  ', d: true }, kindSegment] : [kindSegment]
  const lead: Seg[] = i.building ? [{ t: ' ' }, spinner('spin-' + list), { t: '  ' }] : [{ t: padStart(String(n), 2) + '  ', d: true }]
  const [text = '', ...more] = titleLines(i, iw, kindW, hover)
  const name: Seg = i.building ? { key: 'shine-' + list, columns: textWidth(text), draw: { kind: 'shimmer', text, live: true } }
    : { t: more.length ? text : i.title, href: fileLink(i.spec), ...fade }
  const hot = !i.building && i.title === hover               // under the pointer: a faint band, bold text, no fade or kind colour
  const lit = (s: Seg): Seg => (hot && 't' in s ? { t: s.t, b: true, ...(s.href ? { href: s.href } : {}) } : s)
  const { Box } = drawing().el
  const band = (el: JSX.Element, key: string) => (hot ? <Box key={'band-' + key} flexDirection="column" backgroundColor="userMessageBackground">{el}</Box> : el)
  const first = band(<Line key={list + k} width={iw} segs={[...lead, name].map(lit)} right={right.map(lit) as TextSeg[]} />, list + k)
  return more.length ? [first, ...more.map((t, m) => band(<Line key={list + k + '-' + m} width={iw} segs={[{ t: '    ' }, { t, href: fileLink(i.spec), ...fade }].map(lit)} />, list + k + '-' + m))]
    : first
}

// "── window resets 03:50 · ≈ 6 % left ─────", "── the week runs out here · resets Mon 08:00 ─────": dim, the card's width;
// "── builds pause here from ≈ 02:15 · go on ≈ Tue 09:00 ─────" yellow (the warning colour, as Usage's ┇); too narrow,
// it drops when builds start to wait first, then its last parts
function cutLine(list: QueueKey, line: Cut, k: number, iw: number, n: number) {
  if (line.pause && line.undo) return <Line key={list + k} width={iw} segs={[chip('✕', 'warning'), { t: ' Remove pause', c: 'warning', b: true }]} />
  if (line.pause) {                                                  // as an In flight card's own Pause (Flight.tsx OwnPause)
    return <Line key={list + k} width={iw} segs={[chip('‖', 'warning'), { t: ' Paused here by you', c: 'warning', b: true },
      { t: ' · ' + RUNNER[list] + ' stops before ' + n, c: fadedAmber() }]} />   // its number ("this item" said not which)
  }
  if (line.preview) {                                                // the one under the pointer: a click places it
    return <Line key={list + k} width={iw} segs={[chip('‖', 'warning'), { t: ' Pause here', c: 'warning' },
      { t: ' · ' + RUNNER[list] + ' stops before ' + n, c: fadedAmber() }]} />
  }
  const wide = (words: string) => textWidth('── ' + words + ' ─') > iw
  const parts = (line.short && wide(line.words) ? line.short : line.words).split(' · ')   // the go-on time kept first
  while (parts.length > 1 && wide(parts.join(' · '))) parts.pop()
  const text = '── ' + parts.join(' · ') + ' '
  const look: Partial<TextSeg> = line.gate ? { c: 'warning' } : { d: true }
  return <Line key={list + k} width={iw} segs={[{ t: cut(text + '─'.repeat(Math.max(0, iw - textWidth(text))), iw), ...look }]} />
}

// A pause line's words after its name: amber, faded (the maintainer, 2026-10-14: "faded but yellow", "not dim yellow":
// dim drew them grey)
const fadedAmber = () => hex(drawing().palette.warningLo)

// The queue's own hit layer over its rows (queuehit.tsx), keyed as the list card's (input.ts knows the list by it), with
// what each row shown is: its "pause here" lives in it
function hitLayer(list: QueueKey, rows: QueueRow[], paused?: string, preview?: string, hover?: string, asking?: string) {
  const { Box, Client } = drawing().el
  return (
    <Box key={LAYER + list} position="absolute" top={0} left={0} right={0} bottom={0}>
      <Client key={'hit-' + list} module="../queuehit.tsx" props={{ rows, ...(paused ? { paused } : {}), ...(preview ? { preview } : {}), ...(hover ? { hover } : {}), ...(asking ? { asking } : {}) }}
        width="100%" height="100%" />
    </Box>
  )
}

function QueueList({ list, title, items: given, lines = [], paused, preview, hover: pointed, asking, ...card }: QueueListProps) {
  const iw = inside(card.width)
  const items: Shown[] = list === 'tools' ? given.map((i) => ({ ...i, noNow: true as const })) : given
  const hover = pointed === asking ? undefined : pointed               // an item asked about is one line, never unfolded
  const entries: Entry[] = items.map((item, at) => ({ item, at }))
  for (const c of [...lines].reverse()) entries.splice(c.at, 0, { line: c })   // the later first: places stay right
  let n = 0
  const numbers = items.map((i) => (i.building ? 0 : ++n))           // the item being built is not numbered
  const kindW = Math.max(0, ...items.map((i) => textWidth(i.building ? BUILDING : tagWords(i))))   // all: no jump as it scrolls
  return <List list={list} title={title} items={entries} words={() => [counts(items)]} status={queueStatus(items)} lead={counts(items) ? [{ t: counts(items), d: true }] : undefined} {...card}
    row={(e, _, k) => 'line' in e ? cutLine(list, e.line, k, iw, numbers[e.line.at] || 0)
      : itemLine(list, e.item, k, numbers[e.at] || 0, iw, kindW, faintAt(lines, e.at), hover, asking)}
    hit={(shown) => hitLayer(list, shown.flatMap((e): QueueRow[] => {
      if ('line' in e) return [e.line.pause ? { pause: true } : e.line.preview ? { preview: items[e.line.at]!.title } : {}]
      const item = { n: numbers[e.at] || 0, title: e.item.title }
      const a = !e.item.building && e.item.title === asking ? askLine(e.item, iw) : null
      return [{ item, ...(e.item.building ? { building: true as const } : {}), ...(e.item.next || e.item.noNow ? { next: true as const } : {}),
        ...(a ? { ask: { yes: a.yes, no: a.no } } : {}) },
        ...titleLines(e.item, iw, kindW, hover).slice(1).map((): QueueRow => ({ item, more: true }))]
    }), paused, preview, hover, asking)} />
}

// A lane's queue: its list, its title, what it says when empty
export function LaneQueue({ lane, data, preview, ...list }: ListProps & PickProps & { lane: LaneDef; data: BoardData; preview?: string }) {
  const q = lane.queue
  return <QueueList list={q.list} title={q.title} items={LISTS[q.list].items(data)} empty={q.empty}
    lines={queueCuts(data, { [q.list]: preview })[q.list]} paused={data.pause_at?.[q.list]} preview={preview} {...list} />
}
