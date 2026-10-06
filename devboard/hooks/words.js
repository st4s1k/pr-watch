// devboard's board: what the pane draws, as a tree of plain nodes (col, row, card, line, paint, gap), and the status
// line, from progress.py --json. Pure functions, no $: register.js turns the nodes into elements and paints the
// bars. Every line fits the width it is given (cut with …, never wrapped). At 110 columns and more: In flight over
// the bug runner's In flight, beside the Tests job over Usage; then Next up · Bugs, then Released · Waiting on the
// side, then Sessions; narrower, one column in the same order.
import { bugList, card, eyebrow, inside, kindSeg, log, nextUp, released, sessions, units, waiting } from './lists.js'
import { BAR_ROWS, gateOf, journeyShape, nowAt } from './paint.js'
import { WIDTH } from './gatebox.js'
import { cut, line, pack, pad, plainBar, segsWidth, span, width } from './text.js'

export const WIDE = 110
const shortTest = (test) => test.split('.').pop()
const chip = (t, tone) => ({ t: ' ' + t + ' ', bg: tone, c: 'inverseText', b: true })   // a small solid box: ‖ ✕ ◐

function header(d, cols, problem) {
  const rows = [line('head', cols, [{ t: '◆ ', c: 'success' }, { t: 'pr-watch dev', b: true },
    { t: '  what the development flow runs', d: true }],
  { right: [{ t: '●', c: problem ? 'error' : 'success' }, { t: ' live · ', c: 'inactive' }, { t: d ? d.now : '…' },
    { t: ' · every 5 s', c: 'inactive' }],
  buttons: [...(d ? [{ key: 'pause', label: d.pause && d.pause.by === 'you' ? 'Resume' : 'Pause' }] : []), { key: 'close', label: 'Close' }] })]
  if (problem) rows.push(line('problem', cols, [{ t: '✕ ' + problem, c: 'error' }]))
  return rows
}

function states(d) {
  const r = d.runner
  const w = d.watchdog
  const runner = !r.running ? { c: 'error', t: ' runner: stopped' } : r.restarting ? { c: 'inactive', t: ' runner: restarts after this item' }
    : r.paused ? { c: 'warning', t: ' runner: paused' }
    : r.stopping ? { c: 'warning', t: ' runner: stopping' } : { c: 'success', t: ' runner: running' }
  const b = d.bugs && d.bugs.runner
  const bug = !b ? [] : [{ t: '●', c: BUG_STATE[b.state] ? BUG_STATE[b.state][1] || 'success' : 'success' },
    { t: ' bug runner: ' + (BUG_STATE[b.state] ? BUG_STATE[b.state][0] : b.state), c: 'inactive' }, { t: '   ' }]
  return [{ t: '●', c: runner.c }, { t: runner.t, c: 'inactive' }, { t: '   ' }, ...bug, { t: '●', c: w.running ? 'success' : 'warning' },
    { t: ' watchdog ' + (w.running ? 'on' : 'off') + ' · doctors ' + w.doctors + ' of ' + w.doctors_max + ' in 12 h', c: 'inactive' }]
}

// The banner: red when the runner stopped, amber when it is paused (by you, or the health check red: no network), stops
// after this item or the gate holds it; else one line
function banner(d, cols) {
  const r = d.runner
  const iw = inside(cols)
  const side = states(d)
  if (!r.running) {
    const s = r.stopped || {}
    const say = (key, name, segs) => line(key, iw, [{ t: pad(name, 6), c: 'inactive' }, ...segs])
    return [card('banner', cols, [
      line('b1', iw, [chip('✕', 'error'), { t: ' ' }, { t: 'The runner stopped' + (s.time ? ' at ' + s.time : '') + '.', b: true },
        { t: ' Nothing builds until ', c: 'inactive' }, { t: 'run-queue.sh start' }, { t: '.', c: 'inactive' }]),
      ...(s.why ? [say('b-why', 'why', [{ t: s.why, b: true }])] : []),
      ...(s.item ? [say('b-on', 'on', [{ t: s.item }])] : []),
      ...(s.said ? [say('b-said', 'said', [{ t: s.said }])] : []),
      line('b-side', iw, side),
      ...(d.watchdog.last ? [line('b-wd', iw, [{ t: d.watchdog.last, c: 'inactive' }])] : []),
    ], { edge: 'error' })]   // no fill: its grey words were light on light (the maintainer, 2026-10-06)
  }
  const p = d.pause
  if (p) {                          // run-queue.sh ready: no Claude session starts; tests and git steps go on
    const mine = p.by === 'you'
    const first = [chip('‖', 'warning'), { t: ' ' },
      { t: (mine ? 'Paused by you' : 'Paused: no network') + (p.since ? ' since ' + p.since : '') + '.', c: 'warning', b: true },
      ...(mine ? [{ t: ' No Claude session starts until ', c: 'inactive' }, { t: 'Resume' }, { t: '.', c: 'inactive' }]
        : [{ t: ' Goes on when the health check is green.', c: 'inactive' }])]
    const waits = (p.waiting_for || []).length ? [line('b-waits', iw, [{ t: 'Not answering: ' + p.waiting_for.join(', ') + '.' }])] : []
    return [card('banner', cols, [line('b1', iw, first), ...waits,
      line('b2', iw, [{ t: 'Tests and git steps go on; a cut-off session goes on where it stopped.', c: 'inactive' }]),
      line('b-side', iw, side)], { edge: 'warning' })]
  }
  const amber = r.paused
    ? [chip('◐', 'warning'), { t: ' ' }, { t: 'Builds are paused by the usage gate', c: 'warning', b: true },
      { t: (r.paused.until ? ' until about ' + r.paused.until : '') + ' · looks again ' + r.paused.next_look, c: 'inactive' }]
    : r.stopping ? [chip('‖', 'warning'), { t: ' ' }, { t: 'The runner stops after this item.', c: 'warning', b: true },
      { t: ' Nothing new starts until ', c: 'inactive' }, { t: 'run-queue.sh start' }, { t: '.', c: 'inactive' }] : null
  if (!amber) return [line('states', cols, side)]
  const one = segsWidth(amber) + segsWidth(side) + 2 <= iw
  return [card('banner', cols, one ? [line('b1', iw, amber, { right: side })] : [line('b1', iw, amber), line('b-side', iw, side)],
    { edge: 'warning' })]
}

