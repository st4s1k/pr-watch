// The runner's log, opened by Sessions' Log: newest first, each line's time apart, green what went well, amber what went wrong
import type { BoardData } from '../model.ts'
import { cut, pad } from '../text.ts'
import { inside } from '../ui/Card.tsx'
import { Line } from '../ui/Line.tsx'
import { BoardCard } from '../ui/layers.tsx'

const OK = /READY|ALL CHECKS PASSED|released v|pushed \w+ to main|quick checks|\w{7} (?:parses|passes test_docs)|^tests v\S+: passed/
const WARN =
  /stopping|stopped|watchdog|failed|FAIL|parked|no result line|paused|limit|does not parse|fails test_docs|already queued|: place \d+ of/

// A log line, split: its time, and its words in the tone they have
const split = (l: string) => {
  const when = (l.match(/^((?:yesterday |[A-Z][a-z]{2} |\d+ \S+ )?\d\d:\d\d) /) || ['', ''])[1] || ''
  const text = l.slice(when ? when.length + 1 : 0)
  return { when, text, tone: OK.test(text) ? 'success' as const : WARN.test(text) ? 'warning' as const : 'inactive' as const }
}

export function Log({ data: d, width }: { data: BoardData; width: number }) {
  const iw = inside(width)
  const newest = d.log?.[0] ? split(d.log[0]) : null          // folded: its title line says the newest line
  return (
    <BoardCard key="log" width={width} title="Runner log" status={newest ? [{ t: newest.when + ' ' + newest.text, c: newest.tone }] : []}>
      <Line key="log-about" width={iw} segs={[{ t: 'newest first · queue.log', d: true }]} />
      {(d.log || []).map((l, i) => {
        const { when, text, tone } = split(l)
        return <Line key={'l' + i} width={iw} segs={[{ t: pad(when, 5) + '  ', d: true }, { t: cut(text, 400), c: tone }]} />
      })}
    </BoardCard>
  )
}
