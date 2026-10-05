// devboard's words: what each block and the status line say, from progress.py --json. Pure functions, no $: the
// pane (register.js) only turns these rows into elements. A row is { text, color?, dim?, wrap?, end? }; `end` marks
// a runner session that gets an End button.

const cut = (text, size) => (text.length <= size ? text : text.slice(0, size - 1) + '…')

// Spans as pr-watch says them: min, h, d, then w (never months)
export function span(minutes) {
  if (minutes < 60) return minutes + ' min'
  if (minutes < 1440) return Math.round(minutes / 60) + ' h'
  if (minutes < 10080) return Math.round(minutes / 1440) + ' d'
  return Math.round(minutes / 10080) + ' w'
}

const units = (cost) => (cost == null ? '' : ' · ' + cost.toFixed(2) + ' M units')
const shortTest = (test) => test.split('.').pop()

function runner(d) {
  const r = d.runner
  if (!r.running) {
    const s = r.stopped || {}
    return [
      { text: 'STOPPED' + (s.time ? ' at ' + s.time : ''), color: 'error', bold: true },
      ...(s.item ? [{ text: 'on: ' + s.item, wrap: true }] : []),
      ...(s.why ? [{ text: 'why: ' + s.why, wrap: true }] : []),
      ...(s.said ? [{ text: 'its session said: ' + s.said, wrap: true, color: 'warning' }] : []),
      { text: 'last line: ' + r.last, dim: true },
    ]
  }
  if (r.paused) {
    return [
      { text: 'paused by the usage gate' + (r.paused.until ? ' until about ' + r.paused.until : ''), color: 'warning' },
      { text: 'looks again at ' + r.paused.next_look, dim: true },
    ]
  }
  return [{ text: 'running', color: 'success' }, { text: r.last, dim: true }]
}

function watchdog(d) {
  const w = d.watchdog
  return [
    w.running
      ? { text: 'running · doctor sessions ' + w.doctors + ' of ' + w.doctors_max + ' in 12 h', color: 'success' }
      : { text: 'not running (run-queue.sh start starts it)', color: 'warning' },
    ...(w.last ? [{ text: 'last: ' + w.last, dim: true }] : []),
  ]
}

function building(d) {
  const b = d.building
  const rows = []
  if (b) {
    rows.push({ text: b.item, wrap: true })
    rows.push({ text: span(b.minutes) + ' in' + units(b.cost), dim: true })
    if (b.note) rows.push({ text: 'note: ' + b.note, wrap: true, dim: true })
  }
  if (d.waiting) rows.push({ text: 'built, next to test: ' + d.waiting, wrap: true })
  return rows.length ? rows : [{ text: 'nothing', dim: true }]
}

function testing(d) {
  const t = d.testing
  const rows = []
  if (t) {
    rows.push({ text: t.title + ' (' + t.commit + ')', wrap: true })
    rows.push({ text: span(t.minutes) + ' in' + (t.ends ? ' · ends about ' + t.ends : ''), dim: true })
  }
  if (d.rerunning) {
    rows.push({ text: 'rerunning failed tests alone: ' + d.rerunning.what + ' (' + span(d.rerunning.minutes) + ' in)', wrap: true })
  }
  const failed = new Map()
  for (const f of [...(d.failing || []), ...((t && t.failed) || [])]) failed.set(f.test, f.error)
  for (const [test, error] of failed) rows.push({ text: 'failed: ' + test + ': ' + error, color: 'error', wrap: true })
  return rows.length ? rows : [{ text: 'nothing', dim: true }]
}

function sessions(d) {
  const s = d.sessions || { runner: [], other: [], reviews: [] }
  const rows = s.runner.map((r) => ({
    text: 'runner · ' + r.label + ' · pid ' + r.pid + ' · ' + span(r.minutes) + units(r.cost),
    end: r,
  }))
  if (!s.runner.length) rows.push({ text: 'runner · none', dim: true })
  for (const o of s.other) {
    rows.push({
      text: o.name + ' · ' + o.folder + ' · ' + o.state + ' · ' + span(o.minutes),
      dim: o.state !== 'busy',
    })
  }
  rows.push(
    s.reviews.length
      ? { text: 'PR Watch reviews: ' + s.reviews.join(', '), wrap: true }
      : { text: 'PR Watch reviews: none', dim: true },
  )
  return rows
}

