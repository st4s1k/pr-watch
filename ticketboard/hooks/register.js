// ticketboard: the ticket-workflow skill's progress for one story, in a pane. /ticketboard [key] opens it; Claude
// opens it through the mcp__ticketboard__open tool when the skill starts or resumes a ticket. A status line under the
// prompt says the same in a few words. The story is the checked-out branch's until another is picked in the Stories
// view (s), or given to the command or the tool; the pick holds for this session. Every fact comes from `read.py --json` (WORK.md, the tickets folder, git, gh);
// lines.js lays it out, this file draws. While the pane is open: GitHub is asked again every 30 s, with a countdown
// on the pane, and the local files are read every 10 s in between; Refresh asks GitHub at once. While it is closed:
// one read a minute (gh cached 30 s) for the status line.
// Only in an interactive session whose repo has a folder under the tickets folder (a service repo); anywhere else
// there is no command, no tool and no timer. Read only: it never writes to GitHub, Jira, the tickets folder or a repo.
// Module variables reset on every reload (each save under --plugin-dir); session.start sets them again.
import { board, CARD_PAD, cardWidth, EDGE_X, EDGE_Y, height, statusLine } from './lines.js'
import { barCells, encode, paletteFor, spinCells } from './paint.js'
import { add, due, fromToolCall, fromUserText, joinArgs, joinPrompt, scan } from './joins.js'
import { addMsg, closeConvo, closeNote, envelope, frame as framed, isNotice, noticeKey, noticeLine, peerKey, setNotice } from './peers.js'

const PANE = 'ticketboard'
const TICK_MS = 1000
const FRAME_MS = 125
const LOCAL_EVERY_TICKS = 10
const CHECK_EVERY_MS = 30000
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
let joined = []         // the channels this session joined, opened or wrote to: { file } or { name, alias? }
let rejoined = {}       // channel file → clock time this board last asked the session to join it again
let convo = {}          // this session's conversations with other sessions (peers.js); kept in $.store
let convoFor = ''       // the session id they were loaded for
let talkOpen = []       // peers whose whole conversation is shown
let composing = ''      // the peer whose message box is open
let draft = []          // its lines so far
let view = 'board'      // what the pane shows: the board, or the repo's stories to pick one from
let showClosed = false  // the Stories view lists the closed stories too
let jira = null         // the last Jira read (read.py --jira), apart from the board's own read
let jiraSeen = {}       // the person's own "seen": ticket key → Jira updated; in $.store, for every session
let jiraInflight = null
const JIRA_EVERY_MS = 2 * 60 * 1000
const REJOIN_AGAIN_MS = 10 * 60 * 1000
const AUTO_KEY = 'autoRejoin'
let auto = false        // rejoin by itself: off until the person turns it on; kept in $.store, for every session
let nextCheck = 0       // clock time of the next GitHub check while the pane is open
let left = null         // seconds until then, drawn on the pane
let checking = false    // a read that asks GitHub runs now
let ticks = 0
let nowMs = 0           // the clock at the last tick, for what is drawn
const REJOINING_MS = 60 * 1000
let theme = 'dark'      // /config's theme: the Raster colours follow it
let surface = ''
let moving = []         // the spinners the last drawing holds: { key, tone }
let frame = 0

// Top-level, so validate can follow $ into them
async function read($, fresh) {
  const asked = pinned + '|' + pinHead                     // what this read is for; a pin made meanwhile wins
  checking = Boolean(fresh)
  try {
    const rows = await $.config.list()
    const row = rows.find((r) => r.key === 'theme')
    if (row) theme = String(row.value)
  } catch (err) {
    // the theme stays as it was
  }
  try {
    const argv = ['/usr/bin/python3', reader, '--json', '--cwd', cwd]
    if (fresh) argv.push('--fresh')
    if (joined.length) argv.push('--joined', JSON.stringify(joined))
    if (pinned) argv.push('--key', pinned)
    if (pinned && pinHead !== null) argv.push('--pin-head', pinHead)
    const r = await $.process.run(argv, { cwd, timeoutMs: 120000 })
    if (r.exitCode !== 0) throw new Error('exit ' + r.exitCode + ': ' + (r.stderr.trim().split('\n').pop() || ''))
    if (asked !== pinned + '|' + pinHead) return            // started before a new pin: its story is not the one asked for
    data = JSON.parse(r.stdout)
    problem = ''
    if (pinned && data.ok && !data.pinned) pinned = ''
    if (pinned && data.ok && pinHead === null) pinHead = data.branch
    if (data.ok) known = true
  } catch (err) {
    problem = 'could not read the board: ' + err.message
  }
  checking = false
  await loadConvo($)
  await autoRejoin($)
  $.ui.status(problem || statusLine(data, jira))
  $.ui.invalidate('ui.render')
}

