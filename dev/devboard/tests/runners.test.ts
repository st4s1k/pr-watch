// The RUNNERS card under the board's top line (the maintainer, 2026-10-13): NOW over SETTINGS, each a card of its own;
// Pause and Stop (Start once stopped) at the right end of its title line, the top line with no buttons; in NOW each
// runner a line, in columns: the states start at one x, the shares end at one x, a long state cut, never a share.
import { expect } from 'claude-code/testing'
import { test } from './test.ts'
import type { BoardData } from '../hooks/model.ts'
import { inFlow, natural, type Node } from '../hooks/layout.ts'
import { SHIPPING, STOPPED_BY_YOU, WITH_SHARES } from './fixtures.ts'
import { board, blocks, find, findAll, fits, keyOf, labels, must, opened, runs, said, stubs, TOOLS } from './kit.tsx'

// The NOW card's lines under its title, as drawn, their trailing blanks left out
const nowLines = (tree: Node) => inFlow(must(tree, 'now')).slice(1).map((l) => said(l).trimEnd())
const LONG = 'waits for the ship lock the bug runner holds for its release'
const LONG_CUT = 'waits for the ship lock the b…'                               // the state column's most: 30
const longState = (d: BoardData): BoardData => ({ ...d, tools: { ...d.tools!, runner: { ...d.tools!.runner!, state: LONG } } })
const queueRuns = (runs: string[][]) => runs.filter((argv) => argv[0] === '/bin/bash')
const BUTTONS = '[ Pause ] [ Session ] '.length                                  // the room each NOW line keeps for them

test('the RUNNERS card holds NOW then SETTINGS; its title line ends with Pause and Stop, Start once stopped; the top line none', () => {
  for (const cols of [60, 120, 140]) {
    const b = board(SHIPPING, cols)
    const top = blocks(b).map(keyOf)
    expect(top.slice(0, 2)).toEqual(['head', 'runners'])
    expect(blocks(must(b, 'runners')).map(keyOf)).toEqual(['runners-head', 'now', 'settings'])
    expect(said(must(b, 'runners-h'))).toMatch(/^▾ RUNNERS *$/)
    expect(labels(b, 'runners-head')).toEqual(['Pause', 'Stop'])
    expect(natural(must(b, 'runners-head'))).toBe(cols - 4)                        // the buttons at the right end
    expect(findAll(must(b, 'w-head'), 'Button')).toEqual([])                       // the top line: its name and live time only
    expect(said(must(b, 'head'))).toMatch(/^◆ pr-watch dev .* live · /)
    expect([said(must(b, 'now-h')), said(must(b, 'settings-h'))].map((t) => t.trimEnd())).toEqual(['▾ NOW', '▾ SETTINGS'])
    fits(b, cols)
  }
  expect(labels(board(STOPPED_BY_YOU, 80), 'runners-head')).toEqual(['Start'])
})

test('NOW: each runner a line, the names padded, the states at one x, the shares right-aligned at one x', () => {
  for (const cols of [120, 80]) {
    const lines = nowLines(board(WITH_SHARES, cols))
    expect(lines).toEqual([
      '● runner        running   ≈ 31 %',
      '● bug runner    building   ≈ 9 %',
      '● tools runner  building   ≈ 4 %',
      '  others                   ≈ 6 %',
      '● watchdog on · doctors 1 of 3 in 12 h'])
    const runners = lines.slice(0, 4)
    expect(new Set(runners.slice(0, 3).map((l) => l.search(/(running|building)/))).size).toBe(1)
    expect(new Set(runners.map((l) => l.length)).size).toBe(1)                      // every share ends at one x
  }
  const live: BoardData = { ...WITH_SHARES, shares: { runner: 62, bugs: 18, testfix: 0, tools: 8, others: 0.5 }, usage: { ...WITH_SHARES.usage!, estimated: false } }
  expect(nowLines(board(live, 120)).slice(0, 4).map((l) => l.slice(-5))).toEqual([' 31 %', '  9 %', '  4 %', '< 1 %'])   // on its "%"
})

test('NOW at 80 columns: a long state is cut with …, the name and the share whole, the columns kept', () => {
  const lines = nowLines(board(longState(WITH_SHARES), 80))
  const tools = lines[2]!
  expect(tools).toMatch(/^● tools runner {2}waits for the ship lock .*… {3}≈ 4 %$/)
  expect(tools.length).toBe(80 - 8 - BUTTONS)                                    // the NOW card's inside, its buttons' room kept
  expect(new Set(lines.slice(0, 4).map((l) => l.length)).size).toBe(1)
  expect(lines[0]).toMatch(/^● runner {8}running {2,}≈ 31 %$/)
  expect(nowLines(board(longState(WITH_SHARES), 60))[0]).toMatch(/^● runner {8}runn?i?… {2,}≈ 31 %$/)   // narrower: cut too
  expect(nowLines(board(longState(WITH_SHARES), 140))[2]).toBe('● tools runner  ' + LONG_CUT + '   ≈ 4 %')  // room enough: 30 at most
  for (const cols of [60, 80, 140]) fits(board(longState(WITH_SHARES), cols), cols)
})

