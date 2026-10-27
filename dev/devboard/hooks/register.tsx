// devboard: /devboard opens a pane with everything the pr-watch development flow runs: both runners and their items
// in flight, the tests job, the week's usage and its gate, the queue and the bugs, what shipped, what waits on the
// side, PR Watch's error records the runner triaged, and the sessions and the log; each card folds. Every number comes from
// the reader (reader/: the runners' files read in this session, no Python), read every 5 s while the pane is open;
// every 30 s while it is closed, for one line under the prompt and the toasts. /progress says the same read in words.
// components/ lays the board out, ui/ holds the pieces it is made of. The engine follows `$` only within one file,
// so every hook that reads, draws or acts on a press is here; input.ts holds the pane's clicks, keys and gate box,
// dropdownio.ts what opens and shuts a dropdown, motion.ts what moves, terminal.ts which terminal it draws in. The
// pane redraws on a new read; a redraw that only scrolled it keeps the board laid out (laid.ts).
// Only in an interactive session opened in a pr-watch clone or a folder under it (places.ts); anywhere else (service repos, pr-watch's build folders, the runner's claude -p builds, PR Watch's review
// sessions) it does nothing.
import { atom, read as readState, update } from 'claude-code'
import type { Elements, EngineInterface, On } from 'claude-code'
import type { Followed, RunnerSession } from './model.ts'
import { Board, type BoardActions } from './components/Board.tsx'
import { TakeOver } from './components/TakeOver.tsx'
import { PAD, Pane } from './components/Pane.tsx'
import { afterRead, gateSettled } from './gate.ts'
import { registerInput, setGateMode } from './input.ts'
import { registerDropdowns } from './dropdownio.ts'
import { registerFolds } from './foldsio.ts'
import { press, settingsAfterRead, settingsSettled } from './settings.ts'
import { registerSettings } from './settingsio.ts'
import { registerLists } from './listsio.ts'
import { afterVersionRead, registerVersion } from './version.ts'
import { asking, claimName, keepThere, ownName, registerSessionName, showsStatus, takeOver } from './sessionname.ts'
import { registerSwitches } from './switches.ts'
import { registerMotion } from './motion.ts'
import { registerTerminal } from './terminal.ts'
import { boardRead, progressText } from './boardread.ts'
import { hm, isoSeconds } from './reader/clock.ts'
import { memo, type Io } from './reader/io.ts'
import type { DoneLane } from './reader/lanedone.ts'
import { suiteLog } from './reader/suitelog.ts'
import { registerSuitePane } from './suitepane.tsx'
import { forgetLaid, laidFor } from './laid.ts'
import { paletteFor } from './palette.ts'
import { endQuestion } from './prompts.ts'
import { END, KEEP, registerSessions } from './sessionsio.ts'
import { board, changedByPress, letGo, look, moveList, openDropdown, PANE, paths, pickChart, pickDay, pickRows, select, shown, statusText, SUITE,
  toggle, view } from './state.ts'
import { fresh, type Note } from './toasts.ts'
import { toolsOf } from './places.ts'
import { drawWith, type Drawing } from './ui/context.ts'

const OPEN_EVERY_MS = 5000
const CLOSED_EVERY_MS = 30000
const COMMANDS = [
  { name: 'devboard', description: 'Open the dev board: the item in flight, usage, queue, releases, sessions' },
  { name: 'progress', description: 'How the runners do: released, running now, what needs your answer, usage', argumentHint: '[--peek] [--all] [--since ISO]' },
]

// What a toast has already said in this session (a stop, a failed test, a release, a failed tests job run, a Stuck
// row): each once. It lives in $.state, so a reload of the module does not say it again; the releases that shipped
// before the session are noted without a toast. The notifications the toasts made are kept until dismissed.
const told = atom({ plugin: 'devboard', key: 'told' } as const, [] as string[])
const kept = atom({ plugin: 'devboard', key: 'notes' } as const, [] as Note[])

let inflight: Promise<void> | null = null       // the read that runs now: one at a time
let again = false                               // one more read right after it: a press changed the board while it ran

const message = (err: unknown) => (err instanceof Error ? err.message : String(err))

