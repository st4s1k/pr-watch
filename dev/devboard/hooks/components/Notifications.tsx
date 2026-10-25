// What the toasts said, kept until dismissed (the maintainer: "a notification card with an X for me to dismiss the
// warning and other kinds of notification, maybe a collapsed spoiler with notifications where I can click Mark all as
// seen", then "should be colored differently and ordered by the time they appeared"): folded to one line at first (a
// click on it opens it: folds.ts); open, newest first, coloured by kind, each cut to one row with …, and whole on as many
// lines as it needs while the pointer is on it (the maintainer, 2026-10-13: "can't see what's written when lines are long";
// 2026-10-20: "I think notifications should use the same hover behavior instead of showing full text always": rowhover.tsx),
// × on its first line, and Mark all as seen
import { noteTone, type Note } from '../toasts.ts'
import type { TextSeg } from '../text.ts'
import { inside } from '../ui/Card.tsx'
import { BoardCard } from '../ui/layers.tsx'
import { CutLine } from './rowhover.tsx'

type NotificationsProps = { notes: Note[]; width: number; onDismiss: (key: string) => void }

const hhmm = (ms: number) => {
  const t = new Date(ms)
  return String(t.getHours()).padStart(2, '0') + ':' + String(t.getMinutes()).padStart(2, '0')
}

// Its title line while folded: how many, then the newest, in its colour
export function notesStatus(newest: Note[]): TextSeg[] {
  const x = newest[0]
  return [{ t: newest.length + ' new', d: true }, ...(x ? [{ t: ' · ' + x.text, c: noteTone(x.key) }] : [])]
}

export function Notifications({ notes, width, onDismiss }: NotificationsProps) {
  if (!notes.length) return null
  const iw = inside(width)
  const newest = [...notes].sort((a, b) => b.at - a.at)
  return (
    <BoardCard key="notify" width={width} title="Notifications" status={notesStatus(newest)}
      buttons={[{ key: 'n-all', label: 'Mark all as seen', onPress: () => onDismiss('*'), openOnly: true }]}>
      {newest.map((n, i) => <CutLine key={'n-' + i} width={iw}
        lead={[{ t: hhmm(n.at) + '  ', c: 'inactive' }, { t: '● ', c: noteTone(n.key) }]} text={{ t: n.text, c: noteTone(n.key) }}
        buttons={[{ key: 'n-x-' + i, label: '×', onPress: () => onDismiss(n.key) }]} />)}
    </BoardCard>
  )
}
