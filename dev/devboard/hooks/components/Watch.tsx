// Watch: a runner's Claude session as it works, read only, a card of its own: whose and which session, what it runs on
// (model · effort · workflows), its minutes and cost, then its last steps (live.py's lines: read, run, edit, note).
// Opened by Watch on its In flight card, closed by it again; wide, under the two top columns across the full width
// (both open: side by side); narrow, under its In flight card. A click on its title line folds it (folds.ts). `lane`
// is '' for the runner, 'bugs' for the bug runner, 'testfix' for the tests runner
import type { RunnerSession } from '../model.ts'
import { inside } from '../ui/Card.tsx'
import { Line } from '../ui/Line.tsx'
import { BoardCard } from '../ui/layers.tsx'

type WatchProps = { sessions: RunnerSession[]; lane: '' | 'bugs' | 'testfix'; width: number }

const WHOSE = { '': 'runner', bugs: 'bug runner', testfix: 'tests runner' }

// What the session is, in a few words: "build session · opus · xhigh · workflows off · 12 min · 1.40 M units". Its
// .how starts with its stage (plan, build, retry): said once when it is the label's, else after it ("build session ·
// retry · opus · high …")
const about = (s: RunnerSession) =>
  s.label + ' session · ' + (s.how ? s.how.replace(new RegExp('^' + s.label + ' · '), '') + ' · ' : '') + s.minutes + ' min' + (s.cost != null ? ' · ' + s.cost.toFixed(2) + ' M units' : '')

const NONE = 'no Claude session runs for it now'

export function Watch({ sessions, lane, width }: WatchProps) {
  const iw = inside(width)
  const s = sessions.find((r) => (r.lane || '') === lane)
  const id = 'w-' + lane
  const card = 'watch-card' + (lane ? '-' + lane : '')
  const steps = s ? (s.steps && s.steps.length ? s.steps : ['(no step yet)']) : []
  return (
    <BoardCard key={card} width={width} title={'Watch · ' + WHOSE[lane]} status={[{ t: s ? about(s) : NONE, d: true }]}>
      <Line key={id + '-about'} width={iw} segs={[{ t: s ? about(s) : NONE, d: true }]} />
      {steps.map((t, i) => <Line key={id + '-' + i} width={iw} segs={[{ t, c: 'inactive' }]} />)}
    </BoardCard>
  )
}