// Stuck: what waits on nobody, each with its age; one green line when nothing does
function stuck(d, cols) {
  const rows = d.stuck || []
  if (!rows.length) return [line('stuck', cols, [{ t: '✓ ', c: 'success', b: true }, { t: 'nothing stuck', c: 'success' }])]
  const iw = inside(cols)
  const red = rows.some((x) => x.tone === 'error')
  return [card('stuck', cols, [
    eyebrow('stuck-h', iw, 'Stuck', rows.length + (rows.length === 1 ? ' thing waits on nobody' : ' things wait on nobody')),
    ...rows.map((x, i) => line('stuck' + i, iw, [{ t: '● ', c: x.tone }, { t: x.what, ...(x.tone === 'error' ? { c: 'error' } : {}) }],
      { right: x.since || x.minutes != null ? [{ t: (x.since ? 'since ' + x.since : '') + (x.minutes != null ? ' · ' + span(x.minutes) : ''), c: 'inactive' }] : undefined })),
  ], { edge: red ? 'error' : 'warning' })]
}

// The tests job: the full suite on each release tag, beside the builds (run-queue.sh tests). Running: the tag, its
// minutes against the last full suite's, a bar; done: passed, or failed with the tests it queued as bug items.
// Idle, its last result; not running, amber.
const plural = (n, word) => n + ' ' + word + (n === 1 ? '' : 's')
function jobResult(j, iw) {
  const took = [j.minutes != null ? j.minutes + ' min' : '', j.at].filter(Boolean).join(' · ')
  const right = took ? { right: [{ t: took, c: 'inactive' }] } : {}
  if (j.result === 'passed') {
    const more = [j.tests ? j.tests + ' tests' : '', j.flaky ? plural(j.flaky, 'flaky test') + ', in flaky.log' : ''].filter(Boolean)
    return [line('t-r', iw, [{ t: '✓', c: 'success', b: true }, { t: ' ' + j.tag + ' passed', c: 'success', b: true }], right),
      ...(more.length ? [line('t-r2', iw, [{ t: more.join(' · '), ...(j.flaky ? { c: 'warning' } : { d: true }) }])] : [])]
  }
  if (j.result !== 'failed') return []
  const n = j.failed.length
  const inQueue = j.failed.filter((f) => f.queued || f.already).length      // queued now, or by an earlier release
  const what = !n ? 'nothing named · see the suite log' : n + ' failed → ' + plural(inQueue, 'bug item') + ' queued'
  const shown = j.failed.slice(0, 3)
  return [line('t-r', iw, [{ t: '✕', c: 'error', b: true }, { t: ' ' + j.tag + ' failed', c: 'error', b: true }], right),
    line('t-r2', iw, [{ t: what, c: 'error' }]),
    ...shown.map((f, i) => line('t-f' + i, iw, [{ t: '  ' + shortTest(f.test), d: true }],
      { right: f.queued || f.already ? [{ t: f.queued ? 'queued' : 'already queued', c: 'inactive' }] : undefined })),
    ...(n > shown.length ? [line('t-more', iw, [{ t: '  + ' + (n - shown.length) + ' more', d: true }])] : [])]
}

