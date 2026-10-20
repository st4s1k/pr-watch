// The pane as a surface draws it: its reads and motion, its buttons that act (Pause, Resume, each In
// flight card's own, Stop, Start, End), its close by its own ✕, and a read that fails.
import { expect } from 'claude-code/testing'
import { test } from './test.ts'
import { PALETTES, paletteFor } from '../hooks/palette.ts'
import { usageCells } from '../hooks/usagebar.ts'
import { board, closes, view } from '../hooks/state.ts'
import { STOP_QUESTION } from '../hooks/switches.ts'
import { BUGS_BUILDING, BY_YOU, OWN_PAUSES, RUNNING, SHIPPING, STOPPED, STOPPED_BY_YOU, queueBuilding } from './fixtures.ts'
import { clickTitle, CLOSER, closeBoard, colours, has, opened, pane, rgb, start, stubs, TOOLS } from './kit.tsx'

test('the board sits two columns in from each side, a line below the top and above the end', async ($, on) => {
  stubs(on, [RUNNING])
  const ui = await opened($, 100)
  const pad = await ui.find({ key: 'pad' })
  expect([pad?.props.marginX, pad?.props.marginY]).toEqual([2, 1])
  expect((await ui.find({ key: 'w-flight' }))?.props.width).toBe(96)
  expect((await ui.find({ key: 'flight' }))?.props.width).toBe(96)
})

test('/devboard reads the runners\' state in this session, no Python, and draws the cards, in both apps', async ($, on) => {
  const { calls } = stubs(on, [SHIPPING])
  await start($)
  expect(await $.command.run({ command: 'devboard', args: '' } as never)).toEqual({})
  for (const surface of ['terminal', 'desktop'] as const) {
    const ui = await $.ui.mount({ ...pane(140), surface } as never)
    for (const t of ['IN FLIGHT', 'TESTS JOB', 'USAGE', 'WAITING ON THE SIDE', 'SESSIONS', 'QUEUE', 'RELEASED', '● ',
      "The tests never show a notification on the Mac's screen", ' 83201e2 ', '8.60 M units', 'release ~11:20', ' Build',
      '43', ' Check', 'scripts parse', ' of ~4 min', 'v1.72.4', ' Next build: ', ' v1.72.3', '  running', ' of ~38 min',
      'ends ~11:43 · ~1094 tests', '20.0 %', '20.0 % behind', 'pause 45 %', 'resets Mon 08:00']) await has(ui, t)
    await has(ui, /^S · behaviour/)
    await has(ui, /^An update says the app/)
    expect((await ui.find({ key: 'flight' }))?.props.borderStyle).toBe('round')
    expect((await ui.find({ key: 'st-Release' }))?.props.borderColor).toBe('permission')
    expect((await ui.find({ key: 'spin-release' }))?.type).toBe(surface === 'terminal' ? 'Raster' : undefined)
    expect((await ui.find({ key: 'spin-job' }))?.type).toBe(surface === 'terminal' ? 'Raster' : undefined)
    expect((await ui.find({ key: 'tests' }))?.props.borderDimColor).toBe(true)
    await ui.unmount()
  }
  expect(calls.status.at(-1)).toBe('release █████───── 2/~4 min · tests v1.72.3 10/~38 min · week 20 %')
  expect(calls.reads).toBeGreaterThan(0)
  expect(calls.runs.filter((argv) => argv.some((a) => a.includes('python')))).toEqual([])
})

test('/devboard opens the board 40 rows tall, whatever follows it', async ($, on) => {
  // /devboard full is gone (the maintainer, 2026-10-15: "devboard full doesn't do anything useful, get rid of it")
  const { calls } = stubs(on, [SHIPPING])
  await start($)
  for (const args of ['', 'full']) {
    await $.command.run({ command: 'devboard', args, presentation: { isFullscreen: true, columns: 187 } } as never)
    expect([calls.opened.at(-1)?.rows, calls.opened.at(-1)?.columns]).toEqual([40, undefined])
  }
})

