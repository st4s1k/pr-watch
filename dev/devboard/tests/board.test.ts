// The board's layout and its top parts: wide and narrow, every line fitting, the banners, Stuck, the paused states,
// each In flight card's own Pause, Sessions and Log, Watch.
import { expect } from 'claude-code/testing'
import { test } from './test.ts'
import { WIDE } from '../hooks/components/Board.tsx'
import type { BoardData } from '../hooks/model.ts'
import { GROUPS } from '../hooks/lanegroups.ts'
import { statusLine } from '../hooks/status.ts'
import { BUGS_BUILDING, BUGS_STOPPED, BY_YOU, EVERY, FAILING, GATED, JOB, JOB_OFF, JOB_RUNNING, NO_NET, OWN_PAUSES, RUNNING, SHIPPING, STOPPED, STOPPED_BY_YOU, STOPPING, STOPPING_AFTER,
  STOPPING_NOW, STUCK, TOOLS_PAUSED_IDLE, TOOLS_RUNNER, WATCHED } from './fixtures.ts'
import { blocks, board, clickTitle, edgeOf, find, fits, has, isCard, keyOf, labels, must, nowSaid, opened, runs, said, stubs, texts } from './kit.tsx'

test('one column at 95 and 140 columns: the top group first with no heading, then four lane headings, each its card over its queue', () => {
  for (const cols of [95, 140]) {
    const b = board(SHIPPING, cols, { tools: true })
    const keys = blocks(b).map(keyOf)
    const top = keys.filter((k) => ['runners', 'usage', 'waiting', 'sessions', 'released', ...GROUPS.map((g) => g.key)].includes(k))
    expect(top).toEqual(['runners', 'usage', 'waiting', 'sessions', 'released', 'group-features', 'group-bugs', 'group-tests', 'group-tools'])
    expect(keys.indexOf('released')).toBeLessThan(keys.indexOf('group-features'))
    const inside = (g: string) => blocks(must(b, g + '-in')).map(keyOf)                                          // the cards in the lane's box
    expect(inside('group-features')).toEqual(['flight', 'queue'])
    expect(inside('group-bugs')).toEqual(['bug-flight', 'bugs'])
    expect(inside('group-tests')).toEqual(['test-flight', 'testfix'])
    expect(inside('group-tools')).toEqual(['tools-flight', 'tools'])   // no Done: none gone live
    expect(blocks(must(b, 'group-features')).map(keyOf)).toEqual(['group-features-head', 'group-features-in'])   // title line, its cards
    for (const g of GROUPS) expect(must(b, g.key).props?.width).toBe(cols)
    if (cols >= WIDE) expect(blocks(must(b, 'f-stages')).map(keyOf)).toEqual(['st-Build', 'st-Check', 'st-Push', 'st-Release'])   // cards where wide
    else expect(find(b, 'f-stages')).toBeUndefined()                                                                              // lines where narrow
    for (const [heading, words] of [['group-features-h', /^▾ FEATURES  ● building · 3 waiting · 0 done · 0 parked$/], ['group-tests-h', /^▾ TESTS  testing/]] as const) {
      expect(said(must(b, heading))).toMatch(words)
    }
    expect(texts(b).join('')).not.toMatch(/SHARED|LOG\b/)
  }
  expect(WIDE).toBe(110)
})

test('narrow: a stage per line and the calm week in one line', () => {
  const b = board(SHIPPING, 95)
  expect(said(must(b, 'st-Build'))).toBe('✓ Build   43 min          10:32 – 11:15 · ready')
  expect(said(must(b, 'st-Check'))).toBe('✓ Check   11:15           scripts parse')
  expect(said(must(b, 'st-Push'))).toBe('✓ Push    11:16           to main')
  expect(said(must(b, 'st-Release'))).toBe(' Release 2 of ~4 min     v1.72.4 · being cut')   // its spinner is a Raster
  const week = must(b, 'usage')
  expect(isCard(week)).toBe(false)
  expect(must(week, 'week').props?.columns).toBe(30)                     // the words are 51 wide: the bar at its most
  expect(said(week)).toBe('USAGE     20.0 %  20.0 % behind · calendar 40.0 % · pause at 45 %')
  expect(isCard(must(board(SHIPPING, 140), 'usage'))).toBe(true)         // wide: always the card
})

