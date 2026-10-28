// What the board's buttons do: End and open a session, clear errors, open a suite log, Mark all seen, and the
// dropdown picks. Here, as every function that spells $: validate follows $ only into a function of the same file
import type { EngineInterface } from 'claude-code'
import type { BoardActions } from './components/Board.tsx'
import type { Followed, RunnerSession } from './model.ts'
import { hm, isoSeconds } from './reader/clock.ts'
import type { DoneLane } from './reader/lanedone.ts'
import { suiteLog } from './reader/suitelog.ts'
import { setGateMode } from './input.ts'
import { press } from './settings.ts'
import { endQuestion } from './prompts.ts'
import { END, KEEP } from './sessionsio.ts'
import { board, changedByPress, letGo, moveList, paths, pickChart, pickDay, pickRows, select, shown, SUITE, toggle } from './state.ts'
import { dismiss } from './toastsio.ts'
import { ioOf, message, refresh } from './readloop.ts'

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

// Mark all seen on a lane's Done: the time it was pressed kept for the reader (reader/toolsdone.ts for the tools';
// reader/lanedone.ts for the app lanes', with the newest release shown) by run-queue.sh lane-mark, the one writer of the
// lane's file (state/lane-<lane>.json), and the list empty at once, so the card goes (a read under way is older:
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
    const r = await $.process.run(['/bin/bash', board.tools + paths.queue, 'lane-mark', lane, 'doneSeen', kept.trim()],
      { cwd: board.tools, timeoutMs: 20000 })
    if (r.exitCode !== 0) throw new Error(r.stderr.trim() || r.stdout.trim() || 'exit ' + r.exitCode)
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
export function actions($: EngineInterface): BoardActions {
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

