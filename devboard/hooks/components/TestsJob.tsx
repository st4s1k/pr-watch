// The tests job: the full suite on each release tag, beside the builds (run-queue.sh tests). Running: the tag, its
// minutes against the last full suite's, a bar; done: passed, or failed with the tests it queued as bug items.
// Idle, its last result; not running, amber. A run that failed has Log: its suite log in a pane of its own
import type { TestsJob as Job } from '../model.ts'
import { plural, shortTest, type TextSeg } from '../text.ts'
import { Eyebrow, inside } from '../ui/Card.tsx'
import { Line } from '../ui/Line.tsx'
import { BoardCard } from '../ui/layers.tsx'
import { spinner } from '../ui/segs.ts'
import { Journey } from './Flight.tsx'

type TestsJobProps = { job?: Job | null; width: number; grow?: boolean; onLog?: () => void }

// Log, on a card whose last run failed
const logButton = (j: Job, onLog?: () => void) => (j.result === 'failed' && onLog ? [{ key: 't-log', label: 'Log', onPress: onLog }] : undefined)

// The last run's result: passed with its tests and flaky ones; failed with what it queued as bug items
function result(j: Job, iw: number) {
  const took = [j.minutes != null ? j.minutes + ' min' : '', j.at].filter(Boolean).join(' · ')
  const right: TextSeg[] | undefined = took ? [{ t: took, c: 'inactive' }] : undefined
  if (j.result === 'passed') {
    const more = [j.tests ? j.tests + ' tests' : '', j.flaky ? plural(j.flaky, 'flaky test') + ', in flaky.log' : ''].filter(Boolean)
    return [<Line key="t-r" width={iw} right={right} segs={[{ t: '✓', c: 'success', b: true }, { t: ' ' + j.tag + ' passed', c: 'success', b: true }]} />,
      ...(more.length ? [<Line key="t-r2" width={iw} segs={[{ t: more.join(' · '), ...(j.flaky ? { c: 'warning' as const } : { d: true }) }]} />] : [])]
  }
  if (j.result !== 'failed') return []
  const n = j.failed.length
  const inQueue = j.failed.filter((f) => f.queued || f.already).length      // queued now, or by an earlier release
  const what = !n ? 'nothing named · see the suite log' : n + ' failed → ' + plural(inQueue, 'bug item') + ' queued'
  const shown = j.failed.slice(0, 3)
  return [<Line key="t-r" width={iw} right={right} segs={[{ t: '✕', c: 'error', b: true }, { t: ' ' + j.tag + ' failed', c: 'error', b: true }]} />,
    <Line key="t-r2" width={iw} segs={[{ t: what, c: 'error' }]} />,
    ...shown.map((f, i) => <Line key={'t-f' + i} width={iw} segs={[{ t: '  ' + shortTest(f.test), d: true }]}
      right={f.queued || f.already ? [{ t: f.queued ? 'queued' : 'already queued', c: 'inactive' }] : undefined} />),
    ...(n > shown.length ? [<Line key="t-more" width={iw} segs={[{ t: '  + ' + (n - shown.length) + ' more', d: true }]} />] : [])]
}

function Running({ job: j, width, grow }: TestsJobProps & { job: Job }) {
  const iw = inside(width)
  const status: TextSeg[] = j.rerunning ? [{ t: 'rerunning ' + plural(j.rerunning, 'failed test') + ' alone', c: 'warning' }]
    : j.failing_now ? [{ t: j.failing_now + ' failed so far, rerun later', c: 'error' }]
      : [{ t: [j.ends ? 'ends ~' + j.ends : '', j.tests ? '~' + j.tests + ' tests' : ''].filter(Boolean).join(' · '), d: true }]
  return (
    <BoardCard key="tests" width={width} grow={grow}>
      <Eyebrow key="t-h" width={iw} title="Tests job" extra="the full suite on each release" />
      <Line key="t-run" width={iw} segs={[spinner('spin-job'), { t: ' ' + j.tag, b: true }, { t: '  running', c: 'inactive' }]}
        right={j.minutes != null ? [{ t: String(j.minutes), b: true }, { t: j.expected ? ' of ~' + j.expected + ' min' : ' min', c: 'inactive' }] : undefined} />
      <Journey key="job-bar" stages={[{ state: 'running', fraction: j.fraction || 0, weight: 1 }]} width={iw} />
      <Line key="t-x" width={iw} segs={status} right={j.next ? [{ t: j.next + ' waits', c: 'inactive' }] : undefined} />
    </BoardCard>
  )
}

export function TestsJob({ job: j, width, grow, onLog }: TestsJobProps) {
  const iw = inside(width)
  if (!j) {
    return (
      <BoardCard key="tests" width={width} grow={grow}>
        <Eyebrow key="t-h" width={iw} title="Tests job" extra="the full suite on each release" />
        <Line key="t-none" width={iw} segs={[{ t: 'progress.py says nothing of it yet', d: true }]} />
      </BoardCard>
    )
  }
  if (j.state === 'running') return <Running job={j} width={width} grow={grow} />
  const done = result(j, iw)
  if (j.state === 'off') {
    return (
      <BoardCard key="tests" width={width} grow={grow} edge="warning">
        <Eyebrow key="t-h" width={iw} title="Tests job" extra="not running" tone="warning" buttons={logButton(j, onLog)} />
        <Line key="t-off" width={iw} segs={[{ t: 'New releases go untested.', c: 'warning' }]} />
        <Line key="t-start" width={iw} segs={[{ t: 'run-queue.sh start' }, { t: ' starts it.', c: 'inactive' }]} />
        {j.stopped ? <Line key="t-stop" width={iw} segs={[{ t: 'It stopped during ' + j.tag + '.', d: true }]} /> : null}
        {done}
      </BoardCard>
    )
  }
  const paused = j.state === 'paused'
  return (
    <BoardCard key="tests" width={width} grow={grow}>
      <Eyebrow key="t-h" width={iw} title="Tests job" tone={paused ? 'warning' : 'inactive'} buttons={logButton(j, onLog)}
        extra={j.state === 'idle' ? 'waits for the next release' : paused ? 'paused: ' + j.tag + ' waits for Resume' : 'the full suite on each release'} />
      {done.length ? done : <Line key="t-none" width={iw} segs={[{ t: 'Nothing tested yet.', d: true }]} />}
      {j.next ? <Line key="t-next" width={iw} segs={[{ t: j.next + ' waits', c: 'inactive' }]} /> : null}
    </BoardCard>
  )
}
