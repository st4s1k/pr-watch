// The channels: which joins are spotted (joins.ts), the Channels card, the rejoin button and auto-rejoin (channels.ts)
import { expect, test } from 'claude-code/testing'
import { board, innerWidth, rowWidth } from '../hooks/lines.ts'
import { add, due, fromToolCall, fromUserText, joinArgs, joinPrompt, scan } from '../hooks/joins.ts'
import type { BoardData, Joined } from '../hooks/model.ts'
import type { Row } from '../hooks/rows/text.ts'
import { BOARD, callTool, cardOf, command, FIXTURE, has, mount, opened, settle, start, stubs } from './kit.ts'

// This session joined the story's channel before the module loaded: a Monitor on its file, in the transcript
const CHANNEL = '/fixture/tickets/acme-invoices/ABC-100/CHANNEL-INVOICES-PLATFORM.md'
const JOINED = [{ role: 'assistant', text: '', toolUses: [{ tool: 'Monitor', input: { command: `F='${CHANNEL}'; while true; do sleep 5; done` } }] }]

const chan = BOARD.joined[0]!

test('a join is spotted in a typed command, the Skill tool, a Monitor and a write', () => {
  expect(fromUserText('/open-channel join abc-1 web')).toEqual({ name: 'abc-1', alias: 'web' })
  expect(fromUserText('<command-name>/open-channel</command-name>\n<command-args>join abc-1</command-args>')).toEqual({ name: 'abc-1' })
  expect(fromUserText('open a channel to web')).toBeNull()
  expect(fromToolCall('Skill', { skill: 'open-channel', args: 'join abc-1' })).toEqual({ name: 'abc-1' })
  expect(fromToolCall('Monitor', { command: "F='/t/ABC-1/CHANNEL-API-WEB.md'; last=$(stat -f %m \"$F\")" })).toEqual({ file: '/t/ABC-1/CHANNEL-API-WEB.md' })
  expect(fromToolCall('Write', { file_path: '/t/ABC-1/CHANNEL-API-WEB.md' })).toEqual({ file: '/t/ABC-1/CHANNEL-API-WEB.md' })
  expect(fromToolCall('Bash', { command: "cat >> '/t/CHANNEL-API-WEB.md' <<'X'" })).toEqual({ file: '/t/CHANNEL-API-WEB.md' })
  expect(fromToolCall('Bash', { command: "cat '/t/CHANNEL-API-WEB.md'" })).toBeNull()
  expect(fromToolCall('Read', { file_path: '/t/CHANNEL-API-WEB.md' })).toBeNull()
  const refs = scan([
    { role: 'user', text: '/open-channel join abc-1', toolUses: [] },
    { role: 'assistant', text: '', toolUses: [{ tool: 'Monitor', input: { command: "F='/t/CHANNEL-A.md'" } }] },
  ])
  expect(refs).toEqual([{ name: 'abc-1' }, { file: '/t/CHANNEL-A.md' }])
  expect(add(refs, { name: 'abc-1' }).changed).toBe(false)
  expect(add(refs, { name: 'abc-1', alias: 'web' }).refs[0]).toEqual({ name: 'abc-1', alias: 'web' })
})

test('channels joined before the module loaded, by name through the registry, and joined since, show as joined', async ($, on) => {
  const other = '/chats/CHANNEL-API-WEB.md'
  const fake = FIXTURE.with({}, { '/state/channels/REGISTRY.md': '| name | file |\n|---|---|\n| abc-101-schema | ' + CHANNEL + ' |\n',
    [other]: '# Chat log `api-web`: invoices ⇄ web · ABC-1\n\n> - **invoices**: `/work/acme-invoices`\n\n### [2026-10-05 10:00] web → invoices: hi\n' })
  stubs(on, { fake, state: '/state', messages: [{ role: 'user', text: '/open-channel join abc-101-schema', toolUses: [] }] })
  on('tool.call', () => ({ result: 'ok' }) as never)
  await start($)
  await command($)
  const ui = await mount($)
  expect(await ui.find({ key: 'rejoin-abc-101-schema' })).toBeDefined()   // joined, not watched: it can be joined again
  await callTool($, { tool: 'Monitor', command: `F='${other}'; while true; do sleep 5; done` })
  await command($)                                              // the read the call started, or a new one
  expect(await ui.find({ key: 'rejoin-api-web' })).toBeDefined()
  await has(ui, /^1 new/)
})

