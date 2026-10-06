// @ts-nocheck: not converted yet (the TypeScript upgrade, step by step)
// ticketboard's layout: read.py's JSON laid out as rows for a given width. Pure, no $.
// A row is { key, segs, hover }; a seg is text { t, c, b, d }, a button { btn }, or a painted strip { paint, alt }:
// register.js draws `paint` as a Raster in the terminal and its `alt` text elsewhere. c is a tone (green, blue,
// amber, red), turned into the theme's colour by register.js. A `hover` row lights up under the pointer.
// The look: rounded cards with padding (story, planning, subtasks, acceptance, next), a gradient story bar, one
// segmented track per subtask, a dot and a word for its state, opened steps as a small tree, keycap buttons.

const STEP_MARK = { done: ['✓', 'green'], now: ['◐', 'blue'], failed: ['✗', 'red'], todo: ['○', null] }
const SEG = { done: ['━', 'green'], now: ['━', 'blue'], failed: ['━', 'red'], todo: ['─', null] }   // thin, as devboard's

export const fit = (s, n) => {
  s = String(s || '')
  if (n <= 0) return ''
  return s.length <= n ? s : s.slice(0, Math.max(0, n - 1)) + '…'
}
const pad = (s, n) => fit(s, n).padEnd(Math.max(0, n))

export const segWidth = (s) => (s.btn ? s.btn.label.length + (s.btn.plain ? (s.btn.hotkey ? 3 : 0) : 4)
  : s.paint ? s.paint.columns : s.input ? s.input.columns : s.t.length)
export const rowWidth = (r) => r.segs.reduce((w, s) => w + segWidth(s), 0)

const T = (t, more = {}) => ({ t, ...more })
const tone = (c) => (c && c !== 'dim' ? { c } : { d: true })
const blank = (key) => ({ key, segs: [] })
const label = (t, width) => T(pad(t, width), { b: true, d: true })
const spin = (key, c = 'blue') => ({ paint: { key, kind: 'spin', columns: 1, tone: c }, alt: [T('●', { c })] })

// "waits merge · PR #353" → ["waits merge", "#353"]; "drafted · waits #353" → ["drafted", "waits #353"]
// A row's id: its key, or key@repo for a key whose Where names several repos
export const rowId = (s) => s.id || s.key

export function stateParts(state) {
  const [word, ...rest] = String(state || '').split(' · ')
  return [word, rest.join(' · ').replace(/^PR /, '')]
}

// The row's last column: its PRs as buttons, or the words of what it waits on
function detailSegs(s, detail, width) {
  if (!(s.prs || []).length) return [T(pad(detail, width), { d: true })]
  const c = chips(s.prs, width, rowId(s) === s.key ? '' : 'row-' + rowId(s) + '-')   // the opened lines use rowId + '-'
  return [...c.segs, T(' '.repeat(Math.max(0, width - c.width)))]
}

// Right-align `right` after `left` on a row `cols` wide
function spread(left, right, cols) {
  const lw = left.reduce((w, s) => w + segWidth(s), 0)
  const rw = right.reduce((w, s) => w + segWidth(s), 0)
  return [...left, T(' '.repeat(Math.max(1, cols - lw - rw))), ...right]
}

const prBtn = (p, scope = '') => ({
  btn: { key: 'pr-' + scope + p.number, label: '#' + p.number, press: 'url:' + p.url, plain: true, dim: p.state === 'MERGED' },
})

// A PR's colour: its state's tone while open (red needs you, blue CI running, green approved, amber waits), dim merged
const prTone = (p) => (p.state === 'MERGED' ? { d: true } : tone(p.tone))

// The PR numbers of a row, each after a dot in its colour, as many as fit in `width`, then "+n"
function chips(prs, width, scope) {
  const out = []
  let used = 0
  for (let i = 0; i < prs.length; i++) {
    const w = String(prs[i].number).length + 2 + (out.length ? 1 : 0)
    const more = prs.length - i - 1
    if (used + w + (more ? 3 : 0) > width && out.length) {
      out.push(T(' +' + (prs.length - i), { d: true }))
      used += String(prs.length - i).length + 2
      break
    }
    if (out.length) out.push(T(' '))
    out.push(T('•', prTone(prs[i])), prBtn(prs[i], scope))
    used += w
  }
  return { segs: out, width: used }
}

const chipsWidth = (prs) => prs.reduce((w, p, i) => w + String(p.number).length + 2 + (i ? 1 : 0), 0)

const plural = (n, word) => n + ' ' + word + (n === 1 ? '' : 's')

