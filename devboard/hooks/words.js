// devboard's board: the rows the pane draws and the status line, from progress.py --json. Pure functions, no $:
// register.js only turns each row into elements. Every row fits the width it is given (cut with …, never wrapped);
// one label column of L characters; most important first: the runner, the week, the build, the suite, what shipped,
// what comes next; sessions and the log behind their buttons.
import { bar, cut, fitSegs, pad, plainBar, progress, segsWidth, span, width } from './text.js'

const L = 10                                               // the label column
const MARK = { waits: '○', running: '◐', done: '●', failed: '✕' }
const MARK_COLOR = { running: 'warning', done: 'success', failed: 'error' }
const barCells = (cols) => Math.max(8, Math.min(36, cols - 36))     // every bar the same width, room for its words
const buttonsWidth = (buttons) => (buttons || []).reduce((n, b) => n + width(b.label) + 5, 0)   // "[ Show ]" and a gap
const shortTest = (test) => test.split('.').pop()

const label = (text, style = { b: true }) => [{ t: pad(text, L), ...style }]
const row = (key, name, segs, more = {}) => ({ key, segs: [...label(name, more.style), ...segs], ...more })
const blank = (key) => ({ key, segs: [] })

// A step under BUILDING or TESTING: a spinner while it runs, its name, its bar, then what it says
function step(key, spin, name, fraction, cols, color, after) {
  return {
    key,
    segs: [
      { t: '  ' },
      spin ? { spin, c: color } : { t: ' ' },
      { t: ' ' + pad(name, L - 4), d: !spin },
      ...bar(fraction, barCells(cols), color),
      ...after,
    ],
  }
}

function marks(list) {
  const segs = []
  for (const [name, state, extra] of list) {
    if (segs.length) segs.push({ t: '  ' })
    segs.push({ t: MARK[state] + ' ' + name + (extra ? ' ' + extra : ''), c: MARK_COLOR[state], d: state === 'waits' })
  }
  return segs
}

const shipRow = (key, list) => ({ key, segs: [{ t: '    ' }, { t: pad('ship', L - 4), d: true }, ...marks(list)] })

function runner(d) {
  const r = d.runner
  const w = d.watchdog
  const watch = [
    { t: w.running ? '● watchdog' : '○ watchdog off', c: w.running ? 'success' : 'warning' },
    { t: ' · doctors ' + w.doctors + ' of ' + w.doctors_max + ' in 12 h', d: true },
  ]
  if (!r.running) {
    const s = r.stopped || {}
    const say = (key, name, segs) => row(key, '', [{ t: pad(name, 5), d: true }, ...segs])
    return [
      row('runner', 'RUNNER', [{ t: '✕ stopped', c: 'error', b: true }, { t: s.time ? ' at ' + s.time : '', c: 'error' }],
        { style: { b: true, c: 'error' } }),
      ...(s.why ? [say('stop-why', 'why', [{ t: s.why, c: 'error' }])] : []),
      ...(s.item ? [say('stop-item', 'on', [{ t: s.item, b: true }])] : []),
      ...(d.failing || []).slice(0, 3).map((f, i) =>
        say('stop-f' + i, i ? '' : 'test', [{ t: '✕ ' + shortTest(f.test) + ': ' + f.error, c: 'error' }])),
      ...(s.said ? [say('stop-said', 'said', [{ t: s.said, c: 'warning' }])] : []),
      row('watchdog', '', watch),
      ...(w.last ? [row('watchdog-said', '', [{ t: w.last, d: true }])] : []),
    ]
  }
  if (r.paused) {
    return [row('runner', 'RUNNER', [{ t: '◐ paused by the usage gate', c: 'warning' },
      { t: (r.paused.until ? ' until about ' + r.paused.until : '') + ' · looks again ' + r.paused.next_look, d: true }]),
    row('watchdog', '', watch)]
  }
  const state = r.stopping ? { t: '◐ stops after this item', c: 'warning' } : { t: '● running', c: 'success' }
  return [row('runner', 'RUNNER', [state, { t: '   ' }, ...watch])]
}

