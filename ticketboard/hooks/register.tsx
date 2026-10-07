// ticketboard: the ticket-workflow skill's progress for one story, in a pane (/ticketboard [key], or the
// mcp__ticketboard__open tool the skill calls), and a status line. The story is the checked-out branch's until another
// is picked (the Stories view, the command, the tool); the pick is kept for the session and names it. Every fact comes
// from the reader (reader/); lines.ts lays it out, components/ draw it; timing.ts says how often it reads. The board's
// own events are here (the validator follows $ within one file); talk.ts, channels.ts and jira.ts have hooks of their own.
import type { Elements, EngineInterface, Register } from 'claude-code'
import { registerChannels } from './channels.ts'
import { registerFacts } from './facts.ts'
import { registerJira } from './jira.ts'
import { Pane } from './components/Pane.tsx'
import { board as layout, height, statusLine } from './lines.ts'
import { build } from './reader/build.ts'
import { probe } from './reader/locate.ts'
import { makeFacts } from './reader/real.ts'
import { encode, paletteFor, spinCells } from './paint.ts'
import { board, channels, jira, look, PANE, talk, wire } from './state.ts'
import { registerTalk } from './talk.ts'
import { message } from './text.ts'
import { CHECK_EVERY_MS, CLOSED_EVERY_MS, FRAME_MS, LOCAL_EVERY_TICKS, REJOINING_MS, TICK_MS } from './timing.ts'
import { KEY, OPEN_TOOL } from './tool.ts'
import { drawWith, type Drawing } from './ui/context.ts'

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
    const data = await build(makeFacts(wire.io!, fresh), { cwd: board.cwd, key: board.pinned, tickets: board.tickets, state: board.stateDir,
      joined: channels.joined, jiraSeen: null })
    if (asked !== board.pinned) return                      // started before a new pin: its story is not the one asked for
    board.data = data
    board.problem = ''
    if (board.pinned && data.ok && !data.pinned) board.pinned = ''
    if (data.ok) board.known = true
  } catch (err) {
    board.problem = 'could not read the board: ' + message(err)
  }
  board.checking = false
  if (await restorePick($)) return read($, fresh)
  for (const after of Object.values(wire.afterRead)) await after()
  $.ui.status(board.problem || statusLine(board.data, jira.last))
  $.ui.invalidate('ui.render')
}

