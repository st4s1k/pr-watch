// Errors: PR Watch's error records the runner's errors loop took (run-queue.sh errors), what its triage decided for
// each and how far that got (the maintainer, 2026-10-06: "I wanna see errors acked in devboard and the status of their
// processing, and I want to be able to purge ... those that have been processed"): folded to one line; open, newest
// first, each its time, severity and message (its record's link on ⌘Click), under it what the triage decided and where
// it is now; × on each finished one and Clear done. One that came back after its fix shipped is said in red, and the
// heading counts those of the last 7 days (the maintainer, 2026-10-12: "not fixing the same thing over and over again")
import type { ErrorCounts, ErrorRow, Tone } from '../model.ts'
import { pageLink } from '../links.ts'
import { cut, width } from '../text.ts'
import { Eyebrow, inside } from '../ui/Card.tsx'
import { Line } from '../ui/Line.tsx'
import { BoardCard } from '../ui/layers.tsx'

type ErrorsProps = {
  rows: ErrorRow[]; counts?: ErrorCounts | null; width: number; open: boolean
  onFold: () => void; onClear: (id: string) => void        // an error's id, or '*' for every finished one
}

const SEVERITY: Record<string, Tone> = { critical: 'error', error: 'error', warning: 'warning' }

// What the triage decided, in words; an item dropped and queued again, by the title it has now
function decided(e: ErrorRow) {
  const o = e.outcome
  if (!o) return ''
  switch (o.kind) {
    case 'bug': return 'bug queued: ' + (e.queuedAs || o.text)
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
  return cut('  ' + what, w - width(where)) + where
}

const afterTone = (e: ErrorRow): Tone => e.outcome?.kind === 'back' ? 'error' :
  !e.done ? 'permission' : e.status === 'parked' ? 'warning' : e.status.startsWith('fixed') ? 'success' : 'inactive'

export function Errors({ rows, counts, width, open, onFold, onClear }: ErrorsProps) {
  if (!rows.length) return null
  const iw = inside(width)
  const busy = counts ? counts.in_progress : rows.filter((e) => !e.done).length
  const finished = rows.some((e) => e.done)
  const back = counts?.came_back ? counts.came_back + ' came back this week · ' : ''   // first: a cut never hides it
  const handled = counts ? counts.handled_today + ' handled today · ' : ''
  return (
    <BoardCard key="errors" width={width}>
      <Eyebrow key="e-h" width={iw} title="Errors" extra={back + handled + busy + ' in progress'}
        buttons={[{ key: 'e-fold', label: open ? 'Hide' : 'Show', onPress: onFold },
          ...(open && finished ? [{ key: 'e-done', label: 'Clear done', onPress: () => onClear('*') }] : [])]} />
      {open ? rows.flatMap((e, i) => [
        <Line key={'e-' + i} width={iw} buttons={e.done ? [{ key: 'e-x-' + i, label: '×', onPress: () => onClear(e.id) }] : []}
          segs={[{ t: e.time + '  ', c: 'inactive' }, { t: e.severity + '  ', c: SEVERITY[e.severity] || 'inactive' },
            { t: e.message, href: pageLink(e.link) }]} />,
        <Line key={'e-o-' + i} width={iw} segs={[{ t: afterLine(e, iw), c: afterTone(e) }]} />,
      ]) : null}
    </BoardCard>
  )
}