function testsJob(d, w) {
  const iw = inside(w)
  const j = d.tests_job
  const head = (extra, tone) => line('t-h', iw, [{ t: 'TESTS JOB', d: true, b: true }, { t: '  ' + extra, c: tone || 'inactive' }])
  if (!j) return card('tests', w, [head('the full suite on each release'), line('t-none', iw, [{ t: 'progress.py says nothing of it yet', d: true }])])
  if (j.state === 'running') {
    const shape = journeyShape([{ state: 'running', fraction: j.fraction || 0, weight: 1 }], iw)
    const status = j.rerunning ? [{ t: 'rerunning ' + plural(j.rerunning, 'failed test') + ' alone', c: 'warning' }]
      : j.failing_now ? [{ t: j.failing_now + ' failed so far, rerun later', c: 'error' }]
        : [{ t: [j.ends ? 'ends ~' + j.ends : '', j.tests ? '~' + j.tests + ' tests' : ''].filter(Boolean).join(' · '), d: true }]
    return card('tests', w, [
      head('the full suite on each release'),
      line('t-run', iw, [{ paint: 'spin', key: 'spin-job', color: 'blue' }, { t: ' ' + j.tag, b: true }, { t: '  running', c: 'inactive' }],
        { right: j.minutes != null ? [{ t: String(j.minutes), b: true }, { t: j.expected ? ' of ~' + j.expected + ' min' : ' min', c: 'inactive' }] : undefined }),
      { k: 'paint', key: 'job-bar', columns: iw, rows: BAR_ROWS, draw: { kind: 'journey', shape, live: true, rows: BAR_ROWS } },
      line('t-x', iw, status, j.next ? { right: [{ t: j.next + ' waits', c: 'inactive' }] } : {}),
    ])
  }
  const result = jobResult(j, iw)
  if (j.state === 'off') {
    return card('tests', w, [
      head('not running', 'warning'),
      line('t-off', iw, [{ t: 'New releases go untested.', c: 'warning' }]),
      line('t-start', iw, [{ t: 'run-queue.sh start' }, { t: ' starts it.', c: 'inactive' }]),
      ...(j.stopped ? [line('t-stop', iw, [{ t: 'It stopped during ' + j.tag + '.', d: true }])] : []),
      ...result,
    ], { edge: 'warning' })
  }
  return card('tests', w, [
    head(j.state === 'idle' ? 'waits for the next release' : j.state === 'paused' ? 'paused: ' + j.tag + ' waits for Resume'
      : 'the full suite on each release', j.state === 'paused' ? 'warning' : undefined),
    ...(result.length ? result : [line('t-none', iw, [{ t: 'Nothing tested yet.', d: true }])]),
    ...(j.next ? [line('t-next', iw, [{ t: j.next + ' waits', c: 'inactive' }])] : []),
  ])
}

const MARK = {
  done: (name) => [{ t: '✓', c: 'success', b: true }, { t: ' ' + name, c: 'success', b: true }],
  running: (name, lane = '') => [{ paint: 'spin', key: 'spin-' + lane + name.toLowerCase(), color: 'blue' }, { t: ' ' + name, b: true }],
  waits: (name) => [{ t: '◌', d: true }, { t: ' ' + name, d: true }],
  failed: (name) => [{ t: '✕', c: 'error', b: true }, { t: ' ' + name, c: 'error', b: true }],
}

function stage(x, w) {
  const iw = inside(w)
  const quiet = x.state === 'waits'
  return card('st-' + x.name, w, [
    line('m', iw, MARK[x.state](x.name)),
    line('v', iw, [{ t: x.value, ...(quiet ? { d: true } : { b: true }) }, ...(x.unit ? [{ t: ' ' + x.unit, c: 'inactive' }] : [])]),
    ...pack(x.detail.split(' · '), iw).map((t, i) =>
      line('x' + i, iw, [{ t, ...(x.failed || x.state === 'failed' ? { c: 'error' } : { d: true }) }])),
  ], { edge: x.state === 'running' ? 'permission' : x.state === 'failed' ? 'error' : 'dim' })
}

// A stage on one line, for a narrow pane (and the bug runner's): mark and name, its number, what it does
function stageLine(x, w, lane = '') {
  const tone = x.failed || x.state === 'failed' ? { c: 'error' } : { d: true }
  const name = MARK[x.state](x.name, lane)
  const value = [{ t: x.value, ...(x.state === 'waits' ? { d: true } : { b: true }) }, ...(x.unit ? [{ t: ' ' + x.unit, c: 'inactive' }] : [])]
  return line('st-' + lane + x.name, w, [...name, { t: ' '.repeat(Math.max(1, 10 - segsWidth(name))) }, ...value,
    { t: ' '.repeat(Math.max(2, 26 - segsWidth(name) - Math.max(1, 10 - segsWidth(name)) - segsWidth(value))) }, { t: x.detail, ...tone }])
}

// What the item cost: a build so far against the usual build (amber at twice it or more), a done build's total
function cost(f, usual) {
  if (f.units == null) return []
  const building = f.stages[0] && f.stages[0].state === 'running'
  const big = usual && f.units >= 2 * usual ? { c: 'warning' } : { c: 'inactive' }
  if (building) return [{ t: f.units.toFixed(2) + ' M' + (usual ? ' of a usual ' + usual.toFixed(1) + ' M' : ' units so far'), ...big }, { t: '   ' }]
  return [{ t: units(f.units) + (f.replies ? ' · ' + f.replies + ' replies' : ''), ...big },
    ...(usual && f.units >= 2 * usual ? [{ t: ' (usual ' + usual.toFixed(1) + ' M)', c: 'warning' }] : []), { t: '   ' }]
}

