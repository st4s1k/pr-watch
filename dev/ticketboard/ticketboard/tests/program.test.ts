// The asks the hooks make of the program are the ones the program takes (tests/fixture/asks.js, which the Rust crate's
// tests run through its own words). The engine here answers the program from its recorded answers, so a field renamed in
// an ask, or an answer's key changed in the engine, would pass without this.
import { expect, test } from 'claude-code/testing'
import ASKS from './fixture/asks.js'
import { BIN, DEFAULT_SCENARIO } from './engine.ts'
import { CWD, has, hasNot, opened, picked, settle, start, STAMPS, stubs } from './kit.ts'

const keys = (ask: unknown) => Object.keys(ask as object).sort()
const askedOf = (runs: string[][], word: string) => runs.filter((r) => r[0] === BIN && r[1] === word).map((r) => (r[3] ? JSON.parse(r[3]) : null))

test('every ask the hooks make has the keys of its example, for each of the eight words', async ($, on) => {
  const { calls, clock } = stubs(on, { store: picked() })
  on('classic.UserPromptSubmit', () => ({}))
  await start($)                                                            // a picked story: the board and the Jira card are read at once
  await $.classic.UserPromptSubmit({ prompt: '/ticket-workflow ABC-100' })                  // the name is asked of the program
  await clock.advance(3000)
  await settle(clock, () => askedOf(calls.runs, 'jira').length > 0, 5000)
  for (let t = 0; t < 2 * 60 * 1000 && askedOf(calls.runs, 'jira-probe').length === 0; t += 1000) await clock.advance(1000)   // the first probe, at 30 s
  await $.session.receive({ origin: { kind: 'peer' }, text: '<cross-session-message from="uds:/run/s/102.sock" from-name="platform-chat">hi</cross-session-message>' } as never)   // the board is read: whose it is is asked of the program
  for (const word of Object.keys(ASKS)) {
    const asks = askedOf(calls.runs, word)
    expect(asks.length, word + ' was asked').toBeGreaterThan(0)
    const example = ASKS[word]!.ask
    for (const ask of asks) expect(ask === null ? null : keys(ask), word).toEqual(example === null ? null : keys(example))
  }
})

test('the engine answers a Jira probe with the keys the hooks read', async (_$, on) => {
  const { program } = stubs(on, { store: picked() })
  const ask = ASKS['jira-probe']!.ask as { card: { tickets: { key: string; updated: string }[] } }
  const card = { ...ask.card, tickets: Object.keys(STAMPS).map((key) => ({ key, rel: key === 'ABC-100' ? 'story' : 'sub', updated: '' })) }
  const r = await program([BIN, 'jira-probe', CWD, JSON.stringify({ ...ask, card })])
  expect(r.code).toBe(0)
  expect(keys(JSON.parse(r.stdout))).toEqual([...ASKS['jira-probe']!.answer!].sort())
})

// The program is the only way the board reads anything: when it fails, the pane says why, and never makes one up
test('a program that exits with an error: its first line on stderr is the board\'s why, and no more', async ($, on) => {
  const { world, calls, clock } = stubs(on, { store: picked() })
  world.fails = { board: 'boom' }
  const ui = await opened($)
  await settle(clock, () => askedOf(calls.runs, 'board').length > 0)
  await has(ui, 'The board could not read the story (boom). Press Refresh to try again.')
  await hasNot(ui, /lines after the first/)
})

test('a program that fails the Jira card: its first line on stderr is the card\'s why', async ($, on) => {
  const { world, calls, clock } = stubs(on, { store: picked() })
  world.fails = { jira: 'Jira said 401' }
  const ui = await opened($)
  await clock.advance(3000)
  await settle(clock, () => askedOf(calls.runs, 'jira').length > 0)
  await has(ui, /^The board could not read Jira \(Jira said 401\)\. It asks again in 2 minutes\.$/)
})

test('no program on the machine: the start asks once, logs one line, and no board is read', async ($, on) => {
  const { world, calls, clock } = stubs(on, { store: picked() })
  world.gone = true
  await start($)
  await clock.advance(60000)
  expect(calls.logs.filter((line) => /the program did not answer/.test(line))).toHaveLength(1)
  expect(calls.runs.filter((r) => r[0] === BIN).map((r) => r[1])).toEqual(['probe'])
  expect(calls.status.some((s) => s?.startsWith('ABC-100'))).toBe(false)
})

// The hooks swallow a failed call for the Jira news, so a world that tests the news says why it has none to give as a line
test('the engine says why a world has no Jira news to give, as a line; a world with no card of the story, or no card read, tells nothing', async (_$, on) => {
  const { program, world } = stubs(on, { store: picked() })
  const card = ASKS.moves!.ask.card
  const moves = async (known: string | null, ask = card) => JSON.parse((await program([BIN, 'moves', CWD, JSON.stringify({ known, card: ask })])).stdout)
  world.scenario = 'a linked ticket moved to Done'
  expect(await moves('a world apart')).toEqual({ known: world.scenario, said: ['test engine: moves are recorded from the default world only, not from "a world apart"'] })
  expect((await moves(DEFAULT_SCENARIO)).said).toHaveLength(1)                       // the default world's move, as recorded
  expect(await moves(DEFAULT_SCENARIO, { ...card, ok: false })).toEqual({ known: DEFAULT_SCENARIO, said: [] })   // not read: known stays
  world.scenario = 'no Jira login'
  expect(await moves('a world apart')).toEqual({ known: world.scenario, said: [] })
})

// As src/tests/binary.rs: the example ask is the lowest waits, and the engine's twin of pace.rs gives the same line
test('the engine answers the example pace ask as the program does: the lowest waits', async (_$, on) => {
  const { program } = stubs(on, { store: picked() })
  const r = await program([BIN, 'pace', CWD, JSON.stringify(ASKS.pace!.ask)])
  expect([r.code, r.stdout]).toEqual([0, '{"github":30000,"jira":30000,"urls":120000}\n'])
})

// As src/tests/binary.rs: the example ask names the story's session, and the engine's twin of names.rs gives the same line
test('the engine answers the example name ask as the program does: the session\'s name', async (_$, on) => {
  const { program } = stubs(on, { store: picked() })
  const r = await program([BIN, 'name', CWD, JSON.stringify(ASKS.name!.ask)])
  expect([r.code, r.stdout]).toEqual([0, '{"name":"INV-7-invoices","started":false}\n'])
})

// As src/tests/binary.rs: the example ask is a message from the platform session, and the engine's twin of peers.rs gives the same line
test('the engine answers the example peer ask as the program does: whose the message is', async (_$, on) => {
  const { program } = stubs(on, { store: picked() })
  const r = await program([BIN, 'peer', CWD, JSON.stringify(ASKS.peer!.ask)])
  expect([r.code, r.stdout]).toEqual([0, '{"key":"s-platform","name":"platform-chat","notice":null,"text":"on it"}\n'])
})
