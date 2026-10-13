// Starting a ticket's workflow from the board (start.ts): the pane asks first, in place of the board, and only Start
// runs the ticket-workflow skill
import { expect, test } from 'claude-code/testing'
import { BOARD, command, FIXTURE, fits, has, hasNot, mount, opened, settle, start, stubs, type Calls } from './kit.ts'

const shows = (calls: Calls, key: string) => (calls.status.at(-1) || '').startsWith(key + ' · ')
const started = (calls: Calls) => calls.commands.some((c) => c.startsWith('/ticket-workflow'))

test('the question fits, with no board to show for a key with no story folder', async ($, on) => {
  fits(BOARD, [], { offer: 'ABC-140' })
  fits(BOARD, [], { offer: 'ABC-500' })
  stubs(on)
  const ui = await opened($)
  await ui.press({ key: 'view-stories' })
  await ui.input({ key: 'start-key', text: 'abc-500' })
  await has(ui, 'Start the ticket workflow for ABC-500, which has no story folder yet?')
  expect([await ui.find({ key: 'offer-cancel' }), await ui.find({ key: 'offer-show' })].map(Boolean)).toEqual([true, false])
})

test('a key with no story folder opens the pane on the question; Cancel shows the stories, nothing starts', async ($, on) => {
  const { calls } = stubs(on)
  await start($)
  await command($, 'ABC-500')
  expect(calls.opened).toEqual(['ticketboard'])
  const ui = await mount($)
  await has(ui, 'Start the ticket workflow for ABC-500, which has no story folder yet?')
  await ui.press({ key: 'offer-cancel' })
  expect(calls.commands).toEqual([])
  await has(ui, /^Stories/)
  await ui.press({ key: 'view-board' })
  await has(ui, /^ABC-100$/)
})

test('a story with no branch asks first: Cancel leaves the board as it was; Start runs the skill and shows the story', async ($, on) => {
  const { calls, clock } = stubs(on)
  const ui = await opened($)
  await ui.press({ key: 'view-stories' })
  await ui.press({ key: 'pick-ABC-140' })
  await has(ui, 'Start the ticket workflow for ABC-140 (INV-9: Refund Notes Carry Their Reason)?')
  await ui.press({ key: 'offer-cancel' })
  expect([calls.commands, shows(calls, 'ABC-100')]).toEqual([[], true])   // cancelled: the board as it was
  await has(ui, /^Stories/)
  await ui.press({ key: 'pick-ABC-140' })
  await ui.press({ key: 'offer-start' })
  await settle(clock, () => started(calls))
  await clock.advance(2000)
  expect(calls.commands).toEqual(['/rename INV-9-invoices', '/ticket-workflow start ABC-140'])   // named first; the pick names it no more
  expect(shows(calls, 'ABC-140')).toBe(true)
  await ui.press({ key: 'view-stories' })
  await ui.press({ key: 'pick-ABC-110' })                    // a story with a branch opens at once, as before
  expect([await ui.find({ key: 'offer-start' }), shows(calls, 'ABC-110')]).toEqual([undefined, true])
})

test('/ticketboard with the key of a story with no branch asks too, as its row does; Show the board only shows it', async ($, on) => {
  const { calls } = stubs(on)
  await start($)
  await command($, 'ABC-140')
  const ui = await mount($)
  await has(ui, 'Start the ticket workflow for ABC-140 (INV-9: Refund Notes Carry Their Reason)?')
  await ui.press({ key: 'offer-show' })
  expect([started(calls), shows(calls, 'ABC-140')]).toEqual([false, true])
  await command($, 'ABC-110')                                // a story with a branch opens at once
  expect([await ui.find({ key: 'offer-start' }), shows(calls, 'ABC-110')]).toEqual([undefined, true])
})

test('a key typed in the Stories view asks first; with no story folder the pane says it starts until the export is there', async ($, on) => {
  const { calls, clock, world } = stubs(on)
  const ui = await opened($)
  await ui.press({ key: 'view-stories' })
  await ui.input({ key: 'start-key', text: 'abc-500' })
  await ui.press({ key: 'offer-start' })
  await settle(clock, () => started(calls))
  expect(calls.commands).toEqual(['/rename ABC-500-invoices', '/ticket-workflow start ABC-500'])   // the key, until its number is read
  await has(ui, 'Starting ')
  await has(ui, 'ABC-500')
  world.fake = FIXTURE.with({}, { '/fixture/tickets/acme-invoices/ABC-500/ABC-500.xml':                // step 1 saved the export
    '<rss version="0.92"><channel><item><title>[ABC-500] Late fees</title><key>ABC-500</key><summary>Late fees</summary><type>Story</type><status>To Do</status></item></channel></rss>' })
  await settle(clock, () => shows(calls, 'ABC-500'), 15000)
  expect(shows(calls, 'ABC-500')).toBe(true)
  await hasNot(ui, 'Starting ')
  await clock.advance(2000)
  expect(calls.commands.length).toBe(2)                       // "Late fees" has no number: the key stays its name
})