// Jira on its own: at most every 2 minutes (read.py caches its answers), never holding up the board's own read
async function readJira($) {
  const asked = pinned + '|' + pinHead
  try {
    const argv = ['/usr/bin/python3', reader, '--jira', '--cwd', cwd, '--jira-seen', JSON.stringify(jiraSeen)]
    if (pinned) argv.push('--key', pinned)
    if (pinned && pinHead !== null) argv.push('--pin-head', pinHead)
    const r = await $.process.run(argv, { cwd, timeoutMs: 120000 })
    if (asked !== pinned + '|' + pinHead) return
    jira = r.exitCode === 0 ? JSON.parse(r.stdout) : { ok: false, why: 'Jira read failed: ' + (r.stderr.trim().split('\n').pop() || 'exit ' + r.exitCode), tickets: [], events: [], new: 0 }
  } catch (err) {
    jira = { ok: false, why: 'Jira read failed: ' + (err.message || String(err)), tickets: [], events: [], new: 0 }
  }
  $.ui.status(problem || statusLine(data, jira))
  $.ui.invalidate('ui.render')
}

function refreshJira($) {
  if (!jiraInflight) jiraInflight = readJira($).finally(() => { jiraInflight = null })
  return jiraInflight
}

function refresh($, fresh = false) {
  if (!inflight) inflight = read($, fresh).finally(() => { inflight = null })
  return inflight
}

// The next GitHub check is CHECK_EVERY_MS from now
async function schedule($) {
  nextCheck = (await $.clock.now()) + CHECK_EVERY_MS
  left = Math.round(CHECK_EVERY_MS / 1000)
}

// Every second while the pane is open: the countdown, a local read every 10 s, a GitHub read when it reaches 0
async function tick($) {
  if (!isOpen) return
  const now = await $.clock.now()
  nowMs = now
  ticks += 1
  if (now >= nextCheck && !inflight) {
    nextCheck = now + CHECK_EVERY_MS
    refresh($, true)
  } else if (ticks % LOCAL_EVERY_TICKS === 0 && !inflight) {
    refresh($)
  }
  left = Math.max(0, Math.ceil((nextCheck - now) / 1000))
  $.ui.invalidate('ui.render')
}

// One spinner frame: only the spinners are repainted, never the pane; nothing runs while nothing spins
async function spinFrame($) {
  if (!isOpen || surface !== 'terminal' || !moving.length) return
  frame += 1
  const p = paletteFor(theme)
  for (const m of moving) {
    try {
      await $.ui.blit({ requestId: PANE, key: m.key, columns: 1, rows: 1, cells: encode(spinCells(p, frame, m.tone)) })
    } catch (err) {
      moving = moving.filter((x) => x.key !== m.key)           // not drawn any more: the next drawing says again
    }
  }
}

async function loadConvo($) {
  const me = data && data.me && data.me.sessionId
  if (!me || convoFor === me) return
  convoFor = me
  try {
    const saved = await $.store.get('peers:' + me)
    if (saved && typeof saved === 'object') convo = { ...saved, ...convo }
  } catch (err) {
    // none kept yet
  }
}

async function saveConvo($) {
  $.ui.invalidate('ui.render')
  if (!convoFor) return
  try {
    await $.store.set('peers:' + convoFor, convo)
  } catch (err) {
    // kept for this session only
  }
}

