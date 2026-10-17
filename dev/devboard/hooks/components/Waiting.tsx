// Waiting on the side: the inbox, the flaky tests of the last 7 days (no row with none), parked items, the watchdog's
// doctors (red only while a lane out of them is stopped or stuck), what the daily groom asks you about and how many
// docs fixes the daily docs sweep queued; each a label, a count in a tinted box, one line of what it is
import type { BoardData } from '../model.ts'
import { pad, padStart, shortTest, width as textWidth, type TextSeg } from '../text.ts'
import { inside } from '../ui/Card.tsx'
import { Line } from '../ui/Line.tsx'
import { BoardCard } from '../ui/layers.tsx'

type Tint = 'amber' | 'green' | 'red' | 'grey'
const TINT: Record<Tint, Omit<TextSeg, 't'>> = {
  amber: { bg: 'subtle', c: 'warning', b: true }, green: { bg: 'diffAdded', b: true }, red: { bg: 'diffRemoved', b: true }, grey: { bg: 'subtle' },
}

// Its title line while folded, each row with something in it: "Inbox 1 · Flaky 1 · Doctors 1 / 3" (parked and doctors
// down red, the rest amber); none: "nothing waits"
export function waitingStatus(d: BoardData): TextSeg[] {
  const q = d.queue || { parked: [], flaky: [] }
  const wd = d.watchdog
  const rows: [string, number, boolean][] = [['Inbox', d.inbox.length, false], ['Flaky', q.flaky.length, false],
    ['Parked', q.parked.length, true], ['Doctors', wd.doctors, !!wd.full?.some((l) => l.down)], ['Groom', d.queue?.groom?.asks?.length || 0, false]]
  const some = rows.filter(([, n]) => n > 0)
  if (!some.length) return [{ t: 'nothing waits', d: true }]
  return some.flatMap(([label, n, red], i): TextSeg[] => [...(i ? [{ t: ' · ', d: true }] : []), { t: label + ' ', d: true },
    { t: label === 'Doctors' ? n + ' / ' + wd.doctors_max : String(n), c: red ? 'error' : 'warning' }])
}

export function Waiting({ data: d, width }: { data: BoardData; width: number }) {
  const iw = inside(width)
  const q = d.queue || { parked: [], flaky: [] }
  const wd = d.watchdog
  const lastFlaky = q.flaky[q.flaky.length - 1]
  const doctors = wd.doctors + ' / ' + wd.doctors_max
  const groom = d.queue?.groom
  const asks = groom?.asks || []
  const docs = d.queue?.docs
  const chipW = Math.max(textWidth(doctors), String(d.inbox.length).length, String(q.flaky.length).length,
    String(docs?.queued ?? 0).length)
  const row = (key: string, label: string, count: number | string, tint: Tint, what: string, style: Omit<TextSeg, 't'> = { c: 'inactive' }) =>
    <Line key={key} width={iw} segs={[{ t: pad(label, 9), c: 'inactive' }, { t: ' ' + padStart(String(count), chipW) + ' ', ...TINT[tint] },
      { t: '  ' }, { t: what, ...style }]} />
  return (
    <BoardCard key="waiting" width={width} title="Waiting on the side" status={waitingStatus(d)}>
      {row('inbox', 'Inbox', d.inbox.length, d.inbox.length ? 'amber' : 'grey', d.inbox.length ? d.inbox.join(' · ') : 'empty',
        d.inbox.length ? {} : { d: true })}
      {lastFlaky && row('flaky', 'Flaky', q.flaky.length, 'amber', 'last ' + lastFlaky.time.slice(5) + ' · ' + shortTest(lastFlaky.test))}
      {row('parked', 'Parked', q.parked.length, q.parked.length ? 'red' : 'grey',
        q.parked.length ? q.parked.join(' · ') : 'nothing waits for you', q.parked.length ? { c: 'warning' } : { d: true })}
      {row('doctors', 'Doctors', doctors, wd.full?.some((l) => l.down) ? 'red' : wd.doctors ? 'amber' : 'green', wd.last || 'none in 12 h')}
      {row('groom', 'Groom', asks.length, asks.length ? 'amber' : 'grey', asks.length ? 'asks: ' + asks.map((a) => a.title).join(' · ')
        : groom ? groom.dropped + ' dropped ' + groom.when : 'no daily look yet', asks.length ? { c: 'warning' } : { d: true })}
      {row('docs', 'Docs', docs?.queued ?? 0, 'grey', docs ? 'queued · last ' + docs.when : 'no daily sweep yet', { d: true })}
    </BoardCard>
  )
}
