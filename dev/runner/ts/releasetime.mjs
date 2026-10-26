// When the newest release was cut and whether main has an app change after it, read from git in ../pr-watch, for the
// release gap (release.ts) and the watchdog's cut (watchdog.ts).
import { spawnSync } from 'node:child_process'
import { newestRelease } from '../../devboard/hooks/reader/text.ts'
import { splitLines } from '../../devboard/hooks/reader/io.ts'
import { appUnreleased } from './release.ts'
import { git, gitOut as out } from './world.mjs'

// bin/updates/releasefiles.py's `shipped` on these files (stdin): those a release gives users
const SHIPPED = 'import sys; sys.path.insert(0, "bin"); from updates import releasefiles; ' +
  'print("\\n".join(p for p in sys.stdin.read().split("\\n") if p and releasefiles.shipped(p)))'

// The release clock of the repo folder <repo>: the newest tag's date (seconds since 1970, 0 when none), the files the
// app ships changed since that tag, CHANGELOG.md at a sha; whether main has a release to cut; whether a version is
// tagged on origin
export function releaseClock(repo) {
  const newestTag = () => newestRelease(out(repo, 'tag', '--sort=-v:refname'))
  const clock = {
    seconds: () => Math.floor(Date.now() / 1000),
    newestTag,
    tagAt: () => {
      const t = newestTag()
      return t ? Number(out(repo, 'log', '-1', '--format=%ct', t)) || 0 : 0
    },
    tagged: (version) => out(repo, 'ls-remote', '--tags', 'origin', version).trim() !== '',   // the tag is on origin
    changelogAt: (sha) => git(repo, 'show', `${sha}:CHANGELOG.md`).stdout ?? '',
    shippedSince: (sha) => {                         // all files when the repo's releasefiles.py lacks `shipped`: no lost release
      const t = newestTag()
      const files = splitLines(t ? out(repo, 'diff', '--name-only', t, sha) : out(repo, 'ls-tree', '-r', '--name-only', sha))
      if (!files.length) return []
      const ran = spawnSync('/usr/bin/python3', ['-c', SHIPPED], { cwd: repo, input: files.join('\n'), encoding: 'utf8',
        env: { ...process.env, PYTHONDONTWRITEBYTECODE: '1' } })
      return ran.status === 0 ? splitLines(ran.stdout ?? '').filter(Boolean) : files
    },
  }
  return { ...clock, unreleased: () => appUnreleased(clock, 'origin/main') }
}
