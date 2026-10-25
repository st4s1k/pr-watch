// The SETTINGS card's two master switches (the maintainer, 2026-10-24 and 2026-10-25): "API credit ● on  $3.40 spent ·
// Billing ↗" and "cloud ○ off  Usage ↗", no balance, no "of $200", no end date; each switch pressed runs run-queue.sh
// api-credit|cloud on|off, a read of state/api-credit.json says the dollars, the fallback's "used up" shows the switch off
// with its time, and NOW's title says "on the API credit" only while every running runner is on it.
import { expect } from 'claude-code/testing'
import { test } from './test.ts'
import { BILLING, cloudSegs, creditSegs, onCredit, USAGE } from '../hooks/apicredit.ts'
import { readCredit } from '../hooks/reader/apicredit.ts'
import { DEFAULT as DEFAULTS } from '../hooks/settings.ts'
import { RUNNING, SHIPPING } from './fixtures.ts'
import { board, face, findAll, fits, has, must, opened, said, stubs, TOOLS } from './kit.tsx'
import { fakeIo, STATE } from './world.ts'

const CREDIT = { spent: 3.4, used_up: '', sessions: [] }
const line = (d: object, id = 'api-credit-line', cols = 140) => said(must(board({ ...RUNNING, ...d }, cols), id))
const bash = (calls: { runs: string[][] }) => calls.runs.filter((argv) => argv[0] === '/bin/bash')

test('on: the dollars spent and the Billing link, no balance, no end; off: the link alone', () => {
  expect(line({ api_credit: true, credit: CREDIT })).toMatch(/^API credit +● on +\$3\.40 spent · Billing ↗$/)
  expect(line({ api_credit: false })).toMatch(/^API credit +○ off +Billing ↗$/)
  expect(line({ api_credit: true, credit: CREDIT })).not.toMatch(/ of |ends/)
  expect(creditSegs(true, undefined).map((s) => s.t).join('')).toBe('$0.00 spent · Billing ↗')
})

test('used up: the switch shows off and the line says when', () => {
  expect(line({ api_credit: false, credit: { ...CREDIT, used_up: '14:02' } })).toMatch(/○ off +used up at 14:02 · Billing ↗$/)
  expect(line({ api_credit: false, credit: { ...CREDIT, used_up: '18:21' } }, 'api-credit-line', 78)).toMatch(/used up at 18:21 · Billing ↗$/)   // whole at 78 columns
})

test('the cloud line: its switch and the Usage link', () => {
  expect(line({ cloud_on: false }, 'cloud-master-line')).toMatch(/^cloud +○ off +Usage ↗$/)
  expect(line({ cloud_on: true }, 'cloud-master-line')).toMatch(/^cloud +● on +Usage ↗$/)
})

test('both links carry their addresses', () => {
  expect(creditSegs(true, CREDIT).at(-1)).toMatchObject({ t: 'Billing ↗', href: BILLING })
  expect(creditSegs(false, undefined)).toEqual([expect.objectContaining({ t: 'Billing ↗', href: BILLING })])
  expect(cloudSegs()).toEqual([expect.objectContaining({ t: 'Usage ↗', href: USAGE })])
  expect([BILLING, USAGE]).toEqual(['https://platform.claude.com/settings/billing', 'https://claude.ai/settings/usage'])
  const links = (id: string) => findAll(must(board({ ...RUNNING, api_credit: true, credit: CREDIT }, 140), id), 'Link').map((l) => l.props?.href)
  expect([links('api-credit-line'), links('cloud-master-line')]).toEqual([[BILLING], [USAGE]])
})

test('the lines fit from 60 to 140 columns', () => {
  for (const cols of [60, 80, 100, 140]) fits(board({ ...RUNNING, api_credit: true, cloud_on: true, credit: CREDIT }, cols), cols)
  for (const cols of [60, 80, 100, 140]) fits(board({ ...RUNNING, api_credit: false, credit: { ...CREDIT, used_up: '14:02' } }, cols), cols)
})

