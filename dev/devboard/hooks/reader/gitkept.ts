// A git command's answer kept from one read to the next, while its repo has not moved (the maintainer, 2026-10-28: the
// board under 5 % CPU when nothing changes). The repo has moved when its HEAD, its refs or its packed refs changed: their
// size and time are the stamp. Never `git fetch`, never a failed command, and no answer older than 10 minutes, so a
// change the stamp misses (a ref in a folder two deep) is late, never stuck. Every git command the board runs only
// reads, but fetch; one that writes would need leaving out here.
import type { Io, Ran } from './io.ts'

const KEEP_MS = 10 * 60 * 1000
const MOST = 500                                // answers kept, the oldest out

type Kept = { stamp: string; at: number; ran: Ran }
const kept = new Map<string, Kept>()

// A path joined and made plain: no "." and no ".." in it
function join(base: string, rel: string) {
  const parts = (rel.startsWith('/') ? rel : base + '/' + rel).split('/')
  const out: string[] = []
  for (const p of parts) {
    if (p === '..') out.pop()
    else if (p && p !== '.') out.push(p)
  }
  return '/' + out.join('/')
}

// Where a folder's git keeps its HEAD and its refs: [gitdir, common dir], from the nearest folder up with a .git; a
// worktree's .git is a file naming its own folder, and that names the common one (commondir)
async function gitDirs(io: Io, path: string): Promise<[string, string] | null> {
  for (let dir = path; dir && dir !== '/'; dir = dir.slice(0, dir.lastIndexOf('/'))) {
    const dot = await io.stat(dir + '/.git')
    if (!dot) continue
    if (dot.kind === 'dir') return [dir + '/.git', dir + '/.git']
    const own = ((await io.read(dir + '/.git')) ?? '').split('\n').find((l) => l.startsWith('gitdir:'))?.slice(7).trim()
    if (!own) return null
    const gitdir = join(dir, own)
    const common = ((await io.read(gitdir + '/commondir')) ?? '').trim()
    return [gitdir, common ? join(gitdir, common) : gitdir]
  }
  return null
}

// What a repo's moving looks like: the size and time of its HEAD, its log, its packed refs and its refs folders
async function stampOf(io: Io, path: string) {
  const dirs = await gitDirs(io, path)
  if (!dirs) return ''
  const [gitdir, common] = dirs
  const places = [gitdir + '/HEAD', gitdir + '/logs/HEAD', common + '/packed-refs', common + '/refs/heads', common + '/refs/tags',
    common + '/refs/remotes/origin']
  const stats = await Promise.all(places.map((p) => io.stat(p)))
  if (!stats[0]) return ''                      // no HEAD to see: nothing is kept
  return stats.map((s) => (s ? s.size + ':' + s.mtimeMs : '-')).join(' ')
}

// The same Io, a git command kept while its repo's stamp is the same (one stamp per repo per read)
export function keptGit(io: Io): Io {
  const stamps = new Map<string, Promise<string>>()
  return {
    ...io,
    async run(argv, timeoutMs) {
      const path = argv[0] === 'git' && argv[1] === '-C' && argv[3] !== 'fetch' ? argv[2] : undefined
      if (!path) return io.run(argv, timeoutMs)
      if (!stamps.has(path)) stamps.set(path, stampOf(io, path))
      const stamp = await stamps.get(path)!
      if (!stamp) return io.run(argv, timeoutMs)
      const key = argv.join('\u0000')
      const old = kept.get(key)
      if (old && old.stamp === stamp && io.now.getTime() - old.at < KEEP_MS) return old.ran
      const ran = await io.run(argv, timeoutMs)
      kept.delete(key)
      if (ran.code === 0) {
        kept.set(key, { stamp, at: io.now.getTime(), ran })
        if (kept.size > MOST) kept.delete(kept.keys().next().value!)
      }
      return ran
    },
  }
}