// What comes after the item in flight: the next build running, built and waiting to ship, or held
function afterLine(n, iw, key, noun) {
  if (!n) return []
  if (n.state === 'held') return [line(key, iw, [chip('‖', 'warning'), { t: ' Next ' + noun + ' held: ', c: 'warning' }, { t: n.item }])]
  if (n.state === 'building') {
    return [line(key, iw, [{ t: '◐', c: 'permission' }, { t: ' Next ' + noun + ': ', c: 'permission' }, { t: n.item }],
      { right: [{ t: n.expected ? n.minutes + ' of ~' + n.expected + ' min' : span(n.minutes) + ' in', c: 'inactive' }] })]
  }
  return [line(key, iw, [{ t: '●', c: 'success' }, { t: ' Built, next to ship: ', c: 'success' }, { t: n.item }])]
}

// The bug runner (tmux pr-watch-bugs): its state, then its item as In flight shows one, a stage a line
export const BUG_STATE = {
  building: ['building'], shipping: ['shipping'], running: ['running'], waiting: ['waiting for a bug'],
  paused: ['paused by the usage gate', 'warning'], stopping: ['stops after this bug', 'warning'],
  stopped: ['stopped', 'error'], off: ['not running', 'warning'],
}
// Watch: the runner's Claude session as it works, its last steps (live.py's lines: read, run, edit, note), read only
function watching(d, lane, iw) {
  const s = ((d.sessions || {}).runner || []).find((r) => (r.lane || '') === lane)
  if (!s) return [line('w-' + lane + '-none', iw, [{ t: 'No Claude session runs for it now.', d: true }])]
  const head = '── ' + s.label + ' session · ' + s.minutes + ' min' + (s.cost != null ? ' · ' + s.cost.toFixed(2) + ' M units' : '') + ' '
  return [line('w-' + lane + '-h', iw, [{ t: head + '─'.repeat(Math.max(0, iw - width(head))), d: true }]),
    ...(s.steps && s.steps.length ? s.steps : ['(no step yet)']).map((t, i) => line('w-' + lane + '-' + i, iw, [{ t, c: 'inactive' }]))]
}

function bugFlight(d, w, ui = {}) {
  const iw = inside(w)
  const b = d.bugs
  if (!b) return card('bug-flight', w, [eyebrow('bf-h', iw, 'Bugs in flight'), line('bf-none', iw, [{ t: 'progress.py says nothing of it yet', d: true }])])
  const r = b.runner
  const [word, tone] = BUG_STATE[r.state] || [r.state]
  const s = r.stopped || {}
  const say = (key, name, segs) => line(key, iw, [{ t: pad(name, 6), c: 'inactive' }, ...segs])
  const body = []
  if (r.state === 'stopped') {
    body.push(...(s.why ? [say('bf-why', 'why', [{ t: s.why, c: 'error' }])] : []), ...(s.item ? [say('bf-on', 'on', [{ t: s.item }])] : []),
      ...(s.said ? [say('bf-said', 'said', [{ t: s.said, d: true }])] : []))
  }
  if (r.state === 'stopped' || r.state === 'off') {
    body.push(line('bf-start', iw, [{ t: 'run-queue.sh start' }, { t: ' starts it' + (r.state === 'stopped' ? ' again.' : '.'), c: 'inactive' }]))
  }
  if (r.state === 'paused' && r.paused) body.push(line('bf-pause', iw, [{ t: 'Looks again ' + r.paused.next_look + '.', c: 'inactive' }]))
  const f = b.flight
  if (f) {
    const shape = journeyShape(f.stages, iw)
    const meta = [
      ...(f.size && f.kind ? [kindSeg(f.size, f.kind), { t: '   ' }] : []),
      ...(f.commit ? [{ t: ' ' + f.commit + ' ', bg: 'subtle' }, { t: '   ' }] : []),
      ...cost(f, b.usual_build),
      ...(f.release_eta ? [{ t: 'release ~' + f.release_eta, c: 'inactive' }] : []),
    ]
    body.push(line('bf-title', iw, [{ t: f.item, b: true }]), line('bf-meta', iw, meta),
      { k: 'paint', key: 'journey-bugs', columns: iw, rows: BAR_ROWS, draw: { kind: 'journey', shape, live: f.stages.some((x) => x.state === 'running'), rows: BAR_ROWS } },
      ...f.stages.map((x) => stageLine(x, iw, 'bug-')), ...afterLine(f.next, iw, 'bf-next', 'bug'))
  } else if (r.state === 'waiting') {
    body.push(line('bf-wait', iw, [{ t: 'No bug in its list. It looks at main every 5 min.', d: true }]))
  } else if (!body.length) {
    body.push(line('bf-none', iw, [{ t: 'Nothing builds or ships now.', c: 'inactive' }]))
  }
  return card('bug-flight', w, [
    line('bf-h', iw, [{ t: 'BUGS IN FLIGHT', d: true, b: true }, { t: '  ' + word + (r.state === 'stopped' && s.time ? ' at ' + s.time : ''), c: tone || 'inactive' }],
      { buttons: [{ key: 'watch-bugs', label: ui.watchBugs ? 'Hide' : 'Watch' }] }),
    ...body,
    ...(ui.watchBugs ? watching(d, 'bugs', iw) : []),
  ], { edge: r.state === 'stopped' ? 'error' : r.state === 'off' ? 'warning' : 'dim' })
}

