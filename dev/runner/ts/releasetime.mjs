// When the newest release was cut and whether main has an app change after it, read from git in ../pr-watch, for the
// release gap (release.ts) and the watchdog's cut (watchdog.ts).
import { newestRelease } from '../../devboard/hooks/reader/text.ts'
import { splitLines } from '../../devboard/hooks/reader/io.ts'
import { appUnreleased } from './release.ts'
import { git, gitOut as out } from './world.mjs'

// The files a release gives users (it was bin/updates/releasefiles.py's `shipped`, which went with the old Python app):
// a path of the app's or the jobs' lists that is not in NOT_SHIPPED. A folder ends in "/".
const JOB_PATHS = ['bin/', 'skills-prw/']
const APP_PATHS = ['dashboard/', 'presets/', 'app/', 'crates/', 'Cargo.toml', 'Cargo.lock', '.config/', 'docs/', '.github/', '.claude-plugin/', '.gitignore',
  'ARCHITECTURE.md', 'AGENTS.md', 'CHANGELOG.md', 'CLAUDE.md', 'DECISIONS.md', 'README.md', 'WORK.md',
  'config.example.json', 'support.json']
const NOT_SHIPPED = ['tests/', 'dev/', 'plugins/', '.github/', 'AGENTS.md', 'ARCHITECTURE.md', 'CLAUDE.md', 'DECISIONS.md',
  'WORK.md']
const named = (path, paths) => paths.some((known) => path === known || (known.endsWith('/') && path.startsWith(known)))
export const shipped = (path) => (named(path, JOB_PATHS) || named(path, APP_PATHS)) && !named(path, NOT_SHIPPED)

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
    shippedSince: (sha) => {                         // the files the app ships that changed since the newest tag
      const t = newestTag()
      const files = splitLines(t ? out(repo, 'diff', '--name-only', t, sha) : out(repo, 'ls-tree', '-r', '--name-only', sha))
      if (!files.length) return []
      return files.filter(shipped)
    },
  }
  return { ...clock, unreleased: () => appUnreleased(clock, 'origin/main') }
}