async function stamp($) {
  const d = new Date(await $.clock.now())
  return String(d.getHours()).padStart(2, '0') + ':' + String(d.getMinutes()).padStart(2, '0')
}

// Send the box's lines to a session as the person's own words, and keep them in the conversation
async function sendTo($, sid, lines) {
  const peer = ((data && data.sessions) || []).find((x) => x.sessionId === sid)
  if (!peer || !lines.length) return
  let failed = ''
  try {
    const r = await $.session.send({ to: { sessionId: sid }, text: framed(data.me && data.me.name, data, lines) })
    if (!r || !r.isDelivered) failed = (r && r.reason) || 'not delivered'
  } catch (err) {
    failed = err.message || String(err)
  }
  if (failed) {
    $.ui.toast('Not sent to ' + peer.name + ': ' + failed)
    return
  }
  convo = addMsg(convo, sid, peer.name, { dir: 'out', at: await stamp($), text: lines.join('\n') })
  composing = ''
  draft = []
  await saveConvo($)
}

// Ask the session to join a channel again: the open-channel skill reads the log, answers what waits, and watches.
// The prompt runs as its own turn once the session is idle; a refusal or an error is shown, never swallowed.
async function rejoin($, c, why) {
  rejoined = { ...rejoined, [c.file]: await $.clock.now() }
  $.ui.toast('Rejoining ' + c.name + (why ? ': ' + why : ''))
  $.ui.invalidate('ui.render')
  submitJoin($, c)
}

async function submitJoin($, c) {
  let failed = ''
  try {
    // The skill's own command, as if typed: /open-channel join <name> <side>
    await $.command.run({ command: 'open-channel', args: joinArgs(c) })
    return
  } catch (err) {
    failed = err.message || String(err)
  }
  try {
    const r = await $.prompt.submit({ text: joinPrompt(c), asUser: true })
    failed = r && r.drop ? r.drop : ''
  } catch (err) {
    failed += '; ' + (err.message || String(err))
  }
  if (!failed) return
  rejoined = Object.fromEntries(Object.entries(rejoined).filter(([f]) => f !== c.file))
  $.ui.toast('Rejoin of ' + c.name + ' was not sent: ' + failed)
  $.ui.invalidate('ui.render')
}

// By itself, when the person turned it on: every channel joined in this session that is still open and that nothing
// of this session watches; at most once per channel every REJOIN_AGAIN_MS.
async function autoRejoin($) {
  if (!auto || !data || !data.ok) return
  const now = await $.clock.now()
  const watched = new Set((data.joined || []).filter((c) => c.watching).map((c) => c.file))
  rejoined = Object.fromEntries(Object.entries(rejoined).filter(([f]) => !watched.has(f)))   // joined again: done
  for (const c of due(data.joined, rejoined, now, REJOIN_AGAIN_MS)) await rejoin($, c, c.new.length ? 'a message waits for you' : 'not watched')
}

async function typed($, sid, value) {
  if (String(value || '').trim()) {
    draft = [...draft, String(value)]
    $.ui.invalidate('ui.render')
  } else if (draft.length) {
    await sendTo($, sid, draft)
  }
}

function pin(key) {
  pinned = key
  pinHead = null                               // the read sets it to the branch checked out now
}

// Show a story picked in the Stories view; '' or the checked-out branch's own story follows the branch again. A
// story with no board keeps the view and the pick as they were, and says why.
async function pick($, key) {
  const s = ((data && data.stories) || []).find((x) => x.key === key)
  const before = { pinned, pinHead }
  if (!key || (s && s.this)) {
    pinned = ''
    pinHead = null
  } else pin(key)
  jira = null                                  // the last story's, until the new one is read
  await read($, false)
  if (!data || !data.ok) {
    $.ui.toast('No board for ' + (key || 'the branch') + ': ' + (problem || (data && data.why) || 'nothing read'))
    pinned = before.pinned
    pinHead = before.pinHead
    await read($, false)
    return
  }
  view = 'board'
  opened = []
  refreshJira($)
  await schedule($)
}

