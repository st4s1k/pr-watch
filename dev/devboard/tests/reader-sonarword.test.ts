// The "Sonar:" word of a build's commit message, for its Done row. Nothing real is read: a made-up git show.
import { expect } from 'claude-code/testing'
import { test } from './test.ts'
import { sonarWords, withSonar } from '../hooks/reader/sonarword.ts'
import { fakeIo, REPO } from './world.ts'

const sha = (c: string) => c.repeat(40)
const msg = (c: string, ...lines: string[]) => '\0' + sha(c) + '\n' + lines.join('\n') + '\n'
const SHOWN = [msg('1', 'A feature', '', 'It changed.', '', 'Sonar: clean'), msg('2', 'A bug', '', 'Fixed.', '', 'Sonar: 2 fixed'),
  msg('3', 'A tool', '', 'Built.', '', 'Sonar: skipped, no server'), msg('4', 'Old build', '', 'No word.')].join('')
const io = () => fakeIo({ runs: (argv) => (argv[3] === 'show' ? SHOWN : undefined) })

test('each commit says its word short: clean, N fixed, skipped; an old commit says none', async () => {
  const words = await sonarWords(io(), REPO, ['1111111', '2222222', '3333333', '4444444'])
  expect([...words]).toEqual([['1111111', 'clean'], ['2222222', '2 fixed'], ['3333333', 'skipped']])
})

test('a Done item gets its sonar word; one without stays as it was', async () => {
  const items = await withSonar(io(), REPO, [{ sha: '1111111', title: 'A' }, { sha: '4444444', title: 'B' }])
  expect(items).toEqual([{ sha: '1111111', title: 'A', sonar: 'clean' }, { sha: '4444444', title: 'B' }])
})

test('no commits: no git call', async () => {
  const fake = io()
  await sonarWords(fake, REPO, [])
  expect(fake.ran).toEqual([])
})
