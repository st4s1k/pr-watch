// The tests job: on each release tag, beside the builds, the tests of its changed files; once a night the full suite
// (run-queue.sh tests). Its title line says which kind ran ("changed: 212 tests", "nightly: full suite"). Running: the
// tag, its minutes (a full suite's against the last full suite's, with a bar); done: passed, or failed with the tests
// it queued as bug items. Idle, its last result; not running, amber. A run that failed has Log: its suite log in a
// pane of its own. Pause beside its title (the maintainer, 2026-10-15: "build the pause button and pause it for
// tonight"; switches.ts runs it): the suite running now ends and none starts until Resume, which tests the newest
// release
import type { BoardData, TestsJob as Job, Tone } from '../model.ts'
import { kindWords } from '../reader/testsjob.ts'
import { plural, segsWidth, shortTest, type Seg, type TextSeg } from '../text.ts'
import { inside } from '../ui/Card.tsx'
import { Line, type Press } from '../ui/Line.tsx'
import { BoardCard } from '../ui/layers.tsx'
import { NOT_READ, spinner } from '../ui/segs.ts'
import { Journey, pausedSince, pauseButton } from './Flight.tsx'

type TestsJobProps = { data: BoardData; width: number; onLog?: () => void; onPause: () => void; onStart: () => void }

// Pause (Resume while you paused it), then Log on a card whose last run failed; Start instead of Pause while it does
// not run (the maintainer, 2026-10-15: "why didn't you just pause it, instead of stopping it, this way I could restart
// it with a button")
const buttons = ({ data: d, onLog, onPause, onStart }: TestsJobProps, j?: Job | null): Press[] =>
  [j?.state === 'off' ? { key: 'start-tests', label: 'Start', onPress: onStart } : pauseButton(d, 'tests', onPause),
    ...(j?.result === 'failed' && onLog ? [{ key: 't-log', label: 'Log', onPress: onLog }] : [])]

const WHAT = 'each release'                         // what it tests, before it ran once

// What it says of itself: which kind ran, why it does not run; the first line of its body (open)
function extraOf(d: BoardData, j?: Job | null): { t: string; c: Tone } {
  if (!j) return { t: WHAT, c: 'inactive' }
  if (j.state === 'running') return { t: kindWords(j), c: 'inactive' }
  if (j.state === 'off') return { t: 'not running', c: 'warning' }
  if (j.state === 'paused') return { t: 'paused: ' + j.tag + ' waits for Resume', c: 'warning' }
  if (d.lane_pauses?.tests) return { t: 'paused', c: 'warning' }
  return { t: j.state === 'idle' ? 'waits for a release' : j.result ? kindWords(j) : WHAT, c: 'inactive' }
}

// Its title line while folded: running, "⠋ v1.72.3 · 10 of ~38 min · ends ~11:43"; not running or paused, amber; the last
// result, "✓ v1.72.2 passed", "✕ v1.72.3 failed · 2 failed"; else what it tests
export function testsStatus(d: BoardData, j?: Job | null): Seg[] {
  if (!j) return [{ t: WHAT, d: true }]
  if (j.state === 'running') {
    const took = j.minutes != null ? j.minutes + (j.expected ? ' of ~' + j.expected + ' min' : ' min') : ''
    return [spinner('tests-status-spin'), { t: ' ' + [j.tag, took, j.ends ? 'ends ~' + j.ends : ''].filter(Boolean).join(' · ') }]
  }
  const extra = extraOf(d, j)
  if (extra.c === 'warning') return [{ t: extra.t, c: 'warning' }]
  if (j.result === 'passed') return [{ t: '✓ ' + j.tag + ' passed', c: 'success' }]
  if (j.result === 'failed') return [{ t: '✕ ' + j.tag + (j.failed.length ? ' · ' + j.failed.length + ' failed' : ' failed'), c: 'error' }]
  return [{ t: extra.t, d: true }]
}

const card = (p: TestsJobProps, j?: Job | null) => ({ title: 'Tests job', status: testsStatus(p.data, j), buttons: buttons(p, j) })
const extraLine = (d: BoardData, iw: number, j?: Job | null) => {
  const x = extraOf(d, j)
  return <Line key="t-extra" width={iw} segs={[{ t: x.t, c: x.c }]} />
}

// Paused by you: "‖ Paused by you since 03:18 · tests the newest release at Resume"; on two lines on a card too narrow
function ownPause(d: BoardData, iw: number) {
  const since = d.lane_pauses?.tests
  if (!since) return []
  const one = [...pausedSince(since), { t: ' · tests the newest release at Resume', c: 'inactive' as const }]
  if (segsWidth(one) <= iw) return [<Line key="t-paused" width={iw} segs={one} />]
  return [<Line key="t-paused" width={iw} segs={pausedSince(since)} />,
    <Line key="t-resume" width={iw} segs={[{ t: 'Resume tests the newest release.', c: 'inactive' }]} />]
}

