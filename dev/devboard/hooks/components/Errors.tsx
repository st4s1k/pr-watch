// Errors: PR Watch's error records the runner's errors loop took (run-queue.sh errors), what its triage decided for
// each and how far that got (the maintainer, 2026-10-06: "I wanna see errors acked in devboard and the status of their
// processing, and I want to be able to purge ... those that have been processed"): folded to one line at first (a
// click on it opens it: folds.ts); open, newest first, each its time, severity and message (its record's link on
// ⌘Click), under it what the triage decided and where it is now; × on each finished one and Clear done. One that came
// back after its fix shipped is said in red, and the heading counts those of the last 7 days (the maintainer,
// 2026-10-12: "not fixing the same thing over and over again")
import type { ErrorCounts, ErrorRow, Tone } from '../model.ts'
import { pageLink } from '../links.ts'
import { cut, width, type TextSeg } from '../text.ts'
import { inside } from '../ui/Card.tsx'
import { Line } from '../ui/Line.tsx'
import { CutLine } from './rowhover.tsx'
import { BoardCard } from '../ui/layers.tsx'

type ErrorsProps = {
  rows: ErrorRow[]; counts?: ErrorCounts | null; width: number
  onClear: (id: string) => void        // an error's id, or '*' for every finished one
}

const SEVERITY: Record<string, Tone> = { critical: 'error', error: 'error', warning: 'warning' }

// What the triage decided, in words; an item dropped and queued again, by the title it has now
function decided(e: ErrorRow) {
  const o = e.outcome
  if (!o) return ''
  switch (o.kind) {
    case 'bug': return (e.lane === 'tools' ? 'queued: tools bug ' : 'bug queued: ') + (e.queuedAs || o.text)
    case 'already': return 'already queued: ' + o.text
    case 'back': return 'came back after ' + (o.fixedIn || 'its fix') + ': ' + (e.queuedAs || o.text)
    case 'network': return 'network drop, nothing queued'
    case 'known': return 'known, nothing queued' + (o.text ? ': ' + o.text : '')
    case 'gone': return 'closed in PR Watch before the triage'
    default: return o.text || o.kind
  }
}

// The line under an error, what was decided and where it is: "→ bug queued: <title>", " · building"
function after(e: ErrorRow): [string, string] {
  if (!e.outcome) return ['→ ' + e.status, '']
  return ['→ ' + decided(e), ' · ' + e.status + (e.done && e.status !== 'done' ? ' · done' : '')]
}
export const afterWords = (e: ErrorRow) => after(e).join('')

// Cut in what was decided (a long title), never in where it is
function afterLine(e: ErrorRow, w: number) {
  const [what, where] = after(e)
  return cut(what, w - width(where)) + where
}

const afterTone = (e: ErrorRow): Tone => e.outcome?.kind === 'back' ? 'error' :
  !e.done ? 'permission' : e.status === 'parked' ? 'warning' : e.status.startsWith('fixed') ? 'success' : 'inactive'

// What the heading counts: "2 came back this week · 3 handled today · 2 in progress", what came back first (a cut never
// hides it), in red; folded, in the title line with the newest error after it; open, a line of its own under the title
export function errorsStatus(rows: ErrorRow[], counts?: ErrorCounts | null, newest = true): TextSeg[] {
  const busy = (counts ? counts.in_progress : rows.filter((e) => !e.done).length) + ' in progress'
  const parts: TextSeg[] = [...(counts?.came_back ? [{ t: counts.came_back + ' came back this week', c: 'error' as const }] : []),
    ...(counts ? [{ t: counts.handled_today + ' handled today', d: true }] : []), { t: busy, c: busy.startsWith('0 ') ? 'inactive' : 'warning' },
    ...(newest && rows[0] ? [{ t: 'newest: ' + rows[0].message, d: true }] : [])]
  return parts.flatMap((p, i) => (i ? [{ t: ' · ', d: true }, p] : [p]))
}

export function Errors({ rows, counts, width, onClear }: ErrorsProps) {
  if (!rows.length) return null
  const iw = inside(width)
  const finished = rows.some((e) => e.done)
  return (
    <BoardCard key="errors" width={width} title="Errors" status={errorsStatus(rows, counts)}
      buttons={finished ? [{ key: 'e-done', label: 'Clear done', onPress: () => onClear('*'), openOnly: true }] : []}>
      <Line key="e-count" width={iw} segs={errorsStatus(rows, counts, false)} />
      {rows.flatMap((e, i) => [
        <CutLine key={'e-' + i} width={iw} buttons={e.done ? [{ key: 'e-x-' + i, label: '×', onPress: () => onClear(e.id) }] : []}
          lead={[{ t: e.time + '  ', c: 'inactive' }, { t: e.severity + '  ', c: SEVERITY[e.severity] || 'inactive' }]}
          text={{ t: e.message, href: pageLink(e.link) }} />,
        <CutLine key={'e-o-' + i} width={iw} lead={[{ t: '  ', c: afterTone(e) }]} text={{ t: afterWords(e), c: afterTone(e) }} folded={afterLine(e, iw - 2)} />,
      ])}
    </BoardCard>
  )
}