test('the API switch pressed runs api-credit on, then off, and shows at once', async ($, on) => {
  const { calls } = stubs(on, [{ ...RUNNING, api_credit: false }])
  const ui = await opened($, 140)
  await ui.press({ key: 'api-credit' })
  await has(ui, '● on')
  expect(bash(calls)).toEqual([['/bin/bash', TOOLS + '/run-queue.sh', 'api-credit', 'on']])
  await ui.press({ key: 'api-credit' })
  expect(bash(calls).at(-1)).toEqual(['/bin/bash', TOOLS + '/run-queue.sh', 'api-credit', 'off'])
  expect(face(must(board({ ...RUNNING, api_credit: true }, 140), 'api-credit'))).toBe('● on')
})

test('the cloud switch pressed runs cloud on, then off, and shows at once', async ($, on) => {
  const { calls } = stubs(on, [{ ...RUNNING, cloud_on: false }])
  const ui = await opened($, 140)
  await ui.press({ key: 'cloud-master' })
  expect(bash(calls)).toEqual([['/bin/bash', TOOLS + '/run-queue.sh', 'cloud', 'on']])
  await ui.press({ key: 'cloud-master' })
  expect(bash(calls).at(-1)).toEqual(['/bin/bash', TOOLS + '/run-queue.sh', 'cloud', 'off'])
  expect(face(must(board({ ...RUNNING, cloud_on: true }, 140), 'cloud-master'))).toBe('● on')
})

test("NOW's title: on the API credit while every running runner is on it, else NOW alone", () => {
  const lanes = (picks: Record<string, string>) => Object.fromEntries(Object.entries(picks).map(([l, source]) => [l, { ...DEFAULTS, source }]))
  const d = (picks: Record<string, string>, extra: object = {}) => ({ ...SHIPPING, api_credit: true, settings: lanes(picks), ...extra }) as typeof SHIPPING
  const title = (data: typeof SHIPPING) => said(must(board(data, 100), 'now-h')).trimEnd()
  expect(title(d({}))).toBe('▾ NOW · ON THE API CREDIT')                                                   // all on the default, the API credit
  expect(title(d({ bugs: 'subscription' }))).toBe('▾ NOW')                                                  // one running runner is not
  expect(title(d({}, { api_credit: false }))).toBe('▾ NOW')                                                 // the master off: all on the subscription
  expect(onCredit({ ...d({ tools: 'subscription' }), tools: null })).toBe(true)                             // a runner that does not run does not count
  expect(onCredit({ ...d({}), runner: { ...SHIPPING.runner, running: false }, bugs: null, testfix: null, tools: null })).toBe(false)   // none running
})

test('the read: the file checked, none when missing; the time the credit ran out as HH:MM', async () => {
  expect(await readCredit(fakeIo(), STATE + '/api-credit.json')).toBeUndefined()
  const file = JSON.stringify({ spent: 0.3, limit: 'x', used_up_at: '2026-10-24T14:02:00' })
  expect(await readCredit(fakeIo({ files: { [STATE + '/api-credit.json']: file } }), STATE + '/api-credit.json'))
    .toEqual({ spent: 0.3, used_up: '14:02', sessions: [] })
})

test("the read keeps each keyed session's time and cost, skipping the bad ones", async () => {
  const file = JSON.stringify({ spent: 1, sessions: [{ at: '2026-10-24T10:00:00', usd: 0.5 }, { at: 'x', usd: 1 }, { at: '2026-10-24T11:00:00', usd: -1 }, 7] })
  const read = await readCredit(fakeIo({ files: { [STATE + '/api-credit.json']: file } }), STATE + '/api-credit.json')
  expect(read?.sessions).toEqual([{ at: new Date(2026, 9, 24, 10).getTime(), usd: 0.5 }])
})
