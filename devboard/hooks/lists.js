// devboard's list cards: Next up, Released, Waiting on the side, Sessions and the runner's log. Pure functions, no $.
// A card is { k: 'card', key, width, edge, children }; its inside is `width - 4` (a round border and one space
// each side). Text has three levels: plain, muted (the theme's "inactive") and faint (dim); colour only for state.
import { cut, line, pad, padStart, span, width } from './text.js'

export const inside = (w) => w - 4
export const card = (key, w, children, more = {}) => ({ k: 'card', key, width: w, edge: more.edge || 'dim', bg: more.bg, children })
export const eyebrow = (key, w, title, extra, more = {}) =>
  line(key, w, [{ t: title.toUpperCase(), d: true, b: true }, ...(extra ? [{ t: '  ' + extra, c: 'inactive' }] : [])], more)

export const KIND_COLOR = { bug: 'error', behaviour: 'permission', feature: 'success', docs: 'inactive' }
export const kindSeg = (size, kind) => ({ t: size + ' · ' + kind, ...(KIND_COLOR[kind] ? { c: KIND_COLOR[kind] } : { d: true }) })
const shortTest = (test) => test.split('.').pop()
export const units = (m) => (m >= 10 ? m.toFixed(1) : m.toFixed(2)) + ' M units'

export const QUEUE_ROWS = 4                       // Next up shows this many items; the rest scroll into them
export const clampTop = (top, n) => Math.max(0, Math.min(top, n - QUEUE_ROWS))

// The whole queue, QUEUE_ROWS at a time from `top`: the wheel over the card or its ▲ ▼ move the window (register.js)
export function nextUp(d, w, top = 0) {
  const q = d.queue || { next: [], count: 0 }
  const iw = inside(w)
  const from = clampTop(top, q.next.length)
  const shown = q.next.slice(from, from + QUEUE_ROWS)
  const kindW = Math.max(0, ...q.next.map((i) => width(i.size + ' · ' + i.kind)))   // all of them: no jump as it scrolls
  const rows = shown.map((i, k) => {
    const kind = kindSeg(i.size, i.kind)
    return line('n' + k, iw, [{ t: padStart(String(i.n), 2) + '  ', d: true }, { t: i.title, ...(i.building ? { b: true } : {}) }],
      { right: [{ ...kind, t: pad(kind.t, kindW) }] })
  })
  const scrolls = q.next.length > QUEUE_ROWS
  const extra = scrolls ? (from + 1) + '–' + (from + shown.length) + ' of ' + q.count : q.count + ' in the queue'
  return card('next', w, [
    eyebrow('next-h', iw, 'Next up', extra,
      scrolls ? { buttons: [{ key: 'q-up', label: '▲' }, { key: 'q-down', label: '▼' }] } : {}),
    ...(rows.length ? rows : [line('n0', iw, [{ t: 'The queue is empty.', d: true }])]),
  ])
}

export function released(d, w) {
  const iw = inside(w)
  const fresh = new Set((d.released || []).map((x) => x.tag))
  const shown = (d.releases || []).slice(0, 3)
  const rows = []
  shown.forEach((x, i) => {
    const last = i === shown.length - 1
    rows.push(line('r' + i, iw, [{ t: i ? '○ ' : '● ', c: 'success' }, { t: x.tag, b: true, ...(fresh.has(x.tag) ? { c: 'success' } : {}) },
      { t: '  ' + x.when, d: true }], { right: x.cost != null ? [{ t: units(x.cost), c: 'inactive' }] : undefined }))
    rows.push(line('r' + i + 't', iw, [{ t: last ? '  ' : '│ ', d: true }, { t: x.titles.join('; ') }]))
  })
  return card('released', w, [
    eyebrow('rel-h', iw, 'Released', fresh.size ? fresh.size + ' new since you last looked' : ''),
    ...(rows.length ? rows : [line('r0', iw, [{ t: 'Nothing released yet.', d: true }])]),
  ])
}

// Waiting on the side: a label, a count in a tinted box, one line of what it is
export function waiting(d, w) {
  const iw = inside(w)
  const q = d.queue || { parked: [], flaky: [] }
  const wd = d.watchdog
  const chip = (n, tone) => ({ t: ' ' + n + ' ', ...{ amber: { bg: 'subtle', c: 'warning', b: true }, green: { bg: 'diffAdded', b: true },
    red: { bg: 'diffRemoved', b: true }, grey: { bg: 'subtle' } }[tone] })
  const lastFlaky = q.flaky[q.flaky.length - 1]
  const doctors = wd.doctors + ' / ' + wd.doctors_max
  const chipW = Math.max(width(doctors), String(d.inbox.length).length, String(q.flaky.length).length)
  const row = (key, label, count, tone, what, style = { c: 'inactive' }) =>
    line(key, iw, [{ t: pad(label, 9), c: 'inactive' }, chip(padStart(String(count), chipW), tone), { t: '  ' }, { t: what, ...style }])
  return card('waiting', w, [
    eyebrow('wait-h', iw, 'Waiting on the side'),
    row('inbox', 'Inbox', d.inbox.length, d.inbox.length ? 'amber' : 'grey', d.inbox.length ? d.inbox.join(' · ') : 'empty',
      d.inbox.length ? {} : { d: true }),
    row('flaky', 'Flaky', q.flaky.length, q.flaky.length ? 'amber' : 'grey',
      lastFlaky ? 'last ' + lastFlaky.time.slice(5) + ' · ' + shortTest(lastFlaky.test) : 'none', lastFlaky ? { c: 'inactive' } : { d: true }),
    row('parked', 'Parked', q.parked.length, q.parked.length ? 'red' : 'grey',
      q.parked.length ? q.parked.join(' · ') : 'nothing waits for you', q.parked.length ? { c: 'warning' } : { d: true }),
    row('doctors', 'Doctors', doctors, wd.doctors >= wd.doctors_max ? 'red' : wd.doctors ? 'amber' : 'green',
      wd.last || 'none in 12 h', { c: 'inactive' }),
  ])
}