// The reader's Io in this session: files through $.fs, commands through $.process.run, one command once per read.
// Here, as every function that spells $: validate follows $ only into a function of the same file
async function ioOf($: EngineInterface): Promise<Io> {
  return memo({ home: (await $.env.get('HOME')) || '', tools: board.tools, work: board.work, now: new Date(await $.clock.now()),
    read: (path) => $.fs.read(path).then((t) => (typeof t === 'string' ? t : null), () => null),
    write: (path, text) => $.fs.write(path, text),
    list: (path) => $.fs.list(path).then((all) => all.map((e) => ({ name: e.name, kind: e.kind, size: e.size, mtimeMs: e.mtimeMs })), () => []),
    stat: (path) => $.fs.stat(path).then((s) => ({ kind: s.kind, size: s.size, mtimeMs: s.mtimeMs }), () => null),
    real: (path) => $.fs.stat(path, { resolve: true }).then((s) => s.realPath || path, () => path),
    run: (argv, timeoutMs = 30000) => $.process.run(argv, { cwd: board.tools, timeoutMs })
      .then((r) => ({ code: r.exitCode, out: r.stdout, cut: r.isStdoutTruncated })),
    env: async (name) => (name === 'ANTHROPIC_MODEL' ? await $.env.get('ANTHROPIC_MODEL') : await $.env.get('CLAUDE_CONFIG_DIR')) || '' })
}
const given = async ($: EngineInterface) => (await $.env.get('DEVBOARD_READ')) || ''   // a read given whole (boardread.ts)

// Top-level, so validate can follow $ into them
async function read($: EngineInterface) {
  try {
    const rows = await $.config.list()
    const theme = rows.find((r) => r.key === 'theme')
    if (theme) look.theme = String(theme.value)
    const motion = rows.find((r) => /reduc\w*motion/i.test(r.key))
    look.reducedMotion = !!(motion && motion.value === true)
  } catch (err) {
    // the theme stays as it was
  }
  const settledAtStart = gateSettled()
  const settingsAtStart = settingsSettled()
  const changesAtStart = board.changes
  try {
    const { data } = await boardRead(await ioOf($), await given($), { json: true, peek: true, series: board.isOpen })
    if (board.changes !== changesAtStart) {    // a press while it ran: what it read is older than what the board shows
      again = true
      return
    }
    board.data = settingsAfterRead(afterRead(data, settledAtStart), settingsAtStart)
    board.problem = ''
    board.updated = afterVersionRead(board.updated)
  } catch (err) {
    board.problem = "Could not read the runners' state: " + message(err)
  }
  board.named = showsStatus(await ownName($).catch(() => ''))
  $.ui.status(statusText())
  $.ui.invalidate('ui.render')
}

// One read at a time, and one more right after it when a press changed the board while it ran (read) or when asked
// for a fresh one while it ran (`fresh`: after End or a clear, which wait for the board as it is now)
function refresh($: EngineInterface, fresh = false) {
  if (inflight) {
    if (fresh) again = true
    return inflight
  }
  inflight = (async () => {
    do {
      again = false
      await read($)
    } while (again)
  })().finally(() => { inflight = null })
  return inflight
}

// End asks first, then reads again: only a pid that is still one of the runner's sessions is ended
async function endSession($: EngineInterface, s: RunnerSession) {
  let answer
  try {
    answer = await $.ui.ask(endQuestion(s), { options: [KEEP, END], header: 'End session' })
  } catch (err) {
    return                                     // dismissed
  }
  if (answer !== END) return
  await refresh($, true)
  if (!board.data?.sessions?.runner.some((r) => r.pid === s.pid && r.label === s.label)) {
    $.ui.toast('The ' + s.label + ' session (pid ' + s.pid + ') had already ended.')
    return
  }
  try {
    const r = await $.process.run(['/bin/kill', s.pid], { timeoutMs: 10000 })
    $.ui.toast(r.exitCode === 0 ? 'Ended the ' + s.label + ' session (pid ' + s.pid + ').' : 'Could not end it: ' + r.stderr.trim())
  } catch (err) {
    $.ui.toast('Could not end it: ' + message(err))
  }
  await refresh($, true)
}