function refresh($: EngineInterface, fresh = false) {
  // a read nobody awaits never throws into nothing (a reload or a test's end unloads the module mid-read)
  if (!board.inflight) board.inflight = read($, fresh).catch(() => {}).finally(() => { board.inflight = null })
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

// The story picked in this session: kept in $.store under pick:<session id> ('' follows the branch) for a reload or a
// resume, and the session named after it by /rename, once per story, after the hook the command waits on (the maintainer,
// 2026-10-07: "persist the state of the opened story"; "renames the session with /rename to the parent ticket number")
const sessionOf = () => (board.data && board.data.me ? board.data.me.sessionId : '')
async function keepPick($: EngineInterface) {
  const story = board.data && board.data.ok && board.data.story.key !== board.named ? (board.named = board.data.story.key) : ''
  if (story) $.clock.after(0, () => $.command.run({ command: 'rename', args: story }).catch(() => {}))
  if (!sessionOf()) return
  try {
    await $.store.set('pick:' + sessionOf(), board.pinned)
  } catch {
    // kept until the next reload only
  }
}

// After the module's first read, once: the pick this session kept, when none was made since. True: read again for it.
async function restorePick($: EngineInterface) {
  if (board.restored || !sessionOf()) return false
  board.restored = true
  let saved: unknown = ''
  try {
    saved = await $.store.get('pick:' + sessionOf())
  } catch {
    return false
  }
  if (board.pinned || typeof saved !== 'string' || !saved) return false
  board.pinned = saved
  return true
}

// Show a story picked in the Stories view; '' or the branch's own story follows the branch. A pick holds until the next
// (sessions sharing a folder switch its branch). A story with no board keeps the view and the pick, and says why.
async function pick($: EngineInterface, key: string) {
  const stories = (board.data && board.data.stories) || []
  const s = stories.find((x) => (key ? x.key === key : x.this))
  const before = board.pinned
  board.pinned = !key || (s && s.this) ? '' : key
  jira.last = null                             // the last story's, until the new one is read
  // Seen at once: the pane says which story it opens while it reads ("as if clicking on the story ignored me")
  board.opening = { key: s ? s.key : key, title: s ? s.title : '' }
  board.view = 'board'
  $.ui.invalidate('ui.render')
  await read($, false)
  board.opening = null
  if (!board.data || !board.data.ok) {
    $.ui.toast('No board for ' + (key || 'the branch') + ': ' + why())
    board.pinned = before
    board.view = 'stories'
    await read($, false)
    return
  }
  board.opened = []
  await keepPick($)
  wire.refreshJira()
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

export const register: Register = (on) => {
  registerFacts(on)                          // first: its start hands the reader its Io before the others run
  registerTalk(on)
  registerChannels(on)
  registerJira(on)

  on('session.start', async ($, e, next) => {
    if (!e.isInteractive || !wire.io) return next(e)
    const facts = makeFacts(wire.io)
    board.tickets = (await facts.config('tickets_dir')) || (await wire.io.vars()).HOME + '/Workspace/tickets'
    const found = await probe(facts, e.cwd, board.tickets).catch(() => null)
    if (!found || !found.service) return next(e)
    board.service = found.service
    board.stateDir = await facts.config('state_dir')
    board.cwd = e.cwd
    board.known = Boolean(found.key)
    wire.refresh = () => { if (board.known) refresh($) }
    // One set of timers per loaded module; a reload stops them and the new module starts its own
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
    if (!board.service) return {}
    const key = String(e.args || '').trim().toUpperCase()
    if (key && !KEY.test(key)) {
      $.ui.toast('/ticketboard takes a ticket key, such as ABC-123')
      return {}
    }
    const before = board.pinned
    if (key) board.pinned = key
    await read($, false)                       // its own read: a timer's, awaited here, would count against the hook's 10 s
    if (key) wire.refreshJira()
    if (!board.data || !board.data.ok) {
      $.ui.toast('No ticket board: ' + why())
      if (key) {
        board.pinned = before
        await read($, false)
      }
      if (!board.data || !(board.data.stories || []).length) return {}
      board.view = 'stories'                   // no story here: the repo's stories, to pick one
    } else if (key) await keepPick($)
    await show($, false)
    await schedule($)
    return {}                                  // a { text } would go into the transcript, and Claude reads it
  })

  on('tool.call', { tool: 'mcp__ticketboard__open' }, async ($, e) => {
    if (!board.service) return { result: 'The ticket board runs only in a service repo with a tickets folder.' }
    const key = String((e as { key?: unknown }).key || '').trim().toUpperCase()
    if (!KEY.test(key)) return { result: 'Give a ticket key, such as ABC-123.' }
    const before = board.pinned
    board.pinned = key
    await read($, false)                       // its own read (2026-10-06: awaiting a cold timer read ran past 10 s)
    wire.refreshJira()
    if (!board.data || !board.data.ok) {
      board.pinned = before
      return { result: 'No ticket board for ' + key + ': ' + why() + '. It needs the story folder with the Jira export ' +
        '(ticket-workflow step 1). Call again once it exists.' }
    }
    const story = board.data.story.key
    await keepPick($)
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
      frame: look.frame, spinning: [], onPress: (what) => press($, what),
    }
    const nodes = layout(board.data, cols, board.opened, board.problem, {
      left: board.left, checking: board.checking, auto: channels.auto, jira: jira.last, view: board.view, showClosed: board.showClosed, opening: board.opening,
      rejoining: Object.keys(channels.rejoined).filter((f) => board.nowMs - channels.rejoined[f]! < REJOINING_MS),
      talk: { convo: talk.convo, open: talk.open, composing: talk.composing, draft: talk.draft },
    })
    const tree = drawWith(context, () => <Pane nodes={nodes} cols={cols} />)
    look.moving = context.spinning
    return tree
  })
}