function queue(d) {
  const q = d.queue || { next: [], count: 0, parked: [], flaky: [] }
  const rows = q.next.map((i) => ({
    text: i.n + '. ' + i.title + ' (' + i.size + ' · ' + i.kind + ')',
    bold: i.building,
  }))
  if (q.count > q.next.length) rows.push({ text: q.count + ' in the queue', dim: true })
  rows.push(d.inbox.length ? { text: 'inbox: ' + d.inbox.join('; '), wrap: true } : { text: 'inbox: empty', dim: true })
  if (q.parked.length) rows.push({ text: 'parked: ' + q.parked.join('; '), color: 'warning', wrap: true })
  for (const f of q.flaky.slice(-3).reverse()) {
    rows.push({ text: 'flaky: ' + shortTest(f.test) + ' (' + f.time.slice(5) + ', ' + f.commit + ')', dim: true })
  }
  return rows
}

function releases(d) {
  const r = d.releases || []
  return r.length
    ? r.map((x) => ({ text: x.tag + ' · ' + x.when + ' · ' + x.titles.join('; '), wrap: true }))
    : [{ text: 'none', dim: true }]
}

function usage(d) {
  const u = d.usage
  if (!u) return [{ text: 'usage.py gave nothing', color: 'warning' }]
  const about = u.estimated ? '≈ ' : ''
  const ahead = /ahead/.test(u.pace) && parseInt(u.pace, 10) >= u.gate_points
  return [
    {
      text: 'week ' + about + u.week + ' %' + (u.calendar != null ? ' · calendar ' + u.calendar + ' % · ' + u.pace : ''),
      color: ahead ? 'warning' : undefined,
    },
    { text: '5 h window ' + about + u.window + ' %' + (u.window_resets ? ' · ' + u.window_resets : ''), dim: true },
    {
      text: 'gate: builds pause at ' + u.gate_points + ' points ahead' +
        (u.gate_open_from_used != null ? ', never once ' + u.gate_open_from_used + ' % of the week is used' : ''),
      dim: true,
      wrap: true,
    },
    ...(u.week_resets ? [{ text: 'the week resets ' + u.week_resets, dim: true }] : []),
  ]
}

function log(d) {
  return (d.log || []).map((l) => ({ text: l, dim: true }))
}

// The nine blocks, in the spec's order
export function blocks(d) {
  return [
    { key: 'runner', heading: 'Runner', rows: runner(d) },
    { key: 'watchdog', heading: 'Watchdog', rows: watchdog(d) },
    { key: 'building', heading: 'Being built', rows: building(d) },
    { key: 'testing', heading: 'Being tested', rows: testing(d) },
    { key: 'sessions', heading: 'Sessions', rows: sessions(d) },
    { key: 'queue', heading: 'Queue', rows: queue(d) },
    { key: 'releases', heading: 'Releases', rows: releases(d) },
    { key: 'usage', heading: 'Usage', rows: usage(d) },
    { key: 'log', heading: 'Log · newest first', rows: log(d) },
  ]
}

// The one line under the prompt: a stop or a pause first, else what is built and tested, and the week
export function statusLine(d) {
  const r = d.runner
  if (!r.running) {
    const s = r.stopped || {}
    const failed = (d.failing || [])[0]
    const why = failed ? shortTest(failed.test) : s.why || 'see /devboard'
    return 'runner stopped: ' + cut(s.item || 'no item', 50) + ', ' + cut(why, 60)
  }
  if (r.paused) return 'builds paused by the gate' + (r.paused.until ? ' until ' + r.paused.until : '')
  const parts = []
  if (d.building) parts.push('building ' + cut(d.building.item, 45) + ' (' + span(d.building.minutes) + ')')
  if (d.testing) {
    parts.push('testing ' + d.testing.commit + (d.testing.ends ? ' till ' + d.testing.ends : ''))
    if (d.testing.failed && d.testing.failed.length) parts.push(d.testing.failed.length + ' failed')
  }
  if (!parts.length) parts.push('idle')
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
