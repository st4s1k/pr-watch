// ticketboard's layout: read.py's JSON laid out as rows of text and buttons for a given width. Pure, no $.
// A row is { key, segs }; a seg is text { t, c, b, d } or a button { btn: { key, label, press, plain } }.
// c is a tone (green, blue, amber, red); register.js turns it into the theme's colour, d draws it dim.

export const STEPS_W = 6
const EDGE = 1
const DISC = 12             // "▸ API-4272" and its gap
const CELLS = STEPS_W + 4   // the six cells and " n/6"
const GAP = 2
const LABEL = 9             // NEXT, WAITS, CHANNEL

export const fit = (s, n) => {
  s = String(s || '')
  if (n <= 0) return ''
  return s.length <= n ? s : s.slice(0, Math.max(0, n - 1)) + '…'
}
const pad = (s, n) => fit(s, n).padEnd(n)

export const segWidth = (s) => (s.btn ? s.btn.label.length + (s.btn.plain ? 0 : 4) : s.t.length)
export const rowWidth = (r) => r.segs.reduce((w, s) => w + segWidth(s), 0)

const T = (t, more = {}) => ({ t, ...more })
const blank = (key) => ({ key, segs: [] })
const label = (t, width) => T(pad(t, width), { b: true, d: true })

const MARK = { done: ['✓', 'green'], now: ['◐', 'blue'], failed: ['✗', 'red'], todo: ['○', null] }
const CELL = { done: ['▰', 'green'], now: ['▰', 'blue'], failed: ['▰', 'red'], todo: ['▱', null] }

// The bar: done steps in their subtask's colour, the rest dim, scaled to `width`
function bar(b, width) {
  const segs = []
  let used = 0
  for (const s of b.segments || []) {
    const n = Math.round((s.steps / Math.max(1, b.total)) * width)
    if (n > 0) segs.push(T('━'.repeat(n), { c: s.tone }))
    used += n
  }
  if (width - used > 0) segs.push(T('━'.repeat(width - used), { d: true }))
  return segs
}

function stepLines(s, cols, rows) {
  const indent = ' '.repeat(EDGE + DISC)
  const room = cols - indent.length - 2 - 11
  for (const st of s.steps) {
    const [m, c] = MARK[st.state] || MARK.todo
    rows.push({
      key: s.key + '-' + st.name,
      segs: [T(indent), T(m + ' ', c ? { c } : { d: true }), T(pad(st.name, 11), st.state === 'todo' ? { d: true } : {}),
        T(fit(st.fact, room), { d: true })],
    })
  }
  if (s.next) {
    rows.push({ key: s.key + '-next', segs: [T(indent + '  '), T(pad('next', 11), { d: true }), T(fit(s.next, room))] })
  }
}

// One subtask's row: edge, the disclosure button with the key, title, six cells, n/6, state
function subtaskRow(s, cols, titleW, stateW, opened) {
  const segs = [T(s.active ? '▌' : ' ', s.active ? { c: 'blue' } : {})]
  segs.push({ btn: { key: 'row-' + s.key, label: (opened ? '▾ ' : '▸ ') + s.key, press: 'toggle:' + s.key, plain: true } })
  segs.push(T(' '.repeat(Math.max(0, DISC - 2 - s.key.length))))
  segs.push(T(pad(s.title, titleW - GAP) + ' '.repeat(GAP)))
  for (const st of s.steps) {
    const [m, c] = CELL[st.state] || CELL.todo
    segs.push(T(m, c ? { c } : { d: true }))
  }
  segs.push(T(` ${s.done}/${s.steps.length}`.padEnd(4), { d: true }))
  segs.push(T(' '.repeat(GAP)))
  segs.push(T(fit(s.state, stateW), s.tone === 'dim' ? { d: true } : { c: s.tone }))
  return { key: 'sub-' + s.key, segs }
}

