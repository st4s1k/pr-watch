// ticketboard: one story's ticket-workflow progress in a pane (/ticketboard [key], or the skill's open tool) and a status
// line; the story is the branch's until one is picked (Stories, command, tool), kept and naming the session. The program
// `ticketboard` reads (program.ts asks it), lines.ts lays out, components/ draw. The board's own events are here (validate
// follows $ within one file); features have theirs.
import type { Elements, EngineInterface, Register } from 'claude-code'
import { registerChecks } from './checks.ts'
import { registerFold } from './fold.ts'
import { registerJira } from './jira.ts'
import { registerNotices } from './notices.ts'
import { registerPause } from './pause.ts'
import { registerPlanning } from './planning.ts'
import { registerProgram } from './program.ts'
import { registerRename, sessionName, wantName } from './rename.ts'
import { registerScroll } from './scroll.ts'
import { registerStart, unstarted } from './start.ts'
import { Pane } from './components/Pane.tsx'
import { board as layout, height } from './lines.ts'
import { encode, paletteFor, spinCells } from './paint.ts'
import { activate, askPace, board, idle, jira, look, observe, PANE, pace, press as pressed, sessionOf, sessionsView, settled, shown, viewNow, viewPress, why, wire } from './state.ts'
import { registerTalk } from './talk.ts'
import { message } from './text.ts'
import { CLOSED_EVERY_MS, FRAME_MS, LOCAL_EVERY_TICKS, TICK_MS } from './timing.ts'
import { KEY, OPEN_TOOL } from './tool.ts'
import { drawWith, type Drawing } from './ui/context.ts'

// Top-level, so validate can follow $ into them
async function read($: EngineInterface, fresh: boolean) {
  const asked = board.pinned                               // what this read is for; a pin made meanwhile wins
  board.checking = fresh
  const theme = await $.config.list().then((rows) => rows.find((r) => r.key === 'theme'), () => null)   // else as it was
  if (theme) look.theme = String(theme.value)
  await settled()                                          // a press just now: the waits it reset, not the long ones from before
  try {
    const data = await wire.call!('board', board.cwd, { key: board.pinned, seen: null, planned: board.planned, fresh, wait_ms: pace.github })
    if (asked !== board.pinned) return                      // started before a new pin: its story is not the one asked for
    board.data = data
    board.problem = ''
    if (board.pinned && data.ok && !data.pinned) board.pinned = ''
    if (data.ok) board.known = true
  } catch (err) {
    board.problem = 'The board could not read the story (' + message(err) + '). Press Refresh to try again.'
  }
  board.checking = false
  if (await restorePick($)) return read($, fresh)
  for (const after of Object.values(wire.afterRead)) await after()
  $.ui.status(shown())
  $.ui.invalidate('ui.render')
}

function refresh($: EngineInterface, fresh = false) {
  // a read nobody awaits never throws into nothing (a reload or a test's end unloads the module mid-read). Asked while one
  // runs, one more follows it: the one under way began before what the caller changed (pr-watch-dev, 2026-10-13)
  if (board.inflight) board.again = true
  else board.inflight = (async () => { do { board.again = false; await read($, fresh) } while (board.again) })().catch(() => {}).finally(() => { board.inflight = null })
  return board.inflight
}

// The board is open in this session from now (state.ts activate): its status line shows. True the first time
async function open($: EngineInterface) {
  const first = await activate(await $.clock.now())
  if (first) $.ui.status(shown())
  return first
}

// The next GitHub check is one wait from now: 30 s, or longer while nothing changes (the program's pace.rs)
async function schedule($: EngineInterface) {
  board.nextCheck = (await $.clock.now()) + pace.github
  board.left = pace.github ? Math.round(pace.github / 1000) : null   // no wait from the program yet: no countdown
}

// A read a timer asks for. A scheduled one (it asks GitHub) that finds nothing new doubles the wait, one that finds a
// change brings it back to 30 s; the local read between them only counts when it finds a change. The next one is a wait
// after this one ends
async function watch($: EngineInterface, fresh: boolean, scheduled: boolean) {
  const before = board.data?.sig ?? ''                        // the program's hash of what the board shows: the same twice, nothing changed
  await refresh($, fresh)
  const changed = (board.data?.sig ?? '') !== before
  const now = await $.clock.now()
  if (changed || scheduled) await observe('github', changed, now)
  if (scheduled && !pace.paused) {
    board.nextCheck = now + pace.github
    pace.closedDue = now + pace.github - 5000      // the closed pane's timer comes once a minute: a little early still counts
  }
}

