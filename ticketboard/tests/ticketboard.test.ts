// @ts-nocheck: not converted yet (the TypeScript upgrade, step by step)
import { expect, mock, test } from 'claude-code/testing'
import { accSummary, allRows, board, cardWidth, innerWidth, rowWidth } from '../hooks/lines.ts'
import { add, due, fromToolCall, fromUserText, joinArgs, joinPrompt, scan } from '../hooks/joins.ts'
import { addMsg, envelope, frame, noticeKey, noticeLine, peerKey } from '../hooks/peers.ts'
import BOARD from './fixture/board.js'

// Nothing real runs: process.run answers read.py's --probe and --json from the ABC-100 fixture
const CWD = '/work/acme-invoices'
const PROBE = { service: 'acme-invoices', key: 'ABC-102', branch: 'feature/ABC-102' }
const NOT_A_SERVICE = { service: null, key: null }

const pane = (columns: number) => ({
  plugin: 'ticketboard',
  component: 'Pane',
  requestId: 'ticketboard',
  viewport: { columns: columns + 4, rows: 50 },
  props: { title: 'Ticket board', isFocused: false, bodyColumns: columns, placement: 'inline', scroll: { offset: 0, bodyRows: 45 }, view: {} },
}) as const

function stubs(on, opts: { probe?: object, board?: object | (() => object), placed?: boolean, store?: Map<string, unknown>, sendFails?: string, jira?: object } = {}) {
  const calls = { sends: [] as { to: unknown, text: string }[], commands: [] as string[], prompts: [] as string[], blits: [] as string[], runs: [] as string[][], registered: [] as string[], tools: [] as string[], status: [] as (string | undefined)[], toasts: [] as string[], opened: [] as string[] }
  const clock = mock.clock(on)
  on('session.start', ($, e) => ({ cwd: e.cwd }))
  on('command.register', ($, e) => {
    calls.registered.push(e.name)
    return { value: undefined }
  })
  on('tool.register', ($, e) => {
    calls.tools.push(e.name)
    return { value: undefined }
  })
  on('process.run', ($, e) => {
    calls.runs.push([...e.argv])
    const board = typeof opts.board === 'function' ? opts.board() : opts.board
    const answer = e.argv.includes('--probe') ? (opts.probe || PROBE) : e.argv.includes('--jira') ? (opts.jira || { ...BOARD.jira, story: 'ABC-100' })
      : e.argv.includes('--json') ? (board || BOARD) : null
    return { value: { exitCode: 0, stdout: answer ? JSON.stringify(answer) : '', stderr: '' } }
  })
  on('ui.status', ($, e) => {
    calls.status.push(e.text)
    return { value: undefined }
  })
  on('ui.toast', ($, e) => {
    calls.toasts.push(e.text)
    return { value: undefined }
  })
  on('ui.log', () => ({ value: undefined }))
  on('config.list', () => ({ value: [{ key: 'theme', value: 'dark' }] }))
  on('prompt.submit', ($, e) => {
    calls.prompts.push(e.text)
    return { text: e.text }
  })
  on('command.run', ($, e) => {
    calls.commands.push('/' + e.command + ' ' + e.args)
    return {}
  })
  on('session.send', ($, e) => {
    calls.sends.push({ to: e.to, text: e.text })
    return opts.sendFails ? { isDelivered: false, reason: opts.sendFails } : { isDelivered: true }
  })
  on('session.receive', ($, e) => ({ text: e.text }))
  const saved = opts.store || new Map<string, unknown>()
  on('store.get', ($, e) => ({ value: saved.get(e.key) }))
  on('store.set', ($, e) => {
    saved.set(e.key, e.value)
    return { value: undefined }
  })
  on('ui.blit', ($, e) => {
    calls.blits.push(e.key)
    return { value: {} }
  })
  on('ui.open', ($, e) => {
    calls.opened.push(e.id)
    return { value: opts.placed === false ? { isPlaced: false, reason: '100 columns, 144 needed unasked' } : { isPlaced: true } }
  })
  return { calls, clock }
}

const start = ($, isInteractive = true, cwd = CWD) => $.session.start({ surface: 'terminal', isInteractive, cwd })
const has = async (ui, text: string | RegExp) => expect(await ui.find({ type: 'Text', text })).toBeDefined()
const hasNot = async (ui, text: string | RegExp) => expect(await ui.find({ type: 'Text', text })).toBeUndefined()

test('it starts only in an interactive session in a service repo', async ($, on) => {
  const { calls } = stubs(on, { probe: NOT_A_SERVICE })
  await start($)
  await start($, false)
  expect(calls.registered).toEqual([])
  expect(calls.tools).toEqual([])
  // the non-interactive start never even asks read.py
  expect(calls.runs.length).toBe(1)
})

test('in a service repo it adds the command and the tool, and a status line', async ($, on) => {
  const { calls, clock } = stubs(on)
  await start($)
  expect(calls.registered).toEqual(['ticketboard'])
  expect(calls.tools).toEqual(['open'])
  await clock.advance(1000)
  expect(calls.status.at(-1)).toBe('ABC-100 · 11/18 · 101 approved · 102 CI running · 103 waits #353')
})

