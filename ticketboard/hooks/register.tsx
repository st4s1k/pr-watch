// ticketboard: the ticket-workflow skill's progress for one story, in a pane. /ticketboard [key] opens it; Claude
// opens it through the mcp__ticketboard__open tool when the skill starts or resumes a ticket. A status line under the
// prompt says the same in a few words. The story is the checked-out branch's until another is picked in the Stories
// view (s), or given to the command or the tool; the pick holds for this session. Every fact comes from
// `read.py --json` (WORK.md, the tickets folder, git, gh); lines.ts lays it out, components/ draw it. While the pane is
// open: GitHub is asked again every 30 s, with a countdown on the pane, and the local files are read every 10 s in
// between; Refresh asks GitHub at once. While it is closed: one read a minute (gh cached 30 s) for the status line.
// Only in an interactive session whose repo has a folder under the tickets folder (a service repo); anywhere else
// there is no command, no tool and no timer. Read only: it never writes to GitHub, Jira, the tickets folder or a repo.
// The events only: the validator follows $ within one file, so the hooks that read, draw or answer are here; the
// talks with other sessions (talk.ts) and the channels (channels.ts) have hooks of their own.
import type { Elements, EngineInterface, Register } from 'claude-code'
import { registerChannels } from './channels.ts'
import { Pane } from './components/Pane.tsx'
import { board as layout, height, statusLine } from './lines.ts'
import type { Data, Jira } from './model.ts'
import { encode, paletteFor, spinCells } from './paint.ts'
import { board, channels, jira, look, PANE, talk, wire } from './state.ts'
import { registerTalk } from './talk.ts'
import { drawWith, type Drawing } from './ui/context.ts'

const TICK_MS = 1000
const FRAME_MS = 125
const LOCAL_EVERY_TICKS = 10
const CHECK_EVERY_MS = 30000
const CLOSED_EVERY_MS = 60000
const JIRA_EVERY_MS = 2 * 60 * 1000
const REJOINING_MS = 60 * 1000
const KEY = /^[A-Z][A-Z0-9]+-\d+$/

const message = (err: unknown) => (err instanceof Error ? err.message : String(err))
const lastLine = (text: string) => text.trim().split('\n').pop() || ''
const why = () => board.problem || (board.data && !board.data.ok && board.data.why) || 'nothing read'

// Top-level, so validate can follow $ into them
async function read($: EngineInterface, fresh: boolean) {
  const asked = board.pinned                               // what this read is for; a pin made meanwhile wins
  board.checking = fresh
  try {
    const row = (await $.config.list()).find((r) => r.key === 'theme')
    if (row) look.theme = String(row.value)
  } catch {
    // the theme stays as it was
  }
  try {
    const argv = ['/usr/bin/python3', board.reader, '--json', '--cwd', board.cwd]
    if (fresh) argv.push('--fresh')
    if (channels.joined.length) argv.push('--joined', JSON.stringify(channels.joined))
    if (board.pinned) argv.push('--key', board.pinned)
    const r = await $.process.run(argv, { cwd: board.cwd, timeoutMs: 120000 })
    if (r.exitCode !== 0) throw new Error('exit ' + r.exitCode + ': ' + lastLine(r.stderr))
    if (asked !== board.pinned) return                      // started before a new pin: its story is not the one asked for
    const data = JSON.parse(r.stdout) as Data
    board.data = data
    board.problem = ''
    if (board.pinned && data.ok && !data.pinned) board.pinned = ''
    if (data.ok) board.known = true
  } catch (err) {
    board.problem = 'could not read the board: ' + message(err)
  }
  board.checking = false
  await loadConvo($)
  for (const after of Object.values(wire.afterRead)) await after()
  $.ui.status(board.problem || statusLine(board.data, jira.last))
  $.ui.invalidate('ui.render')
}

