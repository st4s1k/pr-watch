// ticketboard: the ticket-workflow skill's progress for one story, in a pane. /ticketboard [key] opens it; Claude
// opens it through the mcp__ticketboard__open tool when the skill starts or resumes a ticket. A status line under the
// prompt says the same in a few words. Every fact comes from `read.py --json` (WORK.md, the tickets folder, git, gh);
// lines.js lays it out, this file draws. Read every 10 s while the pane is open (gh cached 30 s), every 60 s while
// it is closed; the Refresh button asks gh again at once.
// Only in an interactive session whose repo has a folder under the tickets folder (a service repo); anywhere else
// there is no command, no tool and no timer. Read only: it never writes to GitHub, Jira, the tickets folder or a repo.
// Module variables reset on every reload (each save under --plugin-dir); session.start sets them again.
import { board, statusLine } from './lines.js'

const PANE = 'ticketboard'
const OPEN_EVERY_MS = 10000
const CLOSED_EVERY_MS = 60000
const KEY = /^[A-Z][A-Z0-9]+-\d+$/
const COLOUR = { green: 'success', blue: 'permission', amber: 'warning', red: 'error' }

let reader = ''         // read.py's path, set once the session is a service repo
let cwd = ''
let pinned = ''         // a key given to /ticketboard or the tool; '' follows the checked-out branch
let pinHead = null      // the branch checked out when it was pinned: another story's branch ends the pin
let known = false       // a story was found: only then do the timers read
let isOpen = false
let data = null         // read.py's last answer
let problem = ''        // why the last read failed, if it did
let inflight = null     // the read that runs now: one at a time
let opened = []         // subtasks whose steps are shown

// Top-level, so validate can follow $ into them
async function read($, fresh) {
  try {
    const argv = ['/usr/bin/python3', reader, '--json', '--cwd', cwd]
    if (fresh) argv.push('--fresh')
    if (pinned) argv.push('--key', pinned)
    if (pinned && pinHead !== null) argv.push('--pin-head', pinHead)
    const r = await $.process.run(argv, { cwd, timeoutMs: 120000 })
    if (r.exitCode !== 0) throw new Error('exit ' + r.exitCode + ': ' + (r.stderr.trim().split('\n').pop() || ''))
    data = JSON.parse(r.stdout)
    problem = ''
    if (pinned && data.ok && !data.pinned) pinned = ''
    if (pinned && data.ok && pinHead === null) pinHead = data.branch
    if (data.ok) known = true
  } catch (err) {
    problem = 'could not read the board: ' + err.message
  }
  $.ui.status(problem || statusLine(data))
  $.ui.invalidate('ui.render')
}

function refresh($, fresh = false) {
  if (!inflight) inflight = read($, fresh).finally(() => { inflight = null })
  return inflight
}

function pin(key) {
  pinned = key
  pinHead = null                               // the read sets it to the branch checked out now
}

async function show($, unasked) {
  const rows = board(data, 95, opened, problem).length + 2
  const placed = await $.ui.open({ id: PANE, title: 'Ticket board', closeOnEscape: true, rows: Math.min(40, rows) })
  isOpen = !placed || placed.isPlaced !== false
  if (!isOpen && !unasked) $.ui.toast('The ticket board waits: ' + placed.reason)
  return placed
}

async function press($, what) {
  if (what === 'refresh') {
    await refresh($, true)
    return
  }
  if (what.startsWith('toggle:')) {
    const key = what.slice(7)
    opened = opened.includes(key) ? opened.filter((k) => k !== key) : [...opened, key]
    $.ui.invalidate('ui.render')
    return
  }
  const b = (data && data.buttons) || {}
  const target = { 'open:work': b.work, 'open:pr': b.pr, 'open:channel': b.channel }[what]
  if (!target) return
  try {
    const r = await $.process.run(['/usr/bin/open', target], { cwd, timeoutMs: 10000 })
    if (r.exitCode !== 0) $.ui.toast('Could not open it: ' + r.stderr.trim())
  } catch (err) {
    $.ui.toast('Could not open it: ' + err.message)
  }
}

