// Watch: the runner's Claude session as it works, what it runs on (model · effort · workflows) and its last steps
// (live.py's lines: read, run, edit, note), read only, as lines under its In flight card. `lane` is '' for the runner,
// 'bugs' for the bug runner
import type { RunnerSession } from '../model.ts'
import { width as textWidth } from '../text.ts'
import { Line } from '../ui/Line.tsx'

export function watchLines(sessions: RunnerSession[], lane: string, width: number) {
  const s = sessions.find((r) => (r.lane || '') === lane)
  if (!s) return [<Line key={'w-' + lane + '-none'} width={width} segs={[{ t: 'No Claude session runs for it now.', d: true }]} />]
  const head = '── ' + s.label + ' session · ' + (s.how ? s.how + ' · ' : '') + s.minutes + ' min' + (s.cost != null ? ' · ' + s.cost.toFixed(2) + ' M units' : '') + ' '
  const steps = s.steps && s.steps.length ? s.steps : ['(no step yet)']
  return [
    <Line key={'w-' + lane + '-h'} width={width} segs={[{ t: head + '─'.repeat(Math.max(0, width - textWidth(head))), d: true }]} />,
    ...steps.map((t, i) => <Line key={'w-' + lane + '-' + i} width={width} segs={[{ t, c: 'inactive' }]} />),
  ]
}