// Jira on its own: at most every 2 minutes (read.py caches its answers), never holding up the board's own read
async function readJira($: EngineInterface) {
  const asked = board.pinned
  const failed = (text: string): Jira => ({ ok: false, why: 'Jira read failed: ' + text, tickets: [], events: [], new: 0 })
  try {
    const argv = ['/usr/bin/python3', board.reader, '--jira', '--cwd', board.cwd, '--jira-seen', JSON.stringify(jira.seen)]
    if (board.pinned) argv.push('--key', board.pinned)
    const r = await $.process.run(argv, { cwd: board.cwd, timeoutMs: 120000 })
    if (asked !== board.pinned) return
    jira.last = r.exitCode === 0 ? JSON.parse(r.stdout) as Jira : failed(lastLine(r.stderr) || 'exit ' + r.exitCode)
  } catch (err) {
    jira.last = failed(message(err))
  }
  $.ui.status(board.problem || statusLine(board.data, jira.last))
  $.ui.invalidate('ui.render')
}

function refreshJira($: EngineInterface) {
  if (!jira.inflight) jira.inflight = readJira($).finally(() => { jira.inflight = null })
  return jira.inflight
}

function refresh($: EngineInterface, fresh = false) {
  if (!board.inflight) board.inflight = read($, fresh).finally(() => { board.inflight = null })
  return board.inflight
}

// The next GitHub check is CHECK_EVERY_MS from now
async function schedule($: EngineInterface) {
  board.nextCheck = (await $.clock.now()) + CHECK_EVERY_MS
  board.left = Math.round(CHECK_EVERY_MS / 1000)
}

// Every second while the pane is open: the countdown, a local read every 10 s, a GitHub read when it reaches 0
async function tick($: EngineInterface) {
  if (!board.isOpen) return
  const now = await $.clock.now()
  board.nowMs = now
  board.ticks += 1
  if (now >= board.nextCheck && !board.inflight) {
    board.nextCheck = now + CHECK_EVERY_MS
    refresh($, true)
  } else if (board.ticks % LOCAL_EVERY_TICKS === 0 && !board.inflight) {
    refresh($)
  }
  board.left = Math.max(0, Math.ceil((board.nextCheck - now) / 1000))
  $.ui.invalidate('ui.render')
}

// One spinner frame: only the spinners are repainted, never the pane; nothing runs while nothing spins
async function spinFrame($: EngineInterface) {
  if (!board.isOpen || look.surface !== 'terminal' || !look.moving.length) return
  look.frame += 1
  const p = paletteFor(look.theme)
  for (const m of look.moving) {
    try {
      await $.ui.blit({ requestId: PANE, key: m.key, columns: 1, rows: 1, cells: encode(spinCells(p, look.frame, m.tone)) })
    } catch {
      look.moving = look.moving.filter((x) => x.key !== m.key)   // not drawn any more: the next drawing says again
    }
  }
}

// This session's conversations, kept in $.store, once read.py has said which session this is (talk.ts saves them)
async function loadConvo($: EngineInterface) {
  const me = board.data && board.data.ok && board.data.me && board.data.me.sessionId
  if (!me || talk.convoFor === me) return
  talk.convoFor = me
  try {
    const saved = await $.store.get('peers:' + me)
    if (saved && typeof saved === 'object') talk.convo = { ...(saved as typeof talk.convo), ...talk.convo }
  } catch {
    // none kept yet
  }
}

// Show a story picked in the Stories view; '' or the checked-out branch's own story follows the branch again. A pick
// holds until the next pick or back to branch: sessions sharing one folder switch its branch, so a checkout may be
// another session's. A story with no board keeps the view and the pick as they were, and says why.
async function pick($: EngineInterface, key: string) {
  const s = ((board.data && board.data.stories) || []).find((x) => x.key === key)
  const before = board.pinned
  board.pinned = !key || (s && s.this) ? '' : key
  jira.last = null                             // the last story's, until the new one is read
  await read($, false)
  if (!board.data || !board.data.ok) {
    $.ui.toast('No board for ' + (key || 'the branch') + ': ' + why())
    board.pinned = before
    await read($, false)
    return
  }
  board.view = 'board'
  board.opened = []
  refreshJira($)
  await schedule($)
}

async function show($: EngineInterface, unasked: boolean) {
  const rows = height(layout(board.data, 95, board.opened, board.problem, { view: board.view, showClosed: board.showClosed })) + 2
  const placed = await $.ui.open({ id: PANE, title: 'Ticket board', closeOnEscape: true, rows: Math.min(48, rows) })
  board.isOpen = !placed || placed.isPlaced !== false
  if (placed && placed.isPlaced === false && !unasked) $.ui.toast('The ticket board waits: ' + placed.reason)
  return placed
}