// The maintainer, 2026-10-27: "Buttons after the %": a state wider than 30 is cut, whole on hover, so each runner's Pause
// and Session sit two columns after its %, in one column, near the left, not at the card's right edge
const pauseAt = (b: Node, lane: string) => must(b, 'tb-now-pause-' + lane).props?.left as number

test('NOW: a 60-column state on a 120-column card is cut at 30; Pause sits two columns after the %, one column on every row', () => {
  expect(LONG.length).toBe(60)
  const b = board(longState(SESSIONS), 120)
  const lines = nowLines(b)
  expect(lines[2]).toBe('● tools runner  ' + LONG_CUT + '   ≈ 4 %')
  expect(pauseAt(b, 'tools')).toBe(pauseAt(board(SESSIONS, 120), 'tools') + 30 - 'paused by you'.length)   // only the state column grew
  expect(pauseAt(b, 'tools')).toBe(2 + lines[2]!.length + 2)                    // the card's edge, the line, a blank and the gap: 58, not 93
  expect(new Set(['queue', 'bugs', 'tools'].map((l) => pauseAt(b, l))).size).toBe(1)
  for (const cols of [60, 80, 140]) fits(board(longState(SESSIONS), cols), cols)
})

test('NOW: the pointer on a cut state draws it whole, wrapped in its column, the buttons on its first line', () => {
  const open = board(longState(SESSIONS), 120, { line: { card: 'now', line: 'now-tools' } })
  const lines = inFlow(must(open, 'cl-now-tools'))
  expect(lines.map((l) => said(l).trimEnd())).toEqual([
    '● tools runner  waits for the ship lock the      ≈ 4 %', '                bug runner holds for its', '                release'])
  expect([labels(open, 'now-tools'), labels(open, 'now-tools-0'), labels(open, 'now-tools-1')]).toEqual([['Pause', 'Session'], [], []])
  expect(inFlow(must(board(longState(SESSIONS), 120), 'cl-now-tools')).length).toBe(1)    // away: one line, cut
  expect(find(open, 'cl-now-runner')).toBe(undefined)                                     // a state that fits: a plain line
  for (const cols of [60, 80, 140]) fits(board(longState(SESSIONS), cols, { line: { card: 'now', line: 'now-tools' } }), cols)
})

test('NOW with no shares read yet: the same columns without the last; a runner the board does not show has no line', () => {
  const lines = nowLines(board({ ...WITH_SHARES, shares: null }, 120))
  expect(lines).toEqual(['● runner        running', '● bug runner    building', '● tools runner  building', '● watchdog on · doctors 1 of 3 in 12 h'])
  const cut = nowLines(board(longState({ ...WITH_SHARES, shares: null }), 60))[2]!
  expect([cut.length, cut.endsWith('…')]).toEqual([60 - 8 - BUTTONS, true])
  const alone = board({ ...SHIPPING, bugs: null, testfix: null, tools: null }, 120)            // no bug runner's nor tools runner's read
  expect([find(alone, 'now-bugs'), find(alone, 'now-tools'), find(alone, 'now-others')]).toEqual([undefined, undefined, undefined])
  expect(nowLines(alone)[0]).toBe('● runner  running')
})

// The maintainer, 2026-10-17, on NOW: "here should be pause/resume and session buttons as well": each runner's line
// ends with its In flight card's Pause (Resume) and Session (while it runs one); the others and the watchdog none
const session = (lane: string, pid: string) => ({ label: 'build', pid, minutes: 3, lane })
const SESSIONS: BoardData = { ...WITH_SHARES, lane_pauses: { bugs: '21:04' },
  sessions: { runner: [session('', '99104'), session('tools', '99106')], other: [], elsewhere: 0 } }

test('NOW: each runner line ends with its Pause, Resume when paused by you, and its Session while it runs one', () => {
  for (const cols of [60, 80, 140]) {
    const b = board(SESSIONS, cols)
    expect(['now-runner', 'now-bugs', 'now-tools', 'now-others', 'now-watchdog'].map((k) => labels(b, k)))
      .toEqual([['Pause', 'Session'], ['Resume'], ['Pause', 'Session'], [], []])
    expect(new Set(nowLines(b).slice(0, 3).map((l) => l.length)).size).toBe(1)    // each row's text ends at its %, one column; the buttons follow it
    fits(b, cols)
  }
  const lines = nowLines(board(SESSIONS, 80))
  expect(new Set(lines.slice(0, 4).map((l) => l.length)).size).toBe(1)          // the shares still end at one x
  expect(nowLines(board(longState(SESSIONS), 60))[2]).toMatch(/^● tools runner {2}waits.*… {3}≈ 4 %$/)   // the state cut, never a button
})

