// The lock on origin's world (runner/ts/originlock.ts), for real: refs/runner/lock on the clone's origin read with
// ls-remote, its commit fetched when not here (no local ref, no FETCH_HEAD: three runners ask at once); a new lock
// commit of the empty tree pushed with a lease; state/origin-lock.json, this Mac's name and the clock. A git that
// takes more than a minute did not reach origin.
import { spawnSync } from 'node:child_process'
import { rmSync, writeFileSync } from 'node:fs'
import { hostname } from 'node:os'
import { join } from 'node:path'
import { lockOf } from '../../devboard/hooks/reader/originlock.ts'
import { readText } from './world.mjs'

export const REF = 'refs/runner/lock'

const WHO = ['-c', 'user.name=pr-watch runner', '-c', 'user.email=runner@localhost']   // whatever the clone's identity

// This Mac's name, as hostname says it without .local: "Alexs-MacBook-Pro"
export const thisHost = () => hostname().replace(/\.local$/, '')

// The OriginLockWorld of runner/ts/originlock.ts; <host>: another for a test
export function originLockWorld(f, host = thisHost()) {
  const run = (args, env = {}) => spawnSync('git', ['-C', f.repo, ...args],
    { encoding: 'utf8', input: '', timeout: 60000, killSignal: 'SIGKILL', env: { ...process.env, ...env } })
  const git = (...args) => (run(args).stdout ?? '').trim()
  const ok = (...args) => run(args).status === 0
  const file = join(f.s, 'origin-lock.json')
  return {
    host,
    read: () => {
      const ls = run(['ls-remote', 'origin', REF])
      if (ls.status !== 0) return undefined
      const sha = (ls.stdout ?? '').trim().split(/\s+/)[0] ?? ''
      if (!sha) return null
      const here = () => ok('cat-file', '-e', sha)
      if (!here()) ok('fetch', '--quiet', '--no-tags', '--no-write-fetch-head', 'origin', REF)
      if (!here()) return undefined                 // not reached, or it moved meanwhile: read again at the next look
      const [at = '0', ...words] = git('log', '-1', '--format=%ct %s', sha).split(' ')
      const cut = words.length > 1 ? words.length - 1 : words.length
      return { sha, host: words.slice(0, cut).join(' '), since: words.slice(cut).join(' '), at: Number(at) || 0 }
    },
    push: (old, message, at) => {
      const tree = git('mktree')                    // the empty tree: the lock holds no files
      const time = `${at} +0000`
      const commit = (run([...WHO, 'commit-tree', tree, '-m', message],
        { GIT_COMMITTER_DATE: time, GIT_AUTHOR_DATE: time }).stdout ?? '').trim()
      return !!tree && !!commit
        && ok('push', '--quiet', `--force-with-lease=${REF}:${old}`, 'origin', `${commit}:${REF}`)
    },
    drop: (old) => ok('push', '--quiet', `--force-with-lease=${REF}:${old}`, 'origin', `:${REF}`),
    state: () => lockOf(readText(file)),
    save: (s) => (s ? writeFileSync(file, JSON.stringify(s) + '\n') : rmSync(file, { force: true })),
    now: () => Math.floor(Date.now() / 1000),
  }
}