test('the Tests heading says the last run of the tests job, where its card was', () => {
  const first = (d: BoardData, cols = 95) => said(must(board(d, cols), 'tsf-job'))
  expect(said(must(board(FAILING, 95), 'group-tests-h'))).not.toMatch(/last run/)                        // the heading is every lane's
  expect(first(FAILING)).toMatch(/^Last run v1\.72\.3 · 1 failing · 1 queued$/)                          // the run's words are In flight's first line
  expect(first({ ...SHIPPING, tests_job: JOB })).toMatch(/^Last run v1\.72\.2 · passed$/)
  expect(said(must(board({ ...SHIPPING, tests_job: JOB_RUNNING }, 95), 'group-tests-h'))).toMatch(/^▾ TESTS  testing · 0 done · 0 parked$/)
  expect(first({ ...SHIPPING, tests_job: JOB_OFF })).toMatch(/Tests job not running/)
  expect(said(must(board({ ...SHIPPING, tests_job: null }, 95), 'group-tests-h'))).toMatch(/^▾ TESTS  idle · 0 done · 0 parked$/)
  expect(said(must(board({ ...SHIPPING, lane_pauses: { tests: '03:18' } }, 95), 'group-tests-h'))).toMatch(/^▾ TESTS  idle · 0 done · 0 parked$/)
  expect(first({ ...SHIPPING, lane_pauses: { tests: '03:18' } })).toMatch(/Tests job paused/)
})

test('the SonarQube scan is a line of the Tests In flight, after the last run, not in the heading', () => {
  const sonar = (line: string) => board({ ...SHIPPING, tests_job: { ...JOB, sonar: line } }, 140)
  expect(said(must(sonar('3 new queued, 412 maintainability'), 'tsf-sonar'))).toBe('SonarQube: 3 new queued, 412 maintainability')
  expect(said(must(sonar('skipped, Docker down'), 'tsf-sonar'))).toBe('SonarQube: skipped, Docker down')
  expect(said(must(sonar('skipped, Docker down'), 'group-tests-h'))).not.toMatch(/SonarQube/)
})

test('a heading says when its runner is stopped, not running or paused by you, not that it builds', () => {
  const says = (d: BoardData, heading: string) => said(must(board(d, 95), heading))
  expect(says(BY_YOU, 'group-features-h')).toMatch(/^▾ FEATURES  paused/)
  expect(says({ ...RUNNING, bugs: BUGS_STOPPED }, 'group-bugs-h')).toMatch(/^▾ BUGS  stopped · /)
  expect(says({ ...RUNNING, runner: { ...RUNNING.runner, running: false } }, 'group-features-h')).toMatch(/^▾ FEATURES  not running/)
  expect(says(STOPPED, 'group-features-h')).toMatch(/^▾ FEATURES  stopped/)
  expect(says(OWN_PAUSES, 'group-bugs-h')).toMatch(/^▾ BUGS  paused/)
  expect(says(TOOLS_PAUSED_IDLE, 'group-tools-h')).toMatch(/^▸ TOOLS  paused/)
})

test('a folded lane keeps its heading and makes none of its cards; the Tools lane is folded at first', () => {
  const b = board(SHIPPING, 95, { folded: ['group-bugs'] })
  expect(said(must(b, 'group-bugs-h'))).toMatch(/^▸ BUGS/)
  expect(blocks(must(b, 'group-bugs')).map(keyOf)).toEqual(['group-bugs-head'])
  expect(said(must(board(SHIPPING, 95), 'group-tools-h'))).toMatch(/^▸ TOOLS/)
})

test('narrow: the week in full when it runs ahead of the calendar or near the gate', () => {
  const ahead = { ...SHIPPING, usage: { ...SHIPPING.usage!, week: 43, calendar: 40, pace: '3 % ahead' } }
  expect(isCard(must(board(ahead, 95), 'usage'))).toBe(true)
  const near = { ...SHIPPING, usage: { ...SHIPPING.usage!, week: 40, calendar: 40, pace: 'on pace', gate_points: 2 } }   // gate at 42 %
  expect(isCard(must(board(near, 95), 'usage'))).toBe(true)
})

