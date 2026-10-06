// What the toasts said, kept until dismissed (the maintainer: "a notification card with an X for me to dismiss the
// warning and other kinds of notification, maybe a collapsed spoiler with notifications where I can click Mark all as
// seen", then "should be colored differently and ordered by the time they appeared"): folded to one line; open, one
// line each, newest first, coloured by kind, × on each and Mark all as seen
import { noteTone, type Note } from '../toasts.ts'
import { Eyebrow, inside } from '../ui/Card.tsx'
import { Line } from '../ui/Line.tsx'
import { BoardCard } from '../ui/layers.tsx'

type NotificationsProps = { notes: Note[]; width: number; open: boolean; onFold: () => void; onDismiss: (key: string) => void }

const hhmm = (ms: number) => {
  const t = new Date(ms)
  return String(t.getHours()).padStart(2, '0') + ':' + String(t.getMinutes()).padStart(2, '0')
}

export function Notifications({ notes, width, open, onFold, onDismiss }: NotificationsProps) {
  if (!notes.length) return null
  const iw = inside(width)
  const newest = [...notes].sort((a, b) => b.at - a.at)
  return (
    <BoardCard key="notify" width={width}>
      <Eyebrow key="n-h" width={iw} title="Notifications" extra={notes.length + ' new'}
        buttons={[{ key: 'n-fold', label: open ? 'Hide' : 'Show', onPress: onFold },
          ...(open ? [{ key: 'n-all', label: 'Mark all as seen', onPress: () => onDismiss('*') }] : [])]} />
      {open ? newest.map((n, i) => <Line key={'n-' + i} width={iw}
        segs={[{ t: hhmm(n.at) + '  ', c: 'inactive' }, { t: '● ', c: noteTone(n.key) }, { t: n.text, c: noteTone(n.key) }]}
        buttons={[{ key: 'n-x-' + i, label: '×', onPress: () => onDismiss(n.key) }]} />) : null}
    </BoardCard>
  )
}