// One session: its dot (a busy one pulses), its name, its state and age; under it what it waits for, else its folder,
// and input typed into it and not sent, in amber
function session(key, w, s, more = {}) {
  const dot = s.state === 'busy' ? { paint: 'dot', key: 'dot-' + key, color: 'success' }
    : { t: '●', ...(s.state === 'idle' ? { d: true } : s.state === 'running' ? { c: 'success' } : { c: 'warning' }) }
  const age = s.minutes != null ? ' · ' + span(s.minutes) : ''
  const rows = [line(key, w, [dot, { t: ' ' + s.name, ...(more.bold ? { b: true } : {}) }],
    { right: s.state || age ? [{ t: (s.state || '') + age, c: 'inactive' }] : undefined, buttons: more.buttons })]
  if (s.detail || s.folder) rows.push(line(key + '-f', w, [{ t: '  ' + (s.detail || s.folder), d: true }]))
  if (s.unsent) rows.push(line(key + '-u', w, [{ t: '  ✎ typed, not sent: ', c: 'warning' }, { t: s.unsent, c: 'warning' }]))
  return rows
}

function group(key, w, title, count, rows, empty) {
  return {
    k: 'col', key, width: w,
    children: [line(key + '-h', w, [{ t: title, b: true, c: 'inactive' }, { t: '  ' + count, d: true }]),
      ...(rows.length ? rows : [line(key + '-e', w, [{ t: empty, d: true }])])],
  }
}

export function sessions(d, w, ui, wide) {
  const iw = inside(w)
  const s = d.sessions || { runner: [], other: [], reviews: [] }
  const count = (state) => s.other.filter((o) => o.state === state).length
  const rest = s.other.length - count('busy') - count('idle')
  const head = eyebrow('ses-h', iw, 'Sessions',
    count('busy') + ' busy · ' + count('idle') + ' idle' + (rest ? ' · ' + rest + ' blocked' : '') +
    ' · runner ' + s.runner.length + ' · PR Watch ' + s.reviews.filter((r) => r.kind !== 'timer').length,
    { buttons: [{ key: 'show', label: ui.sessions ? 'Hide' : 'Show' }, { key: 'log', label: ui.log ? 'Hide log' : 'Log' }] })
  if (!ui.sessions) return card('sessions', w, [head])
  const cols = wide ? 3 : 1
  const gw = wide ? Math.floor((iw - 2 * 2) / 3) : iw
  const order = { busy: 0, blocked: 1, idle: 2 }
  const others = [...s.other].sort((a, b) => (order[a.state] ?? 1) - (order[b.state] ?? 1) || a.minutes - b.minutes)
  const shownOthers = others.slice(0, 8)
  const groups = [
    group('g-runner', gw, 'Runner', s.runner.length, s.runner.flatMap((r) => session('s-' + r.pid, gw,
      { name: r.label + ' · pid ' + r.pid, state: 'busy', minutes: r.minutes, folder: r.cost != null ? r.cost.toFixed(2) + ' M units so far' : '' },
      { bold: true, buttons: [{ key: 'end-' + r.pid, label: 'End', end: r }] })),
      d.testing ? 'The suite runs without a Claude session.' : d.tests_job && d.tests_job.state === 'running'
        ? 'The tests job runs without a Claude session.' : 'No runner session now.'),
    group('g-reviews', gw, 'PR Watch', s.reviews.filter((r) => r.kind !== 'timer').length,
      s.reviews.flatMap((r, i) => session('rv' + i, gw, r)), 'No PR Watch sessions.'),
    group('g-yours', gw, 'Your pr-watch sessions', s.other.length, [
      ...shownOthers.flatMap((o) => session('s-' + (o.pid || o.name), gw, o)),
      ...(others.length > shownOthers.length ? [line('more', gw, [{ t: (others.length - shownOthers.length) + ' more', d: true }])] : []),
      ...(s.elsewhere ? [line('elsewhere', gw, [{ t: '+ ' + s.elsewhere + ' other Claude session' + (s.elsewhere > 1 ? 's' : '') + ' on this Mac', d: true }])] : []),
    ], 'None open.'),
  ]
  return card('sessions', w, [head, { k: cols > 1 ? 'row' : 'col', key: 'groups', gap: 2, children: groups }])
}

const OK = /READY|ALL CHECKS PASSED|released v|pushed \w+ to main|quick checks|\w{7} parses|^tests v\S+: passed/
const WARN = /stopping|stopped|watchdog|failed|FAIL|parked|no result line|paused|limit|does not parse|already queued|: place \d+ of/

export function log(d, w) {
  const iw = inside(w)
  return card('log', w, [
    eyebrow('log-h', iw, 'Runner log', 'newest first · queue.log'),
    ...(d.log || []).map((l, i) => {
      const when = (l.match(/^((?:yesterday |[A-Z][a-z]{2} |\d+ \S+ )?\d\d:\d\d) /) || ['', ''])[1]
      const text = l.slice(when ? when.length + 1 : 0)
      return line('l' + i, iw, [{ t: pad(when, 5) + '  ', d: true },
        { t: cut(text, 400), ...(OK.test(text) ? { c: 'success' } : WARN.test(text) ? { c: 'warning' } : { c: 'inactive' }) }])
    }),
  ])
}