// A press on the pane, by the button's press word (rows/). The talks' and the channels' own buttons are taken by their
// files' ui.press hooks before this runs.
async function press($: EngineInterface, what: string) {
  if (what.startsWith('view:') || what === 'stories-closed' || what.startsWith('toggle:')) {
    if (what.startsWith('view:')) board.view = what.slice(5)
    else if (what === 'stories-closed') board.showClosed = !board.showClosed
    else board.opened = board.opened.includes(what.slice(7)) ? board.opened.filter((k) => k !== what.slice(7)) : [...board.opened, what.slice(7)]
    $.ui.invalidate('ui.render')
    return
  }
  if (what.startsWith('pick:') || what === 'follow-branch') return pick($, what.startsWith('pick:') ? what.slice(5) : '')
  if (what === 'jira-seen') {
    for (const t of (jira.last && jira.last.tickets) || []) jira.seen = { ...jira.seen, [t.key]: t.updated }
    try {
      await $.store.set('jiraSeen', jira.seen)
    } catch {
      // kept for this session only
    }
    await refreshJira($)
    return
  }
  if (what === 'refresh') {
    if (board.inflight) await board.inflight   // a local read now would not ask GitHub
    await schedule($)
    await refresh($, true)
    return
  }
  const b = board.data && board.data.ok ? board.data.buttons : { work: '', channel: '' }
  const target = what.startsWith('url:') ? what.slice(4) : what === 'open:work' ? b.work : what === 'open:channel' ? b.channel : ''
  if (!target) return
  try {
    const r = await $.process.run(['/usr/bin/open', target], { cwd: board.cwd, timeoutMs: 10000 })
    if (r.exitCode !== 0) $.ui.toast('Could not open it: ' + r.stderr.trim())
  } catch (err) {
    $.ui.toast('Could not open it: ' + message(err))
  }
}

// The tool Claude calls when the ticket-workflow skill starts or resumes a ticket
const OPEN_TOOL = {
  name: 'open',
  description: 'Open the ticket board: a pane with one Jira story\'s progress (its subtasks, their steps 7 to 11 of the ' +
    'ticket-workflow skill, the acceptance criteria, what is next and what waits), read from the story folder\'s ' +
    'WORK.md, git and gh. Call it when starting or resuming work on a ticket, with the story or subtask key, once ' +
    'the ticket\'s Jira export is in the tickets folder. Read only.',
  inputSchema: {
    type: 'object' as const,
    properties: { key: { type: 'string', description: 'The story or subtask key, e.g. ABC-123' } },
    required: ['key'],
  },
}

