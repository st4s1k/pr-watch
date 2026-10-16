// The boards' and the tools' own releases (reader/boardreleases.ts): main's own commits that touch dev/ or plugins/,
// each a "Dev board 1.27.3", "Ticket board 0.37.4" or "Tools" line on the Released card with its own notification (the
// maintainer, 2026-10-13: "any changes pushed to the repo should be included into the release card and have a
// notification, I wanna see a notification when I improve ticketboard or devboard"); queue, memory and notes commits
// and merges are no release
import { expect } from 'claude-code/testing'
import { test } from './test.ts'
import { boardReleases } from '../hooks/reader/boardreleases.ts'
import { fakeIo } from './world.ts'

const DB = 'dev/devboard/.claude-plugin/plugin.json'
const TB = 'plugins/ticketboard/ticketboard/.claude-plugin/plugin.json'
const LOG = ['\x00s5\t2026-10-07T11:50:00+03:00\tA release\'s notification names main\'s own commits only', '', DB, 'dev/devboard/hooks/x.ts',
  '\x00s6\t2026-10-07T11:55:00+03:00\tSpec: each runner plans on Opus', '', 'dev/specs/a.md', 'dev/specs/b.md',
  '\x00s4\t2026-10-07T11:40:00+03:00\tdev/memory: the move shipped', '', 'dev/memory/a.md',
  '\x00s3\t2026-10-07T11:30:00+03:00\tTicketboard 0.37.4: a check is read every minute', '', TB,
  '\x00s2\t2026-10-07T10:00:00+03:00\tBuilders write each test first', '', 'dev/runner/ts/buildloop.ts',
  '\x00s1\t2026-10-07T09:00:00+03:00\tMerge pr-watch-tools into dev/, with every commit', '', 'dev/README.md'].join('\n')

test('each change on main to dev/ or plugins/ is a line: a board by its version, the rest Tools; queue, notes and merges none', async () => {
  const io = fakeIo({ now: new Date('2026-10-07T12:00:00+03:00'), runs: (argv) => {
    if (argv.includes('log')) return LOG
    if (argv.includes('s5:' + DB)) return '{ "name": "devboard", "version": "1.27.3" }'
    if (argv.includes('s3:' + TB)) return '{ "name": "ticketboard", "version": "0.37.4" }'
    return ''
  } })
  const got = await boardReleases(io)
  expect(got.map((r) => [r.tag, r.kind, r.sha, r.titles, r.minutes])).toEqual([
    ['Dev board 1.27.3', 'devboard', 's5', ["A release's notification names main's own commits only"], 10],
    ['Ticket board 0.37.4', 'ticketboard', 's3', ['a check is read every minute'], 30],
    ['Tools', 'tools', 's2', ['Builders write each test first'], 120],
  ])
  const log = io.ran.find((argv) => argv.includes('log'))!
  expect(log.slice(log.indexOf('log'))).toEqual(['log', '--first-parent', '--format=%x00%H%x09%cI%x09%s', '--name-only', '-n', '40',
    'origin/main', '--', 'dev', 'plugins'])
})
