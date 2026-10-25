// The tests job (run-queue.sh tests, tmux pr-watch-tests: on each new release tag, beside the builds, the tests of its
// changed files; once a night the full suite) from its state file tests-job.json and its lines in queue.log. Pure: the
// caller reads the files and the processes. Its lines: "tests vX: the full suite, the night's run, beside the builds"
// or "tests vX: the changed files' tests (N files since vW), beside the builds", the run's own "  suite <sha7>: ..." (the
// full suite) or "  changed tests <sha7>: ..." (passed with "· N min", or "(N min): failed <classes> - rerunning N, 4
// at a time · Ran N tests", the failed tests as "    FAIL <test>: <error>", "  rerun passed: flakes under load" with "
// flaky <test>: ..." or "  rerun failed too"; "  changed tests <sha7>: no test covers the changed files"), then "tests
// vX: passed", or per failing test "  tests vX: <test>: place N of M: ..." (queued as an S · bug item) or "  tests vX:
// <test> already queued", or "tests vX: failed; vY is out already: ..." (vY's run queues them). "tests vX: no checkout,
// trying again: ..." comes with no run of its own: it ends one left open (a job killed mid-suite), since none runs
// then; so does "tests: paused by you: ..." (its own Pause ends the suite) and "tests vX: yielded: ..." (a ticket session
// waits for the Mac: the suite stopped, the release runs again after). The builds' own lines interleave with them;
// parse() names the job's, so the items' history reads apart. Only the full suite's lines give the time a full suite
// takes and its tests.
import type { TestsJob } from '../model.ts'
import { testsJobFile } from '../statefiles.ts'
import { shortTest } from '../text.ts'
import { hm, iso, plusMinutes, stamp, when } from './clock.ts'

