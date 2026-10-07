// The board's first line: its name, whether the reads are live and when the last was, and Pause or Resume. No Close:
// the pane's own ✕ closes it (the maintainer, 2026-10-07: "there's already an x there, why do we need close").
// Under it, when the last read failed, why
import type { BoardData } from '../model.ts'
import { BoardLine } from '../ui/layers.tsx'

type HeaderProps = { data: BoardData | null; width: number; problem: string; onPause: () => void }

export function Header({ data, width, problem, onPause }: HeaderProps) {
  const pause = data ? [{ key: 'pause', label: data.pause?.by === 'you' ? 'Resume' : 'Pause', onPress: onPause }] : []
  return <BoardLine key="head" width={width}
    segs={[{ t: '◆ ', c: 'success' }, { t: 'pr-watch dev', b: true }, { t: '  what the development flow runs', d: true }]}
    right={[{ t: '●', c: problem ? 'error' : 'success' }, { t: ' live · ', c: 'inactive' }, { t: data ? data.now : '…' },
      { t: ' · every 5 s', c: 'inactive' }]}
    buttons={pause} />
}

export function Problem({ width, problem }: { width: number; problem: string }) {
  return <BoardLine key="problem" width={width} segs={[{ t: '✕ ' + problem, c: 'error' }]} />
}
