// The talks with other sessions: the framing peers.ts keeps, and the Sessions card's box, replies, notices and close
import { expect, test } from 'claude-code/testing'
import type { Engine } from 'claude-code/testing'
import type { Convos } from '../hooks/model.ts'
import { frame } from '../hooks/peers.ts'
import { BOARD, clickHead, has, hasNot, opened, stubs } from './kit.ts'

const receive = ($: Engine, kind: string, text: string) => $.session.receive({ origin: { kind }, text } as never)
const kept = (saved: Map<string, unknown>) => (saved.get('peers:s-own') as Convos)['s-platform']!

test('peers: the framing of what the board sends', () => {
  expect(frame('ABC-100', BOARD, ['line one', 'line two'])).toBe(
    'Typed by the user in the ticket board of ABC-100 (acme-invoices feature/ABC-102), story ABC-100:\n\nline one\nline two')
})

test('message: a box of lines sent as the person\'s own words; replies, notices and Claude\'s sends land in the conversation', async ($, on) => {
  const saved = new Map<string, unknown>()
  const { calls } = stubs(on, { store: saved })
  const ui = await opened($)
  await clickHead(ui, 'sessions')                                 // no conversation yet: the card is one line
  await ui.press({ key: 'message-s-platform' })
  await ui.input({ key: 'msg-s-platform', text: 'please add revision to the schema' })
  await ui.input({ key: 'msg-s-platform', text: 'optional integer, minimum 0' })
  await has(ui, 'please add revision to the schema')                      // the lines so far, above the box
  await ui.input({ key: 'msg-s-platform', text: '' })                      // Enter on an empty line sends
  expect(calls.sends).toEqual([{ to: 's-platform', text:
    'Typed by the user in the ticket board of ABC-100 (acme-invoices feature/ABC-102), story ABC-100:\n\nplease add revision to the schema\noptional integer, minimum 0' }])
  await has(ui, /please add revision to the schema ⏎ optional integer/)    // the last message, on the row
  expect(kept(saved).msgs.length).toBe(1)
  await receive($, 'peer', '<cross-session-message from="uds:/run/s/102.sock" from-name="platform-chat">PR #360 open</cross-session-message>')
  await has(ui, 'PR #360 open')
  await receive($, 'unclassified', '[Cross-session delivery notice] Your message to platform-chat is held for approval. It may expire.')
  await has(ui, 'Your message to platform-chat is held for approval.')
  const n = calls.sends.length
  await $.session.send({ to: 'platform-chat', text: 'thanks, merging', origin: { kind: 'model' } } as never)
  expect(calls.sends.length).toBe(n + 1)
  await ui.press({ key: 'peer-s-platform' })                               // the whole conversation, opened
  await has(ui, 'thanks, merging')
  expect(kept(saved).msgs.map((m) => m.dir)).toEqual(['out', 'in', 'out'])
})

test('close tells the other side, puts the conversation away, and a new message reopens it', async ($, on) => {
  const saved = new Map<string, unknown>()
  const { calls } = stubs(on, { store: saved })
  const ui = await opened($)
  await clickHead(ui, 'sessions')                                 // no conversation yet: the card is one line
  await ui.press({ key: 'message-s-platform' })
  await ui.input({ key: 'msg-s-platform', text: 'first request' })
  await ui.input({ key: 'msg-s-platform', text: '' })
  await ui.press({ key: 'close-s-platform' })
  expect(calls.sends.at(-1)).toEqual({ to: 's-platform', text: 'The user closed this conversation in the ticket board of ABC-100. Nothing more is expected here; no reply needed.' })
  expect(kept(saved).closed).toBe(true)
  await hasNot(ui, /first request/)
  expect((await ui.find({ key: 'message-s-platform' }))?.props.label).toBe('Message')
  expect(await ui.find({ key: 'close-s-platform' })).toBeUndefined()
  await receive($, 'peer', '<cross-session-message from="uds:/run/s/102.sock" from-name="platform-chat">one more thing</cross-session-message>')
  await has(ui, 'one more thing')                                           // reopened, history kept
  expect(kept(saved).msgs.map((m) => m.text)).toEqual(['first request', 'one more thing'])
})

test('a send that fails says why and keeps the box and its lines', async ($, on) => {
  const { calls } = stubs(on, { sendFails: 'tools is gone' })
  const ui = await opened($)
  await clickHead(ui, 'sessions')                                 // no conversation yet: the card is one line
  await ui.press({ key: 'message-s-tools' })
  await ui.input({ key: 'msg-s-tools', text: 'hello' })
  await ui.press({ key: 'send-s-tools' })
  expect(calls.toasts).toEqual(['tools did not get your message (tools is gone). Your lines are still in the box.'])
  expect(await ui.find({ key: 'msg-s-tools' })).toBeDefined()
  await has(ui, 'hello')
})

test('a delivery notice that names no session lands on the conversation last written to', async ($, on) => {
  stubs(on, { store: new Map() })
  const ui = await opened($)
  await clickHead(ui, 'sessions')                                 // no conversation yet: the card is one line
  await ui.press({ key: 'message-s-platform' })
  await ui.input({ key: 'msg-s-platform', text: 'please add revision to the schema' })
  await ui.input({ key: 'msg-s-platform', text: '' })
  await receive($, 'unclassified', '[Cross-session delivery notice] held for approval')
  await has(ui, 'held for approval')
})

// The program says whose a delivery is: when it fails, the card keeps no message, and Claude still gets the text
test('a program that fails peer keeps no message, and the delivery still goes on', async ($, on) => {
  const saved = new Map<string, unknown>()
  const { world } = stubs(on, { store: saved })
  const ui = await opened($)
  await clickHead(ui, 'sessions')
  const text = '<cross-session-message from="uds:/run/s/102.sock" from-name="platform-chat">PR #360 open</cross-session-message>'
  world.fails = { peer: 'usage' }
  expect(await receive($, 'peer', text)).toEqual({ text })
  expect(saved.has('peers:s-own')).toBe(false)
  delete world.fails
  await receive($, 'peer', text.replace('PR #360 open', 'PR #361 open'))
  await has(ui, 'PR #361 open')
})
