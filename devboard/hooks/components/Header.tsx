// The board's first line: its name, whether the reads are live and when the last was, Pause or Resume, and Close.
// Under it, when the last read failed, why
import type { BoardData } from '../model.ts'
import { BoardLine } from '../ui/layers.tsx'

type HeaderProps = { data: BoardData | null; width: number; problem: string; onPause: () => void; onClose: () => void }

export function Header({ data, width, problem, onPause, onClose }: HeaderProps) {
  const pause = data ? [{ key: 'pause', label: data.pause?.by === 'you' ? 'Resume' : 'Pause', onPress: onPause }] : []
  return <BoardLine key="head" width={width}
    segs={[{ t: '◆ ', c: 'success' }, { t: 'pr-watch dev', b: true }, { t: '  what the development flow runs', d: true }]}
    right={[{ t: '●', c: problem ? 'error' : 'success' }, { t: ' live · ', c: 'inactive' }, { t: data ? data.now : '…' },
      { t: ' · every 5 s', c: 'inactive' }]}
    buttons={[...pause, { key: 'close', label: 'Close', onPress: onClose }]} />
}

export function Problem({ width, problem }: { width: number; problem: string }) {
  return <BoardLine key="problem" width={width} segs={[{ t: '✕ ' + problem, c: 'error' }]} />
}