for (const cols of [60, 80, 95, 110, 140]) {
  test('every line fits at ' + cols + ' columns, every state, folds open and shut', () => {
    for (const d of EVERY) {
      for (const ui of [{}, { sessions: true, log: true }, { watch: true }, { watch: true, watchBugs: true, tools: true }]) fits(board(d, cols, ui), cols)
      fits(board({ ...d, stuck: STUCK }, cols), cols)
    }
  })
}

test('banners: red when the runner stopped, amber when it stops after this item, none when it runs', async ($, on) => {
  const red = must(board(STOPPED, 80), 'banner')
  expect([edgeOf(red), red.props?.backgroundColor]).toEqual(['error', undefined])
  expect(edgeOf(must(board(STOPPING, 80), 'banner'))).toBe('warning')
  expect(find(board(SHIPPING, 80), 'banner')).toBeUndefined()
  expect(find(board(STOPPED, 80), 'b-f0')).toBeUndefined()            // its failed tests are in Stuck now
  expect(said(must(red, 'b1'))).toBe(' ✕  The runner stopped at 00:37. Start it again with run-queue.sh start.')   // what to do, not cut
  expect(find(board(SHIPPING, 80), 'now-runner')).toBeDefined()
  const { calls } = stubs(on, [STOPPED])
  const ui = await opened($)
  for (const t of ['The runner stopped at 00:37.', 'the build session did not finish', "The tests never show a notification on the Mac's screen.",
    "You've hit your weekly limit", 'Stopped at 00:37: the build session did not finish.']) await has(ui, t)
  expect(calls.status.at(-1)).toBe("✕ runner stopped: The tests never show a notification on the M…, test_uninstall_from_settings")
})

test('stopping: the amber banner and the next build held', async ($, on) => {
  const { calls } = stubs(on, [STOPPING])
  const ui = await opened($, 140)
  await has(ui, 'The runner stops after this item.')
  expect(said(must(board(STOPPING, 80), 'b1'))).toBe(' ‖  The runner stops after this item. Then start it with run-queue.sh start.')   // not cut
  await has(ui, /^stopping *$/)                                               // NOW's state column
  await has(ui, ' Next build held: ')
  expect(calls.status.at(-1)).toMatch(/^‖ stops after this item · release /)
})

test('Stuck: one green line when calm; else a card, red first, each with its age', async ($, on) => {
  expect(said(must(board(SHIPPING, 95), 'stuck'))).toBe('✓ nothing stuck')
  const b = board({ ...SHIPPING, stuck: STUCK }, 95)
  expect(edgeOf(must(b, 'stuck'))).toBe('error')
  const order = blocks(b).map(keyOf)
  expect(order.indexOf('stuck')).toBeLessThan(order.indexOf('group-features'))
  stubs(on, [{ ...SHIPPING, stuck: STUCK }])
  const ui = await opened($, 95)
  await has(ui, 'STUCK')
  await has(ui, 'runner stopped: the build session did not finish')
  await has(ui, '1 bug waits: the bug runner is not running')
})