// A session followed live in a Ghostty window of its own (run-queue.sh follow: its words, each tool, each result);
// the window says when the session ends and stays until Enter. One window in the Ghostty that runs, by its AppleScript:
// `open -na Ghostty --args -e …` started a second Ghostty that opened each word as a file, a tab and an "Allow Ghostty
// to execute" each (the maintainer, 2026-10-13: "why do 3 tabs open when I click on a session")
export const sessionScript = (tools: string, s: Followed) => 'tell application "Ghostty" to new window with configuration ' +
  '{command:"' + tools + paths.queue + ' follow ' + s.pid.replace(/\D/g, '') + " '" + s.label.replace(/[^\w .-]/g, '') + "'\"}"

async function openSession($: EngineInterface, s: Followed) {
  try {
    const r = await $.process.run(['/usr/bin/osascript', '-e', sessionScript(board.tools, s)], { timeoutMs: 20000 })
    if (r.exitCode !== 0) throw new Error(r.stderr.trim() || 'exit ' + r.exitCode)
  } catch (err) {
    $.ui.toast('Could not open the session: ' + message(err))
  }
}

// × and Clear done on the Errors card (run-queue.sh errorwatch --clear-shown <the ids shown finished>): gone at once, then
// read again. The ids, not --clear-done: the board also sees fixes landed from the cloud (reader/landed.ts), the store
// does not, and its own check kept those ("Clear done" did nothing, the line came back: the maintainer, 2026-10-19)
async function clearErrors($: EngineInterface, id: string) {
  const gone = (e: { id: string; done: boolean }) => e.done && (id === '*' || e.id === id)
  const ids = [...new Set((board.data?.errors || []).filter(gone).map((e) => e.id))]
  if (!ids.length) return
  if (board.data) board.data = { ...board.data, errors: (board.data.errors || []).filter((e) => !gone(e)) }
  changedByPress()
  $.ui.invalidate('ui.render')
  try {
    const r = await $.process.run(['/bin/bash', board.tools + paths.queue, 'errorwatch', '--clear-shown', ...ids],
      { cwd: board.tools, timeoutMs: 20000 })
    if (r.exitCode !== 0) throw new Error(r.stderr.trim() || 'exit ' + r.exitCode)
  } catch (err) {
    $.ui.toast('Could not clear the error' + (id === '*' ? 's' : '') + ': ' + message(err))
  }
  await refresh($, true)
}

// Log on a failed Tests job card: its suite log in a pane of its own (suitepane.tsx draws it), open at once, the log
// read into it (reader/suitelog.ts)
async function openSuiteLog($: EngineInterface, tag: string) {
  board.suite = null
  board.suiteTag = tag
  const placed = await $.ui.open({ id: SUITE, title: 'Suite log · ' + tag, focus: true, closeOnEscape: true, rows: 40 })
  if (placed && placed.isPlaced === false) $.ui.toast('The suite log waits: ' + placed.reason)
  try {
    board.suite = await suiteLog(await ioOf($), tag)
  } catch (err) {
    board.suite = { tag, path: '', failed: [], log: [], cut: 0, missing: 'Could not read the suite log: ' + message(err) }
  }
  $.ui.invalidate('ui.render')
}

// The toasts: on the 30 s timer, from the last read; each event once per session, kept as a notification
async function tell($: EngineInterface) {
  if (!board.data) return
  const said = await readState($, told)
  board.notes = await readState($, kept)
  const { all, shown, first } = fresh(board.data, said)
  if (!all.length) return
  const at = await $.clock.now()
  for (const n of shown) $.ui.toast(n.text)
  if (shown.length) {
    await update($, kept, (old) => [...old, ...shown.map((n) => ({ key: n.key, text: n.text, at }))])
    board.notes = await readState($, kept)
    $.ui.invalidate('ui.render')
  }
  await update($, told, (old) => [...old, ...(first ? ['baseline'] : []), ...all.map((n) => n.key)])
}

async function dismiss($: EngineInterface, key: string) {
  await update($, kept, (old) => old.filter((n) => key !== '*' && n.key !== key))
  board.notes = await readState($, kept)
  $.ui.invalidate('ui.render')
}