function week(d, cols) {
  const u = d.usage
  if (!u) return [row('week', 'WEEK', [{ t: 'usage.py gave nothing', c: 'warning' }])]
  const ahead = /ahead/.test(u.pace) ? parseInt(u.pace, 10) : 0
  const color = ahead >= u.gate_points ? 'error' : ahead > 0 ? 'warning' : 'success'
  const about = u.estimated ? '≈ ' : ''
  const resets = u.window_resets && u.window_resets !== 'none open' ? ' till ' + u.window_resets : ''
  return [
    row('week', 'WEEK', [
      ...bar(u.week / 100, barCells(cols), color, u.calendar != null ? u.calendar / 100 : null),
      { t: '  ' + about + u.week + ' %', c: color, b: true },
      { t: u.pace ? ' · ' + u.pace.replace(/ points?/, '') : '', ...(ahead > 0 ? { c: color } : { d: true }) },
    ]),
    row('week2', '', [{
      t: (u.calendar != null ? 'calendar ' + u.calendar + ' % · ' : '') + '5 h ' + about + u.window + ' %' + resets +
        ' · builds pause at ' + u.gate_points + ' ahead' + (u.week_resets ? ' · resets ' + u.week_resets : ''),
      d: true,
    }]),
  ]
}

function building(d, cols) {
  const b = d.building
  if (!b) {
    return [
      row('build', 'BUILDING', [{ t: 'nothing', d: true }]),
      ...(d.waiting ? [row('waiting', '', [{ t: 'built, next to test: ', d: true }, { t: d.waiting }])] : []),
    ]
  }
  const meta = [b.size && b.kind ? b.size + ' · ' + b.kind : '', b.cost != null ? b.cost.toFixed(2) + ' M units so far' : '']
    .filter(Boolean).join(' · ')
  const seconds = b.seconds != null ? b.seconds : b.minutes * 60
  const over = b.expected != null && b.minutes > b.expected
  const took = b.expected != null ? b.minutes + ' of ~' + b.expected + ' min' : span(b.minutes) + ' in'
  return [
    row('build', 'BUILDING', [{ t: b.item, b: true }]),
    ...(meta ? [row('build-meta', '', [{ t: meta, d: true }])] : []),
    step('build-bar', 'build', 'build', progress(seconds, b.expected ? b.expected * 60 : null) || 0, cols,
      over ? 'warning' : 'success', [{ t: '  ' + took, ...(over ? { c: 'warning' } : { d: true }) }]),
    ...(b.note ? [row('build-note', '', [{ t: b.note, d: true }])] : []),
    step('build-test', null, 'test', 0, cols, 'success',
      [{ t: '  ' + (d.testing ? 'after ' + d.testing.commit : 'next') + (d.suite_minutes ? ' · ~' + d.suite_minutes + ' min' : ''), d: true }]),
    shipRow('build-ship', [['push', 'waits'], ['release', 'waits']]),
  ]
}

function testing(d, cols) {
  const t = d.testing
  const s = d.ship
  const failedRows = (list, key) => list.map((f, i) =>
    row(key + i, '', [{ t: '✕ ' + shortTest(f.test) + ': ' + f.error, c: 'error' }]))
  if (t) {
    const failed = t.failed || []
    const color = failed.length ? 'warning' : 'success'
    const took = (t.ends ? 'ends ' + t.ends + ' · ' : '') +
      (t.expected ? t.minutes + ' of ~' + Math.round(t.expected / 60) + ' min' : span(t.minutes) + ' in')
    const mine = s && s.commit === t.commit ? s : { push: 'waits', release: 'waits' }
    return [
      row('test', 'TESTING', [{ t: t.title, b: true }, { t: ' ' + t.commit, d: true }]),
      step('test-bar', 'test', 'suite', progress(t.seconds != null ? t.seconds : t.minutes * 60, t.expected) || 0, cols,
        color, [{ t: '  ' + took, d: true }]),
      ...failedRows(failed, 'test-f'),
      shipRow('test-ship', [['push', mine.push], ['release', mine.release, mine.version]]),
    ]
  }
  const fromLog = d.runner.running ? failedRows(d.failing || [], 'log-f') : []   // a stopped runner shows them on top
  if (d.rerunning) {
    return [row('test', 'TESTING', [{ t: '◐ rerunning failed tests alone: ' + d.rerunning.what, c: 'warning' },
      { t: ' · ' + span(d.rerunning.minutes) + ' in', d: true }]), ...fromLog]
  }
  if (s && !(s.test === 'done' && s.push === 'done' && s.release === 'done')) {
    return [
      row('test', 'SHIPPING', [{ t: s.title, b: true }, { t: ' ' + s.commit, d: true }]),
      ...fromLog,
      shipRow('test-ship', [['test', s.test], ['push', s.push], ['release', s.release, s.version]]),
      ...(s.parked ? [row('test-parked', '', [{ t: 'parked: waits for you in WORK.md', c: 'warning' }])] : []),
    ]
  }
  return [row('test', 'TESTING', [{ t: 'nothing', d: true }]), ...fromLog]
}