function inFlight(d, w, wide, ui = {}) {
  const iw = inside(w)
  const f = d.flight
  const watchButton = { buttons: [{ key: 'watch', label: ui.watch ? 'Hide' : 'Watch' }] }
  if (!f) {
    const last = (d.releases || [])[0]
    return card('flight', w, [eyebrow('f-h', iw, 'In flight', '', watchButton),
      line('f-none', iw, [{ t: 'Nothing builds or ships now.', c: 'inactive' }]),
      ...(last ? [line('f-last', iw, [{ t: 'Last release ', d: true }, { t: last.tag, b: true }, { t: ' · ' + last.when, d: true }])] : []),
      ...(ui.watch ? watching(d, '', iw) : [])])
  }
  const shape = journeyShape(f.stages, iw)
  const now = nowAt(shape)
  const meta = [
    ...(f.size && f.kind ? [kindSeg(f.size, f.kind), { t: '   ' }] : []),
    ...(f.commit ? [{ t: ' ' + f.commit + ' ', bg: 'subtle' }, { t: '   ' }] : []),
    ...cost(f, d.usual_build),
    ...(f.release_eta ? [{ t: 'release ~' + f.release_eta, c: 'inactive' }] : []),
  ]
  const sw = Math.floor((iw - 3) / 4)
  const grid = wide ? [{ k: 'row', key: 'stages', gap: 1, children: f.stages.map((x) => stage(x, sw)) }]
    : f.stages.map((x) => stageLine(x, iw))
  const after = afterLine(f.next, iw, 'next', 'build')
  return card('flight', w, [
    eyebrow('f-h', iw, 'In flight', '', watchButton),
    line('f-title', iw, [{ t: f.item, b: true }]),
    line('f-meta', iw, meta),
    now != null ? line('f-now', iw, [{ t: ' '.repeat(Math.max(0, Math.min(iw - 3, now - 1))) + 'now', d: true }]) : { k: 'gap', key: 'f-gap' },
    { k: 'paint', key: 'journey', columns: iw, rows: BAR_ROWS, draw: { kind: 'journey', shape, live: f.stages.some((x) => x.state === 'running'), rows: BAR_ROWS } },
    ...(wide ? [{ k: 'gap', key: 'f-gap2' }] : []),
    ...grid,
    ...after,
    ...(ui.watch ? watching(d, '', iw) : []),
  ])
}

// The legend's entries three spaces apart, on a second line when they do not fit on one
function legend(entries, w) {
  const rows = [[]]
  for (const e of entries) {
    const at = rows[rows.length - 1]
    if (at.length && segsWidth(at) + 3 + segsWidth(e) > w) rows.push([...e])
    else rows[rows.length - 1] = at.length ? [...at, { t: '   ' }, ...e] : [...e]
  }
  return rows.map((segs, i) => line('u-legend' + i, w, segs))
}

// The gate's switch and box (gatebox.js, a Client: [on]/[off], ▲ ▼, the arrow keys, typed digits) and what the gate
// does: builds pause that far ahead of the calendar, and the gate is off from 100 - points % of the week; a pause point
// at or past that never pauses; switched off, builds never pause. All follow the box at once (register.js). The
// words are the longest that fit `room` (the numbers last to go)
const gateBox = (u) => ({ client: 'gate', key: 'gate-box', columns: WIDTH, props: { points: u.gate_points, on: u.gate_on !== false } })
export function gateWords(u, room = 99) {
  const g = gateOf(u)
  const ways = !g.on ? ['builds never pause', 'never pause', '']
    : g.pauses ? ['ahead · off from ' + g.off + ' %', 'ahead · off ' + g.off + ' %', 'ahead', '']
      : ['ahead · no pause (off from ' + g.off + ' %)', 'ahead · no pause, off ' + g.off + ' %', 'ahead · no pause', 'ahead', '']
  return ways.find((w) => width(w) <= room) || ''
}

// The week's legend: used, the calendar, then what the gate does (in words that fit `w`)
function gateLegend(u, tone, w) {
  const g = gateOf(u)
  const noPause = [' no pause this week: the gate is off from ' + g.off + ' %', ' no pause: the gate is off from ' + g.off + ' %',
    ' no pause, off from ' + g.off + ' %'].find((t) => width(t) + 1 <= w) || ' no pause'
  return [[{ t: '━', c: tone }, { t: ' used', c: 'inactive' }],
    ...(u.calendar != null ? [[{ t: '┃', b: true }, { t: ' calendar ' + u.calendar + ' %', c: 'inactive' }]] : []),
    ...(!g.on ? [[{ t: 'gate off: builds never pause', c: 'inactive' }]]
      : g.pauses ? [[{ t: '┇', c: 'warning' }, { t: ' builds pause at ' + g.pause + ' %', c: 'warning' }],
        [{ t: '┊', c: 'inactive' }, { t: ' off from ' + g.off + ' %', c: 'inactive' }]]
        : [[{ t: '┊', c: 'inactive' }, { t: noPause, c: 'inactive' }]])]
}