// Mark all seen on a lane's Done: the time it was pressed kept for the reader (reader/toolsdone.ts for the tools';
// reader/lanedone.ts for the app lanes', with the newest release shown), and the list empty at once, so the card goes (a read under way is older:
// changedByPress drops it)
async function doneSeen($: EngineInterface, lane: DoneLane) {
  const now = new Date(await $.clock.now())
  const d = board.data
  const t = d?.tools
  if (d && lane === 'tools' && t) board.data = { ...d, tools: { ...t, last: t.last ?? t.done?.[0], done: [], seen: hm(now) } }
  if (d && lane !== 'tools') board.data = { ...d, done: { ...d.done, [lane]: [] }, done_seen: { ...d.done_seen, [lane]: hm(now) } }
  changedByPress()
  $.ui.invalidate('ui.render')
  try {
    const kept = lane === 'tools' ? isoSeconds(now) : isoSeconds(now) + ' ' + (d?.done_release ?? '')
    await $.fs.write(board.tools + (lane === 'tools' ? paths.doneSeen : paths.laneSeen(lane)), kept.trim() + '\n')
  } catch (err) {
    $.ui.toast('Could not keep the time for Mark all seen: ' + message(err))
  }
}

// A dropdown's pick, shown at once (listsio.ts keeps it); like any button it lets a selected list go
function picked($: EngineInterface, pick: () => void) {
  letGo()
  pick()
  $.ui.invalidate('ui.render')
}

// What the board's buttons do. A button lets a selected list go, but ▲ ▼ select their own list and move it
function actions($: EngineInterface): BoardActions {
  return {
    pause: () => { if (letGo()) $.ui.invalidate('ui.render') },   // switches.ts pauses or resumes
    stop: () => { if (letGo()) $.ui.invalidate('ui.render') },    // switches.ts asks how, then stops
    start: () => { if (letGo()) $.ui.invalidate('ui.render') },   // switches.ts starts
    credit: () => { if (letGo()) $.ui.invalidate('ui.render') },   // switches.ts runs the switch
    cloud: () => { if (letGo()) $.ui.invalidate('ui.render') },    // switches.ts runs the switch
    startTests: () => { if (letGo()) $.ui.invalidate('ui.render') },   // switches.ts starts the tests job
    toggle: (what) => {
      letGo()
      toggle(what)
      $.ui.invalidate('ui.render')
    },
    dismiss: (key) => dismiss($, key),
    doneSeen: (lane) => {
      letGo()
      return doneSeen($, lane)
    },
    clearError: (id) => {
      letGo()
      return clearErrors($, id)
    },
    end: (s) => {
      if (letGo()) $.ui.invalidate('ui.render')
      return endSession($, s)
    },
    session: (s) => {
      if (letGo()) $.ui.invalidate('ui.render')
      return openSession($, s)
    },
    sessions: () => { if (letGo()) $.ui.invalidate('ui.render') },   // sessionsio.ts asks, then ends or folds
    setting: (lane, part, value) => {        // shown at once; settingsio.ts writes it
      letGo()
      board.data = press(board.data, lane, part, value)
      changedByPress()
      $.ui.invalidate('ui.render')
    },
    suiteLog: (tag) => {
      if (letGo()) $.ui.invalidate('ui.render')
      return openSuiteLog($, tag)
    },
    rows: (list, pick) => picked($, () => pickRows(list, pick)),
    chart: (pick) => picked($, () => pickChart(pick)),
    day: (ms) => picked($, () => pickDay(ms)),
    gateMode: (mode) => picked($, () => setGateMode($, mode)),
    scroll: async (list, dir) => {
      select(list, await $.clock.now())
      moveList(list, dir * shown()[list].rows)
      $.ui.invalidate('ui.render')
    },
  }
}