export const register: Register = (on) => {
  registerTalk(on)
  registerChannels(on)

  on('session.start', async ($, e, next) => {
    if (!e.isInteractive) return next(e)
    const script = $.plugin.root + '/read.py'
    let probe: { service?: string | null; key?: string | null } | null = null
    try {
      const r = await $.process.run(['/usr/bin/python3', script, '--probe', '--cwd', e.cwd], { cwd: e.cwd, timeoutMs: 20000 })
      probe = r.exitCode === 0 ? JSON.parse(r.stdout) : null
    } catch {
      probe = null
    }
    if (!probe || !probe.service) return next(e)
    board.reader = script
    board.cwd = e.cwd
    board.known = Boolean(probe.key)
    wire.refresh = () => { if (board.known) refresh($) }
    try {
      const saved = await $.store.get('jiraSeen')
      if (saved && typeof saved === 'object') jira.seen = saved as Record<string, string>
    } catch {
      // none kept yet
    }
    // One set of timers per loaded module; a reload stops them and the new module starts its own
    $.clock.every(JIRA_EVERY_MS, () => { if (board.known) refreshJira($) })
    if (board.known) $.clock.after(3000, () => refreshJira($))
    $.clock.every(TICK_MS, () => tick($))
    $.clock.every(FRAME_MS, () => spinFrame($))
    $.clock.every(CLOSED_EVERY_MS, async () => { if (!board.isOpen && board.known) await refresh($) })
    if (board.known) $.clock.after(1000, () => refresh($))
    try {
      await $.tool.register(OPEN_TOOL)
    } catch (err) {
      $.ui.log('ticketboard: the open tool was not added: ' + message(err))
    }
    // Last: register throws on a taken name, and a throw skips the rest of this hook
    try {
      await $.command.register({
        name: 'ticketboard', description: 'Open the ticket board: the story\'s subtasks, steps, ACs, next and waits',
        argumentHint: '[ticket key]', immediate: true,
      })
    } catch (err) {
      $.ui.log('ticketboard: /ticketboard not added: ' + message(err))
    }
    return next(e)
  })

  on('command.run', { command: 'ticketboard' }, async ($, e) => {
    if (!board.reader) return {}
    const key = String(e.args || '').trim().toUpperCase()
    if (key && !KEY.test(key)) {
      $.ui.toast('/ticketboard takes a ticket key, such as ABC-123')
      return {}
    }
    const before = board.pinned
    if (key) board.pinned = key
    await read($, false)                       // its own read: a timer's, awaited here, would count against the hook's 10 s
    if (key) refreshJira($)
    if (!board.data || !board.data.ok) {
      $.ui.toast('No ticket board: ' + why())
      if (key) {
        board.pinned = before
        await read($, false)
      }
      if (!board.data || !(board.data.stories || []).length) return {}
      board.view = 'stories'                   // no story here: the repo's stories, to pick one
    }
    await show($, false)
    await schedule($)
    return {}                                  // a { text } would go into the transcript, and Claude reads it
  })

  on('tool.call', { tool: 'mcp__ticketboard__open' }, async ($, e) => {
    if (!board.reader) return { result: 'The ticket board runs only in a service repo with a tickets folder.' }
    const key = String((e as { key?: unknown }).key || '').trim().toUpperCase()
    if (!KEY.test(key)) return { result: 'Give a ticket key, such as ABC-123.' }
    const before = board.pinned
    board.pinned = key
    await read($, false)                       // its own read (2026-10-06: awaiting a cold timer read ran past 10 s)
    refreshJira($)
    if (!board.data || !board.data.ok) {
      board.pinned = before
      return { result: 'No ticket board for ' + key + ': ' + why() + '. It needs the story folder with the Jira export ' +
        '(ticket-workflow step 1). Call again once it exists.' }
    }
    const story = board.data.story.key
    const placed = await show($, true)
    await schedule($)
    if (placed && placed.isPlaced === false) {
      $.ui.toast('Ticket board for ' + story + ' is ready: type /ticketboard')
      return { result: 'The ticket board for ' + story + ' is ready but not shown: ' + placed.reason +
        '. Tell the user to type /ticketboard to see it. Board: ' + board.data.status }
    }
    return { result: 'Ticket board open for ' + story + ': ' + board.data.status }
  })

  on('ui.close', async ($, e, next) => {
    if (e.id === PANE) board.isOpen = false
    return next(e)
  })

  on('ui.render', { component: 'Pane' }, async ($, e, next) => {
    if (e.requestId !== PANE) return next(e)
    board.isOpen = true                        // drawn means open, also after a reload reset the variable
    look.surface = e.surface
    const cols = Math.max(60, e.props?.bodyColumns || e.viewport?.columns || 80)
    const context: Drawing = {
      el: $.ui.resolve(e) as Elements['terminal'], terminal: e.surface === 'terminal', palette: paletteFor(look.theme),
      frame: look.frame, spinning: [], onPress: (what) => { press($, what) },
    }
    const nodes = layout(board.data, cols, board.opened, board.problem, {
      left: board.left, checking: board.checking, auto: channels.auto, jira: jira.last, view: board.view, showClosed: board.showClosed,
      rejoining: Object.keys(channels.rejoined).filter((f) => board.nowMs - channels.rejoined[f]! < REJOINING_MS),
      talk: { convo: talk.convo, open: talk.open, composing: talk.composing, draft: talk.draft },
    })
    const tree = drawWith(context, () => <Pane nodes={nodes} cols={cols} />)
    look.moving = context.spinning
    return tree
  })
}
