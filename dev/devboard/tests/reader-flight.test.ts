// The item in flight: its check, push and release from the items' lines (passed, failed, retrying, the other runner's
// tag, nothing to release, parked), what pushes and releases usually take, the next release, the item built and not
// shipped yet, and the four stages with their times. Made-up lines and git answers only.
import { expect } from 'claude-code/testing'
import { test } from './test.ts'
import type { Building } from '../hooks/model.ts'
import { builtWaiting, medians, nextVersion, shipping } from '../hooks/reader/shipping.ts'
import { fakeIo } from './world.ts'

const NOW = new Date(2026, 9, 7, 12, 0)
const BUILT = [
  '2026-10-07 11:00 start: The item. (while the item before is tested)',
  '2026-10-07 11:40   build session: READY abc1234def The item. · 4.20 M units since 2026-10-07T09:00:00Z (150 replies)',
]
const CHECKED = '2026-10-07 11:40   abc1234 parses (the tests job tests its release)'
const PUSHED = '2026-10-07 11:42   pushed abc1234 to main'
const RELEASED = '2026-10-07 11:47   released v1.80.0'

// git as the reader asks it: the subject, the tags (newest first, or containing a commit), the changelog
function git(opts: { contains?: string; added?: boolean; subject?: string; files?: string } = {}) {
  return (argv: string[]) => {
    if (argv.includes('--name-only')) return opts.files ?? 'bin/app.py\nWORK.md\n'
    if (argv.includes('--format=%s')) return opts.subject ?? 'The item. With its story.'
    if (argv.includes('--contains')) return opts.contains ?? ''
    if (argv.includes('--sort=-v:refname')) return 'v1.79.2\nv1.79.1\n'
    if (argv.some((a) => a.endsWith(':CHANGELOG.md'))) return '## Unreleased\n\n' + (opts.added ? '**Added**\n- x\n' : '**Fixed**\n- y\n') + '\n## v1.79.2\n'
    return ''
  }
}
const io = (opts: { contains?: string; added?: boolean; subject?: string; files?: string } = {}) => fakeIo({ now: NOW, runs: git(opts) })

test('checked, pushed and released: each stage done, with its version', async () => {
  const s = await shipping(io(), [...BUILT, CHECKED, PUSHED, RELEASED], '', null)
  expect(s).toMatchObject({ commit: 'abc1234', title: 'The item', check: 'done', push: 'done', release: 'done', version: 'v1.80.0', checked_at: '11:40' })
  expect(s?.pushed).toBe('abc1234')
})

test('a check that fails, a push that waits for GitHub, a push main moved under', async () => {
  const bad = '2026-10-07 11:40   abc1234 does not parse: bin/a.py bin/b.py'
  expect((await shipping(io(), [...BUILT, bad], '', null))?.check).toBe('failed')
  const retry = '2026-10-07 11:41   push failed (GitHub not reachable): retrying'
  expect((await shipping(io(), [...BUILT, CHECKED, retry], '', null))?.push).toBe('running')
  const moved = '2026-10-07 11:41   main moved under the push: by hand'
  expect((await shipping(io(), [...BUILT, CHECKED, moved], '', null))?.push).toBe('failed')
})

test("a release the other runner's tag took, nothing to release, and a parked item", async () => {
  const taken = await shipping(io({ contains: 'v1.80.1\n' }), [...BUILT, CHECKED, PUSHED], '', null)
  expect([taken?.release, taken?.version]).toEqual(['done', 'v1.80.1'])
  const nothing = await shipping(io(), [...BUILT, CHECKED, PUSHED, '2026-10-07 11:43   nothing to release: no Unreleased section'], '', null)
  expect([nothing?.release, nothing?.later]).toEqual(['waits', true])
  const parked = await shipping(io(), [...BUILT, CHECKED, '2026-10-07 11:44   parked "The item": still failing'], '', null)
  expect(parked?.parked).toBe(true)
  expect(await shipping(io(), BUILT, '', null)).toBeNull()                   // nothing handed to its check yet
})

test('a release being cut runs; the next release is minor with an Added, else patch', async () => {
  const s = await shipping(io(), [...BUILT, CHECKED, PUSHED], '', { version: 'v1.80.0' })
  expect([s?.release, s?.version]).toEqual(['running', 'v1.80.0'])
  expect(await nextVersion(io({ added: true }), 'abc1234')).toEqual(['minor', 'v1.80.0'])
  expect(await nextVersion(io(), 'abc1234')).toEqual(['patch', 'v1.79.3'])
})

test('what pushes and releases usually take, at least 1 and 3 minutes', () => {
  expect(medians([...BUILT, CHECKED, PUSHED, RELEASED])).toEqual({ push: 2, release: 5 })
  expect(medians([])).toEqual({ push: 1, release: 3 })
})

test('built and not shipped yet: its READY after the last push, while nothing builds', () => {
  expect(builtWaiting([PUSHED, ...BUILT], null)).toBe('The item.')
  expect(builtWaiting([PUSHED, ...BUILT], { item: 'Next' })).toBeNull()
  expect(builtWaiting([...BUILT, PUSHED], null)).toBeNull()
  expect(builtWaiting([PUSHED, ...BUILT], null, 'abc1234')).toBeNull()      // the one under test is no waiting one
})

test('a ship that runs: test_docs passing does not end Check; a failed cargo is the Check failing', async () => {
  const run = { sha: 'abc1234def', secs: 1800 }
  const docs = [...BUILT, CHECKED, '2026-10-07 11:41   abc1234 passes test_docs', "2026-10-07 11:42   abc1234 runs its changed files' tests: a"]
  expect((await shipping(io(), docs, '', null, run))).toMatchObject({ check: 'running', step: 'tests' })
  expect((await shipping(io(), docs, '', null))?.check).toBe('done')          // no ship runs: it stopped short of a push
  const bad = [...BUILT, CHECKED, '2026-10-07 11:41   abc1234 runs cargo', '2026-10-07 11:42   abc1234 fails cargo: fmt']
  expect((await shipping(io(), bad, '', null, run))?.check).toBe('failed')
  const tests = [...BUILT, CHECKED, "2026-10-07 11:42   abc1234 fails its changed files' tests: a"]
  expect((await shipping(io(), tests, '', null, run))?.check).toBe('failed')
})

