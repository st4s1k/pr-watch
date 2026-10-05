// devboard's board: what the pane draws, as a tree of plain nodes (col, row, card, line, paint, gap), and the status
// line, from progress.py --json. Pure functions, no $: register.js turns the nodes into elements and paints the
// bars. Every line fits the width it is given (cut with …, never wrapped). At 110 columns and more: In flight beside
// Usage, then Next up · Released · Waiting on the side, then Sessions; narrower, one column in the same order.
import { card, eyebrow, inside, kindSeg, log, nextUp, released, sessions, units, waiting } from './lists.js'
import { journeyShape, nowAt } from './paint.js'
import { cut, line, pack, pad, plainBar, segsWidth, span } from './text.js'

export const WIDE = 110
const shortTest = (test) => test.split('.').pop()
const chip = (t, tone) => ({ t: ' ' + t + ' ', bg: tone, c: 'inverseText', b: true })   // a small solid box: ‖ ✕ ◐

function header(d, cols, problem) {
  const rows = [line('head', cols, [{ t: '◆ ', c: 'success' }, { t: 'pr-watch dev', b: true },
    { t: '  what the development flow runs', d: true }],
  { right: [{ t: '●', c: problem ? 'error' : 'success' }, { t: ' live · ', c: 'inactive' }, { t: d ? d.now : '…' },
    { t: ' · every 5 s', c: 'inactive' }], buttons: [{ key: 'close', label: 'Close' }] })]
  if (problem) rows.push(line('problem', cols, [{ t: '✕ ' + problem, c: 'error' }]))
  return rows
}

function states(d) {
  const r = d.runner
  const w = d.watchdog
  const runner = !r.running ? { c: 'error', t: ' runner: stopped' } : r.paused ? { c: 'warning', t: ' runner: paused' }
    : r.stopping ? { c: 'warning', t: ' runner: stopping' } : { c: 'success', t: ' runner: running' }
  return [{ t: '●', c: runner.c }, { t: runner.t, c: 'inactive' }, { t: '   ' }, { t: '●', c: w.running ? 'success' : 'warning' },
    { t: ' watchdog ' + (w.running ? 'on' : 'off') + ' · doctors ' + w.doctors + ' of ' + w.doctors_max + ' in 12 h', c: 'inactive' }]
}

// The banner: red when the runner stopped, amber when it stops after this item or the gate holds it; else one line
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
    ], { edge: 'error', bg: 'diffRemoved' })]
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

