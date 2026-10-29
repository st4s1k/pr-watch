// Sessions, folded to its title line at first (a click on it opens it: folds.ts): the runners' own Claude sessions
// and your pr-watch sessions, busy first, then a blue › line that opens the other Claude sessions on this Mac (the
// installed PR Watch's reviews among them: no development, so apart). A click on any session's name, lit under the
// pointer, follows it in a window of its own (register.tsx openSession); End on each asks first (a runner's:
// register.tsx endSession; yours and the others: sessionsio.ts). A name Claude Code made up shows the first words of
// the session's first request (reader/firstask.ts). Its title line holds Clean up, while one of your sessions is
// idle and was not named by hand (cleanup.ts), and Log, which opens and closes the runner's log under it
import { cleanable } from '../cleanup.ts'
import { AWAY, folded } from '../folds.ts'
import type { BoardData, Followed, OtherSession, RunnerSession } from '../model.ts'
import { hex } from '../palette.ts'
import { span, type Seg, type TextSeg } from '../text.ts'
import { inside } from '../ui/Card.tsx'
import { drawing } from '../ui/context.ts'
import { Line, type Press } from '../ui/Line.tsx'
import { BoardCard } from '../ui/layers.tsx'
import { busyDot } from '../ui/segs.ts'

type SessionsProps = { data: BoardData; width: number; wide: boolean; onLog: () => void; onEnd: (s: RunnerSession) => void
  onOpen: (s: Followed) => void; onPress: () => void }
type Row = { name: string; state: string; minutes?: number; detail?: string; folder?: string }

// One session: its dot (a busy one pulses), its name (`link`: a plain Button that opens it), its state and age; under
// it what it waits for, else its folder
function session(key: string, w: number, s: Row, bold = false, buttons?: Press[], link?: Press) {
  const dot: Seg = s.state === 'busy' ? busyDot('dot-' + key)
    : { t: '●', ...(s.state === 'idle' ? { d: true } : s.state === 'running' ? { c: 'success' as const } : { c: 'warning' as const }) }
  const age = s.minutes != null ? ' · ' + span(s.minutes) : ''
  return [<Line key={key} width={w} buttons={buttons} link={link && { ...link, label: s.name }}
    segs={link ? [dot, { t: ' ' }] : [dot, { t: ' ' + s.name, ...(bold ? { b: true } : {}) }]}
    right={s.state || age ? [{ t: (s.state || '') + age, c: 'inactive' }] : undefined} />,
    ...(s.detail || s.folder ? [<Line key={key + '-f'} width={w} segs={[{ t: '  ' + (s.detail || s.folder), d: true }]} />] : [])]
}

function Group({ key, width, title, count, rows, empty }: { key: string; width: number; title: string; count: number; rows: JSX.Element[]; empty: string }) {
  const { Box } = drawing().el
  return (
    <Box key={key} flexDirection="column" width={width}>
      <Line key={key + '-h'} width={width} segs={[{ t: title, b: true, c: 'inactive' }, { t: '  ' + count, d: true }]} />
      {rows.length ? rows : <Line key={key + '-e'} width={width} segs={[{ t: empty, d: true }]} />}
    </Box>
  )
}

const ORDER: Record<string, number> = { busy: 0, blocked: 1, idle: 2 }
const SHOWN = 8

function runnerRows(s: RunnerSession, w: number, onEnd: SessionsProps['onEnd'], onOpen: SessionsProps['onOpen']) {
  return session('s-' + s.pid, w, { name: ({ bugs: 'bug ', testfix: 'tests ', tools: 'tools ', rust: 'rust ' }[s.lane ?? ''] ?? '') + s.label + ' · pid ' + s.pid, state: 'busy', minutes: s.minutes,
    folder: s.cost != null ? s.cost.toFixed(2) + ' M units so far' : '' }, true, [{ key: 'end-' + s.pid, label: 'End', onPress: () => onEnd(s) }],
  { key: 'open-' + s.pid, label: '', onPress: () => onOpen(s) })
}