test('paused: an amber banner says by whom and until when, the RUNNERS card\'s button says Resume or Pause, the status line too', () => {
  for (const [d, button] of [[BY_YOU, 'Resume'], [NO_NET, 'Pause'], [SHIPPING, 'Pause']] as const) {
    expect(labels(board(d, 80), 'runners-head')).toEqual([button, 'Stop'])  // no Close: the pane's own ✕ closes it
  }
  const mine = must(board(BY_YOU, 80), 'banner')
  expect(edgeOf(mine)).toBe('warning')
  expect(said(mine)).toMatch(/^ ‖  Paused by you since 17:42\. No Claude session starts until Resume\.Tests and git/)
  const net = said(must(board(NO_NET, 80), 'banner'))
  expect(net).toMatch(/Paused: no network since 17:40\. Goes on when the health check is green\.Not answering: GitHub, Claude's servers\.Tests/)
  expect(net).toMatch(/a cut-off session goes on where it stopped\./)
  expect(statusLine(BY_YOU)).toMatch(/^‖ paused by you · /)
  expect(statusLine(NO_NET)).toMatch(/^‖ paused: no network · /)
  for (const cols of [80, 140]) fits(board(NO_NET, cols), cols)
})

test('stopped by you: an amber banner, never red; the RUNNERS card says Start once it ended, all three while it stops', () => {
  const ended = must(board(STOPPED_BY_YOU, 80), 'banner')
  expect(edgeOf(ended)).toBe('warning')
  expect(said(ended)).toBe(' ■  Stopped by you at 18:03. Press Start to go on.Start builds the interrupted items again from scratch.' +
    'Kept: the queues, the inbox, the logs, the branches of interrupted builds.')
  expect(said(ended)).not.toMatch(/runner stopped|The runner stopped/)
  expect(labels(board(STOPPED_BY_YOU, 80), 'runners-head')).toEqual(['Start'])
  expect(said(must(board(STOPPED_BY_YOU, 60), 'b1'))).toBe(' ■  Stopped by you at 18:03. Press Start to go on.')   // not cut at 60
  expect(said(must(board(STOPPING_NOW, 80), 'banner'))).toMatch(/Stopping now \(pressed at 18:02\)\. Waits for a push or release under way\./)
  const after = must(board(STOPPING_AFTER, 140), 'banner')
  expect(said(after)).toMatch(/Stopping after the current items \(pressed at 18:02\)\. Waits for the bug runner, the tests job, on their items\./)
  expect(said(must(board(STOPPING_AFTER, 140), 'now-runner'))).toMatch(/runner +stopped by you/)   // amber: its own stop is no alarm
  for (const d of [STOPPING_NOW, STOPPING_AFTER]) expect(labels(board(d, 80), 'runners-head')).toEqual(['Pause', 'Stop', 'Start'])
  expect(statusLine(STOPPED_BY_YOU)).toBe('■ stopped by you at 18:03 · press Start to go on')
  expect(statusLine(STOPPING_NOW)).toBe('■ stopping now · waits for a push or release under way')
  expect(statusLine(STOPPING_AFTER)).toMatch(/^■ stopping after the current items · waits for the bug runner/)
})

test('a planned restart is no mark: NOW says it restarts, no amber banner, no red', () => {
  const d = { ...SHIPPING, runner: { ...SHIPPING.runner, running: true, restarting: true, stopping: false, stopped: null } }
  expect(find(board(d, 80), 'banner')).toBeUndefined()
  expect(said(must(board(d, 80), 'now-runner'))).toMatch(/runner +restarts after this item/)
})

test('the status line and the banner say a pause by the gate, and a build as the pane does', () => {
  expect(statusLine(GATED)).toBe('◐ waits for room · about Tue 14:00 · build █████───── 15/~30 min · release ~12:10 · week 20 %')
  expect(said(must(board(GATED, 80), 'b1'))).toMatch(/^ ◐  Builds wait for room · about Tue 14:00 · looks again 11:02/)
})

test('a click on its title opens the sessions in two groups with End on the runner\'s own, none of PR Watch\'s; Log opens the log', async ($, on) => {
  stubs(on, [RUNNING])
  const ui = await opened($, 140)
  expect(await ui.find({ key: 'end-99104' })).toBeUndefined()
  await clickTitle(ui, 'sessions')
  for (const t of ['Runners', 'Your pr-watch sessions']) await has(ui, t)
  expect(await ui.find({ type: 'Text', text: 'PR Watch' })).toBeUndefined()
  expect((await ui.find({ type: 'Button', key: 'away' }))?.props.label).toBe('2 other Claude sessions on this Mac')
  expect(await ui.find({ key: 'end-99104' })).toBeDefined()
  expect((await ui.find({ type: 'Button', key: 'open-o-5181' }))?.props.label).toBe('pr-watch-64')
  await has(ui, '  ~/code/pr-watch')
  await has(ui, 'blocked · 2 w')
  expect((await ui.find({ key: 'dot-s-5181' }))?.type).toBe('Raster')
  await ui.press({ key: 'log' })
  await has(ui, 'RUNNER LOG')
  expect((await ui.find({ type: 'Text', text: /^build session: READY/ }))?.props.color).toBe('success')
  expect((await ui.find({ type: 'Text', text: /^83201e2 fails test_docs/ }))?.props.color).toBe('warning')
})

test('Watch: a card of its own, its runner\'s session and last steps, read only; Watch again closes it', () => {
  expect(labels(board(WATCHED, 80), 'flight-h')).toEqual(['Pause', 'Session', 'Watch'])
  const open = board(WATCHED, 80, { watch: true, watchBugs: true })
  expect(labels(open, 'flight-h')).toEqual(['Pause', 'Session', 'Watch'])                                  // no Hide: the same button closes it
  expect(said(must(open, 'watch-card-h'))).toBe('▾ WATCH · RUNNER')                                  // its words are a line under it
  expect(said(must(open, 'w--about'))).toBe('build session · 12 min · 1.40 M units')
  expect(said(must(board(WATCHED, 80, { watch: true, folded: ['watch-card'] }), 'watch-card-h'))).toBe('▸ WATCH · RUNNER  build session · 12 min · 1.40 M units')
  expect(said(must(open, 'w--1'))).toBe('20:54 edit   tests/fakes/gh.py')
  expect([said(must(open, 'watch-card-bugs-h')), said(must(open, 'w-bugs-about'))]).toEqual(['▾ WATCH · BUG RUNNER', 'no Claude session runs for it now'])
  expect(find(board(WATCHED, 80), 'watch-card-h')).toBeUndefined()
  for (const cols of [80, 140]) fits(board(WATCHED, cols, { watch: true, watchBugs: true }), cols)
})

test("each In flight card has its own Pause beside Watch: Resume while you paused that runner, since when on the card", () => {
  const on = board({ ...SHIPPING, bugs: BUGS_BUILDING, tools: TOOLS_RUNNER }, 80, { tools: true })
  expect([labels(on, 'flight-h'), labels(on, 'bug-flight-h'), labels(on, 'tools-flight-h')]).toEqual([['Pause', 'Session', 'Watch'], ['Pause', 'Watch'], ['Pause']])
  expect([find(on, 'f-paused'), find(on, 'bf-paused'), find(on, 'tf-paused')]).toEqual([undefined, undefined, undefined])
  const paused = board(OWN_PAUSES, 80, { tools: true })
  expect([labels(paused, 'flight-h'), labels(paused, 'bug-flight-h'), labels(paused, 'tools-flight-h')]).toEqual([['Pause', 'Session', 'Watch'], ['Resume', 'Watch'], ['Resume']])
  expect(said(must(paused, 'bf-paused'))).toBe(' ‖  Paused by you since 21:04 · goes on where it stopped at Resume')
  expect(said(must(paused, 'tf-paused'))).toBe(' ‖  Paused by you since 21:05 · goes on where it stopped at Resume')
  expect(labels(paused, 'runners-head')).toEqual(['Pause', 'Stop'])     // the RUNNERS card's Pause still pauses every runner
  const idle = board(TOOLS_PAUSED_IDLE, 80, { tools: true })   // nothing in flight: the card says it, its Resume stays
  expect([labels(idle, 'flight-h'), labels(idle, 'tools-flight-h')]).toEqual([['Resume', 'Session', 'Watch'], ['Resume']])
  expect(said(must(idle, 'f-paused'))).toMatch(/^ ‖  Paused by you since 20:30 · /)
  expect(said(must(idle, 'tf-paused'))).toBe(' ‖  Paused by you since 21:05 · goes on where it stopped at Resume')
  for (const cols of [60, 80, 140]) for (const d of [OWN_PAUSES, TOOLS_PAUSED_IDLE]) fits(board(d, cols, { tools: true }), cols)
})

test('NOW says "paused by you" with an amber dot for each runner you paused; stopped or not running wins', () => {
  // Each runner's line in NOW, its blanks run together, and its dot's colour
  const now = (d: BoardData, b = board(d, 140)) => ['now-runner', 'now-bugs', 'now-tools'].filter((k) => find(b, k))
    .map((k) => [nowSaid(b, k), runs(must(b, k))[0]?.[1]])
  const ok = (word: string) => [word, 'success']
  const mine = (name: string) => ['● ' + name + ' paused by you', 'warning']
  // PAUSED-bugs and PAUSED-tools, each mid-build ("start: Bug number 2", "start: Tools card")
  expect(now(OWN_PAUSES)).toEqual([ok('● runner running'), mine('bug runner'), mine('tools runner')])
  expect(now(TOOLS_PAUSED_IDLE)[0]).toEqual(mine('runner'))                     // PAUSED-queue: the runner (main) the same
  const every = { ...BY_YOU, bugs: BUGS_BUILDING, tools: TOOLS_RUNNER }         // state/PAUSED: every runner
  expect(now(every)).toEqual([mine('runner'), mine('bug runner'), mine('tools runner')])
  const net = { ...NO_NET, bugs: BUGS_BUILDING, tools: TOOLS_RUNNER }           // the health check's pause is not yours
  expect(now(net)).toEqual([ok('● runner running'), ok('● bug runner building'), ok('● tools runner building')])
  expect(now(GATED)[0]).toEqual(['● runner paused', 'warning'])                 // the gate's pause as before
  const down = { ...OWN_PAUSES, bugs: BUGS_STOPPED, tools: { ...TOOLS_RUNNER, runner: { ...TOOLS_RUNNER.runner!, state: 'off' } } }
  expect(now(down).slice(1)).toEqual([['● bug runner stopped', 'error'], ['● tools runner not running', 'warning']])
  expect(now({ ...STOPPED, lane_pauses: { queue: '20:30' } })[0]).toEqual(['● runner stopped', 'error'])
  for (const cols of [60, 80, 140]) fits(board(every, cols), cols)
})

test('each Watch under its own In flight card, then that card\'s queue, at every width', () => {
  for (const cols of [95, 140]) {
    const order = blocks(must(board(WATCHED, cols, { watch: true, watchBugs: true }), 'group-features-in')).map(keyOf)
    expect(order).toEqual(['flight', 'watch-card', 'queue'])
    const bugs = blocks(must(board(WATCHED, cols, { watch: true, watchBugs: true }), 'group-bugs-in')).map(keyOf)
    expect(bugs).toEqual(['bug-flight', 'watch-card-bugs', 'bugs'])
  }
})

test('Waiting on the side: what the daily groom asks you about, else what it dropped and when', () => {
  const groom = { when: 'Mon 03:10', dropped: 2, asks: [{ list: 'queue', title: 'Maybe shipped', why: 'v1.89.0?' }] }
  const asked = must(board({ ...RUNNING, queue: { ...RUNNING.queue!, groom } }, 95), 'groom')
  expect(said(asked)).toMatch(/^Groom +1 +asks: Maybe shipped$/)
  expect(said(must(board({ ...RUNNING, queue: { ...RUNNING.queue!, groom: { ...groom, asks: [] } } }, 95), 'groom'))).toMatch(/0 +2 dropped Mon 03:10$/)
  expect(said(must(board(RUNNING, 95), 'groom'))).toMatch(/no daily look yet$/)
})

test('Waiting on the side: how many docs fixes the daily docs sweep queued and when, else none yet', () => {
  const docs = { when: '07:10', queued: 2 }
  expect(said(must(board({ ...RUNNING, queue: { ...RUNNING.queue!, docs } }, 95), 'docs'))).toMatch(/^Docs +2 +queued · last 07:10$/)
  expect(said(must(board({ ...RUNNING, queue: { ...RUNNING.queue!, docs: { ...docs, queued: 0 } } }, 95), 'docs')))
    .toMatch(/^Docs +0 +queued · last 07:10$/)
  expect(said(must(board(RUNNING, 95), 'docs'))).toMatch(/^Docs +0 +no daily sweep yet$/)
})