test('the Raster colours follow the theme: light and dark', async ($, on) => {
  expect(paletteFor('light')).toBe(PALETTES.light)
  expect(paletteFor('dark-daltonized')).toBe(PALETTES.dark)
  const u = RUNNING.usage!
  expect(rgb(usageCells(u, 40, PALETTES.dark)[0]![1]!)).not.toBe(rgb(usageCells(u, 40, PALETTES.light)[0]![1]!))
  stubs(on, [SHIPPING], { theme: 'light' })
  const ui = await opened($, 140)
  const journey = await ui.find({ key: 'journey' })
  expect(journey?.type).toBe('Raster')
  const cells = colours(String(journey?.props.cells))
  expect(cells[0]).toEqual(['━', rgb(PALETTES.light.successLo)])                     // one row of ━, no mark on it
  expect(journey?.props.rows).toBe(1)
  expect([...new Set(cells.map((c) => c[0]))].sort()).toEqual([' ', '━'])
})

test('reads: every 30 s closed, every 5 s open; motion by blit only while something runs and the pane is open', { plugins: [CLOSER] }, async ($, on) => {
  const { calls, clock } = stubs(on, [SHIPPING])
  await start($)
  await clock.advance(1000)
  expect(calls.reads).toBe(1)
  await clock.advance(29000)
  expect(calls.reads).toBe(2)
  expect(calls.blits).toEqual([])
  await $.command.run({ command: 'devboard', args: '' } as never)
  const ui = await $.ui.mount({ ...pane(140), surface: 'terminal' } as never)
  expect(calls.reads).toBe(3)
  await clock.advance(1000)
  expect(new Set(calls.blits)).toEqual(new Set(['journey', 'spin-release', 'job-bar', 'spin-job']))
  expect(calls.blits.filter((k) => k === 'journey').length).toBe(8)
  await clock.advance(4000)
  expect(calls.reads).toBe(4)
  await closeBoard($)
  await ui.unmount()
  const moved = calls.blits.length
  await clock.advance(5000)
  expect(calls.reads).toBe(4)
  expect(calls.blits.length).toBe(moved)
  await clock.advance(20000)
  expect(calls.reads).toBe(5)
})

// What the close hook decides, as a plain function: a test cannot close the pane as a person does (✕ or Escape)
test('no Close button: the pane\'s own ✕ or Escape closes it; a selected list lets go first', () => {
  board.isOpen = true
  view.selected = 'queue'
  expect([closes('devboard', true), board.isOpen, view.selected]).toEqual([false, true, null])     // the list lets go
  expect([closes('devboard', true), board.isOpen, view.selected]).toEqual([true, false, null])     // then it closes: no 5 s reads
  board.isOpen = true
  view.selected = 'bugs'
  expect([closes('suitelog', true), board.isOpen, view.selected]).toEqual([true, true, 'bugs'])   // another pane: the board as it was
  expect([closes('devboard', false), board.isOpen, view.selected]).toEqual([true, false, null])   // not the person's: at once
})

test('nothing moves when nothing runs', async ($, on) => {
  const { calls, clock } = stubs(on, [STOPPED])
  await opened($, 140)
  await clock.advance(3000)
  expect(calls.blits).toEqual([])
})

test('the light on the item being built moves only while the pane is open, and never with reduced motion', { plugins: [CLOSER] }, async ($, on) => {
  const { calls, clock } = stubs(on, [queueBuilding({ ...SHIPPING, bugs: BUGS_BUILDING })])
  const ui = await opened($, 140)
  await clock.advance(1000)
  expect(new Set(calls.blits)).toEqual(new Set(['journey', 'spin-release', 'job-bar', 'spin-job', 'journey-bugs', 'spin-bug-release', 'shine-bugs', 'spin-bugs',
    'shine-queue', 'spin-queue']))
  await closeBoard($)
  await ui.unmount()
  const seen = calls.blits.length
  await clock.advance(3000)
  expect(calls.blits.length).toBe(seen)
})