// Usage in one line, for a narrow pane while the week is calm: its bar, %, pace, the calendar and the gate; the
// gate's box on a line under it
function usageLine(u, cols, tone, pace) {
  const g = gateOf(u)
  const words = [{ t: '  ' + u.week + ' %', b: true }, { t: '  ' + pace, c: tone },
    { t: (u.calendar != null ? ' · calendar ' + u.calendar + ' %' : '') + (g.pauses ? ' · pause at ' + g.pause + ' %' : ''), c: 'inactive' }]
  const bar = Math.max(8, Math.min(30, cols - 8 - segsWidth(words)))      // the words first; the bar takes the rest
  return [line('usage', cols, [{ t: pad('USAGE', 8), d: true, b: true },
    { paint: 'bar', key: 'week', columns: bar, draw: { kind: 'usage', usage: u, rows: 1 } }, ...words]),
  line('u-gate', cols, [{ t: pad('GATE', 8), d: true, b: true }, gateBox(u), { t: gateWords(u, cols - 8 - WIDTH - 2), c: 'inactive' }])]
}

function usage(d, w, wide) {
  const iw = inside(w)
  const u = d.usage
  if (!u) return [card('usage', w, [eyebrow('u-h', iw, 'Usage this week'), line('u-none', iw, [{ t: 'usage.py gave nothing', c: 'warning' }])])]
  const ahead = /ahead/.test(u.pace) ? parseInt(u.pace, 10) : 0
  const calm = ahead <= 0 && (u.calendar == null || u.week < u.calendar + u.gate_points - 2)
  const tone = ahead >= u.gate_points ? 'error' : ahead > 0 ? 'warning' : 'success'
  const pace = ahead > 0 ? ahead + ' % ahead' : 'on pace' + (/behind/.test(u.pace) ? ' · ' + parseInt(u.pace, 10) + ' % behind' : '')
  const about = u.estimated ? '≈ ' : ''
  if (!wide && calm) return usageLine(u, w, tone, pace)
  const kv = (key, k, v) => line(key, iw, [{ t: k, c: 'inactive' }], { right: v })
  const resets = u.window_resets && u.window_resets !== 'none open' ? ' · resets ' + u.window_resets : ''
  return [card('usage', w, [
    eyebrow('u-h', iw, 'Usage this week'),
    line('u-pct', iw, [{ t: about + u.week + ' %', b: true }, { t: '  ' }, { t: pace, c: tone, b: true }]),
    { k: 'paint', key: 'week', columns: iw, rows: BAR_ROWS, draw: { kind: 'usage', usage: u, rows: BAR_ROWS } },
    ...legend(gateLegend(u, tone, iw), iw),
    { k: 'gap', key: 'u-gap' },
    kv('u-resets', 'Resets', [{ t: u.week_resets || '–' }]),
    line('u-gate', iw, [{ t: pad('Gate', 7), c: 'inactive' }, gateBox(u), { t: gateWords(u, iw - 7 - WIDTH - 2), c: u.gate_on === false ? 'inactive' : undefined }]),   // the switch by its label (the maintainer: "I don't like the placement of the on-off button"); fits the card, 2 to spare
    // (a terminal that draws ▲ ▼ two columns wide); the words give first, the numbers last
    { k: 'gap', key: 'u-gap2' },
    kv('u-win', '5-hour window', [{ t: about + u.window + ' %', b: true }, { t: resets, c: 'inactive' }]),
    { k: 'paint', key: 'window', columns: iw, rows: BAR_ROWS, draw: { kind: 'mini', fraction: u.window / 100, rows: BAR_ROWS } },
  ])]
}

// What the toasts said, kept until dismissed (the maintainer: "a notification card with an X for me to dismiss the
// warning and other kinds of notification, maybe a collapsed spoiler with notifications where I can click Mark all as
// seen", then "should be colored differently and ordered by the time they appeared"): folded to one line; open, one
// line each, newest first, coloured by kind, × on each and Mark all as seen
export function noteTone(key) {
  if (/^(stopped|bugs-stopped|failed|tests-failed):/.test(key)) return 'error'
  if (/^(costly|stuck):/.test(key)) return 'warning'
  if (/^release:/.test(key)) return 'success'
  return 'permission'
}
const hhmm = (ms) => { const t = new Date(ms); return String(t.getHours()).padStart(2, '0') + ':' + String(t.getMinutes()).padStart(2, '0') }
export function notifications(list, w, open) {
  if (!list || !list.length) return []
  const iw = inside(w)
  const newest = [...list].sort((a, b) => b.at - a.at)
  const head = eyebrow('n-h', iw, 'Notifications', list.length + ' new', {
    buttons: [{ key: 'n-fold', label: open ? 'Hide' : 'Show' }, ...(open ? [{ key: 'n-all', label: 'Mark all as seen' }] : [])] })
  if (!open) return [card('notify', w, [head])]
  return [card('notify', w, [head, ...newest.map((n, i) => line('n-' + i, iw,
    [{ t: hhmm(n.at) + '  ', c: 'inactive' }, { t: '● ', c: noteTone(n.key) }, { t: n.text, c: noteTone(n.key) }],
    { buttons: [{ key: 'n-x-' + i, label: '×', dismiss: n.key }] }))])]
}

