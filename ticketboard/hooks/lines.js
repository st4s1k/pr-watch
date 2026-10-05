// ticketboard's layout: read.py's JSON laid out as rows for a given width. Pure, no $.
// A row is { key, segs, hover }; a seg is text { t, c, b, d }, a button { btn }, or a painted strip { paint, alt }:
// register.js draws `paint` as a Raster in the terminal and its `alt` text elsewhere. c is a tone (green, blue,
// amber, red), turned into the theme's colour by register.js. A `hover` row lights up under the pointer.
// The look: no boxes; a gradient story bar, one segmented track per subtask, a dot and a word for its state,
// opened steps as a small tree under their row, keycap buttons at the bottom.

const STEP_MARK = { done: ['✓', 'green'], now: ['◐', 'blue'], failed: ['✗', 'red'], todo: ['○', null] }
const SEG = { done: ['━', 'green'], now: ['━', 'blue'], failed: ['━', 'red'], todo: ['─', null] }

export const fit = (s, n) => {
  s = String(s || '')
  if (n <= 0) return ''
  return s.length <= n ? s : s.slice(0, Math.max(0, n - 1)) + '…'
}
const pad = (s, n) => fit(s, n).padEnd(Math.max(0, n))

export const segWidth = (s) => (s.btn ? s.btn.label.length + (s.btn.plain ? (s.btn.hotkey ? 3 : 0) : 4)
  : s.paint ? s.paint.columns : s.t.length)
export const rowWidth = (r) => r.segs.reduce((w, s) => w + segWidth(s), 0)

const T = (t, more = {}) => ({ t, ...more })
const tone = (c) => (c && c !== 'dim' ? { c } : { d: true })
const blank = (key) => ({ key, segs: [] })
const label = (t, width) => T(pad(t, width), { b: true, d: true })
const spin = (key, c = 'blue') => ({ paint: { key, kind: 'spin', columns: 1, tone: c }, alt: [T('●', { c })] })

// "waits merge · PR #353" → ["waits merge", "#353"]; "drafted · waits #353" → ["drafted", "waits #353"]
export function stateParts(state) {
  const [word, ...rest] = String(state || '').split(' · ')
  return [word, rest.join(' · ').replace(/^PR /, '')]
}

// Right-align `right` after `left` on a row `cols` wide
function spread(left, right, cols) {
  const lw = left.reduce((w, s) => w + segWidth(s), 0)
  const rw = right.reduce((w, s) => w + segWidth(s), 0)
  return [...left, T(' '.repeat(Math.max(1, cols - lw - rw))), ...right]
}

function trackSegs(steps, w) {
  const segs = []
  steps.forEach((st, i) => {
    const [ch, c] = SEG[st.state] || SEG.todo
    if (i) segs.push(T(' '))
    segs.push(T(ch.repeat(w), tone(c)))
  })
  return segs
}

// The opened steps of one subtask: a small tree under its row, then what is next
function stepRows(s, cols, indent, rows) {
  const room = cols - indent - 4 - 2 - 11
  s.steps.forEach((st, i) => {
    const [m, c] = STEP_MARK[st.state] || STEP_MARK.todo
    const last = i === s.steps.length - 1 && !s.next
    const mark = st.state === 'now' && s.group === 'running' ? spin('spin-' + s.key + '-' + st.name) : T(m, tone(c))
    rows.push({
      key: s.key + '-' + st.name,
      segs: [T(' '.repeat(indent)), T(last ? '╰─ ' : '├─ ', { d: true }), mark, T(' '),
        T(pad(st.name, 11), st.state === 'todo' ? { d: true } : {}), T(fit(st.fact, room), { d: true })],
    })
  })
  if (s.next) {
    rows.push({
      key: s.key + '-next',
      segs: [T(' '.repeat(indent)), T('╰─ ', { d: true }), T('→ ', { c: 'blue' }), T(pad('next', 11), { d: true }),
        T(fit(s.next, room))],
    })
  }
}

