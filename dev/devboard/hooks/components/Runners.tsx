// The RUNNERS card, under the board's top line, across its width: the NOW card (each runner's state, Now.tsx) over the
// SETTINGS card (their session settings, SessionSettings.tsx), each as wide as it allows (the maintainer, 2026-10-13:
// "wrap em in a card, as well as" the settings, "and all of them in a card together, so one card contains two
// cards"). Its title line ends with the buttons that were the top line's (the maintainer: "and put pause/stop in the
// top right corner vis-a-vis RUNNERS label"): Pause (or Resume) and Stop; once stopped by you only Start, and while it
// stops all three (Stop again, to stop now; Start, to go on). NOW's runner lines have their own Pause and Session, the
// In flight cards' (Now.tsx). An EdgeCard: its title words have a hit layer of their
// own (a click folds it, folds.ts), the two cards theirs; its buttons take their own clicks
import type { BoardData } from '../model.ts'
import { inside } from '../ui/Card.tsx'
import { EdgeCard } from '../ui/layers.tsx'
import type { Press } from '../ui/Line.tsx'
import type { BoardActions } from './Board.tsx'
import { Now } from './Now.tsx'
import { SessionSettings } from './SessionSettings.tsx'

type On = Pick<BoardActions, 'pause' | 'stop' | 'start' | 'setting' | 'session' | 'credit' | 'cloud'>
type RunnersProps = { data: BoardData; width: number; on: On }

// The title line's buttons, by what runs: [ Pause ] [ Stop ], stopping [ Pause ] [ Stop ] [ Start ], stopped [ Start ]
export function runnerButtons(d: BoardData, on: On): Press[] {
  const pause = { key: 'pause', label: d.pause?.by === 'you' ? 'Resume' : 'Pause', onPress: on.pause }
  const stop = { key: 'stop', label: 'Stop', onPress: on.stop }
  const start = { key: 'start', label: 'Start', onPress: on.start }
  if (!d.stop) return [pause, stop]
  return d.stop.ended ? [start] : [pause, stop, start]
}

export function Runners({ data: d, width, on }: RunnersProps) {
  const iw = inside(width)
  return (
    <EdgeCard key="runners" width={width} title="runners" buttons={runnerButtons(d, on)}>
      <Now data={d} width={iw} onPause={on.pause} onSession={on.session} onStart={on.start} />
      <SessionSettings data={d} width={iw} onSet={on.setting} onCredit={on.credit} onCloud={on.cloud} />
    </EdgeCard>
  )
}
