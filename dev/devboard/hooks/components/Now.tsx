// The NOW card, first in the RUNNERS card (Runners.tsx): each runner's state a line, in columns, then the others' use
// of the week and the watchdog's line (runnerrows.ts). The maintainer, 2026-10-13: "can the runners be stacked
// vertically? so that their indicators line up", "yes" to the mockup. Each runner's line ends with its In flight card's
// buttons, the same press doing the same (Flight.tsx): Pause (Resume while you paused it) and Session while it runs one
// (the maintainer, 2026-10-17: "here should be pause/resume and session buttons as well"); the others and the watchdog
// none. Their keys start "now-": the engine draws a key once (switches.ts presses "now-pause-<lane>" as "pause-<lane>").
// Each line's buttons sit two columns after its % (the maintainer, 2026-10-20: "next to the percent, let those buttons be last elements of that row"). Every line keeps the room of the widest buttons, so the columns still line up; where it is narrow, the state is cut,
// never a button
import type { BoardData, RunnerSession } from '../model.ts'
import { onCredit } from '../apicredit.ts'
import { cloneWaitLine, rowLines, runnerRows, watchdogLine, type RunnerRow } from '../runnerrows.ts'
import { buttonsWidth, cut } from '../text.ts'
import { inside } from '../ui/Card.tsx'
import type { Press } from '../ui/Line.tsx'
import { Line } from '../ui/Line.tsx'
import { BoardCard } from '../ui/layers.tsx'
import { pauseButton, sessionButton } from './Flight.tsx'

type NowProps = { data: BoardData; width: number; onPause: () => void; onSession: (s: RunnerSession) => void; onStart: () => void }

// A runner you stopped on its own (run-queue.sh stop-bugs, ...): its row has a Start for it alone; the board's Stop has the card's
const youStopped = (r: RunnerRow, d: BoardData) => !d.stop && r.word.startsWith('stopped by you')

const room = (buttons: Press[]) => buttonsWidth(buttons.map((b) => b.label))
const here = (b: Press): Press => ({ ...b, key: 'now-' + b.key })

export function Now({ data: d, width, onPause, onSession, onStart }: NowProps) {
  const iw = inside(width)
  const rows = runnerRows(d)
  const buttons = (r: RunnerRow): Press[] => (r.lane ? [pauseButton(d, r.lane, onPause), ...sessionButton(d, r.lane, onSession),
    ...(youStopped(r, d) ? [{ key: 'start-' + r.lane, label: 'Start', onPress: onStart }] : [])].map(here) : [])
  const kept = Math.max(0, ...rows.map((r) => room(buttons(r))))
  return (
    <BoardCard key="now" width={width} title={onCredit(d) ? 'now · on the API credit' : 'now'}>
      {rowLines(rows, iw, kept).map((l, i) => {
        const own = buttons(rows[i]!)
        const blank = own.length ? 2 : 0                                        // its buttons two columns after the %
        return <Line key={'now-' + l.key} width={iw} segs={[...l.segs, ...(blank ? [{ t: ' '.repeat(blank) }] : [])]} buttons={own} />
      })}
      {d.clone_wait && <Line key="now-clone" width={iw} segs={[{ t: cut(cloneWaitLine(d.clone_wait), iw), c: 'warning' }]} />}
      <Line key="now-watchdog" width={iw} segs={watchdogLine(d)} />
    </BoardCard>
  )
}