export function register(on: On) {
  on('session.start', async ($, e, next) => {
    // From where the session started, which a shell cd does not move: a reload of this module (each save) starts it
    // again, and from the folder a cd left it in the board was gone (2026-10-15: "devboard runs only in a pr-watch
    // clone" in the dev session itself). The folder it is in now, for a session that started outside the clone
    const kind = (path: string) => $.fs.stat(path).then((s) => s.kind, () => null)
    const tools = !e.isInteractive ? ''
      : (await toolsOf(kind, await $.session.root().catch(() => ''))) || (await toolsOf(kind, e.cwd || ''))
    if (!tools) return next(e)
    board.tools = tools
    board.work = (await $.env.get('PR_WATCH_WORK')) || ''      // the work folders' place, when not beside the clone
    // One set of timers per loaded module; a reload stops them and the new module starts its own
    $.clock.every(OPEN_EVERY_MS, async () => {
      if (board.isOpen) await refresh($)
    })
    $.clock.every(CLOSED_EVERY_MS, async () => {
      if (!board.isOpen) await refresh($)       // open, the pane's own reads keep the data fresh
      await tell($)
    })
    $.clock.after(1000, () => refresh($))       // the status line from the start, without holding the session up
    // Last: register throws on a taken name (/progress: the progress skill's, which the command.run hook answers anyway,
    // so no line for it: it showed at every start)
    for (const spec of COMMANDS) {
      try {
        await $.command.register({ ...spec, immediate: true })
      } catch (err) {
        if (spec.name !== 'progress') $.ui.log('devboard: /' + spec.name + ' not added: ' + message(err))
      }
    }
    return next(e)
  })

  on('command.run', { command: 'devboard' }, async ($) => {
    if (!board.tools) return { text: 'devboard runs only in a pr-watch clone and its folders.' }
    await claimName($)                         // the session's name, or the question in place of the board
    board.isOpen = true
    forgetLaid()                               // opened, it is laid out afresh
    void refresh($)                                 // not awaited: a slow first read must not hold the command past its budget
    const placed = await $.ui.open({ id: PANE, title: 'Dev board', closeOnEscape: true, rows: 40 })
    if (placed && placed.isPlaced === false) $.ui.toast('The dev board waits: ' + placed.reason)
    return {}                                  // a { text } would go into the transcript, and Claude reads it
  })

  // /progress: the read in words (boardread.ts), no Claude turn; elsewhere it goes on to whatever else answers it
  on('command.run', { command: 'progress' }, async ($, e, next) =>
    (board.tools ? { text: await progressText(await ioOf($), await given($), e.args) } : next(e)))

  registerInput(on)
  registerDropdowns(on)
  registerSuitePane(on)
  registerSettings(on)
  registerLists(on)
  registerFolds(on)
  registerVersion(on)
  registerSessionName(on)
  registerSessions(on)
  registerSwitches(on)
  registerMotion(on)
  registerTerminal(on)

  on('ui.render', { component: 'Pane' }, async ($, e, next) => {
    if (e.requestId !== PANE) return next(e)
    board.isOpen = true                        // drawn means open, also after a reload reset the variable
    look.surface = e.surface
    const cols = Math.max(40, e.props?.bodyColumns || e.viewport?.columns || 80)
    view.paneOffset = e.props?.scroll?.offset || 0
    view.bodyRows = e.props?.scroll?.bodyRows || view.bodyRows
    const context: Drawing = { el: $.ui.resolve(e) as Elements['terminal'], terminal: e.surface === 'terminal',
      palette: paletteFor(look.theme), frame: look.reducedMotion ? 0 : look.frame, moves: e.surface === 'terminal' && !look.reducedMotion,
      pictures: look.pictures, blocks: look.blocks, moving: [], pulsing: false, dropdowns: { open: view.open?.id ?? null, onOpen: openDropdown, list: null, room: cols - 2 * PAD.x }, folds: view.folds, hover: view.line }
    const width = cols - 2 * PAD.x
    const laid = laidFor(width, context, () => drawWith(context, () => asking.held ? <TakeOver held={asking.held} home={asking.home}
      data={board.data} problem={board.problem} width={width} on={{ yes: () => takeOver($), no: () => keepThere($) }} /> : <Board data={board.data} width={width} problem={board.problem}
      on={actions($)} view={{ toggles: view.toggles, tops: view.tops, selected: view.selected, picks: view.picks, previews: view.previews, hovers: view.hovers, notes: board.notes,
        chart: view.chart, day: view.day, dayHover: view.dayHover, updated: board.updated?.version }} />))   // a scroll alone keeps the board laid out (laid.ts)
    look.moving = laid.moving
    look.pulsing = laid.pulsing
    return drawWith(context, () => <Pane board={laid.board} width={cols} offset={view.paneOffset} list={laid.list}
      bodyRows={view.bodyRows} />)
  })
}
