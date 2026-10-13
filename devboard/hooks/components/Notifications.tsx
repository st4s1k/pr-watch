// What the toasts said, kept until dismissed (the maintainer: "a notification card with an X for me to dismiss the
// warning and other kinds of notification, maybe a collapsed spoiler with notifications where I can click Mark all as
// seen", then "should be colored differently and ordered by the time they appeared"): folded to one line; open,
// newest first, coloured by kind, each whole on as many lines as it needs (the maintainer, 2026-10-13: "can't see
// what's written when lines are long"), × on its first line, and Mark all as seen
import { noteTone, type Note } from '../toasts.ts'
import { Eyebrow, inside } from '../ui/Card.tsx'
import { BoardCard } from '../ui/layers.tsx'
import { Wrapped } from '../ui/Wrapped.tsx'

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
      {open ? newest.map((n, i) => <Wrapped key={'n-' + i} width={iw}
        lead={[{ t: hhmm(n.at) + '  ', c: 'inactive' }, { t: '● ', c: noteTone(n.key) }]} text={{ t: n.text, c: noteTone(n.key) }}
        buttons={[{ key: 'n-x-' + i, label: '×', onPress: () => onDismiss(n.key) }]} />) : null}
    </BoardCard>
  )
}