test('reduced motion: nothing on the board moves', async ($, on) => {
  const { calls, clock } = stubs(on, [{ ...SHIPPING, bugs: BUGS_BUILDING }], { still: true })
  const ui = await opened($, 140)
  await clock.advance(2000)
  expect(calls.blits).toEqual([])
  expect((await ui.find({ key: 'shine-bugs' }))?.type).toBe('Raster')
})

// 2026-10-15: a bug titled with "🤖" blanked the board once the bug runner built it: a Raster refuses a code point past
// U+FFFF, and the shining title is one. It showed while the item only waited, a list's line being Text.
test('a title with an emoji still draws while it is built: in a Raster its cell holds □', async ($, on) => {
  const bugs = JSON.parse(JSON.stringify(BUGS_BUILDING).replaceAll('Bug number', '🤖 Bug number'))
  stubs(on, [{ ...SHIPPING, bugs }])
  const ui = await opened($, 140)
  expect((await ui.find({ key: 'shine-bugs' }))?.type).toBe('Raster')
})

test('a read that fails says why, in the pane and the status line', async ($, on) => {
  const { calls } = stubs(on, [RUNNING], { fail: 'gone' })
  const ui = await opened($)
  await has(ui, "✕ Could not read the runners' state: no read in /fixture/read.json")
  expect(calls.status.at(-1)).toBe("Could not read the runners' state: no read in /fixture/read.json")
})

test('Pause runs run-queue.sh pause and the banner shows at once', async ($, on) => {
  const { calls } = stubs(on, [SHIPPING])
  const ui = await opened($)
  await ui.press({ key: 'pause' })
  expect(calls.runs.filter((argv) => argv[0] === '/bin/bash')).toEqual([['/bin/bash', TOOLS + '/run-queue.sh', 'pause']])
  expect(calls.toasts).toEqual([])
})

test('Resume runs run-queue.sh resume', async ($, on) => {
  const { calls } = stubs(on, [BY_YOU])
  const ui = await opened($)
  await has(ui, /Paused by you since 17:42\./)
  await ui.press({ key: 'pause' })
  expect(calls.runs.filter((argv) => argv[0] === '/bin/bash')).toEqual([['/bin/bash', TOOLS + '/run-queue.sh', 'resume']])
})

test('a read that began before Resume and ends after it never shows Pause back; the read after it is the truth', async ($, on) => {
  // the maintainer, 2026-10-13: "when I press something, like resume, pause disappears, then reappears, then disappears
  // again". A read takes 3 s and says the files as they were when it started: paused until run-queue.sh resume ran
  const resumed = (c: { runs: string[][] }) => c.runs.some((argv) => argv[0] === '/bin/bash' && argv.includes('resume'))
  const { clock } = stubs(on, (c) => (resumed(c) ? SHIPPING : BY_YOU), { slowRead: 3000 })
  const ui = await opened($)
  await clock.advance(5500)                                          // the first reads end, and one more is under way
  await has(ui, /Paused by you since 17:42\./)
  await ui.press({ key: 'pause' })                                   // Resume, while that read runs
  const seen = []
  for (let t = 0; t < 60; t++) {
    await clock.advance(100)
    seen.push(!!(await ui.find({ type: 'Text', text: /Paused by you since 17:42\./ })))
  }
  expect(seen).toEqual(seen.map(() => false))                        // the banner never comes back
})