const START = /^tests (v\S+): the (full suite|changed files' tests)/
const PASSED = /^tests (v\S+): passed/
const FAILED = /^tests (v\S+): failed/            // a newer release queues its failures
const NO_CHECKOUT = /^tests (v\S+): no checkout/
const PAUSED = /^tests: paused by you/            // its own Pause: the suite running now ends
const YIELDED = /^tests (v\S+): yielded/          // a ticket session's wait for the Mac stopped the suite: it runs again
const OWN = /^tests( v\S+)?: /                    // the job's other lines (a stale index.lock removed, Resume, Stop)
const BUG = /^  tests (v\S+): (.*)/
const SUITE = /^  (suite|quick checks|changed tests) (\w{7})/
const NONE = /: no test covers/                   // a changed run with no test to run: passed
const FAIL = /^    (FAIL|ERROR) ([\w.]+): (.*)/
const ADDED = /^[\w.]+: (bugs )?place \d|^[\w.]+: scrubbed \d/   // queue-add took it (not "not queued: ...")
const FULL = /  suite \w{7}(?:: ALL CHECKS PASSED.*· (\d+) min$| \((\d+) min\): failed)/

export type JobRun = {
  tag: string; start: Date | null; end: Date | null; state: string; minutes: number | null; tests: number | null
  suite: boolean; rerun: string | null; flaky: string[]; errors: Record<string, string>; queued: string[]; already: string[]
  open: boolean
}

// Each run of the job in the log, oldest first, and the indexes of the log's lines that are the job's
export function parse(log: string[]): { runs: JobRun[]; job: Set<number> } {
  const runs: JobRun[] = []
  const job = new Set<number>()
  let run: JobRun | null = null
  log.forEach((l, i) => {
    const text = stamp(l) ? l.slice(17) : l
    let m = START.exec(text)
    if (m) {
      run = { tag: m[1]!, start: stamp(l), end: null, state: 'running', minutes: null, tests: null, suite: false, rerun: null,
        flaky: [], errors: {}, queued: [], already: [], open: true }
      runs.push(run)
      job.add(i)
      return
    }
    if ((m = PASSED.exec(text))) {
      job.add(i)
      if (run && run.tag === m[1]) Object.assign(run, { state: 'passed', end: stamp(l), open: false })
      return
    }
    if ((m = FAILED.exec(text))) {
      job.add(i)
      if (run && run.tag === m[1]) Object.assign(run, { state: 'failed', end: run.end ?? stamp(l), open: false })
      return
    }
    if (NO_CHECKOUT.test(text) || PAUSED.test(text) || YIELDED.test(text)) {
      job.add(i)
      if (run?.open) Object.assign(run, { state: run.state === 'running' ? 'idle' : run.state, end: run.end ?? stamp(l),
        open: false })
      return
    }
    if (OWN.test(text)) {
      job.add(i)
      return
    }
    if ((m = BUG.exec(text))) {
      job.add(i)
      if (run && run.tag === m[1]) {
        Object.assign(run, { state: 'failed', end: stamp(l), open: false })
        const what = m[2]!
        if (what.endsWith(' already queued')) run.already.push(what.slice(0, -' already queued'.length))
        else if (ADDED.test(what)) run.queued.push(what.split(': ')[0]!)
      }
      return
    }
    if (!run || !run.open) return                  // its suite's lines come before its last words
    if ((m = SUITE.exec(text)) && !run.suite && run.state === 'running') {
      job.add(i)
      run.suite = true
      const took = /· (\d+) min$|\((\d+) min\)/.exec(text)
      const ran = /Ran (\d+) tests/.exec(text)
      run.minutes = took ? Number(took[1] || took[2]) : null
      run.tests = ran ? Number(ran[1]) : NONE.test(text) ? 0 : null
      if (!text.includes('ALL CHECKS PASSED') && !text.includes('rerunning') && !NONE.test(text)) {
        Object.assign(run, { state: 'failed', end: stamp(l) })
      }
      return
    }
    if (!run.suite) return
    if ((m = FAIL.exec(text))) {
      job.add(i)
      run.errors[m[2]!] = m[3]!.slice(0, 200)       // the rerun's words win over the full run's
    } else if (text.startsWith('  rerun passed')) {
      job.add(i)
      run.rerun = 'passed'
    } else if (text.startsWith('  rerun failed too')) {
      job.add(i)
      Object.assign(run, { rerun: 'failed', state: 'failed', end: stamp(l) })
    } else if (run.rerun === 'passed' && /^  flaky \S+: /.test(text)) {
      job.add(i)
      run.flaky.push(text.trim().split(/\s+/)[1]!.replace(/:+$/, ''))
    }
  })
  return { runs, job }
}

// The last full suite's minutes (passed, or failed before its rerun), from any run, the items' old ones too
export function suiteMinutes(log: string[]) {
  for (let i = log.length - 1; i >= 0; i--) {
    const m = FULL.exec(log[i]!)
    if (m) return Number(m[1] || m[2])
  }
  return null
}

// How many tests the last full suite ran
function testsRun(log: string[]) {
  const found = [...log.join('\n').matchAll(/  suite \w{7}: ALL CHECKS PASSED \(Ran (\d+) tests/g)]
  return found.length ? Number(found[found.length - 1]![1]) : null
}

// Whether release tag a comes after b
function newer(a: string, b: string) {
  const key = (t: string) => (t.match(/\d+/g) || []).slice(0, 3).map(Number)
  if (!a || !b) return false
  const [x, y] = [key(a), key(b)]
  for (let i = 0; i < Math.max(x.length, y.length); i++) {
    if ((x[i] ?? -1) !== (y[i] ?? -1)) return (x[i] ?? -1) > (y[i] ?? -1)
  }
  return false
}

export type Live = { failed?: number; rerunning?: number }

const kindOf = (k: string | undefined) => (k === 'changed' || k === 'nightly' ? k : '')

// Which kind of run, in a few words (the maintainer, 2026-10-13): "changed: 212 tests" ("changed files' tests" until
// its count is known), "nightly: full suite"; <old>: what a tests-job.json from before the kinds says
export function kindWords(b: TestsJob, old = 'the full suite') {
  if (b.kind === 'nightly') return 'nightly: full suite'
  if (b.kind !== 'changed') return old
  return b.tests === 0 ? 'changed: no test covers them' : b.tests ? 'changed: ' + b.tests + ' tests' : "changed files' tests"
}

// What the board and /progress say of the tests job. <given>: tests-job.json (undefined when not there yet); <alive>:
// its process runs; <live>: the suite running now; <latest>: the newest release tag
export function block(given: unknown, log: string[], now: Date, alive: boolean, live: Live = {}, latest = ''): TestsJob {
  const { runs } = parse(log)
  const state = testsJobFile(given)
  const tag = state.tag || (runs.length ? runs[runs.length - 1]!.tag : '')
  const run = tag ? [...runs].reverse().find((r) => r.tag === tag) ?? null : null
  let said = state.state || ''
  if (!said && run) said = run.state !== 'running' || alive ? run.state : 'running'   // no state file: the log alone
  const kind = kindOf(said === 'running' || said === 'passed' || said === 'failed' ? state.kind : state.lastDone?.kind)
  const changed = kind === 'changed'                // its own tests: no full suite's time or count
  const expected = changed ? null : suiteMinutes(log)
  const tests = changed ? run?.tests ?? null : run?.tests || testsRun(log)
  const out: TestsJob = { state: said || 'idle', tag, kind, minutes: null, expected, fraction: null, ends: '', since: '',
    at: '', result: null, failed: [], queued: 0, flaky: run ? run.flaky.length : 0, tests, rerunning: null, failing_now: 0,
    stopped: false, next: '' }
  const since = iso(state.since) || run?.start || null
  if (out.state === 'running') {
    if (since) {
      const passed = (now.getTime() - since.getTime()) / 1000
      out.minutes = Math.max(0, Math.floor(passed / 60))
      out.since = hm(since)
      if (expected) {
        out.fraction = Math.min(0.95, passed / (expected * 60))
        const end = plusMinutes(since, expected)
        out.ends = hm(end > now ? end : now)
      }
    }
    out.rerunning = live.rerunning ?? null
    out.failing_now = live.failed || 0
    if (!alive) Object.assign(out, { state: 'off', stopped: true })
  } else {
    const last = state.lastDone
    const result = said === 'passed' || said === 'failed' ? said : last?.state || run?.state
    out.result = result === 'passed' || result === 'failed' ? result : null
    const ended = iso(said === 'passed' || said === 'failed' ? state.at : last?.at) || run?.end || null
    out.at = ended && out.result ? when(ended, now) : ''
    out.minutes = state.minutes ?? run?.minutes ?? null
    if (out.result === 'failed') {
      const queued = new Set(state.queued?.length ? state.queued : run?.queued || [])
      const already = new Set(run?.already || [])
      const names = [...new Set([...(state.failed || []), ...(run?.queued || []), ...already])]
      const errors = run?.errors || {}
      out.failed = names.map((t) => ({ test: t, error: errors[t] || '', queued: queued.has(t), already: already.has(t) && !queued.has(t) }))
      out.queued = out.failed.filter((f) => f.queued).length
    }
    if (out.result === null) out.tag = ''           // idle and nothing done yet: no tag to show
    if (!alive) out.state = 'off'
  }
  if (state.sonar) out.sonar = state.sonar
  if (latest && newer(latest, tag)) out.next = latest
  return out
}

// The shown run's result in a few words: "v1.77.0 passed (nightly: full suite, 38 min, 14:05)", or failed with its
// tests
function result(b: TestsJob) {
  const parts = [kindWords(b, ''), b.minutes !== null ? b.minutes + ' min' : '', b.at].filter(Boolean)
  const took = parts.length ? ' (' + parts.join(', ') + ')' : ''
  if (b.result === 'passed') return b.tag + ' passed' + took + (b.flaky ? ', ' + b.flaky + ' flaky (named in flaky.log)' : '')
  if (b.result !== 'failed') return ''
  const names = b.failed.slice(0, 4).map((f) => shortTest(f.test)).join(', ') + (b.failed.length > 4 ? ' and ' + (b.failed.length - 4) + ' more' : '')
  const already = b.failed.filter((f) => f.already).length
  const queued = b.failed.filter((f) => f.queued).length
  const notes = [queued ? queued + ' queued as bug item' + (queued !== 1 ? 's' : '') : '', already ? already + ' already queued' : '']
  return b.tag + ' failed' + took + (names ? ': ' + names : ', see the suite log') + notes.filter(Boolean).map((q) => '; ' + q).join('')
}

// The tests job for /progress's Tests row: its state first, then a line for each thing more
export function words(b: TestsJob | null | undefined): string[] {
  if (!b) return []
  const last = result(b)
  const next = b.next ? [b.next + ' is next'] : []
  if (b.state === 'running') {
    const took = b.minutes !== null ? b.minutes + (b.expected ? ' of ~' + b.expected : '') + ' min' : ''
    const more = b.rerunning ? ['rerunning ' + b.rerunning + ' failed tests, 4 at a time']
      : b.failing_now ? [b.failing_now + ' failed so far (rerun at the end)'] : []
    return [[b.tag + ', ' + kindWords(b, 'full suite'), took, b.ends ? 'ends about ' + b.ends : ''].filter(Boolean).join(' · '), ...more, ...next]
  }
  if (b.state === 'passed' || b.state === 'failed') return [last, ...next]
  const lasts = last ? ['last: ' + last] : []
  if (b.state === 'idle') return ['waits for the next release', ...lasts, ...next]
  return ['not running: new releases go untested (the watchdog starts it again)', ...(b.stopped ? ['it stopped during ' + b.tag] : []),
    ...lasts, ...next]
}