// One of your sessions or one elsewhere: its name opens it, End ends it (sessionsio.ts asks first)
function otherRows(o: OtherSession, w: number, onOpen: SessionsProps['onOpen'], onPress: () => void) {
  if (!o.pid) return session('s-' + o.name, w, o)
  return session('s-' + o.pid, w, o, false, o.sid ? [{ key: 'end-o-' + o.pid, label: 'End', onPress }] : undefined,
    { key: 'open-o-' + o.pid, label: '', onPress: () => onOpen({ pid: o.pid, label: o.name }) })
}

// The blue › line: the other Claude sessions on this Mac, listed under it once it is pressed
function awayRows(s: { away?: OtherSession[]; elsewhere?: number }, w: number, onOpen: SessionsProps['onOpen'], onPress: () => void) {
  const n = s.away?.length ?? s.elsewhere ?? 0
  if (!n) return []
  const { palette } = drawing()
  const words = n + ' other Claude session' + (n > 1 ? 's' : '') + ' on this Mac'
  const shut = folded(drawing().folds ?? {}, AWAY)                    // its own fold, opened by this line
  const line = <Line key="away" width={w} segs={[{ t: shut ? '›' : '▾', c: hex(palette.blue) }, { t: ' ' }]}
    link={{ key: 'away', label: words, onPress }} />
  return [line, ...(shut ? [] : sorted(s.away || []).flatMap((o) => otherRows(o, w, onOpen, onPress)))]
}

const sorted = (list: OtherSession[]) => [...list].sort((a, b) => (ORDER[a.state] ?? 1) - (ORDER[b.state] ?? 1) || a.minutes - b.minutes)

// Its title line while folded: "2 busy · 1 idle · 1 blocked: <name>" (the runners are busy too)
export function sessionsStatus(s: NonNullable<BoardData['sessions']>): TextSeg[] {
  const count = (state: string) => s.other.filter((o) => o.state === state).length
  const blocked = s.other.filter((o) => o.state !== 'busy' && o.state !== 'idle')
  return [{ t: s.runner.length + count('busy') + ' busy', c: 'success' }, { t: ' · ' + count('idle') + ' idle', d: true },
    ...(blocked.length ? [{ t: ' · ' + blocked.length + ' blocked: ' + blocked[0]!.name, c: 'warning' as const }] : [])]
}

export function Sessions({ data: d, width, wide, onLog, onEnd, onOpen, onPress }: SessionsProps) {
  const iw = inside(width)
  const s = d.sessions || { runner: [], other: [] }
  const buttons = [...(cleanable(s).length ? [{ key: 'cleanup', label: 'Clean up', onPress }] : []), { key: 'log', label: 'Log', onPress: onLog }]
  const { Box } = drawing().el
  const gw = wide ? Math.floor((iw - 2) / 2) : iw
  const others = sorted(s.other)
  const shown = others.slice(0, SHOWN)
  const idle = d.testing ? 'The suite runs without a Claude session.' : d.tests_job && d.tests_job.state === 'running'
    ? 'The tests job runs without a Claude session.' : 'No runner session now.'
  return (
    <BoardCard key="sessions" width={width} title="Sessions" status={sessionsStatus(s)} buttons={buttons}>
      <Box key="groups" flexDirection={wide ? 'row' : 'column'} columnGap={wide ? 2 : undefined}>
        <Group key="g-runner" width={gw} title="Runners" count={s.runner.length} empty={idle} rows={s.runner.flatMap((r) => runnerRows(r, gw, onEnd, onOpen))} />
        <Group key="g-yours" width={gw} title="Your pr-watch sessions" count={s.other.length} empty="None open." rows={[
          ...shown.flatMap((o) => otherRows(o, gw, onOpen, onPress)),
          ...(others.length > shown.length ? [<Line key="more" width={gw} segs={[{ t: (others.length - shown.length) + ' more', d: true }]} />] : []),
          ...awayRows(s, gw, onOpen, onPress),
        ]} />
      </Box>
    </BoardCard>
  )
}