test('/ticketboard opens the pane, collapsed, at 80 and 95 columns', async ($, on) => {
  const { calls } = stubs(on)
  await start($)
  expect(await $.command.run({ command: 'ticketboard', args: '' })).toEqual({})
  expect(calls.opened).toEqual(['ticketboard'])
  for (const columns of [80, 95]) {
    const ui = await $.ui.mount({ ...pane(columns), surface: 'terminal' })
    await has(ui, 'ABC-100')
    await has(ui, '11 of 18 steps')
    await has(ui, '61%')
    await has(ui, /^approved\s*$/)
    expect(await ui.find({ key: 'pr-353' })).toBeDefined()
    await has(ui, /^CI running\s*$/)
    await has(ui, /^drafted\s*$/)
    await has(ui, /^waits #353\s*$/)
    await hasNot(ui, /^Hand over/)
    await has(ui, 'CI on PR #152 finishes, then review (ABC-102)')
    await ui.unmount()
  }
})

test('a press on a row opens its steps under it, and closes them again', async ($, on) => {
  stubs(on)
  await start($)
  await $.command.run({ command: 'ticketboard', args: '' })
  const ui = await $.ui.mount({ ...pane(95), surface: 'terminal' })
  await ui.press({ key: 'row-ABC-102' })
  await has(ui, /^Hand over/)
  await has(ui, 'PR #152 into feature/ABC-99 · CI running')
  await has(ui, 'after #150 merges')
  await ui.press({ key: 'row-ABC-102' })
  await hasNot(ui, /^Hand over/)
})

test('colours: green done, blue now, amber waiting', async ($, on) => {
  stubs(on)
  await start($)
  await $.command.run({ command: 'ticketboard', args: '' })
  const ui = await $.ui.mount({ ...pane(95), surface: 'terminal' })
  expect((await ui.find({ type: 'Text', text: /^drafted\s*$/ })).props.color).toBe('warning')
  expect((await ui.find({ type: 'Text', text: /^CI running\s*$/ })).props.color).toBe('permission')
  expect((await ui.find({ type: 'Text', text: 'needs 0.1.60' })).props.color).toBe('warning')
})

test('the Desktop app draws the same board', async ($, on) => {
  stubs(on)
  await start($)
  await $.command.run({ command: 'ticketboard', args: '' })
  const ui = await $.ui.mount({ ...pane(95), surface: 'desktop' })
  await has(ui, /^CI running\s*$/)
  await has(ui, '61%')
})

test('the buttons open WORK.md and the channel; there is no story-wide PR button', async ($, on) => {
  const { calls } = stubs(on)
  await start($)
  await $.command.run({ command: 'ticketboard', args: '' })
  const ui = await $.ui.mount({ ...pane(95), surface: 'terminal' })
  for (const key of ['work', 'chan-abc-101-schema-open']) await ui.press({ key })
  const opens = calls.runs.filter((r) => r[0] === '/usr/bin/open').map((r) => r[1])
  expect(opens.length).toBe(2)
  expect(opens[0]).toMatch(/ABC-100\/WORK\.md$/)
  expect(opens[1]).toMatch(/CHANNEL-INVOICES-PLATFORM\.md$/)
  expect(await ui.find({ key: 'pr' })).toBeUndefined()
})

test('each PR number opens its PR: in its row, in the opened steps, in the stack', async ($, on) => {
  const { calls } = stubs(on)
  await start($)
  await $.command.run({ command: 'ticketboard', args: '' })
  const ui = await $.ui.mount({ ...pane(95), surface: 'terminal' })
  await ui.press({ key: 'pr-353' })
  await ui.press({ key: 'row-ABC-102' })
  await ui.press({ key: 'pr-ABC-102-152' })
  await ui.press({ key: 'pr-stack-149' })
  const opens = calls.runs.filter((r) => r[0] === '/usr/bin/open').map((r) => r[1])
  expect(opens).toEqual([
    'https://github.example/acme/acme-platform/pull/353',
    'https://github.example/acme/acme-invoices/pull/152',
    'https://github.example/acme/acme-invoices/pull/149',
  ])
})

test('the branches card: a tree per repo from its default branch, named, other stories dim', () => {
  const stack = board(BOARD, 95, []).find((n) => n.key === 'stack')
  const text = (r) => r.segs.map((s) => (s.btn ? s.btn.label : s.t)).join('').replace(/ {2,}.*$/, '').trimEnd()
  const lines = stack.rows.map(text)
  expect(lines[0]).toBe('BRANCHES')
  expect(lines).toContain('⎇ acme-platform · main')                         // another repo: named
  expect(lines).toContain('⎇ main')                                          // this repo: the branch alone
  expect(stack.rows.find((r) => r.key === 'stack-⎇ main' || r.key === 'stack-main').segs.at(-1)).toEqual({ t: 'main', b: true })
  const full = stack.rows.map((r) => r.segs.map((s) => (s.btn ? s.btn.label : s.t)).join(''))
  const at = lines.indexOf('⎇ main')
  expect(full[at + 1]).toMatch(/^╰─ #149 {2}ABC-98 +other story$/)
  expect(full[at + 2]).toMatch(/^ {3}╰─ #150 {2}ABC-99 +other story$/)
  expect(full[at + 3]).toMatch(/^ {6}╰─ #152 {2}ABC-102 {2}Publish revision.* +● CI running$/)
})

test('Refresh reads again at once, past the gh cache', async ($, on) => {
  const { calls } = stubs(on)
  await start($)
  await $.command.run({ command: 'ticketboard', args: '' })
  const ui = await $.ui.mount({ ...pane(95), surface: 'terminal' })
  await ui.press({ key: 'refresh' })
  expect(calls.runs.at(-1)).toContain('--fresh')
})

test('the pane counts down to the next GitHub check, then asks GitHub', async ($, on) => {
  const { calls, clock } = stubs(on)
  await start($)
  await $.command.run({ command: 'ticketboard', args: '' })
  const ui = await $.ui.mount({ ...pane(95), surface: 'terminal' })
  await clock.advance(1000)
  await has(ui, '↻ 29s')
  const fresh = () => calls.runs.filter((r) => r.includes('--fresh')).length
  await clock.advance(9000)
  expect(fresh()).toBe(0)                       // the 10 s read is a local one
  await has(ui, '↻ 20s')
  await clock.advance(20000)
  expect(fresh()).toBe(1)
  await has(ui, '↻ 30s')
})

test('/ticketboard KEY pins the story', async ($, on) => {
  const { calls } = stubs(on)
  await start($)
  await $.command.run({ command: 'ticketboard', args: 'abc-100' })
  const read = calls.runs.find((r) => r.includes('--json'))
  expect(read.slice(-2)).toEqual(['--key', 'ABC-100'])
})

test('the tool opens the board for the key it is given', async ($, on) => {
  const { calls } = stubs(on)
  on('tool.call', () => ({ result: 'claude code answered' }))
  await start($)
  const out = await $.tool.call({ tool: 'mcp__ticketboard__open', key: 'ABC-100' })
  expect(out.result).toBe('Ticket board open for ABC-100: ABC-100 · 11/18 · 101 approved · 102 CI running · 103 waits #353')
  expect(calls.opened).toEqual(['ticketboard'])
})

test('in a narrow terminal the tool says to type /ticketboard', async ($, on) => {
  const { calls } = stubs(on, { placed: false })
  on('tool.call', () => ({ result: 'claude code answered' }))
  await start($)
  const out = await $.tool.call({ tool: 'mcp__ticketboard__open', key: 'ABC-100' })
  expect(out.result).toMatch(/Tell the user to type \/ticketboard/)
  expect(calls.toasts).toEqual(['Ticket board for ABC-100 is ready: type /ticketboard'])
})

test('the tool says what is missing when there is no story folder yet', async ($, on) => {
  const { calls } = stubs(on, { board: { ok: false, service: 'acme-invoices', why: 'no story folder for ABC-500' } })
  on('tool.call', () => ({ result: 'claude code answered' }))
  await start($)
  const out = await $.tool.call({ tool: 'mcp__ticketboard__open', key: 'ABC-500' })
  expect(out.result).toMatch(/^No ticket board for ABC-500: no story folder for ABC-500\. It needs the story folder/)
  expect(calls.opened).toEqual([])
})

test('only what runs moves: the CI running dot spins, nothing else is repainted', async ($, on) => {
  const { calls, clock } = stubs(on)
  await start($)
  await $.command.run({ command: 'ticketboard', args: '' })
  await $.ui.mount({ ...pane(95), surface: 'terminal' })
  await clock.advance(250)
  expect([...new Set(calls.blits)]).toEqual(['spin-ABC-102'])
})

test('nothing spins when nothing runs', async ($, on) => {
  const quiet = { ...BOARD, subtasks: BOARD.subtasks.map((s) => (s.group === 'running' ? { ...s, group: 'waiting', tone: 'amber' } : s)) }
  const { calls, clock } = stubs(on, { board: quiet })
  await start($)
  await $.command.run({ command: 'ticketboard', args: '' })
  await $.ui.mount({ ...pane(95), surface: 'terminal' })
  await clock.advance(1000)
  expect(calls.blits).toEqual([])
})

test('PR numbers carry a dot in their colour; Needs you lists the PRs to act on, Approved the approved ones', () => {
  const sub = BOARD.subtasks.find((x) => x.key === 'ABC-102')
  const pr = { ...sub.prs[0], status: '2 comments', tone: 'red', comments: 2, todo: 'answer 2 comments on PR #152' }
  const data = {
    ...BOARD,
    subtasks: BOARD.subtasks.map((x) => (x.key === 'ABC-102' ? { ...x, prs: [pr] } : x)),
    attention: [{ number: 152, url: pr.url, status: '2 comments', key: 'ABC-102' }],
  }
  const nodes = board(data, 95, ['ABC-102'])
  const rows = allRows(nodes)
  const row = rows.find((r) => r.key === 'sub-ABC-102')
  const dot = row.segs.findIndex((x) => x.btn && x.btn.key === 'pr-152') - 1
  expect(row.segs[dot]).toEqual({ t: '•', c: 'red' })
  const approvedRow = rows.find((r) => r.key === 'sub-ABC-101')
  expect(approvedRow.segs[approvedRow.segs.findIndex((x) => x.btn && x.btn.key === 'pr-353') - 1]).toEqual({ t: '•', c: 'green' })
  const text = (r) => r.segs.map((x) => (x.btn ? x.btn.label : x.t)).join('').trimEnd()
  expect(text(rows.find((r) => r.key === 'needs'))).toBe('Needs you  #152 2 comments')
  expect(text(rows.find((r) => r.key === 'approved'))).toBe('Approved   #353')
  expect(text(rows.find((r) => r.key === 'ABC-102-pr-152'))).toMatch(/^ {3}├─ #152 +Publish revision[^ ]* .* +2 comments · CI running · 1 optional failed$/)
})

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

test('channels joined before the module loaded, and joined since, go to the reader', async ($, on) => {
  const { calls } = stubs(on)
  on('session.messages', () => ({ value: [{ role: 'user', text: '/open-channel join abc-1', toolUses: [] }] }))
  on('tool.call', () => ({ result: 'ok' }))
  await start($)
  await $.command.run({ command: 'ticketboard', args: '' })
  const joinedArg = () => JSON.parse(calls.runs.filter((r) => r.includes('--json')).at(-1).slice(-1)[0])
  expect(joinedArg()).toEqual([{ name: 'abc-1' }])
  await $.tool.call({ tool: 'Monitor', command: "F='/t/CHANNEL-API-WEB.md'; while true; do sleep 5; done" })
  await $.command.run({ command: 'ticketboard', args: '' })     // the read the call started, or a new one
  expect(joinedArg()).toEqual([{ name: 'abc-1' }, { file: '/t/CHANNEL-API-WEB.md' }])
})

test('the channels card: each joined channel with its side, last message, what is new, watching or not', () => {
  const chan = BOARD.joined[0]
  const data = { ...BOARD, joined: [chan, { ...chan, name: 'abc-7', file: '/t/CHANNEL-X.md', watching: true, new: [{ from: 'web', time: '13:02', what: 'done' }, { from: 'web', time: '13:05', what: 'and this' }] }] }
  const rows = board(data, 95, []).find((n) => n.key === 'channels').rows
  const text = (r) => r.segs.map((x) => (x.btn ? '[' + x.btn.label + ']' : x.paint ? '*' : x.t)).join('').replace(/ {2,}/g, '  ').trimEnd()
  const sides = rows[1].segs.filter((x) => x.t === 'invoices' || x.t === 'platform')
  expect(sides).toEqual([{ t: 'invoices' }, { t: 'platform', d: true }])    // this session's side in full colour
  expect(rows.map(text)).toEqual([
    'CHANNELS  joined in this session  [auto-rejoin off]',
    '[abc-101-schema]  invoices ⇄ platform · last 12:21  ○ not watching  [rejoin]',
    '[abc-7]  invoices ⇄ platform · last 12:21  2 new  ● watching',
  ])
  const rejoining = board(data, 95, [], '', { rejoining: [chan.file] }).find((n) => n.key === 'channels').rows
  expect(text(rejoining[1])).toBe('[abc-101-schema]  invoices ⇄ platform · last 12:21  * rejoining')
})

test('which channels rejoin by themselves, and with what prompt', () => {
  const c = { name: 'abc-7', file: '/t/CHANNEL-X.md', me: 'invoices', state: 'open', watching: false, auto: true, new: [{ from: 'web' }] }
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

test('the rejoin button; auto-rejoin is off until turned on, then rejoins what nothing watches, once', async ($, on) => {
  const quiet = { ...BOARD.joined[0], new: [] }
  const boards = [{ ...BOARD, joined: [quiet] }]
  const which = 0
  const saved = new Map<string, unknown>()
  const { calls, clock } = stubs(on, { board: () => boards[which], store: saved })
  await start($)
  await $.command.run({ command: 'ticketboard', args: '' })
  const ui = await $.ui.mount({ ...pane(95), surface: 'terminal' })
  await clock.advance(30 * 1000)
  expect(calls.commands).toEqual([])                            // off by default
  expect((await ui.find({ key: 'auto-rejoin' })).props.label).toBe('auto-rejoin off')
  await ui.press({ key: 'auto-rejoin' })
  expect(saved.get('autoRejoin')).toBe(true)
  await ui.unmount()                                            // no drawing to repaint every second from here on
  await clock.advance(10 * 1000)
  expect(calls.commands).toEqual(['/open-channel join abc-101-schema invoices'])      // the skill's own join
  expect(calls.toasts.at(-1)).toBe('Rejoining abc-101-schema: not watched')
  await clock.advance(60 * 1000)
  expect(calls.commands.length).toBe(1)                         // once: again only after 10 minutes (due() test)
})

test('the rejoin button runs the skill\'s join at once', async ($, on) => {
  const { calls } = stubs(on, { board: { ...BOARD, joined: [{ ...BOARD.joined[0], new: [] }] } })
  await start($)
  await $.command.run({ command: 'ticketboard', args: '' })
  const ui = await $.ui.mount({ ...pane(95), surface: 'terminal' })
  await ui.press({ key: 'rejoin-abc-101-schema' })
  expect(calls.commands).toEqual(['/open-channel join abc-101-schema invoices'])
  expect(calls.toasts).toEqual(['Rejoining abc-101-schema'])
})

test('auto-rejoin leaves a watched channel alone', async ($, on) => {
  const saved = new Map<string, unknown>([['autoRejoin', true]])
  const { calls, clock } = stubs(on, { board: { ...BOARD, joined: [{ ...BOARD.joined[0], watching: true }] }, store: saved })
  await start($)
  await $.command.run({ command: 'ticketboard', args: '' })
  await clock.advance(11 * 60 * 1000)
  expect(calls.commands).toEqual([])
})

test('peers: an envelope, whose it is, the framing, a notice', () => {
  const sessions = BOARD.sessions
  const env = envelope('<cross-session-message from="uds:/tmp/s/102.sock" from-name="platform-chat" from-mode="prompting">\non it\n</cross-session-message>')
  expect(env).toEqual({ from: 'uds:/tmp/s/102.sock', fromName: 'platform-chat', body: 'on it' })
  expect(peerKey(sessions, env.from)).toBe('s-platform')
  expect(peerKey(sessions, 'tools')).toBe('s-tools')
  expect(peerKey(sessions, 'uds:/tmp/s/999.sock', 'someone')).toBe('uds:/tmp/s/999.sock')
  expect(frame('ABC-100', BOARD, ['line one', 'line two'])).toBe(
    'Typed by the user in the ticket board of ABC-100 (acme-invoices feature/ABC-102), story ABC-100:\n\nline one\nline two')
  const c = addMsg({}, 's-platform', 'platform-chat', { dir: 'out', at: '10:00', text: 'hi' })
  expect(noticeKey(sessions, c, '[Cross-session delivery notice] held for approval')).toBe('s-platform')   // the last written to
  expect(noticeKey(sessions, c, 'message to tools held')).toBe('s-tools')
  expect(noticeLine('[Cross-session delivery notice] Your message to tools is held for approval. It may expire.')).toBe('Your message to tools is held for approval.')
})

test('message: a box of lines sent as the person\'s own words; replies, notices and Claude\'s sends land in the conversation', async ($, on) => {
  const saved = new Map<string, unknown>()
  const { calls } = stubs(on, { store: saved })
  await start($)
  await $.command.run({ command: 'ticketboard', args: '' })
  const ui = await $.ui.mount({ ...pane(95), surface: 'terminal' })
  await ui.press({ key: 'message-s-platform' })
  await ui.input({ key: 'msg-s-platform', text: 'please add revision to the schema' })
  await ui.input({ key: 'msg-s-platform', text: 'optional integer, minimum 0' })
  await has(ui, 'please add revision to the schema')                      // the lines so far, above the box
  await ui.input({ key: 'msg-s-platform', text: '' })                      // Enter on an empty line sends
  expect(calls.sends).toEqual([{ to: 's-platform', text:
    'Typed by the user in the ticket board of ABC-100 (acme-invoices feature/ABC-102), story ABC-100:\n\nplease add revision to the schema\noptional integer, minimum 0' }])
  await has(ui, /please add revision to the schema ⏎ optional integer/)    // the last message, on the row
  expect((saved.get('peers:s-own') as any)['s-platform'].msgs.length).toBe(1)
  await $.session.receive({ origin: { kind: 'peer' }, text: '<cross-session-message from="uds:/tmp/s/102.sock" from-name="platform-chat">PR #360 open</cross-session-message>' })
  await has(ui, 'PR #360 open')
  await $.session.receive({ origin: { kind: 'unclassified' }, text: '[Cross-session delivery notice] Your message to platform-chat is held for approval. It may expire.' })
  await has(ui, 'Your message to platform-chat is held for approval.')
  const n = calls.sends.length
  await $.session.send({ to: 'platform-chat', text: 'thanks, merging', origin: { kind: 'model' } } as any)
  expect(calls.sends.length).toBe(n + 1)
  await ui.press({ key: 'peer-s-platform' })                               // the whole conversation, opened
  await has(ui, 'thanks, merging')
  expect((saved.get('peers:s-own') as any)['s-platform'].msgs.map((m) => m.dir)).toEqual(['out', 'in', 'out'])
})

test('close tells the other side, puts the conversation away, and a new message reopens it', async ($, on) => {
  const saved = new Map<string, unknown>()
  const { calls } = stubs(on, { store: saved })
  await start($)
  await $.command.run({ command: 'ticketboard', args: '' })
  const ui = await $.ui.mount({ ...pane(95), surface: 'terminal' })
  await ui.press({ key: 'message-s-platform' })
  await ui.input({ key: 'msg-s-platform', text: 'first request' })
  await ui.input({ key: 'msg-s-platform', text: '' })
  await ui.press({ key: 'close-s-platform' })
  expect(calls.sends.at(-1)).toEqual({ to: 's-platform', text: 'The user closed this conversation in the ticket board of ABC-100. Nothing more is expected here; no reply needed.' })
  expect((saved.get('peers:s-own') as any)['s-platform'].closed).toBe(true)
  await hasNot(ui, /first request/)
  expect((await ui.find({ key: 'message-s-platform' })).props.label).toBe('message')
  expect(await ui.find({ key: 'close-s-platform' })).toBeUndefined()
  await $.session.receive({ origin: { kind: 'peer' }, text: '<cross-session-message from="uds:/tmp/s/102.sock" from-name="platform-chat">one more thing</cross-session-message>' })
  await has(ui, 'one more thing')                                           // reopened, history kept
  expect((saved.get('peers:s-own') as any)['s-platform'].msgs.map((m) => m.text)).toEqual(['first request', 'one more thing'])
})

test('a send that fails says why and keeps the box and its lines', async ($, on) => {
  const { calls } = stubs(on, { sendFails: 'tools is gone' })
  await start($)
  await $.command.run({ command: 'ticketboard', args: '' })
  const ui = await $.ui.mount({ ...pane(95), surface: 'terminal' })
  await ui.press({ key: 'message-s-tools' })
  await ui.input({ key: 'msg-s-tools', text: 'hello' })
  await ui.press({ key: 'send-s-tools' })
  expect(calls.toasts).toEqual(['Not sent to tools: tools is gone'])
  expect(await ui.find({ key: 'msg-s-tools' })).toBeDefined()
  await has(ui, 'hello')
})

test('an opened blocked subtask shows its blocker in WORK.md\'s words', () => {
  const text = 'ABC-103 overlaps PR #68. It adds the same rule. Plan: when #68 merges, check the rule; if #68 drops it, add it here.'
  const data = { ...BOARD, subtasks: BOARD.subtasks.map((x) => (x.key === 'ABC-103' ? { ...x, blocker: text, next: 'when #68 merges, check the rule' } : x)) }
  const rows = allRows(board(data, 95, ['ABC-103']))
  const lines = rows.filter((r) => r.key.startsWith('ABC-103-blocker-')).map((r) => r.segs.map((x) => x.t).join('').trim())
  expect(lines.length).toBeGreaterThan(1)
  expect(lines[0]).toMatch(/^├─ ! blocked +ABC-103 overlaps PR #68\./)
  expect(lines.map((l) => l.replace(/^[│├─!\s]+(blocked\s+)?/, '')).join(' ')).toMatch(/Plan: when #68 merges, check the rule; if #68 drops it, add it here\./)
  for (const r of rows) expect(rowWidth(r)).toBeLessThan(innerWidth(95) + 1)
})

test('bars are the thin ━, one unbroken line (block characters show seams)', async ($, on) => {
  stubs(on)
  await start($)
  await $.command.run({ command: 'ticketboard', args: '' })
  const ui = await $.ui.mount({ ...pane(95), surface: 'terminal' })
  const bar = await ui.find({ type: 'Raster' })                          // the first painted thing: the story bar
  expect(bar.props.rows).toBe(1)
  const words = new Uint32Array(Uint8Array.from(atob(bar.props.cells), (c) => c.charCodeAt(0)).buffer)
  const chars = Array.from({ length: words.length / 3 }, (_, i) => String.fromCodePoint(words[i * 3]))
  expect(new Set(chars)).toEqual(new Set(['━']))
  const row = allRows(board(BOARD, 95, [])).find((r) => r.key === 'sub-ABC-102')
  expect(row.segs.filter((x) => x.t && /^[━─]+$/.test(x.t)).length).toBe(6)
})

test('jira: its own read, what is new on the card and in the status line, seen kept for every session', async ($, on) => {
  const saved = new Map<string, unknown>()
  const { calls, clock } = stubs(on, { store: saved })
  await start($)
  await clock.advance(3000)                                                 // the first Jira read, a moment after start
  const jiraRead = calls.runs.find((r) => r.includes('--jira'))
  expect(jiraRead).toBeDefined()
  expect(jiraRead.includes('--json')).toBe(false)                         // apart from the board's own read
  expect(calls.status.at(-1)).toMatch(/ · 5 new on Jira$/)
  await $.command.run({ command: 'ticketboard', args: '' })
  const ui = await $.ui.mount({ ...pane(95), surface: 'terminal' })
  await has(ui, /^JIRA · ABC-100/)
  await has(ui, 'NEW SINCE YOU LAST LOOKED')
  await has(ui, /^comment: QA passed on dev/)
  await has(ui, /^status: Closed → Open/)
  await has(ui, /^assigned to you/)
  await hasNot(ui, /Picking this up/)                                       // your own comment
  await has(ui, 'TICKETS')
  await has(ui, /^In QA/)
  await has(ui, /^1 closed/)
  expect(await ui.find({ key: 'jira-ABC-101' })).toBeDefined()               // the closed one, still a link
  expect((await ui.find({ key: 'jira-seen' })).props.label).toBe('mark read')
  await ui.press({ key: 'jira-seen' })
  expect(saved.get('jiraSeen')).toEqual(Object.fromEntries(BOARD.jira.tickets.map((t) => [t.key, t.updated])))
  const again = calls.runs.filter((r) => r.includes('--jira')).at(-1)
  expect(JSON.parse(again[again.indexOf('--jira-seen') + 1])['ABC-102']).toBe('2026-10-06T09:05:00+0000')
})

test('the jira card: every row fits, the newest 8 changes show with how many earlier, closed tickets fold', () => {
  const events = Array.from({ length: 11 }, (_, i) => ({ key: 'ABC-' + (100 + i), at: '11:' + String(10 + i), who: 'someone with a long name ' + i,
    kind: 'change', what: 'status: Ready to Test → Reopened '.repeat(3), url: 'https://jira.example/browse/ABC-1' }))
  const tickets = [...BOARD.jira.tickets, ...Array.from({ length: 9 }, (_, i) => ({ key: 'ABC-30' + i, rel: 'linked', summary: '', status: 'Closed',
    assignee: 'dev.one', updated: '', closed: true, url: 'https://jira.example/browse/ABC-30' + i }))]
  for (const columns of [60, 80, 95]) {
    const rows = board(BOARD, columns, [], '', { jira: { ok: true, why: '', new: 11, events, tickets } }).find((n) => n.key === 'jira').rows
    for (const r of rows) expect(rowWidth(r)).toBeLessThan(innerWidth(columns) + 1)
    expect(rows.filter((r) => r.key.startsWith('jira-ev-')).length).toBe(8)
    expect(rows.find((r) => r.key === 'jira-earlier').segs[1].t).toBe('+3 earlier')
    expect(rows.find((r) => r.key === 'jira-closed').segs[2].t).toMatch(/^10 closed/)
  }
  const quiet = board(BOARD, 95, [], '', { jira: { ...BOARD.jira, new: 0, events: [] } }).find((n) => n.key === 'jira').rows
  expect(quiet.map((r) => r.key)).not.toContain('jira-new-h')
  expect(quiet[0].segs.map((x) => x.t || '').join('')).toMatch(/nothing new$/)
})

test('the jira card says why when Jira cannot be read', () => {
  const rows = allRows(board(BOARD, 95, [], '', { jira: { ok: false, why: 'no Jira credentials', tickets: [], events: [], new: 0 } }))
  expect(rows.find((r) => r.key === 'jira-h').segs.map((x) => x.t).join('')).toMatch(/^JIRA +no Jira credentials$/)
})

// A closed story with a local branch, and a branch whose key has no story folder
const CLOSED_130 = { key: 'ABC-130', title: 'Retired export', status: 'Closed', kind: 'story', subtasks: 0, branches: ['feature/ABC-130-fix'],
  sessions: [], this: false, shown: false, closed: true }
const WORK_ONLY_120 = { key: 'ABC-120', title: 'Archive invoices older than seven years', status: '', kind: '', subtasks: 0, branches: ['feature/ABC-120'],
  sessions: [], this: false, shown: false, closed: false }

test('the stories view: s lists the stories of the local branches, each with its branches; a press shows its board; closed ones fold', async ($, on) => {
  const { calls } = stubs(on, { board: { ...BOARD, stories: [...BOARD.stories, CLOSED_130] } })
  await start($)
  await $.command.run({ command: 'ticketboard', args: '' })
  const ui = await $.ui.mount({ ...pane(95), surface: 'terminal' })
  await ui.press({ key: 'view-stories' })
  await has(ui, /^STORIES/)
  await has(ui, 'acme-invoices · local branches')
  await has(ui, /^this branch · ABC-103 tests/)
  await has(ui, /^Blocked/)
  await has(ui, '⎇ ABC-102')
  await has(ui, '⎇ ABC-111')
  await has(ui, 'No story folder: ABC-99, ABC-98')
  expect((await ui.find({ key: 'pick-ABC-110' })).props.label).toMatch(/^ABC-110  INV-8: Credit Notes Name/)
  expect(await ui.find({ key: 'pick-ABC-130' })).toBeUndefined()
  await hasNot(ui, /^SUBTASK/)
  await ui.press({ key: 'stories-closed' })
  expect(await ui.find({ key: 'pick-ABC-130' })).toBeDefined()
  await ui.press({ key: 'pick-ABC-110' })
  expect(calls.runs.filter((r) => r.includes('--json')).at(-1).slice(-2)).toEqual(['--key', 'ABC-110'])
  await has(ui, /^SUBTASK/)
})

test('picking the checked-out branch\'s own story follows the branch: no key is pinned', async ($, on) => {
  const { calls } = stubs(on, { board: () => ({ ...BOARD, pinned: true }) })
  await start($)
  await $.command.run({ command: 'ticketboard', args: 'ABC-110' })
  const ui = await $.ui.mount({ ...pane(95), surface: 'terminal' })
  await ui.press({ key: 'view-stories' })
  await ui.press({ key: 'pick-ABC-100' })
  expect(calls.runs.filter((r) => r.includes('--json')).at(-1)).not.toContain('--key')
})

test('a story with no board keeps the pick and says why', async ($, on) => {
  let answer: object = { ...BOARD, stories: [...BOARD.stories, WORK_ONLY_120] }
  const { calls } = stubs(on, { board: () => answer })
  await start($)
  await $.command.run({ command: 'ticketboard', args: '' })
  const ui = await $.ui.mount({ ...pane(95), surface: 'terminal' })
  await ui.press({ key: 'view-stories' })
  answer = { ok: false, service: 'acme-invoices', why: 'no story folder for ABC-120', stories: BOARD.stories }
  await ui.press({ key: 'pick-ABC-120' })
  expect(calls.toasts.at(-1)).toBe('No board for ABC-120: no story folder for ABC-120')
  expect(calls.runs.filter((r) => r.includes('--json')).at(-1)).not.toContain('--key')    // read again as before
  await has(ui, /^STORIES/)
})

test('with no story on the branch, /ticketboard opens the stories to pick one', async ($, on) => {
  const { calls } = stubs(on, { board: { ok: false, service: 'acme-invoices', why: 'no ticket key on this branch', stories: BOARD.stories } })
  await start($)
  await $.command.run({ command: 'ticketboard', args: '' })
  expect(calls.opened).toEqual(['ticketboard'])
  expect(calls.toasts).toEqual(['No ticket board: no ticket key on this branch'])
  const ui = await $.ui.mount({ ...pane(95), surface: 'terminal' })
  await has(ui, /^STORIES/)
  await ui.press({ key: 'view-board' })
  await has(ui, 'no ticket key on this branch')
  expect(await ui.find({ key: 'view-stories' })).toBeDefined()
})

test('every stories row fits, the title keeps room, and back to branch shows only on a pick', () => {
  const stories = [...BOARD.stories, { key: 'ABC-1234', title: 'A very long title '.repeat(8), status: 'Ready to Test for a long time', kind: 'story',
    subtasks: 9, branches: ['feature/ABC-1234', 'feature/ABC-1235-a-very-long-suffix-for-a-follow-up', 'fix/ABC-1236'], sessions: ['one session with a long name', 'two'], this: false, shown: false, closed: false }]
  for (const columns of [60, 80, 95, 140]) {
    const nodes = board({ ...BOARD, stories }, columns, [], '', { view: 'stories', showClosed: true })
    for (const r of nodes[0].rows) expect(rowWidth(r)).toBeLessThan(innerWidth(columns) + 1)
    expect(rowWidth(nodes[1])).toBeLessThan(cardWidth(columns) + 1)
    const pick = nodes[0].rows.find((r) => r.key === 'st-ABC-1234').segs.find((x) => x.btn)
    expect(pick.btn.label.length).toBeGreaterThan(10 + 19)
  }
  const keys = (b) => board(b, 95, [], '', { view: 'stories' }).at(-1).segs.filter((x) => x.btn).map((x) => x.btn.key)
  expect(keys(BOARD)).toEqual(['view-board', 'refresh'])
  expect(keys({ ...BOARD, pinned: true })).toEqual(['view-board', 'follow-branch', 'refresh'])
})

test('a long legend drops the step count, then planning, before it would overflow', () => {
  const legend = ['needs you', 'running', 'waiting', 'blocked', 'approved', 'merged'].map((label) => ({ label, count: 1, tone: 'amber' }))
  for (const columns of [60, 80, 95]) {
    const row = allRows(board({ ...BOARD, legend }, columns, [])).find((r) => r.key === 'legend')
    expect(rowWidth(row)).toBeLessThan(innerWidth(columns) + 1)
  }
})

test('a channel row fits at 80 columns with its rejoin button', () => {
  const c = { ...BOARD.joined[0], name: 'acme-invoices-152', sides: 'review ⇄ invoices', me: 'invoices', new: [1, 2].map((i) => ({ from: 'review', time: '17:1' + i, what: 'f' + i })) }
  const rows = board({ ...BOARD, joined: [c] }, 80, []).find((n) => n.key === 'channels').rows
  for (const r of rows) expect(rowWidth(r)).toBeLessThan(innerWidth(80) + 1)
})

test('every line fits its card at 80 and 95 columns, collapsed and opened', () => {
  for (const columns of [80, 95]) {
    for (const opened of [[], ['ABC-101', 'ABC-102', 'ABC-103']]) {
      for (const node of board(BOARD, columns, opened)) {
        if (node.k === 'card') for (const row of node.rows) expect(rowWidth(row)).toBeLessThan(innerWidth(columns) + 1)
        else expect(rowWidth(node)).toBeLessThan(cardWidth(columns) + 1)
      }
    }
  }
})

test('the board is cards: story, subtasks, acceptance, next, then the buttons', () => {
  expect(board(BOARD, 95, []).map((n) => n.k + ':' + n.key)).toEqual(
    ['card:story', 'card:subtasks', 'card:stack', 'card:acceptance', 'card:next', 'card:jira', 'card:sessions', 'card:channels', 'row:buttons'])
})

test('two active subtasks carry the edge, the others none', () => {
  const edges = allRows(board(BOARD, 95, [])).filter((r) => r.key.startsWith('sub-ABC')).map((r) => [r.key, r.segs[0].t])
  expect(edges).toEqual([['sub-ABC-101', '▎'], ['sub-ABC-102', '▎'], ['sub-ABC-103', ' ']])
})

test('a long AC range keeps a gap before its text', () => {
  const data = { ...BOARD, acceptance: { total: 7, met: 5, groups: [{ state: 'met', mark: '✓', tone: 'green', acs: 'AC 1–4, 7', what: 'met in ABC-105', need: '' }] } }
  const row = allRows(board(data, 95, [])).find((r) => r.key === 'acc-AC 1–4, 7')
  expect(row.segs.map((s) => s.t || '').join('')).toBe('✓ AC 1–4, 7  met in ABC-105')
})

test('acceptance is grouped by state, not one mark per AC', () => {
  const text = (r) => r.segs.map((s) => s.t || '').join('')
  const acs = allRows(board(BOARD, 95, [])).filter((r) => r.key.startsWith('acc-')).map(text)
  expect(acs.length).toBe(3)
  expect(acs[0]).toMatch(/^ACCEPTANCE +5 drafted · 1 waiting$/)
  const g = (state, acs) => ({ state, acs, mark: '', tone: '', what: '', need: '' })
  expect(accSummary({ total: 6, met: 0, groups: [g('review', 'AC 1–6')] })).toBe('6 in review')
  expect(accSummary({ total: 7, met: 5, groups: [g('met', 'AC 1–4, 7'), g('loose', 'AC 5–6')] })).toBe('5 met · 2 untracked')
  expect(accSummary({ total: 6, met: 6, groups: [g('met', 'AC 1–6')] })).toBe('6 of 6 met')
  expect(accSummary({ total: 5, met: 0, groups: [g('running', 'AC 2–3'), g('missing', 'AC 5'), g('drafted', 'AC 1'), g('untested', 'AC 4'), g('ignored', 'AC 6')] }))
    .toBe('2 CI running · 1 test not found · 1 drafted · 1 untested · 1 ignored')
  expect(accSummary({ total: 1, met: 1, groups: [g('met', 'AC 1'), g('tested', 'NFR latency')] })).toBe('1 of 1 met · NFR 0 of 1 met')
  expect(acs[1]).toBe('◐ AC 2–6   tests drafted in ABC-103')
  expect(acs[2]).toBe('○ AC 1     InvoiceIssued schema declares optional integer  ·  needs 0.1.60')
  // the same at 95 columns: "needs" follows the text, it is not pushed to the edge
  const wide = allRows(board(BOARD, 95, [])).find((r) => r.key === 'acc-AC 1')
  expect(wide.segs.map((s) => s.t || '').join('')).toBe(acs[2])
})

// One key with branches in two repos (Where: "invoices, platform"), and a branch in a repo no Where names
const home102 = BOARD.subtasks.find((s) => s.key === 'ABC-102')
const TWO_REPOS = {
  ...BOARD,
  subtasks: [...BOARD.subtasks.map((s) => (s.key === 'ABC-102' ? { ...s, part: 'invoices' } : s)),
    { ...home102, id: 'ABC-102@platform', part: 'platform', repo: '/work/acme-platform', current: false, active: false,
      steps: home102.steps.map((st) => ({ ...st, fact: { 'Hand over': 'PR #360 into main · CI passed', Merged: '' }[st.name] ?? st.fact })),
      prs: [{ ...home102.prs[0], number: 360, url: 'https://github.example/acme/acme-platform/pull/360', title: 'Schema half' }] }],
  stack: [...BOARD.stack, { repo: 'acme-platform', base: 'main', nodes: [{ branch: 'feature/ABC-102', number: 360,
    url: 'https://github.example/acme/acme-platform/pull/360', key: 'ABC-102', id: 'ABC-102@platform', mine: true, title: home102.title }] }],
  unlisted: [{ repo: 'acme-billing', branches: ['feature/ABC-103-fix'] }],
}

test('a key in two repos: a row each, the repo before the title, each opens alone, every line fits', () => {
  const text = (r) => r.segs.map((s) => (s.btn ? s.btn.label : s.t || '')).join('')
  for (const columns of [80, 95]) {
    for (const opened of [[], ['ABC-102', 'ABC-102@platform']]) {
      for (const node of board(TWO_REPOS, columns, opened)) {
        if (node.k === 'card') for (const row of node.rows) expect(rowWidth(row)).toBeLessThan(innerWidth(columns) + 1)
        else expect(rowWidth(node)).toBeLessThan(cardWidth(columns) + 1)
      }
    }
  }
  const rows = allRows(board(TWO_REPOS, 95, ['ABC-102@platform']))
  expect(rows.filter((r) => r.key.startsWith('sub-ABC-102')).map((r) => r.key)).toEqual(['sub-ABC-102', 'sub-ABC-102@platform'])
  expect(text(rows.find((r) => r.key === 'sub-ABC-102'))).toMatch(/^▎▸ ABC-102 +invoices Publish revis/)
  expect(text(rows.find((r) => r.key === 'sub-ABC-102@platform'))).toMatch(/^ ▾ ABC-102 +platform Publish revis/)
  expect(rows.some((r) => r.key === 'ABC-102@platform-Hand over')).toBe(true)
  expect(rows.some((r) => r.key === 'ABC-102-Hand over')).toBe(false)
  // the same branch name in two repos: two lines in the branches card, each with its own key
  const stack = rows.filter((r) => r.key.startsWith('stack-'))
  expect(stack.map((r) => r.key)).toContain('stack-acme-platform:feature/ABC-102')
  expect(new Set(stack.map((r) => r.key)).size).toBe(stack.length)
  expect(text(rows.find((r) => r.key === 'unlisted-acme-billing')))
    .toBe('Not listed acme-billing: feature/ABC-103-fix · add the repo to Where in WORK.md')
})

test('a press on the second repo\'s row opens that row only; its PR opens', async ($, on) => {
  const { calls } = stubs(on, { board: TWO_REPOS })
  await start($)
  await $.command.run({ command: 'ticketboard', args: '' })
  const ui = await $.ui.mount({ ...pane(95), surface: 'terminal' })
  await ui.press({ key: 'row-ABC-102@platform' })
  await ui.press({ key: 'pr-ABC-102@platform-360' })
  expect(calls.runs.filter((r) => r[0] === '/usr/bin/open').map((r) => r[1])).toEqual(['https://github.example/acme/acme-platform/pull/360'])
  await has(ui, 'PR #360 into main · CI passed')
  await hasNot(ui, 'PR #152 into feature/ABC-99 · CI running')
})
