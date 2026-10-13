// Where the board runs: pr-watch, pr-watch-tools and any folder under them; never a sibling with the same start
// (a build folder), never a session nobody types in.
import { expect } from 'claude-code/testing'
import { test } from './test.ts'
import { isPlace } from '../hooks/places.ts'
import { RUNNING } from './fixtures.ts'
import { HOME, start, stubs } from './kit.tsx'

test('the two places, with or without a trailing /, and any folder under them', () => {
  for (const folder of ['/Workspace/pr-watch', '/Workspace/pr-watch-tools/', '/Workspace/pr-watch/bin',
    '/Workspace/pr-watch-tools/runner', '/Workspace/pr-watch-tools/devboard/hooks/']) expect(isPlace(HOME, HOME + folder)).toBe(true)
})

test('a sibling with the same start, a folder above, another repo or no home stay out', () => {
  for (const folder of ['/Workspace/pr-watch-dev', '/Workspace/pr-watch-bugs/bin', '/Workspace/pr-watch-tools.wt',
    '/Workspace/pr-watch-tools.wt/runner', '/Workspace', '/Workspace/acme-orders', '']) {
    expect(isPlace(HOME, HOME + folder)).toBe(false)
  }
  expect(isPlace('', '/Workspace/pr-watch')).toBe(false)
})

test('/devboard is added only in an interactive session there: not in another repo, pr-watch-dev or pr-watch-tools.wt', async ($, on) => {
  const { calls } = stubs(on, [RUNNING])
  await start($, HOME + '/Workspace/acme-orders')
  await start($, HOME + '/Workspace/pr-watch-dev')
  await start($, HOME + '/Workspace/pr-watch-tools.wt/runner')
  await start($, HOME + '/Workspace/pr-watch', false)
  await start($, HOME + '/Workspace/pr-watch/bin', false)
  expect(calls.registered).toEqual([])
  await start($, HOME + '/Workspace/pr-watch/bin')
  expect(calls.registered).toEqual(['devboard', 'progress'])
})

for (const folder of ['/Workspace/pr-watch-tools/', '/Workspace/pr-watch-tools/runner']) {
  test('/devboard is added in a session whose folder is ~' + folder, async ($, on) => {
    const { calls } = stubs(on, [RUNNING])
    await start($, HOME + folder)
    expect(calls.registered).toEqual(['devboard', 'progress'])
  })
}