// The last run's result: passed with its tests and flaky ones; failed with what it queued as bug items
function result(j: Job, iw: number) {
  const took = [j.minutes != null ? j.minutes + ' min' : '', j.at].filter(Boolean).join(' · ')
  const right: TextSeg[] | undefined = took ? [{ t: took, c: 'inactive' }] : undefined
  if (j.result === 'passed') {
    const more = [j.tests && j.kind !== 'changed' ? j.tests + ' tests' : '', j.flaky ? plural(j.flaky, 'flaky test') + ', in flaky.log' : ''].filter(Boolean)
    return [<Line key="t-r" width={iw} right={right} segs={[{ t: '✓', c: 'success', b: true }, { t: ' ' + j.tag + ' passed', c: 'success', b: true }]} />,
      ...(more.length ? [<Line key="t-r2" width={iw} segs={[{ t: more.join(' · '), ...(j.flaky ? { c: 'warning' as const } : { d: true }) }]} />] : [])]
  }
  if (j.result !== 'failed') return []
  const n = j.failed.length
  const inQueue = j.failed.filter((f) => f.queued || f.already).length      // queued now, or by an earlier release
  const what = !n ? 'nothing named · see the suite log' : n + ' failed · ' + plural(inQueue, 'bug item') + ' queued'
  const shown = j.failed.slice(0, 3)
  return [<Line key="t-r" width={iw} right={right} segs={[{ t: '✕', c: 'error', b: true }, { t: ' ' + j.tag + ' failed', c: 'error', b: true }]} />,
    <Line key="t-r2" width={iw} segs={[{ t: what, c: 'error' }]} />,
    ...shown.map((f, i) => <Line key={'t-f' + i} width={iw} segs={[{ t: '  ' + shortTest(f.test), d: true }]}
      right={f.queued || f.already ? [{ t: f.queued ? 'queued' : 'already queued', c: 'inactive' }] : undefined} />),
    ...(n > shown.length ? [<Line key="t-more" width={iw} segs={[{ t: '  + ' + (n - shown.length) + ' more', d: true }]} />] : [])]
}

function Running(p: TestsJobProps & { job: Job }) {
  const { job: j, width } = p
  const iw = inside(width)
  const status: TextSeg[] = j.rerunning ? [{ t: 'rerunning ' + plural(j.rerunning, 'failed test') + ', 4 at a time', c: 'warning' }]
    : j.failing_now ? [{ t: j.failing_now + ' failed so far, rerun later', c: 'error' }]
      : [{ t: [j.ends ? 'ends ~' + j.ends : '', j.tests ? '~' + j.tests + ' tests' : ''].filter(Boolean).join(' · '), d: true }]
  return (
    <BoardCard key="tests" width={width} {...card(p, j)}>
      {extraLine(p.data, iw, j)}
      {ownPause(p.data, iw)}
      <Line key="t-run" width={iw} segs={[spinner('spin-job'), { t: ' ' + j.tag, b: true }, { t: '  running', c: 'inactive' }]}
        right={j.minutes != null ? [{ t: String(j.minutes), b: true }, { t: j.expected ? ' of ~' + j.expected + ' min' : ' min', c: 'inactive' }] : undefined} />
      {j.kind === 'changed' ? null : <Journey key="job-bar" stages={[{ state: 'running', fraction: j.fraction || 0, weight: 1 }]} width={iw} />}
      <Line key="t-x" width={iw} segs={status} right={j.next ? [{ t: j.next + ' waits', c: 'inactive' }] : undefined} />
    </BoardCard>
  )
}

export function TestsJob(p: TestsJobProps) {
  const { data: d, width } = p
  const j = d.tests_job
  const iw = inside(width)
  if (!j) {
    return (
      <BoardCard key="tests" width={width} {...card(p)}>
        {extraLine(d, iw)}
        {ownPause(d, iw)}
        <Line key="t-none" width={iw} segs={[NOT_READ]} />
      </BoardCard>
    )
  }
  if (j.state === 'running') return <Running {...p} job={j} />
  const done = result(j, iw)
  if (j.state === 'off') {
    return (
      <BoardCard key="tests" width={width} edge="warning" {...card(p, j)}>
        {extraLine(d, iw, j)}
        {ownPause(d, iw)}
        <Line key="t-off" width={iw} segs={[{ t: 'New releases go untested.', c: 'warning' }]} />
        {j.stopped ? <Line key="t-stop" width={iw} segs={[{ t: 'It stopped during ' + j.tag + '.', d: true }]} /> : null}
        {done}
      </BoardCard>
    )
  }
  return (
    <BoardCard key="tests" width={width} {...card(p, j)}>
      {extraLine(d, iw, j)}
      {ownPause(d, iw)}
      {done.length ? done : <Line key="t-none" width={iw} segs={[{ t: 'Nothing tested yet.', d: true }]} />}
      {j.next ? <Line key="t-next" width={iw} segs={[{ t: j.next + ' waits', c: 'inactive' }]} /> : null}
    </BoardCard>
  )
}
