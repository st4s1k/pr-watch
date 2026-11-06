// A temp HOME (homekit.mjs) for the shipping and the build loop run for real: ../pr-watch on main (WORK.md,
// CHANGELOG.md, app/app.txt, a fake bin/release.sh), its bare origin with the tag v1.2.3, ../pr-watch-work/dev and
// ../pr-watch-work/release at origin/main. It was devboard/tests/test_shipping.py's ShipHome.
import { join } from 'node:path'
import { ymdhm } from '../../../devboard/hooks/reader/clock.ts'
import { writePair } from '../item.mjs'
import { laneMark } from '../lanestate.mjs'
import { slugOf } from '../names.ts'
import { home, read, write } from './homekit.mjs'

const QUEUED = `   Queued: ${ymdhm(new Date())}`   // stamped, so the sort asks git for none
export const WORK = `# Work

## Queue (in order)

1. **First item.** *(S · feature)* Build it.
${QUEUED}
2. **Second item.** *(S · feature)* Then this.
${QUEUED}

## Waiting for the maintainer

Nothing.

## Done

- Old.
`
const CHANGELOG = '# Changelog\n\n## Unreleased\n\n**Added**\n\n- A thing.\n\n## v1.2.3\n\n- Old.\n'
// Its tests: that its head is the one cut; what the ship lock says while it runs, in $RELEASED.for
const RELEASE = '#!/bin/bash\necho "$1" >> "$RELEASED"\ncat "$TOOLS/state/.ship.lock/for" >> "$RELEASED.for" 2>/dev/null\n' +
  'eval "$RELEASE_TESTS"\n'

export function shipHome(it) {
  const h = home(it)
  write(h.state('queue.log'), '')
  h.dev = join(h.work, 'dev')
  h.fix = join(h.work, 'fix')
  const origin = join(h.home, 'origin.git')
  h.git(h.home, 'init', '-q', '--bare', '-b', 'main', origin)
  for (const [path, text] of [['WORK.md', WORK], ['CHANGELOG.md', CHANGELOG], ['app/app.txt', 'x = 1\n']]) {
    write(join(h.repo, path), text)
  }
  write(join(h.repo, 'bin', 'release.sh'), RELEASE, 0o755)
  h.git(h.repo, 'init', '-q', '-b', 'main')
  h.git(h.repo, 'add', '-A')
  h.env.GIT_COMMITTER_DATE = '2020-01-01T00:00:00'   // an old start: its tag v1.2.3 is over 3 h old, a release is due
  h.git(h.repo, 'commit', '-q', '-m', 'start')
  delete h.env.GIT_COMMITTER_DATE
  h.git(h.repo, 'remote', 'add', 'origin', origin)
  h.git(h.repo, 'push', '-q', '-u', 'origin', 'main')
  h.git(h.repo, 'tag', 'v1.2.3')
  h.git(h.repo, 'push', '-q', 'origin', 'v1.2.3')
  h.git(h.repo, 'worktree', 'add', '-q', '--detach', join(h.work, 'release'), 'origin/main')
  h.git(h.repo, 'worktree', 'add', '-q', '--detach', h.dev, 'origin/main')
  h.main = () => {                                   // main as the origin has it
    h.git(h.repo, 'fetch', '-q', 'origin')
    return h.git(h.repo, 'rev-parse', 'origin/main')
  }
  h.base = h.main()
  h.env.RELEASED = join(h.home, 'released')
  h.commit = (files, subject = 'First item. Built.', on = h.base) => {   // a commit in ../pr-watch-work/dev: its sha
    h.git(h.dev, 'checkout', '-q', '--detach', on)
    for (const [path, text] of Object.entries(files)) write(join(h.dev, path), text)
    h.git(h.dev, 'add', '-A')
    h.git(h.dev, 'commit', '-q', '-m', subject)
    return h.git(h.dev, 'rev-parse', 'HEAD')
  }
  // the app queue as a folder (dev/queue/app/<slug>.item), one item for each title: the items live there, not in WORK.md
  h.queueItems = async (...titles) => {
    await h.runQueue(['queuedir', 'ensure'])
    const root = join(h.t, 'queue')
    for (const title of titles) {
      const id = slugOf(title)
      writePair(root, 'queued', { id, title, size: 'S', kind: 'feature', lane: 'app', content: [`items/${id}.md`], queued: ymdhm(new Date()),
        confirmed: [], waits: [], needs: [], steps: [] }, 'Build it.\n')
    }
    h.git(root, 'add', '-A')
    h.git(root, 'commit', '-q', '-m', 'queue: items')
  }
  h.mainMoves = (files) => h.git(h.dev, 'push', '-q', 'origin', h.commit(files, 'Another item. On main.') + ':main')
  h.shipped = () => laneMark(h.state(''), '', 'shipped').trim()
  h.released = () => read(h.env.RELEASED).split(/\s+/).filter(Boolean)
  return h
}
