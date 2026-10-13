// The board's first line: its name, whether the reads are live and when the last was; no buttons: Pause and Stop sit
// on the RUNNERS card's title line (Runners.tsx). No Close: the pane's own ✕ closes it (the maintainer, 2026-10-07:
// "there's already an x there, why do we need close"). While another Mac holds the lock on origin, its words in amber
// in place of what the board shows ("another Mac runs the builds: <host> since <time>"; runner/ts/originlock.ts).
// Under it, when the last read failed, why
import type { BoardData } from '../model.ts'
import type { Seg } from '../text.ts'
import { BoardLine } from '../ui/layers.tsx'

type HeaderProps = { data: BoardData | null; width: number; problem: string }

export function Header({ data, width, problem }: HeaderProps) {
  const about: Seg = data?.origin_lock ? { t: '  ' + data.origin_lock, c: 'warning' } : { t: '  what the development flow runs', d: true }
  return <BoardLine key="head" width={width}
    segs={[{ t: '◆ ', c: 'success' }, { t: 'pr-watch dev', b: true }, about]}
    right={[{ t: '●', c: problem ? 'error' : 'success' }, { t: ' live · ', c: 'inactive' }, { t: data ? data.now : '…' },
      { t: ' · every 5 s', c: 'inactive' }]} />
}

export function Problem({ width, problem }: { width: number; problem: string }) {
  return <BoardLine key="problem" width={width} segs={[{ t: '✕ ' + problem, c: 'error' }]} />
}
