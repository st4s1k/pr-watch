// The board's first line: its name, whether the reads are live and when the last was, and its buttons: Pause (or
// Resume) and Stop; once stopped by you only Start, and while it stops all three (Stop again, to stop now; Start, to
// go on). No Close: the pane's own ✕ closes it (the maintainer, 2026-10-07: "there's already an x there, why do we
// need close"). While another Mac holds the lock on origin, its words in amber in place of what the board shows
// ("another Mac runs the builds: <host> since <time>"; runner/ts/originlock.ts). Under it, when the last read failed,
// why
import type { BoardData } from '../model.ts'
import type { Seg } from '../text.ts'
import { BoardLine } from '../ui/layers.tsx'
import type { BoardActions } from './Board.tsx'

type HeaderProps = { data: BoardData | null; width: number; problem: string; on: Pick<BoardActions, 'pause' | 'stop' | 'start'> }

// The top line's buttons, by what runs: [ Pause ] [ Stop ], stopping [ Pause ] [ Stop ] [ Start ], stopped [ Start ]
export function headerButtons(d: BoardData | null, on: HeaderProps['on']) {
  if (!d) return []
  const pause = { key: 'pause', label: d.pause?.by === 'you' ? 'Resume' : 'Pause', onPress: on.pause }
  const stop = { key: 'stop', label: 'Stop', onPress: on.stop }
  const start = { key: 'start', label: 'Start', onPress: on.start }
  if (!d.stop) return [pause, stop]
  return d.stop.ended ? [start] : [pause, stop, start]
}

export function Header({ data, width, problem, on }: HeaderProps) {
  const about: Seg = data?.origin_lock ? { t: '  ' + data.origin_lock, c: 'warning' } : { t: '  what the development flow runs', d: true }
  return <BoardLine key="head" width={width}
    segs={[{ t: '◆ ', c: 'success' }, { t: 'pr-watch dev', b: true }, about]}
    right={[{ t: '●', c: problem ? 'error' : 'success' }, { t: ' live · ', c: 'inactive' }, { t: data ? data.now : '…' },
      { t: ' · every 5 s', c: 'inactive' }]}
    buttons={headerButtons(data, on)} />
}

export function Problem({ width, problem }: { width: number; problem: string }) {
  return <BoardLine key="problem" width={width} segs={[{ t: '✕ ' + problem, c: 'error' }]} />
}