// An open PR's line end: its state word, then CI, approvals, comments and change requests not already in the word
function prDetails(p) {
  if (p.state === 'MERGED') return [T('merged', { c: 'green' })]
  const out = [T(p.status, tone(p.tone))]
  const more = []
  if (p.ci_state === 'failed' && p.status !== 'CI failed') more.push(T('CI failed' + (p.ci_failed.length ? ' (' + p.ci_failed.join(', ') + ')' : ''), { c: 'red' }))
  if (p.ci_state === 'running' && p.status !== 'CI running') more.push(T('CI running', { c: 'blue' }))
  if (p.ci_state === 'passed') more.push(T('CI passed', { d: true }))
  if (p.ci_optional) more.push(T(p.ci_optional + ' optional failed', { d: true }))
  if (p.approvals) more.push(T(plural(p.approvals, 'approval'), { c: 'green' }))
  if (p.comments && !/comment/.test(p.status)) more.push(T(plural(p.comments, 'comment'), { c: 'red' }))
  if (p.changes && p.status !== 'changes asked') more.push(T('changes asked', { c: 'red' }))
  for (const m of more) out.push(T(' · ', { d: true }), m)
  return out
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

// Words into lines of at most `width` characters
export function wrap(text, width) {
  const lines = []
  let line = ''
  for (const word of String(text || '').split(/\s+/).filter(Boolean)) {
    if (line && (line + ' ' + word).length > width) {
      lines.push(line)
      line = ''
    }
    line = line ? line + ' ' + word : fit(word, width)
  }
  if (line) lines.push(line)
  return lines
}

// The opened steps of one subtask: a small tree under its row, then what is next
function stepRows(s, cols, indent, rows) {
  const room = cols - indent - 4 - 2 - 11
  s.steps.forEach((st, i) => {
    const [m, c] = STEP_MARK[st.state] || STEP_MARK.todo
    const last = i === s.steps.length - 1 && !s.next && !(s.prs || []).length
    const mark = st.state === 'now' && s.group === 'running' ? spin('spin-' + rowId(s) + '-' + st.name) : T(m, tone(c))
    rows.push({
      key: rowId(s) + '-' + st.name,
      segs: [T(' '.repeat(indent)), T(last ? '╰─ ' : '├─ ', { d: true }), mark, T(' '),
        T(pad(st.name, 11), st.state === 'todo' ? { d: true } : {}), T(fit(st.fact, room), { d: true })],
    })
  })
  for (const p of s.prs || []) {
    let state = prDetails(p)
    let stateW = state.reduce((n, x) => n + segWidth(x), 0)
    while (stateW > cols - indent - 3 - 6 - 12 && state.length > 1) {
      state = state.slice(0, -2)                                   // the least important detail goes first
      stateW = state.reduce((n, x) => n + segWidth(x), 0)
    }
    const num = '#' + p.number
    rows.push({
      key: rowId(s) + '-pr-' + p.number,
      segs: spread([T(' '.repeat(indent)), T('├─ ', { d: true }), prBtn(p, rowId(s) + '-'), T(' '.repeat(Math.max(1, 6 - num.length))),
        T(fit((p.follow ? 'follow-up: ' : '') + p.title, cols - indent - 3 - 6 - stateW - 2), { d: true })], state, cols),
    })
  }
  if (s.blocker) {
    // The blocker in WORK.md's own words, under the steps: up to four lines
    wrap(s.blocker, room).slice(0, 4).forEach((line, i, all) => rows.push({
      key: rowId(s) + '-blocker-' + i,
      segs: [T(' '.repeat(indent)), T(i ? '│  ' : '├─ ', { d: true }), T(i ? ' ' : '!', { c: 'amber' }), T(' '),
        T(pad(i ? '' : 'blocked', 11), { c: 'amber' }), T(i === all.length - 1 && wrap(s.blocker, room).length > 4 ? fit(line + ' …', room) : line, { d: true })],
    }))
  }
  if (s.next) {
    rows.push({
      key: rowId(s) + '-next',
      segs: [T(' '.repeat(indent)), T('╰─ ', { d: true }), T('→ ', { c: 'blue' }), T(pad('next', 11), { d: true }),
        T(fit(s.next, room))],
    })
  }
}

// The pane's frame: padding around its edge, and each card's border plus padding inside
export const EDGE_X = 2
export const EDGE_Y = 1
export const CARD_PAD = 1
export const cardWidth = (cols) => cols - 2 * EDGE_X
export const innerWidth = (cols) => cardWidth(cols) - 2 - 2 * CARD_PAD

const card = (key, rows, accent) => ({ k: 'card', key, rows, ...(accent ? { accent } : {}) })

// The board as nodes: cards ({ k: 'card', key, rows }) laid out for innerWidth(cols), and loose rows (the buttons)
// for cardWidth(cols). Story, planning (until done), subtasks, acceptance, next; the buttons under them.
export function board(data, cols, opened = [], problem = '', clock = {}) {
  const w = innerWidth(cols)
  if (clock.view === 'stories' && data && (data.stories || []).length) return storyNodes(data, w, Boolean(clock.showClosed))
  if (!data || !data.ok) {
    const nodes = [card('why', [{ key: 'why', segs: [T(fit(problem || (data && data.why) || 'reading…', w), { d: true })] }])]
    if (data && (data.stories || []).length) nodes.push({ k: 'row', key: 'buttons', segs: [T(' '.repeat(1 + CARD_PAD)), STORIES_BTN] })
    return nodes
  }
  const st = data.story
  const subs = data.subtasks
  const nodes = []

  // Story: key and title with the countdown on the right, its facts, the bar with its share, the legend
  const story = []
  const when = clock.checking ? [spin('spin-refresh'), T(' refreshing', { d: true })]
    : clock.left != null ? [T(`↻ ${clock.left}s`, { d: true })] : [T(data.now || '', { d: true })]
  const whenW = when.reduce((n, x) => n + segWidth(x), 0)
  const titleW = w - st.key.length - 2 - whenW - 2
  story.push({ key: 'title', segs: spread([T(st.key, { b: true, c: 'blue' }), T('  '), T(fit(st.title, titleW), { b: true })], when, w) })
  const meta = [st.code, st.kind, subs.length + ' subtasks', data.branch ? 'on ' + data.branch : '',
    data.pinned ? 'pinned' : ''].filter(Boolean).join('  ·  ')
  story.push({ key: 'meta', segs: [T(fit(meta, w), { d: true })] })
  if (problem) story.push({ key: 'problem', segs: [T(fit(problem, w), { c: 'red' })] })
  story.push(blank('s1'))
  const b = data.bar
  const pct = `${Math.round((b.done / Math.max(1, b.total)) * 100)}%`
  const barW = Math.max(10, w - 2 - 4)
  story.push({
    key: 'bar',
    segs: [{ paint: { key: 'bar', kind: 'bar', columns: barW, parts: b.segments || [], total: b.total }, alt: barAlt(b, barW) },
      T('  '), T(pct.padStart(4), { b: true })],
  })
  // The legend; with no room left, the step count goes first (the percentage says it), then planning
  const legend = []
  const items = data.legend.map((l) => [T('● ', tone(l.tone)), T(`${l.count} ${l.label}`), T('   ')])
  let used = 0
  items.forEach((it, i) => {
    const iw = it.reduce((n, x) => n + segWidth(x), 0)
    const more = items.length - i
    if (legend.length === i * 3 && used + iw <= w - (more > 1 ? 9 : 0)) {
      legend.push(...it)
      used += iw
    } else if (legend.length === i * 3) legend.push(T(`+${more} more`, { d: true }), T('   '))
  })
  const plan = [T(data.planning.done ? '✓ ' : '○ ', data.planning.done ? { c: 'green' } : { d: true }), T('planning', { d: true })]
  const steps = [T(`${b.done} of ${b.total} steps`, { d: true })]
  const widthOf = (xs) => xs.reduce((n, x) => n + segWidth(x), 0)
  const legendRow = widthOf(legend) + widthOf(plan) + 1 + widthOf(steps) <= w ? spread([...legend, ...plan], steps, w)
    : widthOf(legend) + widthOf(plan) <= w ? [...legend, ...plan] : legend
  story.push({ key: 'legend', segs: legendRow })
  nodes.push(card('story', story))

  // Planning, while steps 1–6 are not all done
  if (!data.planning.done) {
    const plan = [{ key: 'plan-h', segs: [label('PLANNING', 10)] }]
    data.planning.steps.forEach((p, i) => {
      const [m, c] = STEP_MARK[p.state] || STEP_MARK.todo
      const last = i === data.planning.steps.length - 1
      plan.push({
        key: 'plan-' + p.name,
        segs: [T(last ? '╰─ ' : '├─ ', { d: true }), T(m, tone(c)), T(' '),
          T(pad(p.name, 14), p.state === 'todo' ? { d: true } : {}), T(fit(p.fact, w - 20), { d: true })],
      })
    })
    nodes.push(card('planning', plan))
  }

  // Subtasks: edge, ▸ key, title, the six-step track, n/6, a dot and a word, the PR or what it waits on
  if (subs.length) {
    const rows = []
    const segW = w >= 86 ? 2 : 1
    const trackW = 6 * segW + 5
    const words = subs.map((s) => stateParts(s.state))
    const wordW = Math.min(12, Math.max(...words.map((x) => x[0].length)))
    const detailW = Math.min(18, Math.max(0, ...subs.map((s, i) => ((s.prs || []).length ? chipsWidth(s.prs) : words[i][1].length))))
    const fixed = 1 + 12 + 2 + trackW + 2 + 3 + 3 + 2 + wordW + 2 + detailW
    const titleW = Math.max(8, w - fixed)
    rows.push({
      key: 'sub-h',
      segs: [T('   '), label('SUBTASK', 12 + titleW), label('PROGRESS', trackW + 8), label('STATE', 2 + wordW + 2 + detailW)],
    })
    subs.forEach((s, i) => {
      const id = rowId(s)
      const isOpen = opened.includes(id)
      const [word, detail] = words[i]
      const dot = s.group === 'running' ? spin('spin-' + id) : T('●', tone(s.tone))
      // A key with a row in each of several repos: the repo leads the title
      const part = s.part ? fit(s.part, Math.max(1, titleW - 2)) : ''
      const title = part ? [T(part, { c: 'blue' }), T(' ' + pad(s.title, titleW - part.length - 1), s.group === 'merged' ? { d: true } : {})]
        : [T(pad(s.title, titleW), s.group === 'merged' ? { d: true } : {})]
      rows.push({
        key: 'sub-' + id,
        hover: true,
        segs: [T(s.active ? '▎' : ' ', s.active ? { c: 'blue' } : {}),
          { btn: { key: 'row-' + id, label: (isOpen ? '▾ ' : '▸ ') + s.key, press: 'toggle:' + id, plain: true } },
          T(' '.repeat(Math.max(2, 12 - 2 - s.key.length))),
          ...title, T('  '),
          ...trackSegs(s.steps, segW), T('  '),
          T(`${s.done}/${s.steps.length}`, { d: true }), T('   '),
          dot, T(' '), T(pad(word, wordW), tone(s.tone)), T('  '), ...detailSegs(s, detail, detailW)],
      })
      if (isOpen) stepRows(s, w, 3, rows)
    })
    nodes.push(card('subtasks', rows))
  }

  // The stack: branches based on other branches, as a tree from main up
  if ((data.stack || []).length) {
    const rows = [{ key: 'stack-h', segs: spread([label('BRANCHES', 10)], [T('open PRs, from the default branch up', { d: true })], w) }]
    for (const line of stackLines(data.stack, data.subtasks, w, data.service)) rows.push(line)
    nodes.push(card('stack', rows))
  }

  // Acceptance criteria, grouped by state
  const acc = data.acceptance
  if (acc.total) {
    const rows = [{ key: 'acc-h', segs: spread([label('ACCEPTANCE', 10)], [T(accSummary(acc), { d: true })], w) }]
    const acsW = Math.max(9, ...acc.groups.map((g) => g.acs.length + 2))
    const whatW = Math.max(...acc.groups.map((g) => g.what.length))
    for (const g of acc.groups) {
      const need = g.need ? [T('  ·  ', { d: true }), T(g.need, { c: 'amber' })] : []
      const needW = g.need ? 5 + g.need.length : 0
      const room = Math.min(whatW, w - 2 - acsW - needW)
      rows.push({
        key: 'acc-' + g.acs,
        segs: [T(g.mark + ' ', tone(g.tone)), T(pad(g.acs, acsW)), T(need.length ? pad(g.what, room) : fit(g.what, room), { d: true }), ...need],
      })
    }
    nodes.push(card('acceptance', rows))
  }

  // Next, what needs you, what is approved, waits, chats: a coloured word, then the line
  const LW = 11
  const room = w - LW
  const next = []
  const prLine = (key, word, c, prs, withStatus) => {
    const segs = [T(pad(word, LW), { b: true, c })]
    let used = 0
    prs.forEach((p, i) => {
      const text = withStatus ? ' ' + p.status : ''
      const width = (i ? 5 : 0) + String(p.number).length + 1 + text.length
      if (used + width > room) return
      if (i) segs.push(T('  ·  ', { d: true }))
      segs.push(prBtn(p, key + '-'), T(text, tone(withStatus ? 'red' : 'dim')))
      used += width
    })
    return { key, segs }
  }
  if ((data.attention || []).length) next.push(prLine('needs', 'Needs you', 'red', data.attention, true))
  if (data.next) next.push({ key: 'next', segs: [T(pad('Next', LW), { b: true, c: 'blue' }), T(fit(data.next, room))] })
  if ((data.approved || []).length) next.push(prLine('approved', 'Approved', 'green', data.approved, false))
  if (data.waits) next.push({ key: 'waits', segs: [T(pad('Waits', LW), { b: true, c: 'amber' }), T(fit(data.waits, room))] })
  // A branch of this story in a repo WORK.md's Where does not name: the board does not read it
  for (const u of data.unlisted || []) {
    next.push({ key: 'unlisted-' + u.repo, segs: [T(pad('Not listed', LW), { b: true, c: 'amber' }),
      T(fit(u.repo + ': ' + u.branches.join(', ') + ' · add the repo to Where in WORK.md', room))] })
  }
  if (next.length) nodes.push(card('next', next))

  // Jira: the story, its subtasks, the tickets they link to, and what is new; Slack: the thread links in the notes
  const jira = jiraRows(clock.jira || data.jira, w, st.key)
  if (jira.length) nodes.push(card('jira', jira))
  const slack = slackRows(data.slack || [], w)
  if (slack.length) nodes.push(card('slack', slack))

  // Sessions: the other Claude sessions on this Mac, to message
  const sess = sessionRows(data, w, clock.talk || {})
  if (sess.length) nodes.push(card('sessions', sess))

  // Channels: the ones this session joined, then the story folder's it has not; each name opens its file
  const chans = channelRows(data, w, clock.rejoining || [], Boolean(clock.auto))
  if (chans.length) nodes.push(card('channels', chans))

  // Keycap buttons under the cards, in line with the cards' text
  const bt = data.buttons
  const buttons = []
  if (bt.work) buttons.push({ btn: { key: 'work', label: 'WORK.md', press: 'open:work', plain: true, hotkey: 'w' } })
  if ((data.stories || []).length) buttons.push(STORIES_BTN)
  buttons.push({ btn: { key: 'refresh', label: 'Refresh', press: 'refresh', plain: true, hotkey: 'r' } })
  const segs = [T(' '.repeat(1 + CARD_PAD))]
  buttons.forEach((x, i) => segs.push(...(i ? [T('     ')] : []), x))
  nodes.push({ k: 'row', key: 'buttons', segs })
  return nodes
}

// The chains as trees, one per repo and default branch: chains that share their start share their lines; the root is
// the default branch by its real name (the repo named too when it is not this one)
function stackLines(chains, subs, w, service = '') {
  const byKey = {}
  for (const s of subs) byKey[s.key] = byKey[s.key] || s          // a key's home row
  const byId = Object.fromEntries(subs.map((s) => [rowId(s), s]))
  const root = { children: new Map() }
  for (const c of chains) {
    let at = root
    const rootKey = 'base:' + (c.repo || '') + ':' + c.base
    const base = at.children.get(rootKey) || { label: (c.repo && c.repo !== service ? c.repo + ' · ' : '') + c.base, children: new Map() }
    at.children.set(rootKey, base)
    at = base
    for (const n of c.nodes) {
      const next = at.children.get(n.branch) || { node: n, repo: c.repo && c.repo !== service ? c.repo : '', children: new Map() }
      at.children.set(n.branch, next)
      at = next
    }
  }
  const rows = []
  const walk = (t, lead, isLast, depth) => {
    const kids = [...t.children.values()]
    if (t.label) rows.push({ key: 'stack-' + t.label, segs: [T('⎇ ', { d: true }), T(t.label, { b: true })] })
    if (t.node) {
      const n = t.node
      const sub = byId[n.id] || byKey[n.key]
      const right = sub ? [T('● ', tone(sub.tone)), T(stateParts(sub.state)[0], tone(sub.tone))] : [T('other story', { d: true })]
      const rightW = right.reduce((x, y) => x + segWidth(y), 0)
      const head = [T(lead + (isLast ? '╰─ ' : '├─ '), { d: true }),
        n.number ? prBtn({ number: n.number, url: n.url, state: 'OPEN' }, 'stack-') : T('no PR', { d: true }),
        T('  '), T(n.branch.replace(/^feature\//, ''), n.mine ? {} : { d: true })]
      const headW = head.reduce((x, y) => x + segWidth(y), 0)
      const title = n.title ? [T('  '), T(fit(n.title, w - headW - 2 - rightW - 2), { d: true })] : []
      rows.push({ key: 'stack-' + (t.repo ? t.repo + ':' : '') + n.branch, segs: spread([...head, ...title], right, w) })
    }
    const nextLead = t.node ? lead + (isLast ? '   ' : '│  ') : lead
    kids.forEach((k, i) => walk(k, nextLead, i === kids.length - 1, depth + 1))
  }
  for (const t of root.children.values()) walk(t, '', true, 0)
  return rows
}

// The Jira card in two parts, each under its heading: what others changed since "mark read" (else since the story's
// last Jira sync), one line each with who and when, the newest last; then the tickets with their status and assignee,
// the closed ones folded into one line. Every key opens it on Jira.
const link = (key, label, url) => ({ btn: { key, label, press: 'url:' + url, plain: true } })
const NEWS_SHOWN = 8
function jiraRows(jira, w, storyKey = '') {
  if (!jira) return []
  if (!jira.ok) return [{ key: 'jira-h', segs: spread([label('JIRA', 10)], [T(fit(jira.why || 'not read', w - 12), { d: true })], w) }]
  const n = jira.new || 0
  const head = 'JIRA' + (storyKey ? ' · ' + storyKey : '')
  const right = n ? [T(`${n} new`, { c: 'amber' }), T('   '), { btn: { key: 'jira-seen', label: 'mark read', press: 'jira-seen', plain: true } }]
    : [T('nothing new', { d: true })]
  const rows = [{ key: 'jira-h', segs: spread([label(head, head.length)], right, w) }]
  const sub = (key, text) => ({ key, segs: [T('  '), T(text, { d: true })] })
  const shown = (jira.events || []).slice(-NEWS_SHOWN)
  const keyW = Math.max(9, ...jira.tickets.map((t) => t.key.length + 2), ...shown.map((e) => e.key.length + 2))
  const gap = (k) => T(' '.repeat(Math.max(1, keyW - k.length)))
  if (n) {
    rows.push(sub('jira-new-h', 'NEW SINCE YOU LAST LOOKED'))
    if (n > shown.length) rows.push({ key: 'jira-earlier', segs: [T('  '), T(`+${n - shown.length} earlier`, { d: true })] })
    const whoW = Math.min(18, Math.max(...shown.map((e) => e.who.length)))
    const atW = Math.max(...shown.map((e) => e.at.length))
    const whatW = Math.max(8, w - 2 - keyW - 2 - whoW - 2 - atW)
    shown.forEach((e, i) => rows.push({
      key: 'jira-ev-' + i,
      segs: [T('  '), link('jira-ev-' + i, e.key, e.url), gap(e.key), T(pad(e.what, whatW)), T('  '),
        T(pad(e.who, whoW), { d: true }), T('  '), T(e.at.padStart(atW), { d: true })],
    }))
    rows.push(blank('jira-g'))
  }
  rows.push(sub('jira-t-h', 'TICKETS'))
  const open = jira.tickets.filter((t) => !t.closed || t.rel === 'story')
  const closed = jira.tickets.filter((t) => t.closed && t.rel !== 'story')
  const statusW = Math.min(16, Math.max(0, ...open.map((t) => t.status.length)) + 2)
  for (const t of open) {
    const left = [T('  '), link('jira-' + t.key, t.key, t.url), gap(t.key), T(pad(t.rel, 9), { d: true }),
      T(pad(t.status, statusW), t.status.toLowerCase() === 'blocked' ? { c: 'amber' } : {})]
    const used = left.reduce((x, y) => x + segWidth(y), 0)
    rows.push({ key: 'jira-t-' + t.key, segs: [...left, T(fit(t.assignee || 'nobody', w - used), t.assignee === 'you' ? {} : { d: true })] })
  }
  if (closed.length) {
    // "3 closed" in the relation and status columns, then their keys as links, as many as fit
    const segs = [T('  '), T(' '.repeat(keyW)), T(pad(closed.length + ' closed', 9 + statusW), { d: true })]
    let used = segs.reduce((x, y) => x + segWidth(y), 0)
    for (let i = 0; i < closed.length; i++) {
      const more = closed.length - i - 1
      if (used + closed[i].key.length + (i ? 2 : 0) + (more ? 4 : 0) > w) {
        segs.push(T(` +${closed.length - i}`, { d: true }))
        break
      }
      if (i) segs.push(T('  '))
      segs.push(link('jira-' + closed[i].key, closed[i].key, closed[i].url))
      used += closed[i].key.length + (i ? 2 : 0)
    }
    rows.push({ key: 'jira-closed', segs })
  }
  return rows
}

// The Slack card: the thread links found in the story's notes, each with its file; no Slack access to read replies yet
function slackRows(links, w) {
  if (!links.length) return []
  const rows = [{ key: 'slack-h', segs: spread([label('SLACK', 10)], [T('links in the story notes · replies not read', { d: true })], w) }]
  links.forEach((l, i) => {
    const file = '  ' + l.file
    rows.push({ key: 'slack-' + i, segs: spread([link('slack-' + i, 'thread', l.url), T('  '), T(fit(l.what || 'no words beside it', w - 10 - file.length), {})], [T(file, { d: true })], w) })
  })
  return rows
}

// How long ago, in a few characters: 40s, 12m, 3h, 2d
export function ago(seconds) {
  const s = Math.max(0, Math.round(seconds || 0))
  return s < 60 ? s + 's' : s < 3600 ? Math.floor(s / 60) + 'm' : s < 86400 ? Math.floor(s / 3600) + 'h' : Math.floor(s / 86400) + 'd'
}

// One row per session: name, repo and branch, busy or idle and since when, message (and close, once talked to).
// Under one with a conversation: its last message (all of them when opened), a delivery notice, the box being typed.
// A session that ended keeps its conversation, dim. `talk` is { convo, open: [keys], composing, draft: [lines] }.
function sessionRows(data, w, talk) {
  const convo = talk.convo || {}
  const live = data.sessions || []
  const ended = Object.keys(convo).filter((k) => !convo[k].closed && !live.some((x) => x.sessionId === k)).map((k) => ({ sessionId: k, name: convo[k].name || k, ended: true }))
  const list = [...live, ...ended]
  if (!list.length) return []
  const rows = [{ key: 'sess-h', segs: spread([label('SESSIONS', 10)], [T('on this Mac', { d: true })], w) }]
  const nameW = Math.min(18, Math.max(...list.map((x) => x.name.length)) + 2)
  const room = w - 3 - 2 - 6
  const msgRow = (key, m) => ({
    key,
    segs: [T(m.dir === 'out' ? '   ↗ ' : '   ↙ ', m.dir === 'out' ? { d: true } : { c: 'blue' }), T(pad(m.at || '', 6), { d: true }),
      T(fit(m.text.replace(/\s*\n\s*/g, ' ⏎ '), room), m.dir === 'out' ? { d: true } : {})],
  })
  for (const x of list) {
    const c = convo[x.sessionId]
    const msgs = (c && !c.closed && c.msgs) || []
    const busy = x.status === 'busy'
    const right = x.ended ? [T('ended', { d: true })]
      : [T(busy ? '● ' : '○ ', busy ? { c: 'blue' } : { d: true }), T(`${x.status || '?'} ${ago(x.for_s)}`.padEnd(10), { d: true }), T('  '),
        { btn: { key: 'message-' + x.sessionId, label: 'message', press: 'message:' + x.sessionId, plain: true, ...(msgs.length ? {} : { dim: true }) } },
        ...(msgs.length ? [T('  '), { btn: { key: 'close-' + x.sessionId, label: 'close', press: 'close:' + x.sessionId, plain: true, dim: true } }] : [])]
    const rightW = right.reduce((n, y) => n + segWidth(y), 0)
    const name = msgs.length
      ? { btn: { key: 'peer-' + x.sessionId, label: fit(x.name, nameW - 2), press: 'peer:' + x.sessionId, plain: true } }
      : T(fit(x.name, nameW - 2), x.ended ? { d: true } : {})
    const nameUsed = msgs.length ? Math.min(x.name.length, nameW - 2) : Math.min(x.name.length, nameW - 2)
    const where = [x.repo, x.branch].filter(Boolean).join(' ')
    rows.push({
      key: 'sess-' + x.sessionId,
      hover: true,
      segs: spread([name, T(' '.repeat(nameW - nameUsed)), T(fit(where, w - nameW - rightW - 1), { d: true })], right, w),
    })
    const shown = (talk.open || []).includes(x.sessionId) ? msgs.slice(-12) : msgs.slice(-1)
    shown.forEach((m, i) => rows.push(msgRow('sess-msg-' + x.sessionId + '-' + i, m)))
    if (c && c.notice) rows.push({ key: 'sess-note-' + x.sessionId, segs: [T('   ◷ ', { c: 'amber' }), T(fit(c.notice, w - 5), { c: 'amber' })] })
    if (talk.composing === x.sessionId) {
      ;(talk.draft || []).forEach((line, i) => rows.push({ key: 'sess-draft-' + i, segs: [T('   │ ', { d: true }), T(fit(line, w - 5))] }))
      rows.push({
        key: 'sess-compose-' + x.sessionId,
        segs: [T('   │ ', { d: true }),
          { input: { key: 'msg-' + x.sessionId, sessionId: x.sessionId, placeholder: (talk.draft || []).length ? 'next line, or Enter to send' : 'what you need from ' + x.name, columns: Math.max(10, w - 5 - 20) } },
          T('  '), { btn: { key: 'send-' + x.sessionId, label: 'send', press: 'send-compose', plain: true } },
          T('  '), { btn: { key: 'cancel-' + x.sessionId, label: 'cancel', press: 'cancel-compose', plain: true, dim: true } }],
      })
      rows.push({ key: 'sess-hint', segs: [T('   ', {}), T(fit('Enter adds a line · Enter on an empty line sends · sent as typed by you', w - 3), { d: true })] })
    }
  }
  return rows
}

// One row per channel: name (opens the file), sides, this session's side, the last message, what is new for it
function channelRows(data, w, rejoining = [], auto = false) {
  const joined = data.joined || []
  const files = new Set(joined.map((c) => c.file))
  const story = (data.channels || []).filter((c) => !files.has(c.file))
  if (!joined.length && !story.length) return []
  const ended = data.joined_ended ? ` · ${data.joined_ended} closed or left` : ''
  const toggle = joined.length ? [T('   '), { btn: { key: 'auto-rejoin', label: 'auto-rejoin ' + (auto ? 'on' : 'off'), press: 'toggle-auto', plain: true, hotkey: 'a', ...(auto ? {} : { dim: true }) } }] : []
  const rows = [{ key: 'chan-h', segs: spread([label('CHANNELS', 10)], [T((joined.length ? 'joined in this session' : 'in the story folder') + ended, { d: true }), ...toggle], w) }]
  const nameW = Math.min(22, Math.max(...[...joined, ...story].map((c) => c.name.length)) + 2)
  // The sides with this session's own in full colour, the others dim; then when the last message came
  const facts = (c, room) => {
    const sides = (c.sides || '').split(' ⇄ ').filter(Boolean)
    const segs = []
    sides.forEach((x, i) => segs.push(...(i ? [T(' ⇄ ', { d: true })] : []), T(x, x === c.me ? {} : { d: true })))
    if (c.last) segs.push(T(' · last ' + c.last, { d: true }))
    const width = segs.reduce((n, x) => n + segWidth(x), 0)
    return width <= room ? segs : [T(fit(segs.map((x) => x.t).join(''), room), { d: true })]
  }
  const line = (c, key, status) => {
    const rightW = status.reduce((n, x) => n + segWidth(x), 0)
    return {
      key,
      segs: spread([{ btn: { key: key + '-open', label: fit(c.name, nameW - 2), press: 'url:' + c.file, plain: true } },
        T(' '.repeat(Math.max(2, nameW - Math.min(c.name.length, nameW - 2)))), ...facts(c, w - nameW - rightW - 1)], status, w),
    }
  }
  for (const c of joined) {
    // Watching (this session's watch runs) or not, what waits for it, and a button to join again when it does not
    const n = c.new.length
    const status = []
    if (n) status.push(T(`${n} new`, { c: 'amber' }), T('  '))
    if (c.watching) status.push(T('● ', { c: 'green' }), T('watching', { d: true }))
    else if (rejoining.includes(c.file)) status.push(spin('spin-rejoin-' + c.name), T(' rejoining', { c: 'blue' }))
    else {
      status.push(T('○ ', { c: 'amber' }), T('not watching', { c: 'amber' }), T('  '),
        { btn: { key: 'rejoin-' + c.name, label: 'rejoin', press: 'rejoin:' + c.file } })
    }
    rows.push(line(c, 'chan-' + c.name, status))
  }
  for (const c of story) {
    const status = c.unanswered.length ? [T(`${c.unanswered.length} unanswered`, { c: 'amber' })] : [T('not joined', { d: true })]
    rows.push(line(c, 'chan-' + c.name, status))
  }
  return rows
}

// The acceptance header: "6 of 6 met" when all are, else how many are in each state ("1 met · 5 in review")
const AC_WORDS = { met: 'met', tested: 'tested', running: 'CI running', failing: 'failing', missing: 'test not found',
  review: 'in review', drafted: 'drafted', open: 'open', waits: 'waiting', untested: 'untested', loose: 'untracked',
  ignored: 'ignored' }
export function accSummary(acc) {
  const nfr = acc.groups.filter((g) => g.acs.startsWith('NFR'))
  const nfrText = nfr.length ? ' · NFR ' + nfr.filter((g) => g.state === 'met').length + ' of ' + nfr.length + ' met' : ''
  if (acc.total && acc.met === acc.total) return `${acc.met} of ${acc.total} met` + nfrText
  const count = {}
  for (const g of acc.groups.filter((x) => !x.acs.startsWith('NFR'))) {
    const n = g.acs.replace(/^AC /, '').split(', ').reduce((sum, part) => {
      const r = part.split('–').map(Number)
      return sum + (r.length === 2 ? r[1] - r[0] + 1 : 1)
    }, 0)
    count[g.state] = (count[g.state] || 0) + n
  }
  return Object.keys(AC_WORDS).filter((k) => count[k]).map((k) => `${count[k]} ${AC_WORDS[k]}`).join(' · ') + nfrText
}

const STORIES_BTN = { btn: { key: 'view-stories', label: 'stories', press: 'view:stories', plain: true, hotkey: 's' } }

// The Stories view: the stories of this repo's local branches, one row each with its branches under it; a press shows
// that story's board, in this session only, until the next pick. The one shown has the blue edge; "this branch" marks
// the checked-out branch's story, which the board follows until a pick. Each row: key and title, the branch mark and
// the other sessions on it, the Jira status. Closed ones fold into one row; branches with no story folder, one line.
function storyNodes(data, w, showClosed) {
  const all = data.stories
  const open = all.filter((s) => !s.closed)
  const closed = all.filter((s) => s.closed)
  const rows = [{ key: 'st-h', segs: spread([label('STORIES', 11)], [T(`${data.service} · local branches`, { d: true })], w) }]
  const tags = (s) => [s.this ? 'this branch' : '', s.sessions.join(', ')].filter(Boolean).join(' · ')
  const keyW = Math.max(...all.map((s) => s.key.length)) + 2
  const statusW = Math.min(14, Math.max(0, ...all.map((s) => s.status.length)))
  // The title keeps at least 20 columns: the tags give way first
  const tagW = Math.max(0, Math.min(28, Math.max(0, ...all.map((s) => tags(s).length)), w - 1 - keyW - 20 - 2 - statusW - 2))
  const titleW = w - 1 - keyW - 2 - statusW - (tagW ? tagW + 2 : 0)
  // The story's local branches under its title, dim, as many as fit
  const branchRow = (s) => ({ key: 'st-b-' + s.key, segs: [T(' '.repeat(1 + keyW)),
    T(fit('⎇ ' + s.branches.map((b) => b.replace(/^feature\//, '')).join(', '), w - 1 - keyW), { d: true })] })
  const line = (s) => ({
    key: 'st-' + s.key,
    hover: true,
    segs: [T(s.shown ? '▎' : ' ', s.shown ? { c: 'blue' } : {}),
      { btn: { key: 'pick-' + s.key, label: pad(s.key, keyW) + pad(s.title, titleW), press: 'pick:' + s.key, plain: true, ...(s.closed ? { dim: true } : {}) } },
      ...(tagW ? [T('  '), T(pad(tags(s), tagW), s.this ? { c: 'blue' } : { d: true })] : []),
      T('  '), T(pad(s.status, statusW), s.status.toLowerCase() === 'blocked' ? { c: 'amber' } : { d: true })],
  })
  const both = (s) => [line(s), ...(s.branches.length ? [branchRow(s)] : [])]
  for (const s of open) rows.push(...both(s))
  if (closed.length) {
    rows.push({ key: 'st-closed', segs: [T(' '), { btn: { key: 'stories-closed', label: (showClosed ? '▾ ' : '▸ ') + closed.length + ' closed', press: 'stories-closed', plain: true, dim: true } }] })
    if (showClosed) for (const s of closed) rows.push(...both(s))
  }
  if ((data.no_story || []).length) {
    rows.push({ key: 'st-loose', segs: [T(' '), T(fit('No story folder: ' + data.no_story.map((b) => b.replace(/^feature\//, '')).join(', '), w - 1), { d: true })] })
  }
  rows.push(blank('st-g'))
  wrap('Pick a story to see its board in this session. It stays until you pick again, whoever switches the branch. ' +
    'Until you pick one, the board shows the story of the checked-out branch.', w)
    .forEach((text, i) => rows.push({ key: 'st-hint-' + i, segs: [T(text, { d: true })] }))
  const btns = [{ btn: { key: 'view-board', label: 'board', press: 'view:board', plain: true, hotkey: 'b' } }]
  if (data.pinned) btns.push({ btn: { key: 'follow-branch', label: 'back to branch', press: 'follow-branch', plain: true, hotkey: 'c' } })
  btns.push({ btn: { key: 'refresh', label: 'Refresh', press: 'refresh', plain: true, hotkey: 'r' } })
  const segs = [T(' '.repeat(1 + CARD_PAD))]
  btns.forEach((x, i) => segs.push(...(i ? [T('     ')] : []), x))
  return [card('stories', rows), { k: 'row', key: 'buttons', segs }]
}

// Every row of the board, cards opened up: for tests and for counting the pane's height
export const allRows = (nodes) => nodes.flatMap((n) => (n.k === 'card' ? n.rows : [n]))
export const height = (nodes) => 2 * EDGE_Y + nodes.reduce((h, n) => h + (n.k === 'card' ? n.rows.length + 2 : 1), 0) +
  Math.max(0, nodes.length - 1)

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
export const statusLine = (data, jira) => (data && data.ok
  ? data.status + (jira && jira.ok && jira.new ? ` · ${jira.new} new on Jira` : '') : undefined)