async function show($, unasked) {
  const rows = height(board(data, 95, opened, problem, { view, showClosed })) + 2
  const placed = await $.ui.open({ id: PANE, title: 'Ticket board', closeOnEscape: true, rows: Math.min(48, rows) })
  isOpen = !placed || placed.isPlaced !== false
  if (!isOpen && !unasked) $.ui.toast('The ticket board waits: ' + placed.reason)
  return placed
}

async function press($, what) {
  if (what.startsWith('view:')) {
    view = what.slice(5)
    $.ui.invalidate('ui.render')
    return
  }
  if (what.startsWith('pick:') || what === 'follow-branch') {
    await pick($, what.startsWith('pick:') ? what.slice(5) : '')
    return
  }
  if (what === 'stories-closed') {
    showClosed = !showClosed
    $.ui.invalidate('ui.render')
    return
  }
  if (what === 'jira-seen') {
    for (const t of (jira && jira.tickets) || []) jiraSeen = { ...jiraSeen, [t.key]: t.updated }
    try {
      await $.store.set('jiraSeen', jiraSeen)
    } catch (err) {
      // kept for this session only
    }
    await refreshJira($)
    return
  }
  if (what.startsWith('message:')) {
    composing = what.slice(8)
    draft = []
    if (!talkOpen.includes(composing)) talkOpen = [...talkOpen, composing]
    $.ui.invalidate('ui.render')
    return
  }
  if (what.startsWith('peer:')) {
    const k = what.slice(5)
    talkOpen = talkOpen.includes(k) ? talkOpen.filter((x) => x !== k) : [...talkOpen, k]
    $.ui.invalidate('ui.render')
    return
  }
  if (what.startsWith('close:')) {
    const sid = what.slice(6)
    const peer = ((data && data.sessions) || []).find((x) => x.sessionId === sid)
    if (peer) {
      try {
        const r = await $.session.send({ to: { sessionId: sid }, text: closeNote(data.me && data.me.name) })
        if (!r || !r.isDelivered) $.ui.toast('Closed; ' + peer.name + ' was not told: ' + ((r && r.reason) || 'not delivered'))
      } catch (err) {
        $.ui.toast('Closed; ' + peer.name + ' was not told: ' + (err.message || String(err)))
      }
    }
    convo = closeConvo(convo, sid)
    if (composing === sid) {
      composing = ''
      draft = []
    }
    talkOpen = talkOpen.filter((k) => k !== sid)
    await saveConvo($)
    return
  }
  if (what === 'send-compose') {
    await sendTo($, composing, draft)
    return
  }
  if (what === 'cancel-compose') {
    composing = ''
    draft = []
    $.ui.invalidate('ui.render')
    return
  }
  if (what.startsWith('rejoin:')) {
    const c = ((data && data.joined) || []).find((x) => x.file === what.slice(7))
    if (c) await rejoin($, c, '')
    return
  }
  if (what === 'toggle-auto') {
    auto = !auto
    try {
      await $.store.set(AUTO_KEY, auto)
    } catch (err) {
      // kept for this session only
    }
    $.ui.toast('Auto-rejoin ' + (auto ? 'on: a joined channel nothing watches is joined again' : 'off'))
    if (auto) await autoRejoin($)
    $.ui.invalidate('ui.render')
    return
  }
  if (what === 'refresh') {
    if (inflight) await inflight               // a local read now would not ask GitHub
    await schedule($)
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
  const target = what.startsWith('url:') ? what.slice(4) : { 'open:work': b.work, 'open:channel': b.channel }[what]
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
    try {
      auto = (await $.store.get(AUTO_KEY)) === true
    } catch (err) {
      auto = false
    }
    try {
      const saved = await $.store.get('jiraSeen')
      if (saved && typeof saved === 'object') jiraSeen = saved
    } catch (err) {
      // none kept yet
    }
    $.clock.every(JIRA_EVERY_MS, () => {
      if (known) refreshJira($)
    })
    if (known) $.clock.after(3000, () => refreshJira($))
    // The channels joined before this module loaded (a reload, /reload-plugins): from the transcript
    try {
      for (const ref of scan(await $.session.messages())) joined = add(joined, ref).refs
    } catch (err) {
      // no transcript to read: the joins from now on still count
    }
    // One set of timers per loaded module; a reload stops them and the new module starts its own
    $.clock.every(TICK_MS, () => tick($))
    $.clock.every(FRAME_MS, () => spinFrame($))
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
          properties: { key: { type: 'string', description: 'The story or subtask key, e.g. ABC-123' } },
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
      $.ui.toast('/ticketboard takes a ticket key, such as ABC-123')
      return {}
    }
    const before = { pinned, pinHead }
    if (key) pin(key)
    await read($, false)                       // its own read: a timer's, awaited here, would count against the hook's 10 s
    if (key) refreshJira($)
    if (!data || !data.ok) {
      $.ui.toast('No ticket board: ' + (problem || (data && data.why) || 'nothing read'))
      if (key) {
        pinned = before.pinned
        pinHead = before.pinHead
        await read($, false)
      }
      if (!data || !(data.stories || []).length) return {}
      view = 'stories'                         // no story here: the repo's stories, to pick one
    }
    await show($, false)
    await schedule($)
    return {}                                  // a { text } would go into the transcript, and Claude reads it
  })

  on('tool.call', { tool: 'mcp__ticketboard__open' }, async ($, e) => {
    if (!reader) return { result: 'The ticket board runs only in a service repo with a tickets folder.' }
    const key = String(e.key || '').trim().toUpperCase()
    if (!KEY.test(key)) return { result: 'Give a ticket key, such as ABC-123.' }
    const before = { pinned, pinHead }
    pin(key)
    await read($, false)                       // its own read (2026-10-06: awaiting a cold timer read ran past 10 s)
    refreshJira($)
    if (!data || !data.ok) {
      pinned = before.pinned
      pinHead = before.pinHead
      return {
        result: 'No ticket board for ' + key + ': ' + (problem || (data && data.why) || 'nothing read') +
          '. It needs the story folder with the Jira export (ticket-workflow step 1). Call again once it exists.',
      }
    }
    const placed = await show($, true)
    await schedule($)
    if (placed && placed.isPlaced === false) {
      $.ui.toast('Ticket board for ' + data.story.key + ' is ready: type /ticketboard')
      return { result: 'The ticket board for ' + data.story.key + ' is ready but not shown: ' + placed.reason +
        '. Tell the user to type /ticketboard to see it. Board: ' + data.status }
    }
    return { result: 'Ticket board open for ' + data.story.key + ': ' + data.status }
  })

  // A join, an open or a write to a channel file in this session: note it, and read again once the call is done
  on('tool.call', async ($, e, next) => {
    if (!reader) return next(e)
    const ref = fromToolCall(e.tool, e)
    const change = ref ? add(joined, ref) : { changed: false }
    if (change.changed) joined = change.refs
    const result = await next(e)
    if (change.changed && known) refresh($)
    return result
  })

  on('prompt.submit', async ($, e, next) => {
    if (reader) {
      const ref = fromUserText(e.text)
      const change = ref ? add(joined, ref) : { changed: false }
      if (change.changed) {
        joined = change.refs
        if (known) refresh($)
      }
    }
    return next(e)
  })

  // A message from another session, or a delivery notice about one of ours: into the conversation, then on to Claude
  on('session.receive', async ($, e, next) => {
    if (reader && data && data.ok) {
      if (isNotice(e.text)) {
        const k = noticeKey(data.sessions, convo, e.text)
        if (k) {
          convo = setNotice(convo, k, noticeLine(e.text))
          await saveConvo($)
        }
      } else if (e.origin && (e.origin.kind === 'peer' || e.origin.kind === 'peer-send-message')) {
        const env = envelope(e.text)
        const k = peerKey(data.sessions, env.from, env.fromName)
        if (k) {
          convo = addMsg(convo, k, env.fromName, { dir: 'in', at: await stamp($), text: env.body })
          await saveConvo($)
        }
      }
    }
    return next(e)
  })

  // What this session's Claude sends with SendMessage goes into the conversation too (the board's own sends are kept
  // where they are made)
  on('session.send', async ($, e, next) => {
    const result = await next(e)
    if (reader && data && data.ok && e.origin && e.origin.kind === 'model' && result && result.isDelivered) {
      const k = peerKey(data.sessions, e.to)
      const peer = (data.sessions || []).find((x) => x.sessionId === k)
      if (k) {
        convo = addMsg(convo, k, peer ? peer.name : String(e.to), { dir: 'out', at: await stamp($), text: e.text })
        await saveConvo($)
      }
    }
    return result
  })

  on('ui.close', async ($, e, next) => {
    if (e.id === PANE) isOpen = false
    return next(e)
  })

  on('ui.render', { component: 'Pane' }, async ($, e, next) => {
    if (e.requestId !== PANE) return next(e)
    isOpen = true                              // drawn means open, also after a reload reset the variable
    surface = e.surface
    const { Box, Text, Button, Raster, Input } = $.ui.resolve(e)
    const cols = Math.max(60, (e.props && e.props.bodyColumns) || (e.viewport && e.viewport.columns) || 80)
    const terminal = surface === 'terminal'
    const p = paletteFor(theme)
    const spinning = []
    const text = (s, key) => Text({
      key,
      wrap: 'truncate-end',
      ...(s.c && COLOUR[s.c] ? { color: COLOUR[s.c] } : {}),
      ...(s.b ? { bold: true } : {}),
      ...(s.d ? { dimColor: true } : {}),
      children: [s.t],
    })
    const paint = (s, i) => {
      const k = s.paint.kind
      if (!terminal) return Box({ key: 'p' + i, flexDirection: 'row', children: s.alt.map((a, j) => text(a, 'a' + j)) })
      if (k === 'spin') spinning.push({ key: s.paint.key, tone: s.paint.tone })
      const cells = k === 'bar' ? barCells(s.paint.parts, s.paint.total, s.paint.columns, p) : spinCells(p, frame, s.paint.tone)
      return Raster({ key: s.paint.key, columns: s.paint.columns, rows: 1, cells: encode(cells) })
    }
    const seg = (s, i) => {
      if (s.paint) return paint(s, i)
      if (s.input) {
        return Input({
          key: s.input.key, placeholder: s.input.placeholder, value: '', submitLabel: 'add line', autoFocus: true,
          onSubmit: (value) => typed($, s.input.sessionId, value),
        })
      }
      if (s.btn) {
        return Button({
          key: s.btn.key, label: s.btn.label, ...(s.btn.plain ? { plain: true } : {}), ...(s.btn.dim ? { dimColor: true } : {}),
          ...(s.btn.hotkey ? { hotkey: s.btn.hotkey } : {}), onPress: () => press($, s.btn.press),
        })
      }
      return text(s, 's' + i)
    }
    const line = (row) => Box({
      key: row.key,
      flexDirection: 'row',
      ...(row.hover ? { hover: { backgroundColor: 'subtle' } } : {}),
      children: row.segs.length ? row.segs.map(seg) : [Text({ key: 'blank', children: [' '] })],
    })
    const tree = Box({
      flexDirection: 'column',
      paddingX: EDGE_X,
      paddingY: EDGE_Y,
      rowGap: 1,
      children: board(data, cols, opened, problem, { left, checking, rejoining: Object.keys(rejoined).filter((f) => nowMs - rejoined[f] < REJOINING_MS), auto, jira, view, showClosed,
        talk: { convo, open: talkOpen, composing, draft } }).map((n) => (n.k === 'card'
        ? Box({
          key: n.key, flexDirection: 'column', width: cardWidth(cols), borderStyle: 'round', borderDimColor: true,
          paddingX: CARD_PAD, children: n.rows.map(line),
        })
        : line(n))),
    })
    moving = spinning
    return tree
  })
}
