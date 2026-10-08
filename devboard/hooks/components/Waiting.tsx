// Waiting on the side: the inbox, flaky tests, parked items, the watchdog's doctors (red only while a lane out of them
// is stopped or stuck) and what the daily groom asks you about; each a label, a count in a tinted box, one line of
// what it is
import type { BoardData } from '../model.ts'
import { pad, padStart, shortTest, width as textWidth, type TextSeg } from '../text.ts'
import { Eyebrow, inside } from '../ui/Card.tsx'
import { Line } from '../ui/Line.tsx'
import { BoardCard } from '../ui/layers.tsx'

type Tint = 'amber' | 'green' | 'red' | 'grey'
const TINT: Record<Tint, Omit<TextSeg, 't'>> = {
  amber: { bg: 'subtle', c: 'warning', b: true }, green: { bg: 'diffAdded', b: true }, red: { bg: 'diffRemoved', b: true }, grey: { bg: 'subtle' },
}

export function Waiting({ data: d, width }: { data: BoardData; width: number }) {
  const iw = inside(width)
  const q = d.queue || { parked: [], flaky: [] }
  const wd = d.watchdog
  const lastFlaky = q.flaky[q.flaky.length - 1]
  const doctors = wd.doctors + ' / ' + wd.doctors_max
  const groom = d.queue?.groom
  const asks = groom?.asks || []
  const chipW = Math.max(textWidth(doctors), String(d.inbox.length).length, String(q.flaky.length).length)
  const row = (key: string, label: string, count: number | string, tint: Tint, what: string, style: Omit<TextSeg, 't'> = { c: 'inactive' }) =>
    <Line key={key} width={iw} segs={[{ t: pad(label, 9), c: 'inactive' }, { t: ' ' + padStart(String(count), chipW) + ' ', ...TINT[tint] },
      { t: '  ' }, { t: what, ...style }]} />
  return (
    <BoardCard key="waiting" width={width}>
      <Eyebrow key="wait-h" width={iw} title="Waiting on the side" />
      {row('inbox', 'Inbox', d.inbox.length, d.inbox.length ? 'amber' : 'grey', d.inbox.length ? d.inbox.join(' · ') : 'empty',
        d.inbox.length ? {} : { d: true })}
      {row('flaky', 'Flaky', q.flaky.length, q.flaky.length ? 'amber' : 'grey',
        lastFlaky ? 'last ' + lastFlaky.time.slice(5) + ' · ' + shortTest(lastFlaky.test) : 'none', lastFlaky ? { c: 'inactive' } : { d: true })}
      {row('parked', 'Parked', q.parked.length, q.parked.length ? 'red' : 'grey',
        q.parked.length ? q.parked.join(' · ') : 'nothing waits for you', q.parked.length ? { c: 'warning' } : { d: true })}
      {row('doctors', 'Doctors', doctors, wd.full?.some((l) => l.down) ? 'red' : wd.doctors ? 'amber' : 'green', wd.last || 'none in 12 h')}
      {row('groom', 'Groom', asks.length, asks.length ? 'amber' : 'grey', asks.length ? 'asks: ' + asks.map((a) => a.title).join(' · ')
        : groom ? groom.dropped + ' dropped ' + groom.when : 'no daily look yet', asks.length ? { c: 'warning' } : { d: true })}
    </BoardCard>
  )
}
