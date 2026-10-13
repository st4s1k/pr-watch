// The releases' subjects (reader/releases.ts): main's own commits since the tag before, never the history a merge
// brought in, and none that touch only dev/ or plugins/ (the maintainer, 2026-10-13: the notification of v1.170.6,
// after the tools and the ticket board moved into pr-watch with their history, named all 562 of their old commits)
import { expect } from 'claude-code/testing'
import { test } from './test.ts'
import { releases, subjectsOf } from '../hooks/reader/releases.ts'
import { fakeIo, STATE } from './world.ts'

test("a release's subjects: main's own line from the tag before, dev/ and plugins/ left out, a merge's subject too", async () => {
  const io = fakeIo({ runs: (argv) => {
    if (argv.includes('for-each-ref')) return 'v1.170.5 aaa\nv1.170.6 bbb\n'
    if (argv.includes('describe')) return 'v1.170.5\n'
    if (argv.includes('log')) return "PR Watch's guard sees the log files\nMerge GitHub's last releases into the move\nRelease v1.170.6\n"
    return ''
  } })
  const [release] = await releases(io, subjectsOf(io), ['2026-10-13 23:10 [bugs]   released v1.170.6'])
  expect(release!.titles).toEqual(["PR Watch's guard sees the log files"])
  const log = io.ran.find((argv) => argv.includes('log'))!
  expect(log.slice(log.indexOf('log'))).toEqual(['log', '--first-parent', '--format=%s', 'v1.170.5..v1.170.6', '--', '.',
    ':(exclude)dev', ':(exclude)plugins'])
  expect(Object.keys(io.files)).toContain(STATE + '/.progress-releases-2.json')   // a cache read the old way is not used
})