// clock: { left, checking }, the countdown to the next GitHub check, drawn at the end of the second line
export function board(data, cols, opened = [], problem = '', clock = {}) {
  const rows = []
  if (!data || !data.ok) {
    rows.push({ key: 'why', segs: [T(fit(problem || (data && data.why) || 'reading…', cols), { d: true })] })
    return rows
  }
  const st = data.story
  const now = data.now || ''
  const head = st.key + '  '
  rows.push({
    key: 'title',
    segs: [T(head, { b: true }), T(pad(st.title, cols - head.length - now.length - 1), { b: true }), T(' '), T(now, { d: true })],
  })
  const meta = [st.code, st.kind, data.subtasks.length + ' subtasks', data.branch ? 'on ' + data.branch : '']
    .filter(Boolean).join(' · ') + (data.pinned ? ' · pinned' : '')
  const when = clock.checking ? 'refreshing…' : clock.left != null ? `refresh in ${clock.left} s` : ''
  const metaW = when ? cols - when.length - 1 : cols
  rows.push({ key: 'meta', segs: [T(pad(fit(meta, metaW), metaW), { d: true }), ...(when ? [T(' '), T(when, { d: true })] : [])] })
  if (problem) rows.push({ key: 'problem', segs: [T(fit(problem, cols), { c: 'red' })] })
  rows.push(blank('g1'))

  const b = data.bar
  const count = `   ${b.done} of ${b.total} steps`
  rows.push({ key: 'bar', segs: [...bar(b, Math.max(10, cols - count.length)), T(count)] })
  const legend = []
  for (const l of data.legend) legend.push(T('■ ', { c: l.tone === 'dim' ? undefined : l.tone, d: l.tone === 'dim' }), T(`${l.label} ${l.count}   `, { d: true }))
  legend.push(T(data.planning.done ? 'planning ✓' : 'planning', { d: true }))
  rows.push({ key: 'legend', segs: legend })
  rows.push(blank('g2'))

  if (!data.planning.done) {
    rows.push({ key: 'plan-h', segs: [T('  '), label('PLANNING', 9)] })
    for (const p of data.planning.steps) {
      const [m, c] = MARK[p.state] || MARK.todo
      rows.push({
        key: 'plan-' + p.name,
        segs: [T('  '), T(m + ' ', c ? { c } : { d: true }), T(pad(p.name, 14), p.state === 'todo' ? { d: true } : {}),
          T(fit(p.fact, cols - 18), { d: true })],
      })
    }
    rows.push(blank('g3'))
  }

  if (data.subtasks.length) {
    const fixed = EDGE + DISC + CELLS + GAP
    let stateW = Math.min(30, Math.max(5, ...data.subtasks.map((s) => s.state.length)))
    let titleW = Math.min(44, cols - fixed - stateW)
    if (titleW < 10) {
      titleW = 10
      stateW = Math.max(5, cols - fixed - titleW)
    }
    rows.push({
      key: 'sub-h',
      segs: [T(' '.repeat(EDGE + 2)), label('SUBTASKS', DISC - 2 + titleW), label('STEPS', CELLS + GAP), label('STATE', stateW)],
    })
    for (const s of data.subtasks) {
      const isOpen = opened.includes(s.key)
      rows.push(subtaskRow(s, cols, titleW, stateW, isOpen))
      if (isOpen) stepLines(s, cols, rows)
    }
    rows.push(blank('g4'))
  }

  const acc = data.acceptance
  if (acc.total) {
    rows.push({ key: 'acc-h', segs: [T('  '), label('ACCEPTANCE', 12), T(`${acc.met} of ${acc.total} met`, { d: true })] })
    const acsW = Math.max(9, ...acc.groups.map((g) => g.acs.length + 2))
    const whatW = Math.max(...acc.groups.map((g) => g.what.length))   // "needs" sits right after the longest text
    for (const g of acc.groups) {
      const need = g.need ? '  ' + g.need : ''
      const room = Math.min(whatW, cols - 2 - 2 - acsW - need.length)
      rows.push({
        key: 'acc-' + g.acs,
        segs: [T('  '), T(g.mark + ' ', g.tone === 'dim' ? { d: true } : { c: g.tone }), T(pad(g.acs, acsW)),
          T(need ? pad(g.what, room) : fit(g.what, room), { d: true }), ...(need ? [T(need, { c: 'amber' })] : [])],
      })
    }
    rows.push(blank('g5'))
  }

  const room = cols - 2 - LABEL
  if (data.next) rows.push({ key: 'next', segs: [T('  '), label('NEXT', LABEL), T(fit(data.next, room))] })
  if (data.waits) rows.push({ key: 'waits', segs: [T('  '), label('WAITS', LABEL), T(fit(data.waits, room))] })
  for (const c of data.channels) {
    const open = c.unanswered.length
      ? `${c.unanswered.length} unanswered: ${c.unanswered[0].from} → ${c.unanswered[0].to} ${c.unanswered[0].time}`
      : 'all answered'
    const text = [c.name, c.sides, c.last ? 'last ' + c.last : '', open].filter(Boolean).join(' · ')
    rows.push({
      key: 'chan-' + c.name,
      segs: [T('  '), label('CHANNEL', LABEL), T(fit(text, room), c.unanswered.length ? { c: 'amber' } : { d: true })],
    })
  }
  if (data.next || data.waits || data.channels.length) rows.push(blank('g6'))

  const buttons = []
  const bt = data.buttons
  if (bt.work) buttons.push({ btn: { key: 'work', label: 'WORK.md', press: 'open:work' } })
  if (bt.pr) buttons.push({ btn: { key: 'pr', label: bt.pr_label || 'PR', press: 'open:pr' } })
  if (bt.channel) buttons.push({ btn: { key: 'channel', label: 'Channel', press: 'open:channel' } })
  buttons.push({ btn: { key: 'refresh', label: 'Refresh', press: 'refresh' } })
  if (buttons.length) {
    const segs = [T('  ')]
    buttons.forEach((x, i) => segs.push(...(i ? [T('  ')] : []), x))
    rows.push({ key: 'buttons', segs })
  }
  return rows
}

// The few words under the prompt
export const statusLine = (data) => (data && data.ok ? data.status : undefined)
