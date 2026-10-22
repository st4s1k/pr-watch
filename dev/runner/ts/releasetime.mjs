// When the newest release was cut and whether main has commits after it, read from git in ../pr-watch, for the
// release gap (release.ts) and the watchdog's cut (watchdog.ts).
import { newestRelease } from '../../devboard/hooks/reader/text.ts'
import { gitOut as out } from './world.mjs'

// The release clock of the repo folder <repo>: the newest tag's date (seconds since 1970, 0 when none) and whether main
// has commits after that tag
export function releaseClock(repo) {
  const tag = () => newestRelease(out(repo, 'tag', '--sort=-v:refname'))
  return {
    seconds: () => Math.floor(Date.now() / 1000),
    tagAt: () => {
      const t = tag()
      return t ? Number(out(repo, 'log', '-1', '--format=%ct', t)) || 0 : 0
    },
    unreleased: () => {
      const t = tag()
      return !t || Number(out(repo, 'rev-list', '--count', `${t}..origin/main`)) > 0
    },
  }
}
