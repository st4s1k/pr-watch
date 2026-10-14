// Sessions, folded to its title line at first (a click on it opens it: folds.ts): the runners' own Claude sessions
// (a click on one's name, lit under the pointer, follows it in a window of its own: register.tsx openSession; End on
// each, after a question) and your pr-watch sessions, busy first; the installed PR Watch's own sessions are no
// development and are not here. Its title line holds Log, which opens and closes the runner's log under it
import type { BoardData, OtherSession, RunnerSession } from '../model.ts'
import { span, type Seg } from '../text.ts'
import { Eyebrow, inside, shut } from '../ui/Card.tsx'
import { drawing } from '../ui/context.ts'
import { Line, type Press } from '../ui/Line.tsx'
import { BoardCard } from '../ui/layers.tsx'
import { busyDot } from '../ui/segs.ts'

type SessionsProps = { data: BoardData; width: number; wide: boolean; onLog: () => void; onEnd: (s: RunnerSession) => void
  onOpen: (s: RunnerSession) => void }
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
  return session('s-' + s.pid, w, { name: (s.lane === 'bugs' ? 'bug ' : s.lane === 'tools' ? 'tools ' : '') + s.label + ' · pid ' + s.pid, state: 'busy', minutes: s.minutes,
    folder: s.cost != null ? s.cost.toFixed(2) + ' M units so far' : '' }, true, [{ key: 'end-' + s.pid, label: 'End', onPress: () => onEnd(s) }],
  { key: 'open-' + s.pid, label: '', onPress: () => onOpen(s) })
}

export function Sessions({ data: d, width, wide, onLog, onEnd, onOpen }: SessionsProps) {
  const iw = inside(width)
  const s = d.sessions || { runner: [], other: [] }
  const count = (state: string) => s.other.filter((o) => o.state === state).length   // the runners are busy too ("also 0 busy" beside two)
  const rest = s.other.length - count('busy') - count('idle')
  const head = <Eyebrow key="ses-h" width={iw} title="Sessions"
    extra={s.runner.length + count('busy') + ' busy · ' + count('idle') + ' idle' + (rest ? ' · ' + rest + ' blocked' : '') + ' · runner ' + s.runner.length}
    buttons={[{ key: 'log', label: 'Log', onPress: onLog }]} fold="sessions" />
  if (shut('sessions')) return <BoardCard key="sessions" width={width} head={head} />
  const { Box } = drawing().el
  const gw = wide ? Math.floor((iw - 2) / 2) : iw
  const others = [...s.other].sort((a: OtherSession, b: OtherSession) => (ORDER[a.state] ?? 1) - (ORDER[b.state] ?? 1) || a.minutes - b.minutes)
  const shown = others.slice(0, SHOWN)
  const idle = d.testing ? 'The suite runs without a Claude session.' : d.tests_job && d.tests_job.state === 'running'
    ? 'The tests job runs without a Claude session.' : 'No runner session now.'
  return (
    <BoardCard key="sessions" width={width} head={head}>
      <Box key="groups" flexDirection={wide ? 'row' : 'column'} columnGap={wide ? 2 : undefined}>
        <Group key="g-runner" width={gw} title="Runners" count={s.runner.length} empty={idle} rows={s.runner.flatMap((r) => runnerRows(r, gw, onEnd, onOpen))} />
        <Group key="g-yours" width={gw} title="Your pr-watch sessions" count={s.other.length} empty="None open." rows={[
          ...shown.flatMap((o) => session('s-' + (o.pid || o.name), gw, o)),
          ...(others.length > shown.length ? [<Line key="more" width={gw} segs={[{ t: (others.length - shown.length) + ' more', d: true }]} />] : []),
          ...(s.elsewhere ? [<Line key="elsewhere" width={gw}
            segs={[{ t: '+ ' + s.elsewhere + ' other Claude session' + (s.elsewhere > 1 ? 's' : '') + ' on this Mac', d: true }]} />] : []),
        ]} />
      </Box>
    </BoardCard>
  )
}