test("NOW's Pause and Session do what their In flight card's do", async ($, on) => {
  const { calls } = stubs(on, [SESSIONS])
  const ui = await opened($)                                        // the Tools lane shut: the tools runner's are NOW's only
  await ui.press({ key: 'now-pause-tools' })
  await ui.press({ key: 'now-session-tools' })
  expect(queueRuns(calls.runs)).toEqual([['/bin/bash', TOOLS + '/run-queue.sh', 'pause', 'tools']])
  expect(calls.runs.filter((argv) => argv[0] === '/usr/bin/osascript').map((argv) => argv[2]))
    .toEqual(['tell application "Ghostty" to new window with configuration {command:"' + TOOLS + "/run-queue.sh follow 99106 'build'\"}"])
})

test('the RUNNERS card\'s Pause, Stop and Start still pause, stop and start', async ($, on) => {
  const { calls } = stubs(on, [SHIPPING], { ask: 'Stop now' })
  const ui = await opened($)
  await ui.press({ key: 'pause' })
  await ui.press({ key: 'stop' })
  expect(queueRuns(calls.runs)).toEqual([['/bin/bash', TOOLS + '/run-queue.sh', 'pause'], ['/bin/bash', TOOLS + '/run-queue.sh', 'stop-all', 'now']])
})

test('Start on the RUNNERS card starts the runners again', async ($, on) => {
  const { calls } = stubs(on, [STOPPED_BY_YOU])
  const ui = await opened($)
  await ui.press({ key: 'start' })
  expect(queueRuns(calls.runs)).toEqual([['/bin/bash', TOOLS + '/run-queue.sh', 'start']])
})

test('a SETTINGS dropdown still opens over the board and saves its pick', async ($, on) => {
  const { calls, clock } = stubs(on, [SHIPPING])
  const ui = await opened($, 120)
  await ui.press({ key: 'set-runner-build-model' })
  expect(await ui.find({ key: 'set-runner-build-model:opus' })).toBeDefined()           // its list, open
  await ui.press({ key: 'set-runner-build-model:opus' })
  await clock.advance(5000)
  const saved = calls.writes.filter(([p]) => p === TOOLS + '/state/sessions.json.tmp').at(-1)?.[1] || 'null'
  expect(JSON.parse(saved)?.['']?.build?.model).toBe('opus')
})

// The maintainer, 2026-10-21: "ticket flow never waits on the dev pipeline; the dev runners yield": a runner that holds for
// a ticket session says so in its state, amber; one paused by you still says that
test('NOW: a runner that holds for a ticket session says "holds: ABC-101 waits for the Mac"; paused by you wins; down wins', () => {
  const WAIT = 'ABC-101 waits for the Mac'
  const holding: BoardData = { ...WITH_SHARES, lane_pauses: {}, runner: { ...WITH_SHARES.runner, holds: WAIT },
    bugs: { ...WITH_SHARES.bugs!, runner: { ...WITH_SHARES.bugs!.runner!, holds: WAIT } },
    tools: { ...WITH_SHARES.tools!, runner: { ...WITH_SHARES.tools!.runner!, holds: WAIT } } }
  const held = 'holds: ' + WAIT.slice(0, 22) + '…'                                // 32 columns, cut at 30
  expect(nowLines(board(holding, 140)).slice(0, 3).map((l) => l.replace(/\s+≈.*$/, ''))).toEqual([
    '● runner        ' + held, '● bug runner    ' + held, '● tools runner  ' + held])
  expect(runs(must(board(holding, 140), 'now-runner'))[0]?.[1]).toBe('warning')
  const mine = { ...holding, lane_pauses: { bugs: '21:04' } }
  expect(nowLines(board(mine, 140))[1]).toMatch(/^● bug runner {4}paused by you/)
  const down = { ...holding, runner: { ...holding.runner, running: false } }
  expect(nowLines(board(down, 140))[0]).toMatch(/^● runner {8}stopped/)
  for (const cols of [60, 80, 140]) fits(board(holding, cols), cols)
})

test("NOW's title line says ON THE API CREDIT only while every running runner is on it (apicredit.test.ts has the cases)", () => {
  const said_ = (d: BoardData) => said(must(board(d, 100), 'now-h')).trimEnd()
  expect(said_({ ...SHIPPING, api_credit: true })).toBe('▾ NOW · ON THE API CREDIT')
  expect(said_({ ...SHIPPING, api_credit: false })).toBe('▾ NOW')
})