test('the channels card: each joined channel with its side, last message, what is new, watching or not', () => {
  const data: BoardData = { ...BOARD, joined: [chan, { ...chan, name: 'abc-7', file: '/t/CHANNEL-X.md', watching: true, new: [{ from: 'web', time: '13:02', what: 'done' }, { from: 'web', time: '13:05', what: 'and this' }] }] }
  const rows = cardOf(board(data, 95, []), 'channels')
  const text = (r: Row) => r.segs.map((x) => ('btn' in x ? '[' + x.btn.label + ']' : 'paint' in x ? '*' : 't' in x ? x.t : '')).join('').replace(/ {2,}/g, '  ').trimEnd()
  const sides = rows[1]!.segs.filter((x) => 't' in x && (x.t === 'invoices' || x.t === 'platform'))
  expect(sides).toEqual([{ t: 'invoices' }, { t: 'platform', d: true }])    // this session's side in full colour
  expect(rows.map(text)).toEqual([
    'Channels  joined in this session  [Auto-rejoin off]',
    '[abc-101-schema]  invoices ⇄ platform · last 12:21  ○ not watching  [Rejoin]',
    '[abc-7]  invoices ⇄ platform · last 12:21  2 new  ● watching',
  ])
  const rejoining = cardOf(board(data, 95, [], '', { rejoining: [chan.file] }), 'channels')
  expect(text(rejoining[1]!)).toBe('[abc-101-schema]  invoices ⇄ platform · last 12:21  * rejoining')
})

test('a channel row fits at 80 columns with its rejoin button', () => {
  const c: Joined = { ...chan, name: 'acme-invoices-152', sides: 'review ⇄ invoices', me: 'invoices', new: [1, 2].map((i) => ({ from: 'review', time: '17:1' + i, what: 'f' + i })) }
  for (const r of cardOf(board({ ...BOARD, joined: [c] }, 80, []), 'channels')) expect(rowWidth(r)).toBeLessThan(innerWidth(80) + 1)
})

test('which channels rejoin by themselves, and with what prompt', () => {
  const c: Joined = { name: 'abc-7', file: '/t/CHANNEL-X.md', sides: '', last: '', me: 'invoices', state: 'open', watching: false, new: [{ from: 'web', time: '', what: '' }] }
  expect(joinPrompt(c)).toBe('Rejoin channel abc-7 as invoices: use the open-channel skill to join it (join abc-7 invoices): read the log, answer what waits for you, and watch it.')
  expect(joinPrompt({ ...c, me: '' })).toMatch(/^Rejoin channel abc-7: use the open-channel skill to join it \(join abc-7\)/)
  expect(joinPrompt(c).startsWith('/')).toBe(false)
  expect(joinArgs(c)).toBe('join abc-7 invoices')
  expect(due([c], {}, 0, 600000)).toEqual([c])
  expect(due([{ ...c, new: [] }], {}, 0, 600000)).toEqual([{ ...c, new: [] }])   // nothing waits: still kept watched
  expect(due([{ ...c, watching: true }], {}, 0, 600000)).toEqual([])          // already watching
  expect(due([{ ...c, state: 'left' }], {}, 0, 600000)).toEqual([])           // left or closed: never
  expect(due([{ ...c, state: 'closed' }], {}, 0, 600000)).toEqual([])
  expect(due([c], { '/t/CHANNEL-X.md': 0 }, 599999, 600000)).toEqual([])     // asked less than 10 minutes ago
  expect(due([c], { '/t/CHANNEL-X.md': 0 }, 600000, 600000)).toEqual([c])
})

// Its clock runs 100 s of the board's timers (a tick a second, reads, auto-rejoin): about a second alone, past 5 s once on a
// busy machine
test('the rejoin button; auto-rejoin is off until turned on, then rejoins what nothing watches, once', { timeoutMs: 20000 }, async ($, on) => {
  const saved = new Map<string, unknown>()
  const { calls, clock } = stubs(on, { messages: JOINED, store: saved })
  const ui = await opened($)
  await clock.advance(30 * 1000)
  expect(calls.commands).toEqual([])                            // off by default
  expect((await ui.find({ key: 'auto-rejoin' }))?.props.label).toBe('Auto-rejoin off')
  await ui.press({ key: 'auto-rejoin' })
  expect(saved.get('autoRejoin')).toBe(true)
  await ui.unmount()                                            // no drawing to repaint every second from here on
  await clock.advance(10 * 1000)
  await settle(clock, () => calls.commands.length > 0)
  expect(calls.commands).toEqual(['/open-channel join abc-101-schema invoices'])      // the skill's own join
  expect(calls.toasts.at(-1)).toBe('Rejoining abc-101-schema because nothing watches it')
  await clock.advance(60 * 1000)
  expect(calls.commands.length).toBe(1)                         // once: again only after 10 minutes (due() test)
})

test('the rejoin button runs the skill\'s join at once', async ($, on) => {
  const { calls } = stubs(on, { messages: JOINED })
  const ui = await opened($)
  await ui.press({ key: 'rejoin-abc-101-schema' })
  expect(calls.commands).toEqual(['/open-channel join abc-101-schema invoices'])
  expect(calls.toasts).toEqual(['Rejoining abc-101-schema'])
})

test('auto-rejoin leaves a watched channel alone', async ($, on) => {
  const saved = new Map<string, unknown>([['autoRejoin', true]])
  const { calls, clock } = stubs(on, { messages: JOINED, watching: [CHANNEL], store: saved })
  await start($)
  await command($)
  await clock.advance(30 * 1000)                  // three reads, each one followed by auto-rejoin's look
  await settle(clock, () => false, 300)
  expect(calls.commands).toEqual([])
})