export function board(data, cols, opened = [], problem = '', clock = {}) {
  const rows = []
  if (!data || !data.ok) {
    rows.push({ key: 'why', segs: [T(' '), T(fit(problem || (data && data.why) || 'reading…', cols - 1), { d: true })] })
    return rows
  }
  const st = data.story
  const subs = data.subtasks

  // Header: key and title, the countdown on the right; then the story's facts
  const when = clock.checking ? [spin('spin-refresh'), T(' refreshing', { d: true })]
    : clock.left != null ? [T(`↻ ${clock.left}s`, { d: true })] : [T(data.now || '', { d: true })]
  const whenW = when.reduce((w, s) => w + segWidth(s), 0)
  const head = [T(' '), T(st.key, { b: true, c: 'blue' }), T('  ')]
  const titleW = cols - 1 - st.key.length - 2 - whenW - 2
  rows.push({ key: 'title', segs: spread([...head, T(fit(st.title, titleW), { b: true })], when, cols) })
  const meta = [st.code, st.kind, subs.length + ' subtasks', data.branch ? 'on ' + data.branch : '',
    data.pinned ? 'pinned' : ''].filter(Boolean).join('  ·  ')
  rows.push({ key: 'meta', segs: [T(' '), T(fit(meta, cols - 1), { d: true })] })
  if (problem) rows.push({ key: 'problem', segs: [T(' '), T(fit(problem, cols - 1), { c: 'red' })] })
  rows.push(blank('g1'))

  // The story bar, its share in big type, the legend under it
  const b = data.bar
  const pct = `${Math.round((b.done / Math.max(1, b.total)) * 100)}%`
  const barW = Math.max(10, cols - 1 - 2 - 4)
  rows.push({
    key: 'bar',
    segs: [T(' '), { paint: { key: 'bar', kind: 'bar', columns: barW, parts: b.segments || [], total: b.total }, alt: barAlt(b, barW) },
      T('  '), T(pct.padStart(4), { b: true })],
  })
  const legend = [T(' ')]
  for (const l of data.legend) legend.push(T('● ', tone(l.tone)), T(`${l.count} ${l.label}`), T('    '))
  legend.push(T(data.planning.done ? '✓ ' : '○ ', data.planning.done ? { c: 'green' } : { d: true }), T('planning', { d: true }))
  rows.push({ key: 'legend', segs: spread(legend, [T(`${b.done} of ${b.total} steps`, { d: true })], cols) })
  rows.push(blank('g2'))

  // Planning, while steps 1–6 are not all done
  if (!data.planning.done) {
    rows.push({ key: 'plan-h', segs: [T('   '), label('PLANNING', 10)] })
    data.planning.steps.forEach((p, i) => {
      const [m, c] = STEP_MARK[p.state] || STEP_MARK.todo
      const last = i === data.planning.steps.length - 1
      rows.push({
        key: 'plan-' + p.name,
        segs: [T('   '), T(last ? '╰─ ' : '├─ ', { d: true }), T(m, tone(c)), T(' '),
          T(pad(p.name, 14), p.state === 'todo' ? { d: true } : {}), T(fit(p.fact, cols - 23), { d: true })],
      })
    })
    rows.push(blank('g3'))
  }

  // Subtasks: edge, ▸ key, title, the six-step track, n/6, a dot and a word, the PR or what it waits on
  if (subs.length) {
    const segW = cols >= 90 ? 2 : 1
    const trackW = 6 * segW + 5
    const words = subs.map((s) => stateParts(s.state))
    const wordW = Math.min(12, Math.max(...words.map((w) => w[0].length)))
    const detailW = Math.min(14, Math.max(0, ...words.map((w) => w[1].length)))
    const fixed = 1 + 12 + 2 + trackW + 2 + 3 + 3 + 2 + wordW + 2 + detailW
    const titleW = Math.max(8, cols - fixed)
    rows.push({
      key: 'sub-h',
      segs: [T(' '.repeat(3)), label('SUBTASK', 12 + titleW), label('PROGRESS', trackW + 8), label('STATE', 2 + wordW + 2 + detailW)],
    })
    subs.forEach((s, i) => {
      const isOpen = opened.includes(s.key)
      const [word, detail] = words[i]
      const dot = s.group === 'running' ? spin('spin-' + s.key) : T('●', tone(s.tone))
      rows.push({
        key: 'sub-' + s.key,
        hover: true,
        segs: [T(s.active ? '▎' : ' ', s.active ? { c: 'blue' } : {}),
          { btn: { key: 'row-' + s.key, label: (isOpen ? '▾ ' : '▸ ') + s.key, press: 'toggle:' + s.key, plain: true } },
          T(' '.repeat(Math.max(2, 12 - 2 - s.key.length))),
          T(pad(s.title, titleW), s.group === 'merged' ? { d: true } : {}), T('  '),
          ...trackSegs(s.steps, segW), T('  '),
          T(`${s.done}/${s.steps.length}`, { d: true }), T('   '),
          dot, T(' '), T(pad(word, wordW), tone(s.tone)), T('  '), T(pad(detail, detailW), { d: true })],
      })
      if (isOpen) stepRows(s, cols, 3, rows)
    })
    rows.push(blank('g4'))
  }

  // Acceptance criteria, grouped by state
  const acc = data.acceptance
  if (acc.total) {
    rows.push({ key: 'acc-h', segs: spread([T('   '), label('ACCEPTANCE', 10)], [T(`${acc.met} of ${acc.total} met`, { d: true })], cols) })
    const acsW = Math.max(9, ...acc.groups.map((g) => g.acs.length + 2))
    const whatW = Math.max(...acc.groups.map((g) => g.what.length))
    for (const g of acc.groups) {
      const need = g.need ? [T('  ·  ', { d: true }), T(g.need, { c: 'amber' })] : []
      const needW = g.need ? 5 + g.need.length : 0
      const room = Math.min(whatW, cols - 3 - 2 - acsW - needW)
      rows.push({
        key: 'acc-' + g.acs,
        segs: [T('   '), T(g.mark + ' ', tone(g.tone)), T(pad(g.acs, acsW)), T(need.length ? pad(g.what, room) : fit(g.what, room), { d: true }), ...need],
      })
    }
    rows.push(blank('g5'))
  }

  // Next, waits, chats: a coloured word, then the line
  const room = cols - 3 - 8
  if (data.next) rows.push({ key: 'next', segs: [T('   '), T(pad('Next', 8), { b: true, c: 'blue' }), T(fit(data.next, room))] })
  if (data.waits) rows.push({ key: 'waits', segs: [T('   '), T(pad('Waits', 8), { b: true, c: 'amber' }), T(fit(data.waits, room))] })
  for (const c of data.channels) {
    const open = c.unanswered.length
      ? `${c.unanswered.length} unanswered: ${c.unanswered[0].from} → ${c.unanswered[0].to} ${c.unanswered[0].time}`
      : 'all answered'
    const text = [c.name, c.sides, c.last ? 'last ' + c.last : '', open].filter(Boolean).join('  ·  ')
    rows.push({
      key: 'chan-' + c.name,
      segs: [T('   '), T(pad('Chat', 8), { b: true, d: true }), T(fit(text, room), c.unanswered.length ? { c: 'amber' } : { d: true })],
    })
  }
  if (data.next || data.waits || data.channels.length) rows.push(blank('g6'))

  // Keycap buttons: the key, then what it opens
  const bt = data.buttons
  const buttons = []
  if (bt.work) buttons.push({ btn: { key: 'work', label: 'WORK.md', press: 'open:work', plain: true, hotkey: 'w' } })
  if (bt.pr) buttons.push({ btn: { key: 'pr', label: bt.pr_label || 'PR', press: 'open:pr', plain: true, hotkey: 'p' } })
  if (bt.channel) buttons.push({ btn: { key: 'channel', label: 'Chat', press: 'open:channel', plain: true, hotkey: 'c' } })
  buttons.push({ btn: { key: 'refresh', label: 'Refresh', press: 'refresh', plain: true, hotkey: 'r' } })
  const segs = [T('   ')]
  buttons.forEach((x, i) => segs.push(...(i ? [T('     ')] : []), x))
  rows.push({ key: 'buttons', segs })
  return rows
}

// The story bar as text, for a surface with no Raster: each part in its colour, then the track
function barAlt(b, width) {
  const segs = []
  let used = 0
  for (const s of b.segments || []) {
    const n = Math.min(width - used, Math.round((s.steps / Math.max(1, b.total)) * width))
    if (n > 0) segs.push(T('━'.repeat(n), { c: s.tone }))
    used += Math.max(0, n)
  }
  if (width - used > 0) segs.push(T('━'.repeat(width - used), { d: true }))
  return segs
}

// The few words under the prompt
export const statusLine = (data) => (data && data.ok ? data.status : undefined)