export function register(on) {
  on('session.start', async ($, e, next) => {
    if (!e.isInteractive) return next(e)
    const script = $.plugin.root + '/read.py'
    let probe = null
    try {
      const r = await $.process.run(['/usr/bin/python3', script, '--probe', '--cwd', e.cwd], { cwd: e.cwd, timeoutMs: 20000 })
      probe = r.exitCode === 0 ? JSON.parse(r.stdout) : null
    } catch (err) {
      probe = null
    }
    if (!probe || !probe.service) return next(e)
    reader = script
    cwd = e.cwd
    known = Boolean(probe.key)
    // One set of timers per loaded module; a reload stops them and the new module starts its own
    $.clock.every(OPEN_EVERY_MS, async () => {
      if (isOpen) await refresh($)
    })
    $.clock.every(CLOSED_EVERY_MS, async () => {
      if (!isOpen && known) await refresh($)
    })
    if (known) $.clock.after(1000, () => refresh($))
    try {
      await $.tool.register({
        name: 'open',
        description: 'Open the ticket board: a pane with one Jira story\'s progress (its subtasks, their steps 7 to 11 of the ' +
          'ticket-workflow skill, the acceptance criteria, what is next and what waits), read from the story folder\'s ' +
          'WORK.md, git and gh. Call it when starting or resuming work on a ticket, with the story or subtask key, once ' +
          'the ticket\'s Jira export is in the tickets folder. Read only.',
        inputSchema: {
          type: 'object',
          properties: { key: { type: 'string', description: 'The story or subtask key, e.g. API-3654' } },
          required: ['key'],
        },
      })
    } catch (err) {
      $.ui.log('ticketboard: the open tool was not added: ' + err.message)
    }
    // Last: register throws on a taken name, and a throw skips the rest of this hook
    try {
      await $.command.register({
        name: 'ticketboard', description: 'Open the ticket board: the story\'s subtasks, steps, ACs, next and waits',
        argumentHint: '[ticket key]', immediate: true,
      })
    } catch (err) {
      $.ui.log('ticketboard: /ticketboard not added: ' + err.message)
    }
    return next(e)
  })

  on('command.run', { command: 'ticketboard' }, async ($, e) => {
    if (!reader) return {}
    const key = String(e.args || '').trim().toUpperCase()
    if (key && !KEY.test(key)) {
      $.ui.toast('/ticketboard takes a ticket key, such as API-3654')
      return {}
    }
    if (key) pin(key)
    await refresh($)
    if (!data || !data.ok) {
      $.ui.toast('No ticket board: ' + (problem || (data && data.why) || 'nothing read'))
      return {}
    }
    await show($, false)
    return {}                                  // a { text } would go into the transcript, and Claude reads it
  })

  on('tool.call', { tool: 'mcp__ticketboard__open' }, async ($, e) => {
    if (!reader) return { result: 'The ticket board runs only in a service repo with a tickets folder.' }
    const key = String(e.key || '').trim().toUpperCase()
    if (!KEY.test(key)) return { result: 'Give a ticket key, such as API-3654.' }
    const before = { pinned, pinHead }
    pin(key)
    await refresh($)
    if (!data || !data.ok) {
      pinned = before.pinned
      pinHead = before.pinHead
      return {
        result: 'No ticket board for ' + key + ': ' + (problem || (data && data.why) || 'nothing read') +
          '. It needs the story folder with the Jira export (ticket-workflow step 1). Call again once it exists.',
      }
    }
    const placed = await show($, true)
    if (placed && placed.isPlaced === false) {
      $.ui.toast('Ticket board for ' + data.story.key + ' is ready: type /ticketboard')
      return { result: 'The ticket board for ' + data.story.key + ' is ready but not shown: ' + placed.reason +
        '. Tell the user to type /ticketboard to see it. Board: ' + data.status }
    }
    return { result: 'Ticket board open for ' + data.story.key + ': ' + data.status }
  })

  on('ui.close', async ($, e, next) => {
    if (e.id === PANE) isOpen = false
    return next(e)
  })

  on('ui.render', { component: 'Pane' }, async ($, e, next) => {
    if (e.requestId !== PANE) return next(e)
    isOpen = true                              // drawn means open, also after a reload reset the variable
    const { Box, Text, Button } = $.ui.resolve(e)
    const cols = Math.max(60, (e.props && e.props.bodyColumns) || (e.viewport && e.viewport.columns) || 80)
    const text = (s, key) => Text({
      key,
      wrap: 'truncate-end',
      ...(s.c && COLOUR[s.c] ? { color: COLOUR[s.c] } : {}),
      ...(s.b ? { bold: true } : {}),
      ...(s.d ? { dimColor: true } : {}),
      children: [s.t],
    })
    const seg = (s, i) => (s.btn
      ? Button({ key: s.btn.key, label: s.btn.label, ...(s.btn.plain ? { plain: true } : {}), onPress: () => press($, s.btn.press) })
      : text(s, 's' + i))
    return Box({
      flexDirection: 'column',
      children: board(data, cols, opened, problem).map((row) => Box({
        key: row.key,
        flexDirection: 'row',
        children: row.segs.length ? row.segs.map(seg) : [Text({ key: 'blank', children: [' '] })],
      })),
    })
  })
}