test('a runner session opens in a Ghostty window: a click on its name in Sessions, lit under the pointer, or Session on its In flight card', async ($, on) => {
  // the maintainer, 2026-10-13: "a [ Session ] button for inflight that opens a terminal window that I can watch", "or
  // at least let me click the session in sessions card ... I need visual feedback on hover"
  const { calls } = stubs(on, [RUNNING])
  const ui = await opened($, 140)
  // one window in the Ghostty that runs (its AppleScript): `open -na` started a second Ghostty, which brought back the
  // saved tabs (3 tabs a click) and asked before running the command (the maintainer, 2026-10-13)
  const open = ['/usr/bin/osascript', '-e', 'tell application "Ghostty" to new window with configuration {command:"/usr/bin/python3 ' +
    TOOLS + "/runner/follow.py 99104 'build'\"}"]
  const opens = () => calls.runs.filter((argv) => argv[0] === '/usr/bin/osascript')
  await ui.press({ key: 'session-queue' })
  expect(opens()).toEqual([open])
  await clickTitle(ui, 'sessions')
  const name = await ui.find({ type: 'Button', key: 'open-99104' })
  expect(name?.props).toMatchObject({ label: 'build · pid 99104', plain: true })   // plain: the pointer lights it
  await ui.press({ key: 'open-99104' })
  expect(opens()).toEqual([open, open])
  expect(calls.toasts).toEqual([])
})

test('no runner session in a lane: its In flight card has no Session', async ($, on) => {
  stubs(on, [{ ...RUNNING, sessions: { runner: [], other: [], elsewhere: 0 } }])
  const ui = await opened($, 140)
  expect(await ui.find({ key: 'session-queue' })).toBeUndefined()
  expect(await ui.find({ key: 'pause-queue' })).toBeDefined()
})

const queueRuns = (runs: string[][]) => runs.filter((argv) => argv[0] === '/bin/bash')

test("a card's own Pause runs run-queue.sh pause <its runner> and the card says it at once", async ($, on) => {
  const { calls } = stubs(on, [{ ...SHIPPING, bugs: BUGS_BUILDING }])
  const ui = await opened($)
  await ui.press({ key: 'pause-bugs' })
  expect(queueRuns(calls.runs)).toEqual([['/bin/bash', TOOLS + '/run-queue.sh', 'pause', 'bugs']])
  await has(ui, /^ Paused by you since \d\d:\d\d$/)                     // on the bug runner's card
  expect((await ui.find({ type: 'Button', key: 'pause' }))?.props.label).toBe('Pause')   // the others go on
})

test("a card's Resume runs run-queue.sh resume <its runner>; another card's Pause pauses its own", async ($, on) => {
  const { calls } = stubs(on, [OWN_PAUSES])
  const ui = await opened($)
  await clickTitle(ui, 'devtools-title')                         // the Dev tools fold open: its In flight's Resume
  await ui.press({ key: 'pause-tools' })
  await ui.press({ key: 'pause-queue' })
  expect(queueRuns(calls.runs)).toEqual([['/bin/bash', TOOLS + '/run-queue.sh', 'resume', 'tools'],
    ['/bin/bash', TOOLS + '/run-queue.sh', 'pause', 'queue']])
  const label = async (key: string) => (await ui.find({ type: 'Button', key }))?.props.label
  expect([await label('pause-queue'), await label('pause-bugs'), await label('pause-tools'), await label('pause')])
    .toEqual(['Resume', 'Resume', 'Pause', 'Pause'])               // shown at once; the top line's for every runner
})

test("the Tests job card's Pause runs run-queue.sh pause tests, its Resume resume tests; the card says it at once", async ($, on) => {
  const { calls } = stubs(on, [RUNNING])
  const ui = await opened($)
  await ui.press({ key: 'pause-tests' })
  await has(ui, /^ Paused by you since \d\d:\d\d$/)
  expect((await ui.find({ type: 'Button', key: 'pause-tests' }))?.props.label).toBe('Resume')
  expect((await ui.find({ type: 'Button', key: 'pause' }))?.props.label).toBe('Pause')   // the runners go on
  await ui.press({ key: 'pause-tests' })
  expect(queueRuns(calls.runs)).toEqual([['/bin/bash', TOOLS + '/run-queue.sh', 'pause', 'tests'],
    ['/bin/bash', TOOLS + '/run-queue.sh', 'resume', 'tests']])
})