function released(d) {
  const all = d.releases || []
  const fresh = new Set((d.released || []).map((x) => x.tag))
  const shown = all.slice(0, Math.max(2, Math.min(5, fresh.size)))
  if (!shown.length) return [row('rel', 'RELEASED', [{ t: 'nothing yet', d: true }])]
  const tagW = Math.max(...shown.map((x) => width(x.tag)))
  const whenW = Math.max(...shown.map((x) => width(x.when)))
  return shown.map((x, i) => row('rel' + i, i ? '' : 'RELEASED', [
    { t: pad(x.tag, tagW), ...(fresh.has(x.tag) ? { c: 'success', b: true } : {}) },
    { t: '  ' + pad(x.when, whenW) + '  ', d: true },
    { t: x.titles.join('; ') },
  ]))
}

function next(d) {
  const q = d.queue || { next: [], count: 0, parked: [], flaky: [] }
  const kindW = Math.max(0, ...q.next.slice(0, 3).map((i) => width(i.size + ' · ' + i.kind)))
  const rows = q.next.slice(0, 3).map((i, k) => ({
    key: 'next' + k,
    segs: [...(k ? label('') : [{ t: 'NEXT', b: true }, { t: pad(' ' + q.count, L - 4), d: true }]),
      { t: pad(String(i.n), 3), d: true }, { t: i.title, ...(i.building ? { b: true } : {}) }],
    right: [{ t: pad(i.size + ' · ' + i.kind, kindW), d: true }],
  }))
  if (!rows.length) rows.push(row('next0', 'NEXT', [{ t: 'the queue is empty', d: true }]))
  rows.push(row('inbox', 'INBOX', d.inbox.length ? [{ t: d.inbox.join(' · ') }] : [{ t: 'empty', d: true }]))
  if (q.parked.length) rows.push(row('parked', 'PARKED', [{ t: q.parked.join(' · '), c: 'warning' }], { style: { b: true, c: 'warning' } }))
  if (q.flaky.length) {
    const last = q.flaky[q.flaky.length - 1]
    rows.push(row('flaky', 'FLAKY', [{ t: String(q.flaky.length), c: 'warning' },
      { t: ' · last ' + last.time.slice(5) + ' · ' + shortTest(last.test), d: true }]))
  }
  return rows
}

function sessions(d, ui) {
  const s = d.sessions || { runner: [], other: [], reviews: [] }
  const count = (state) => s.other.filter((o) => o.state === state).length
  const rest = s.other.length - count('busy') - count('idle')
  const rows = [row('sessions', 'SESSIONS', [
    { t: 'runner ' + s.runner.length, ...(s.runner.length ? { c: 'success' } : { d: true }) },
    { t: ' · busy ' + count('busy') + ' · idle ' + count('idle') + (rest ? ' · blocked ' + rest : '') +
      ' · PR Watch ' + s.reviews.length },
  ], { buttons: [{ key: 'show', label: ui.sessions ? 'Hide' : 'Show' }, { key: 'log', label: ui.log ? 'Hide log' : 'Log' }] })]
  if (ui.sessions) {
    for (const r of s.runner) {
      rows.push({
        key: 's-' + r.pid,
        segs: [{ t: '  ● ', c: 'success' }, { t: r.label, b: true },
          { t: ' · pid ' + r.pid + ' · ' + span(r.minutes) + (r.cost != null ? ' · ' + r.cost.toFixed(2) + ' M units' : ''), d: true }],
        buttons: [{ key: 'end-' + r.pid, label: 'End', end: r }],
      })
    }
    const nameW = Math.min(26, Math.max(0, ...s.other.map((o) => width(o.name))))
    for (const o of s.other) {
      const busy = o.state === 'busy'
      rows.push({
        key: 's-' + (o.pid || o.name),
        segs: [{ t: busy ? '  ● ' : '  ○ ', ...(busy ? { c: 'success' } : o.state === 'idle' ? { d: true } : { c: 'warning' }) },
          { t: pad(cut(o.name, nameW), nameW) + '  ' }, { t: o.state + ' · ' + span(o.minutes) + ' · ' + o.folder, d: !busy }],
      })
    }
    rows.push({ key: 's-reviews', segs: [{ t: '  PR Watch: ', d: true },
      s.reviews.length ? { t: s.reviews.join(', ') } : { t: 'no review sessions', d: true }] })
  }
  if (ui.log) {
    rows.push(blank('log-gap'))
    ;(d.log || []).forEach((l, i) => rows.push(row('log' + i, i ? '' : 'LOG', [{ t: l, d: true }])))
  }
  return rows
}