// Every second while the pane is open: the countdown, a local read every 10 s, a GitHub read when it reaches 0. Paused:
// nothing, until Resume
async function tick($: EngineInterface) {
  if (!board.isOpen || pace.paused) return
  const now = await $.clock.now()
  if (!pace.github) {
    board.left = null                                // no wait from the program yet: no countdown, and it is asked again
    void askPace(now)
    return
  }
  board.nowMs = now
  board.ticks += 1
  if (now >= board.nextCheck && !board.inflight) {
    board.nextCheck = now + pace.github
    void watch($, true, true).catch(() => {})
  } else if (board.ticks % LOCAL_EVERY_TICKS === 0 && !board.inflight) void watch($, false, false).catch(() => {})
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

// The pick: kept in $.store under pick:<session id> ('' follows the branch) for a reload or a resume; names the session
async function keepPick($: EngineInterface) {
  const name = board.data && board.data.ok ? sessionName(board.data.story.code || board.data.story.key, board.data) : ''
  wantName(name)
  if (sessionOf()) await $.store.set('pick:' + sessionOf(), board.pinned).catch(() => {})   // else kept until the next reload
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
  if (await open($)) wire.refreshJira()    // a story kept for this session: its board is open again
  return true
}

// Show a picked story ('' or the branch's own follows the branch; a pick holds); with no board, keep all and say why
async function pick($: EngineInterface, key: string) {
  board.picking += 1                           // nothing is told to the session until the pick has named it (notices.ts)
  try {
    await picked($, key)
  } finally {
    board.picking -= 1
  }
}

async function picked($: EngineInterface, key: string) {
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
    $.ui.toast(why())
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
  await open($)                                // from here the status line shows and the timers read
  const rows = height(layout(board.data, 95, board.opened, board.problem, { view: board.view, showClosed: board.showClosed })) + 2
  const placed = await $.ui.open({ id: PANE, title: 'Ticket board', closeOnEscape: true, rows: Math.min(48, rows) })
  board.isOpen = !placed || placed.isPlaced !== false
  if (placed && placed.isPlaced === false && !unasked) $.ui.toast('The ticket board opens once the terminal is wide enough (' + placed.reason + ').')
  return placed
}

// A press on the pane, by the button's press word (rows/); talk.ts takes its own buttons first
async function press($: EngineInterface, what: string) {
  if (viewPress(what)) {
    $.ui.invalidate('ui.render')
    return
  }
  if (what.startsWith('pick:') || what === 'follow-branch') return pick($, what.startsWith('pick:') ? what.slice(5) : '')
  if (what === 'refresh') {
    board.checking = true; $.ui.invalidate('ui.render')   // seen at once, before a read under way ends
    if (board.inflight) await board.inflight   // a local read now would not ask GitHub
    await schedule($)
    wire.refreshJira(true)                   // Jira too, past its cache (the maintainer, 2026-11-03: "yes make it refresh jira")
    await refresh($, true)
    return
  }
  const b = board.data && board.data.ok ? board.data.buttons : { work: '' }
  const target = what.startsWith('url:') ? what.slice(4) : what === 'open:work' ? b.work : ''
  if (!target) return
  try {
    const r = await $.process.run(['/usr/bin/open', target], { cwd: board.cwd, timeoutMs: 10000 })
    if (r.exitCode !== 0) $.ui.toast('Could not open ' + target + ' (' + r.stderr.trim() + ').')
  } catch (err) {
    $.ui.toast('Could not open ' + target + ' (' + message(err) + ').')
  }
}

export const register: Register = (on) => {
  registerProgram(on)                        // first: its start hands the others their way to the program
  registerTalk(on)
  registerJira(on)
  registerPause(on)
  registerRename(on)
  registerPlanning(on)
  registerNotices(on)
  registerChecks(on)
  registerStart(on)
  registerScroll(on)
  registerFold(on)

  on('session.start', async ($, e, next) => {
    if (!e.isInteractive || !wire.call) return next(e)
    const found = await wire.call('probe', e.cwd).catch(() => null)
    if (!found) $.ui.log('ticketboard: the program did not answer (~/.local/bin/ticketboard)')
    if (!found || !found.service) return next(e)
    board.service = found.service
    board.away = found.away                  // the architecture repo, say: /ticketboard KEY shows a story and names the session
    board.cwd = e.cwd
    board.known = Boolean(found.key)
    wire.refresh = (fresh = false) => { if (board.known && !pace.paused) void refresh($, fresh) }
    wire.read = () => board.inflight || refresh($)
    wire.pick = (key) => pick($, key)
    wire.keepPick = () => keepPick($)
    // One set of timers per loaded module; a reload stops them and the new module starts its own
    $.clock.every(TICK_MS, () => tick($))
    $.clock.every(FRAME_MS, () => spinFrame($))
    $.clock.every(CLOSED_EVERY_MS, async () => {
      if (board.isOpen || !board.active || !board.known) return
      const now = await $.clock.now()
      if (!pace.github) return void askPace(now)   // no waits yet: asked again, the read comes with them
      if (idle() || now < pace.closedDue) return
      await watch($, false, true)
    })
    $.clock.after(1000, () => refresh($))       // with no story too: the stories, and the session's name (rename.ts)
    try {
      if (!board.away) await $.tool.register(OPEN_TOOL)   // the ticket-workflow skill's, which works in a service repo
    } catch (err) {
      $.ui.log('ticketboard: the open tool was not added: ' + message(err))
    }
    // Last: register throws on a taken name, and a throw skips the rest of this hook
    try {
      await $.command.register({
        name: 'ticketboard', description: 'Show the story of this branch or of a ticket key, with its subtasks, PRs and next step',
        argumentHint: '[ticket key]', immediate: true,
      })
    } catch (err) {
      $.ui.log('ticketboard: /ticketboard not added: ' + message(err))
    }
    return next(e)
  })

  on('command.run', { command: 'ticketboard' }, async ($, e) => {
    board.picking += 1                         // nothing is told to the session until a pick has named it (notices.ts)
    try {
      if (!board.service) return {}
      const cold = !board.active                 // the first time here: Jira has not been read for this board
      const key = String(e.args || '').trim().toUpperCase()
      if (key && !KEY.test(key)) {
        $.ui.toast('Type a ticket key after /ticketboard, such as ABC-123.')
        return {}
      }
      const before = board.pinned
      if (key) board.pinned = key
      await pressed(await $.clock.now())         // opening is a press: 30 s again. Paused: one fresh read, then paused still
      await read($, pace.paused)                 // its own read: a timer's, awaited here, would count against the hook's 10 s
      if (key || cold || pace.paused) wire.refreshJira(pace.paused)
      const none = !board.data || !board.data.ok                // no board for the key, or with none given for the branch
      const asked = Boolean(key) && (none || (!board.away && unstarted(board.data!.stories || [], key)))
      const said = why()
      if (asked) {                               // no story folder, or no branch yet: start.ts asks first, as its row does
        board.offer = board.away ? '' : key      // away: nothing starts there, and the story shown stays
        board.pinned = before
        await read($, false)
      }
      if (none) {
        if (board.away || !board.data || !board.data.service) {
          $.ui.toast(said)
          return {}
        }
        board.view = 'stories'                   // no story here: the repo's stories, to pick or start one
      } else if (key && !asked) await keepPick($)
      await show($, false)
      await schedule($)
      return {}                                  // a { text } would go into the transcript, and Claude reads it
    } finally {
      board.picking -= 1
    }
  })

  on('tool.call', { tool: 'mcp__ticketboard__open' }, async ($, e) => {
    board.picking += 1                         // nothing is told to the session until a pick has named it (notices.ts)
    try {
      if (!board.service) return { result: 'The ticket board runs only in a service repo with a tickets folder.' }
      const key = String((e as { key?: unknown }).key || '').trim().toUpperCase()
      if (!KEY.test(key)) return { result: 'Give a ticket key, such as ABC-123.' }
      const before = board.pinned
      board.pinned = key
      await pressed(await $.clock.now())
      await read($, pace.paused)                 // its own read (2026-10-06: awaiting a cold timer read ran past 10 s)
      wire.refreshJira(pace.paused)
      if (!board.data || !board.data.ok) {
        board.pinned = before
        return { result: 'No ticket board for ' + key + '. ' + why() + ' It needs the story folder with the Jira export ' +
          '(ticket-workflow step 1). Call again once it exists.' }
      }
      const story = board.data.story.key
      await keepPick($)
      const placed = await show($, true)
      await schedule($)
      if (placed && placed.isPlaced === false) {
        $.ui.toast('The ticket board for ' + story + ' is ready. Type /ticketboard to see it.')
        return { result: 'The ticket board for ' + story + ' is ready but not shown: ' + placed.reason +
          '. Tell the user to type /ticketboard to see it. Board: ' + board.data.status }
      }
      return { result: 'Ticket board open for ' + story + ': ' + board.data.status }
    } finally {
      board.picking -= 1
    }
  })

  on('ui.close', async ($, e, next) => {
    if (e.id === PANE) board.isOpen = false
    return next(e)
  })

  on('ui.render', { component: 'Pane' }, async ($, e, next) => {
    if (e.requestId !== PANE) return next(e)
    board.isOpen = true                        // drawn means open, also after a reload reset the variable
    if (await open($)) wire.refreshJira()
    look.surface = e.surface
    const cols = Math.max(60, e.props?.bodyColumns || e.viewport?.columns || 80)
    Object.assign(sessionsView, { cols, offset: e.props?.scroll?.offset || 0, bodyRows: e.props?.scroll?.bodyRows || sessionsView.bodyRows })   // scroll.ts
    const context: Drawing = {
      el: $.ui.resolve(e) as Elements['terminal'], terminal: e.surface === 'terminal', palette: paletteFor(look.theme),
      frame: look.frame, spinning: [], onPress: (what) => press($, what),
    }
    const nodes = layout(board.data, cols, board.opened, board.problem, viewNow())
    const tree = drawWith(context, () => <Pane nodes={nodes} cols={cols} offset={sessionsView.offset} />)
    look.moving = context.spinning
    return tree
  })
}
