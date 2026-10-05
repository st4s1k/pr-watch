// devboard's list cards: Next up, Bugs, Released, Waiting on the side, Sessions and the runner's log. Pure functions,
// no $. A card is { k: 'card', key, width, edge, children }; its inside is `width - 4` (a round border and one space
// each side). Text has three levels: plain, muted (the theme's "inactive") and faint (dim); colour only for state.
// A list card (`list: true`) is drawn by register.js inside a Client region, so a click in it selects it; `selected`
// marks the one selected (the wheel and the arrow keys scroll it).
import { cut, line, pad, padStart, span, width } from './text.js'

export const inside = (w) => w - 4
export const card = (key, w, children, more = {}) => ({ k: 'card', key, width: w, edge: more.edge || 'dim', bg: more.bg, children,
  ...(more.list ? { list: true, selected: !!more.selected } : {}) })
export const eyebrow = (key, w, title, extra, more = {}) =>
  line(key, w, [{ t: title.toUpperCase(), d: true, b: true }, ...(extra ? [{ t: '  ' + extra, c: 'inactive' }] : [])], more)

export const KIND_COLOR = { bug: 'error', behaviour: 'permission', feature: 'success', docs: 'inactive' }
export const kindSeg = (size, kind) => ({ t: size + ' · ' + kind, ...(KIND_COLOR[kind] ? { c: KIND_COLOR[kind] } : { d: true }) })
const shortTest = (test) => test.split('.').pop()
export const units = (m) => (m >= 10 ? m.toFixed(1) : m.toFixed(2)) + ' M units'

export const QUEUE_ROWS = 4                       // a queue shows this many items; the rest scroll into them
export const clampTop = (top, n, rows = QUEUE_ROWS) => Math.max(0, Math.min(top, n - rows))

// The lists that scroll, by card key: their items, how many show at once, their ▲ ▼ buttons (register.js moves them)
export const LISTS = {
  next: { items: (d) => ((d && d.queue) || {}).next || [], rows: QUEUE_ROWS, up: 'q-up', down: 'q-down' },
  bugs: { items: (d) => ((d && d.bugs && d.bugs.queue) || {}).next || [], rows: QUEUE_ROWS, up: 'b-up', down: 'b-down' },
  released: { items: (d) => (d && d.releases) || [], rows: 3, up: 'r-up', down: 'r-down' },
}
export const RELEASE_ROWS = LISTS.released.rows

// One list, QUEUE_ROWS at a time from `top`: the wheel over the card or its ▲ ▼ move the window (register.js). The
// item its runner builds now is in the running blue with a light that moves along it (a painted title)
function listCard(key, w, title, items, count, top, empty, more = [], selected = false) {
  const iw = inside(w)
  const from = clampTop(top, items.length)
  const shown = items.slice(from, from + QUEUE_ROWS)
  const kindW = Math.max(0, ...items.map((i) => width(i.size + ' · ' + i.kind)))   // all of them: no jump as it scrolls
  const rows = shown.map((i, k) => {
    const kind = kindSeg(i.size, i.kind)
    const n = { t: padStart(String(i.n), 2) + '  ', ...(i.building ? { c: 'permission', b: true } : { d: true }) }
    const name = !i.building ? { t: i.title } : (() => {
      const text = cut(i.title, Math.max(1, iw - kindW - 2 - width(n.t)))
      return { paint: 'shimmer', key: 'shine-' + key, columns: width(text), draw: { kind: 'shimmer', text, live: true } }
    })()
    return line(key + k, iw, [n, name], { right: [{ ...kind, t: pad(kind.t, kindW) }] })
  })
  const scrolls = items.length > QUEUE_ROWS
  const extra = scrolls ? (from + 1) + '–' + (from + shown.length) + ' of ' + items.length : count
  return card(key, w, [
    eyebrow(key + '-h', iw, title, extra,
      scrolls ? { buttons: [{ key: LISTS[key].up, label: '▲' }, { key: LISTS[key].down, label: '▼' }] } : {}),
    ...(rows.length ? rows : [line(key + '0', iw, [{ t: empty, d: true }])]),
    ...more.map((segs, i) => line(key + '-m' + i, iw, segs)),
  ], { list: true, selected })
}

export const nextUp = (d, w, top = 0, selected = false) =>
  listCard('next', w, 'Next up', LISTS.next.items(d), ((d.queue || {}).count || 0) + ' in the queue', top, 'The queue is empty.', [], selected)

// The bug runner's list (WORK.md's Bugs), and what waits in inbox/bugs for its next build
export function bugList(d, w, top = 0, selected = false) {
  const inbox = (d.bugs && d.bugs.inbox) || []
  const n = LISTS.bugs.items(d).length
  return listCard('bugs', w, 'Bugs', LISTS.bugs.items(d), n ? n + ' queued for the bug runner' : 'the bug runner\'s list', top, 'No bugs queued.',
    inbox.length ? [[{ t: '+ ' + inbox.length + ' in inbox/bugs: ', c: 'inactive' }, { t: inbox.join(' · '), d: true }]] : [], selected)
}

// What shipped, newest first, RELEASE_ROWS at a time from `top` (a list like Next up: it scrolls once selected)
export function released(d, w, top = 0, selected = false) {
  const iw = inside(w)
  const fresh = new Set((d.released || []).map((x) => x.tag))
  const all = LISTS.released.items(d)
  const from = clampTop(top, all.length, RELEASE_ROWS)
  const shown = all.slice(from, from + RELEASE_ROWS)
  const scrolls = all.length > RELEASE_ROWS
  const rows = []
  shown.forEach((x, k) => {
    const i = from + k
    const last = i === all.length - 1
    rows.push(line('r' + k, iw, [{ t: i ? '○ ' : '● ', c: 'success' }, { t: x.tag, b: true, ...(fresh.has(x.tag) ? { c: 'success' } : {}) },
      { t: '  ' + x.when, d: true }], { right: x.cost != null ? [{ t: units(x.cost), c: 'inactive' }] : undefined }))
    rows.push(line('r' + k + 't', iw, [{ t: last ? '  ' : '│ ', d: true }, { t: x.titles.join('; ') }]))
  })
  const extra = [fresh.size ? fresh.size + ' new since you last looked' : '',
    scrolls ? (from + 1) + '–' + (from + shown.length) + ' of ' + all.length : ''].filter(Boolean).join(' · ')
  return card('released', w, [
    eyebrow('rel-h', iw, 'Released', extra, scrolls ? { buttons: [{ key: 'r-up', label: '▲' }, { key: 'r-down', label: '▼' }] } : {}),
    ...(rows.length ? rows : [line('r0', iw, [{ t: 'Nothing released yet.', d: true }])]),
  ], { list: true, selected })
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
    group('g-runner', gw, 'Runners', s.runner.length, s.runner.flatMap((r) => session('s-' + r.pid, gw,
      { name: (r.lane === 'bugs' ? 'bug ' : '') + r.label + ' · pid ' + r.pid, state: 'busy', minutes: r.minutes,
        folder: r.cost != null ? r.cost.toFixed(2) + ' M units so far' : '' },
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