// The board at `cols` columns; `ui` says which folds are open
export function board(d, cols, ui = {}, problem = '') {
  const top = header(d, cols, problem)
  if (!d) return { k: 'col', key: 'board', children: top }
  const wide = cols >= WIDE
  const left = Math.floor(((cols - 1) * 2) / 3)
  const children = [...top, ...banner(d, cols), ...stuck(d, cols), ...notifications(ui.notes, cols, ui.notify)]
  const tops = { next: ui.queueTop || 0, bugs: 0, released: 0, ...(ui.tops || {}) }
  const sel = (key) => ui.selected === key
  if (wide) {
    const right = cols - 1 - left
    const half = Math.floor((cols - 1) / 2)
    const grow = (cards) => cards.map((c, i) => (i === cards.length - 1 ? { ...c, grow: true } : c))   // both columns end level
    const main = grow([inFlight(d, left, true, ui), bugFlight(d, left, ui)])
    const side = grow([testsJob(d, right), ...usage(d, right, true)])
    children.push({ k: 'row', key: 'row-top', gap: 1, children: [{ k: 'col', key: 'main', width: left, children: main },
      { k: 'col', key: 'side', width: right, children: side }] })
    children.push({ k: 'row', key: 'row-queues', gap: 1, children: [nextUp(d, half, tops.next, sel('next')),
      bugList(d, cols - 1 - half, tops.bugs, sel('bugs'))] })
    children.push({ k: 'row', key: 'row-lists', gap: 1, children: [released(d, half, tops.released, sel('released')), waiting(d, cols - 1 - half)] })
  } else {
    children.push(inFlight(d, cols, false, ui), bugFlight(d, cols, ui), testsJob(d, cols), ...usage(d, cols, false),
      nextUp(d, cols, tops.next, sel('next')), bugList(d, cols, tops.bugs, sel('bugs')), released(d, cols, tops.released, sel('released')),
      waiting(d, cols))
  }
  children.push(sessions(d, cols, ui, wide))
  if (ui.log) children.push(log(d, cols))
  return { k: 'col', key: 'board', children }
}

// The one line under the prompt (it takes no colour): the same words as the pane, a stop or a pause first
export function statusLine(d) {
  const r = d.runner
  if (!r.running) {
    const s = r.stopped || {}
    const failed = (d.failing || [])[0]
    return '✕ runner stopped: ' + cut(s.item || 'no item', 45) + ', ' + cut(failed ? shortTest(failed.test) : s.why || 'see /devboard', 50)
  }
  const parts = d.pause ? [d.pause.by === 'you' ? '‖ paused by you' : '‖ paused: no network']
    : r.paused ? ['◐ paused by the usage gate' + (r.paused.until ? ' until about ' + r.paused.until : '')]
    : r.stopping ? ['‖ stops after this item'] : []
  const f = d.flight
  const run = f && f.stages.find((x) => x.state === 'running')
  if (run) {
    parts.push(run.name.toLowerCase() + ' ' + plainBar(run.fraction || 0, 10) + ' ' + run.value +
      (/^of /.test(run.unit) ? '/' + run.unit.slice(3) : run.unit ? ' ' + run.unit : ''))
    if (run.failed) parts.push(run.failed + ' failed')
    if (f.release_eta && run.name !== 'Release') parts.push('release ~' + f.release_eta)
  } else if (f) {
    const at = f.stages.find((x) => x.state !== 'done') || f.stages[f.stages.length - 1]
    parts.push(at.name.toLowerCase() + ' ' + (at.state === 'failed' ? '✕ ' : '') + at.detail)
  } else parts.push('idle')
  const bf = d.bugs && d.bugs.flight
  const brun = bf && bf.stages.find((x) => x.state === 'running')
  const br = d.bugs && d.bugs.runner
  if (br && br.state === 'stopped') parts.push('✕ bug runner stopped')
  else if (brun) parts.push('bug ' + brun.name.toLowerCase() + ' ' + brun.value + (/^of /.test(brun.unit) ? '/' + brun.unit.slice(3) : brun.unit ? ' ' + brun.unit : ''))
  const j = d.tests_job
  if (j && j.state === 'running') parts.push('tests ' + j.tag + ' ' + (j.minutes != null ? j.minutes + (j.expected ? '/~' + j.expected : '') + ' min' : 'running'))
  else if (j && j.state === 'off') parts.push('tests job off')
  else if (j && j.result === 'failed') parts.push(j.tag + ' tests failed')
  if (d.usage) parts.push('week ' + d.usage.week + ' %')
  return parts.join(' · ')
}

