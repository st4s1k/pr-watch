// The runner's log, opened by Sessions' Log: newest first, each line's time apart, green what went well, amber what went wrong
import type { BoardData } from '../model.ts'
import { cut, pad } from '../text.ts'
import { Eyebrow, inside } from '../ui/Card.tsx'
import { Line } from '../ui/Line.tsx'
import { BoardCard } from '../ui/layers.tsx'

const OK = /READY|ALL CHECKS PASSED|released v|pushed \w+ to main|quick checks|\w{7} (?:parses|passes test_docs)|^tests v\S+: passed/
const WARN =
  /stopping|stopped|watchdog|failed|FAIL|parked|no result line|paused|limit|does not parse|fails test_docs|already queued|: place \d+ of/

export function Log({ data: d, width }: { data: BoardData; width: number }) {
  const iw = inside(width)
  return (
    <BoardCard key="log" width={width} head={<Eyebrow key="log-h" width={iw} title="Runner log" extra="newest first · queue.log" fold="log" />}>
      {(d.log || []).map((l, i) => {
        const when = (l.match(/^((?:yesterday |[A-Z][a-z]{2} |\d+ \S+ )?\d\d:\d\d) /) || ['', ''])[1] || ''
        const text = l.slice(when ? when.length + 1 : 0)
        return <Line key={'l' + i} width={iw} segs={[{ t: pad(when, 5) + '  ', d: true },
          { t: cut(text, 400), c: OK.test(text) ? 'success' : WARN.test(text) ? 'warning' : 'inactive' }]} />
      })}
    </BoardCard>
  )
}