const MARK = {
  done: (name) => [{ t: '✓', c: 'success', b: true }, { t: ' ' + name, c: 'success', b: true }],
  running: (name) => [{ paint: 'spin', key: 'spin-' + name.toLowerCase(), color: 'blue' }, { t: ' ' + name, b: true }],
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

// A stage on one line, for a narrow pane: mark and name, its number, what it does
function stageLine(x, w) {
  const tone = x.failed || x.state === 'failed' ? { c: 'error' } : { d: true }
  const name = MARK[x.state](x.name)
  const value = [{ t: x.value, ...(x.state === 'waits' ? { d: true } : { b: true }) }, ...(x.unit ? [{ t: ' ' + x.unit, c: 'inactive' }] : [])]
  return line('st-' + x.name, w, [...name, { t: ' '.repeat(Math.max(1, 10 - segsWidth(name))) }, ...value,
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

function inFlight(d, w, wide) {
  const iw = inside(w)
  const f = d.flight
  if (!f) {
    const last = (d.releases || [])[0]
    return card('flight', w, [eyebrow('f-h', iw, 'In flight'),
      line('f-none', iw, [{ t: 'Nothing builds or ships now.', c: 'inactive' }]),
      ...(last ? [line('f-last', iw, [{ t: 'Last release ', d: true }, { t: last.tag, b: true }, { t: ' · ' + last.when, d: true }])] : [])])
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
  const n = f.next
  const after = !n ? [] : n.state === 'held'
    ? [line('next', iw, [chip('‖', 'warning'), { t: ' Next build held: ', c: 'warning' }, { t: n.item }])]
    : n.state === 'building'
      ? [line('next', iw, [{ t: '◐', c: 'permission' }, { t: ' Next build: ', c: 'permission' }, { t: n.item }],
        { right: [{ t: n.expected ? n.minutes + ' of ~' + n.expected + ' min' : span(n.minutes) + ' in', c: 'inactive' }] })]
      : [line('next', iw, [{ t: '●', c: 'success' }, { t: ' Built, next to test: ', c: 'success' }, { t: n.item }])]
  return card('flight', w, [
    eyebrow('f-h', iw, 'In flight'),
    line('f-title', iw, [{ t: f.item, b: true }]),
    line('f-meta', iw, meta),
    now != null ? line('f-now', iw, [{ t: ' '.repeat(Math.max(0, Math.min(iw - 3, now - 1))) + 'now', d: true }]) : { k: 'gap', key: 'f-gap' },
    { k: 'paint', key: 'journey', columns: iw, draw: { kind: 'journey', shape, live: f.stages.some((x) => x.state === 'running') } },
    ...(wide ? [{ k: 'gap', key: 'f-gap2' }] : []),
    ...grid,
    ...after,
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

// Usage in one line, for a narrow pane while the week is calm: its bar, %, pace, the calendar and the gate
function usageLine(u, cols, tone, pace) {
  const gate = u.calendar != null ? u.calendar + u.gate_points : null
  const words = [{ t: '  ' + u.week + ' %', b: true }, { t: '  ' + pace, c: tone },
    { t: (u.calendar != null ? ' · calendar ' + u.calendar + ' %' : '') + (gate != null ? ' · pause at ' + gate + ' %' : ''), c: 'inactive' }]
  const bar = Math.max(8, Math.min(30, cols - 8 - segsWidth(words)))      // the words first; the bar takes the rest
  return [line('usage', cols, [{ t: pad('USAGE', 8), d: true, b: true },
    { paint: 'bar', key: 'week', columns: bar, draw: { kind: 'usage', usage: u } }, ...words])]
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
  const gate = u.calendar != null ? u.calendar + u.gate_points : null
  const resets = u.window_resets && u.window_resets !== 'none open' ? ' · resets ' + u.window_resets : ''
  return [card('usage', w, [
    eyebrow('u-h', iw, 'Usage this week'),
    line('u-pct', iw, [{ t: about + u.week + ' %', b: true }, { t: '  ' }, { t: pace, c: tone, b: true }]),
    { k: 'paint', key: 'week', columns: iw, draw: { kind: 'usage', usage: u } },
    ...legend([[{ t: '━', c: tone }, { t: ' used', c: 'inactive' }],
      ...(u.calendar != null ? [[{ t: '┃', b: true }, { t: ' calendar ' + u.calendar + ' %', c: 'inactive' }]] : []),
      ...(gate != null && gate <= 100 ? [[{ t: '┇', c: 'warning' }, { t: ' builds pause at ' + gate + ' %', c: 'warning' }]] : [])], iw),
    { k: 'gap', key: 'u-gap' },
    kv('u-resets', 'Resets', [{ t: u.week_resets || '–' }]),
    kv('u-gate', 'Gate', [{ t: u.gate_points + ' % ahead' + (u.gate_open_from_used != null ? ' · off from ' + u.gate_open_from_used + ' %' : '') }]),
    { k: 'gap', key: 'u-gap2' },
    kv('u-win', '5-hour window', [{ t: about + u.window + ' %', b: true }, { t: resets, c: 'inactive' }]),
    { k: 'paint', key: 'window', columns: iw, draw: { kind: 'mini', fraction: u.window / 100 } },
  ])]
}

// The board at `cols` columns; `ui` says which folds are open
export function board(d, cols, ui = {}, problem = '') {
  const top = header(d, cols, problem)
  if (!d) return { k: 'col', key: 'board', children: top }
  const wide = cols >= WIDE
  const left = Math.floor(((cols - 1) * 2) / 3)
  const third = Math.floor((cols - 2) / 3)
  const children = [...top, ...banner(d, cols), ...stuck(d, cols)]
  if (wide) {
    children.push({ k: 'row', key: 'row-top', gap: 1, children: [inFlight(d, left, true), ...usage(d, cols - 1 - left, true)] })
    children.push({ k: 'row', key: 'row-lists', gap: 1, children: [nextUp(d, third, ui.queueTop), released(d, third), waiting(d, cols - 2 - 2 * third)] })
  } else {
    children.push(inFlight(d, cols, false), ...usage(d, cols, false), nextUp(d, cols, ui.queueTop), released(d, cols), waiting(d, cols))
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
  const parts = r.paused ? ['◐ paused by the usage gate' + (r.paused.until ? ' until about ' + r.paused.until : '')]
    : r.stopping ? ['‖ stops after this item'] : []
  const f = d.flight
  const run = f && f.stages.find((x) => x.state === 'running')
  if (run) {
    parts.push(run.name.toLowerCase() + ' ' + plainBar(run.fraction || 0, 10) + ' ' + run.value +
      (/^of /.test(run.unit) ? '/' + run.unit.slice(3) : run.unit ? ' ' + run.unit : ''))
    if (run.failed) parts.push(run.failed + ' failed')
    if (f.release_eta) parts.push('release ~' + f.release_eta)
  } else if (f) {
    const at = f.stages.find((x) => x.state !== 'done') || f.stages[f.stages.length - 1]
    parts.push(at.name.toLowerCase() + ' ' + (at.state === 'failed' ? '✕ ' : '') + at.detail)
  } else parts.push('idle')
  if (d.usage) parts.push('week ' + d.usage.week + ' %')
  return parts.join(' · ')
}

// What deserves a toast: a stop, a failed test, a release, a new Stuck row; each with the key it is told once by
export function notes(d) {
  const out = []
  const r = d.runner
  if (!r.running && r.stopped) {
    out.push({ key: 'stopped:' + r.stopped.time + ':' + (r.stopped.item || ''), text: 'Runner stopped: ' + (r.stopped.why || 'see /devboard') })
  }
  for (const f of [...((d.testing && d.testing.failed) || []), ...(d.failing || [])]) {
    out.push({ key: 'failed:' + f.test, text: 'Test failed: ' + shortTest(f.test) + ': ' + cut(f.error, 80) })
  }
  const rel = (d.releases || [])[0]
  if (rel) out.push({ key: 'release:' + rel.tag, release: true, text: 'Released ' + rel.tag + ': ' + rel.titles.join('; ') })
  for (const x of d.stuck || []) if (!/^(stopped|failed):/.test(x.key)) out.push({ key: 'stuck:' + x.key, text: 'Stuck: ' + x.what })
  return out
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