// What deserves a toast: a stop, a failed test, a release, a tests job run that failed, a new Stuck row; each with
// the key it is told once by. `quiet`: not said on a session's first read (a release that shipped before it)
export function notes(d) {
  const out = []
  const r = d.runner
  if (!r.running && r.stopped) {
    out.push({ key: 'stopped:' + r.stopped.time + ':' + (r.stopped.item || ''), text: 'Runner stopped: ' + (r.stopped.why || 'see /devboard') })
  }
  const b = d.bugs && d.bugs.runner
  if (b && b.stopped) {
    out.push({ key: 'bugs-stopped:' + b.stopped.time + ':' + (b.stopped.item || ''), text: 'Bug runner stopped: ' + (b.stopped.why || 'see /devboard') })
  }
  for (const f of [...((d.testing && d.testing.failed) || []), ...(d.failing || [])]) {
    out.push({ key: 'failed:' + f.test, text: 'Test failed: ' + shortTest(f.test) + ': ' + cut(f.error, 80) })
  }
  const rel = (d.releases || [])[0]
  if (rel) out.push({ key: 'release:' + rel.tag, quiet: true, text: 'Released ' + rel.tag + ': ' + rel.titles.join('; ') })
  const j = d.tests_job
  if (j && j.result === 'failed') {
    const names = j.failed.slice(0, 2).map((f) => shortTest(f.test)).join(', ') + (j.failed.length > 2 ? ' and ' + (j.failed.length - 2) + ' more' : '')
    const inQueue = j.failed.filter((f) => f.queued || f.already).length
    out.push({ key: 'tests-failed:' + j.tag,
      text: 'Tests failed on ' + j.tag + (names ? ': ' + names : '') + (inQueue ? ' → ' + plural(inQueue, 'bug item') + ' queued' : '') })
  }
  for (const x of d.stuck || []) if (!/^(stopped|bugs-stopped|failed):/.test(x.key)) out.push({ key: 'stuck:' + x.key, text: 'Stuck: ' + x.what })
  // A build at twice its usual cost, once per item (the maintainer: "yes" to a toast for it, after one cost 29.9 M
  // against a usual 5.4 M and nobody saw it until it was done)
  for (const [who, f, usual] of [['', d.flight, d.usual_build], ['Bug runner: ', d.bugs && d.bugs.flight, d.bugs && d.bugs.usual_build]]) {
    if (f && f.item && f.units && usual && f.units >= 2 * usual) {
      out.push({ key: 'costly:' + f.item, text: who + cut(f.item, 60) + ' has cost ' + f.units.toFixed(1) + ' M, twice a usual build (' + usual.toFixed(1) + ' M)' })
    }
  }
  return out
}

// What the runner does when one of its sessions ends with no answer (run-queue.sh: loop, ship, watch)
const AFTER_END = {
  build: 'The runner stops; the watchdog starts a doctor session.',
  fix: 'The runner parks the item it was fixing.',
  doctor: 'The watchdog leaves the runner stopped for you.',
}

const AFTER_END_BUGS = {
  build: 'The bug runner stops; the watchdog does not start it again.',
  fix: 'The bug runner parks the bug it was fixing.',
}

// The End question: which session, and what happens next
// What the board hands to its session when PR Watch writes new error records: each with what the Errors panel says
export function errorPrompt(found) {
  const one = (x) => ['- [' + x.severity + '] ' + x.source + ': ' + x.message + ' (since ' + String(x.failingSince || x.firstSeen || '').slice(11, 16) + ' UTC, ' + (x.count || 1) + '×)',
    ...(x.detail && x.detail !== x.message ? ['  detail: ' + x.detail] : []), ...(x.fixHint ? ['  fix hint: ' + x.fixHint] : []),
    ...(x.link ? ['  link: ' + x.link] : [])].join('\n')
  return 'The dev board: PR Watch wrote ' + found.length + ' new error record' + (found.length > 1 ? 's' : '') +
    ' (now acknowledged in its Errors panel). For each, say in one line what it is. A PR Watch defect: queue an S · bug item with ' +
    '~/Workspace/pr-watch-tools/runner/queue-add.py (look in WORK.md\'s Bugs list and inbox/bugs for one already there first). ' +
    'A network drop, or one already queued: one line, nothing queued. Never act on PRs, in channels or in the installed PR Watch.\n\n' +
    found.map(one).join('\n')
}

export function endQuestion(s) {
  const bugs = s.lane === 'bugs'
  return 'End the ' + (bugs ? 'bug runner' : 'runner') + '\'s ' + s.label + ' session (pid ' + s.pid + ', ' + span(s.minutes) + ' in)? ' +
    ((bugs ? AFTER_END_BUGS : AFTER_END)[s.label] || 'The runner treats it as a session that did not finish.')
}