// Every row cut to `cols`: the buttons keep their room, a right part is pushed to the edge
function fit(rows, cols) {
  return rows.map((r) => {
    const room = cols - buttonsWidth(r.buttons)
    if (!r.right) return { ...r, segs: fitSegs(r.segs, room) }
    const rightW = segsWidth(r.right)
    const left = fitSegs(r.segs, Math.max(0, room - rightW - 2))
    return { ...r, segs: [...left, { t: ' '.repeat(Math.max(1, room - segsWidth(left) - rightW)) }, ...r.right] }
  })
}

// The board: rows to draw at `cols` columns; `ui` says which folds are open
export function board(d, cols, ui = {}, problem = '') {
  const rows = [{
    key: 'head',
    segs: [{ t: 'pr-watch dev', b: true }, { t: d ? ' · ' + d.now : ' · reading…', d: true }],
    right: [{ t: 'every 5 s', d: true }],
    buttons: [{ key: 'close', label: 'Close' }],
  }]
  if (problem) rows.push({ key: 'problem', segs: [{ t: '✕ ' + problem, c: 'error' }] })
  if (d) {
    rows.push(blank('g1'), ...runner(d), ...week(d, cols), blank('g2'), ...building(d, cols), blank('g3'),
      ...testing(d, cols), blank('g4'), ...released(d), ...next(d), blank('g5'), ...sessions(d, ui))
  }
  return fit(rows, cols)
}

// The one line under the prompt (it takes no colour): a stop or a pause first, else the build, the suite, the week
export function statusLine(d) {
  const r = d.runner
  if (!r.running) {
    const s = r.stopped || {}
    const failed = (d.failing || [])[0]
    return '✕ runner stopped: ' + cut(s.item || 'no item', 45) + ', ' + cut(failed ? shortTest(failed.test) : s.why || 'see /devboard', 50)
  }
  if (r.paused) return '◐ builds paused by the gate' + (r.paused.until ? ' until about ' + r.paused.until : '')
  const parts = r.stopping ? ['◐ stops after this item'] : []
  const b = d.building
  if (b) {
    const seconds = b.seconds != null ? b.seconds : b.minutes * 60
    parts.push('build ' + plainBar(progress(seconds, b.expected ? b.expected * 60 : null) || 0, 10) + ' ' +
      (b.expected ? b.minutes + '/~' + b.expected + ' min' : span(b.minutes)))
  }
  const t = d.testing
  if (t) parts.push('test ' + (t.ends ? 'ends ' + t.ends : span(t.minutes) + ' in') + (t.failed && t.failed.length ? ' · ' + t.failed.length + ' failed' : ''))
  if (!b && !t) parts.push('idle')
  if (d.usage) parts.push('week ' + d.usage.week + ' %')
  return parts.join(' · ')
}

// What the runner does when one of its sessions ends with no answer (run-queue.sh: loop, ship, watch)
const AFTER_END = {
  build: 'The runner stops; the watchdog starts a doctor session.',
  fix: 'The runner parks the item it was fixing.',
  doctor: 'The watchdog leaves the runner stopped for you.',
}

// The End question: which session, and what happens next
export function endQuestion(s) {
  return 'End the runner\'s ' + s.label + ' session (pid ' + s.pid + ', ' + span(s.minutes) + ' in)? ' +
    (AFTER_END[s.label] || 'The runner treats it as a session that did not finish.')
}