test("the Tests job card's Start, while it does not run, runs run-queue.sh start-tests", async ($, on) => {
  const { calls } = stubs(on, [STOPPED])
  const ui = await opened($)
  expect((await ui.find({ type: 'Button', key: 'pause-tests' }))).toBeFalsy()   // Start takes Pause's place
  await ui.press({ key: 'start-tests' })
  expect(queueRuns(calls.runs)).toEqual([['/bin/bash', TOOLS + '/run-queue.sh', 'start-tests']])
})

test('Stop asks how; Stop now runs run-queue.sh stop-all now and the amber banner shows at once', async ($, on) => {
  const { calls } = stubs(on, [SHIPPING], { ask: 'Stop now' })
  const ui = await opened($)
  await ui.press({ key: 'stop' })
  expect(calls.asked).toEqual([STOP_QUESTION])
  expect(queueRuns(calls.runs)).toEqual([['/bin/bash', TOOLS + '/run-queue.sh', 'stop-all', 'now']])
  await has(ui, /Stopping now \(pressed at \d\d:\d\d\)\./)
  expect(calls.status.at(-1)).toBe('■ stopping now')
})

test('Stop: After the current items runs stop-all after; Cancel stops nothing', async ($, on) => {
  const after = stubs(on, [SHIPPING], { ask: 'After the current items' })
  let ui = await opened($)
  await ui.press({ key: 'stop' })
  expect(queueRuns(after.calls.runs)).toEqual([['/bin/bash', TOOLS + '/run-queue.sh', 'stop-all', 'after']])
  await has(ui, /Stopping after the current items/)
})

test('Stop, then Cancel: nothing runs', async ($, on) => {
  const { calls } = stubs(on, [SHIPPING], { ask: 'Cancel' })
  const ui = await opened($)
  await ui.press({ key: 'stop' })
  expect(queueRuns(calls.runs)).toEqual([])
})

test('Start runs run-queue.sh start and the banner goes at once', async ($, on) => {
  const { calls } = stubs(on, [STOPPED_BY_YOU])
  const ui = await opened($)
  await has(ui, /Stopped by you at 18:03\./)
  await ui.press({ key: 'start' })
  expect(queueRuns(calls.runs)).toEqual([['/bin/bash', TOOLS + '/run-queue.sh', 'start']])
  expect(calls.asked).toEqual([])
})

test('End asks first; Keep it running ends nothing', async ($, on) => {
  const { calls } = stubs(on, [RUNNING])
  const ui = await opened($)
  await clickTitle(ui, 'sessions')
  await ui.press({ key: 'end-99104' })
  expect(calls.asked).toEqual(["End the runner's build session (pid 99104, 15 min in)? The runner stops; the watchdog starts a doctor session."])
  expect(calls.runs.some((argv) => argv[0] === '/bin/kill')).toBe(false)
})

test('End it reads again and ends only a session the runner still has', async ($, on) => {
  const { calls } = stubs(on, [RUNNING], { ask: 'End it' })
  const ui = await opened($)
  await clickTitle(ui, 'sessions')
  await ui.press({ key: 'end-99104' })
  expect(calls.runs.filter((argv) => argv[0] === '/bin/kill')).toEqual([['/bin/kill', '99104']])
  expect(calls.toasts).toEqual(['Ended the build session (pid 99104).'])
})

test('End it on a session that ended meanwhile kills nothing', async ($, on) => {
  const { calls } = stubs(on, [RUNNING, STOPPED], { ask: 'End it' })
  const ui = await opened($)
  await clickTitle(ui, 'sessions')
  await ui.press({ key: 'end-99104' })
  expect(calls.runs.some((argv) => argv[0] === '/bin/kill')).toBe(false)
  expect(calls.toasts).toEqual(['The build session (pid 99104) had already ended.'])
})
