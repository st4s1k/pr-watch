// The reader's Facts from the real world: git and gh by their commands, the files, this Mac's session files and
// processes, Jira over HTTP. Everything goes through an Io (hooks/facts.ts makes one from $; tools/compare.mjs one from
// Node), so this file holds the commands and their parsing once; Jira's are in jirahttp.ts. gh answers are cached 30 s
// in the temp folder, shared by every session; a few gh calls at a time per module.
import { prInfo, PR_QUERY } from './ci.ts'
import type { Entry, Facts, GhPr, KeyPr, Review, Run } from './facts.ts'
import { jiraFacts } from './jirahttp.ts'
import { basename, dirname, join, keyOf, namesKey, pool } from './words.ts'

export type Ran = { code: number; stdout: string; stderr: string }
export type Io = {
  run(argv: string[], cwd?: string, timeoutMs?: number): Promise<Ran>      // rejects when it cannot start
  read(path: string): Promise<string | null>
  write(path: string, text: string): Promise<void>                        // whole: a temp file, then moved
  list(dir: string): Promise<Entry[] | null>
  stat(path: string): Promise<{ mtimeMs: number; dir: boolean } | null>
  fetch(url: string, headers: Record<string, string>): Promise<{ status: number; text: string }>
  vars(): Promise<{ HOME: string; TMPDIR: string; JIRA_CREDENTIALS: string; CLAUDE_CONFIG_DIR: string }>    // '' when unset
  now(): Promise<number>
}

const GH_CACHE_S = 30
const KEY_PRS = 'query($q: String!) { search(query: $q, type: ISSUE, first: 20) { nodes { ... on PullRequest { number url title state ' +
  'headRefName baseRefName mergedAt } } } }'
const TEST_CACHE_S = 24 * 3600               // whether a test is in a commit never changes: a day, to stay small
// gh calls run GH_AT_ONCE at a time per module: one at a time made a cold story wait some 17 s (2026-10-07)
const GH_AT_ONCE = 4
let ghRunning = 0
const ghWaiting: (() => void)[] = []
async function ghSlot<T>(work: () => Promise<T>): Promise<T> {
  if (ghRunning >= GH_AT_ONCE) await new Promise<void>((go) => ghWaiting.push(go))
  ghRunning += 1
  try {
    return await work()
  } finally {
    ghRunning -= 1
    ghWaiting.shift()?.()
  }
}
let claudePid = 0

async function sha1(text: string) {
  const bytes = new Uint8Array(await crypto.subtle.digest('SHA-1', new TextEncoder().encode(text)))
  return [...bytes].map((b) => b.toString(16).padStart(2, '0')).join('')
}

export function makeFacts(io: Io, fresh = false, ghCacheS = GH_CACHE_S): Facts {
  const ran = async (argv: string[], cwd?: string, timeoutMs = 30000): Promise<string | null> => {
    try {
      const r = await io.run(argv, cwd, timeoutMs)
      return r.code === 0 ? r.stdout : null
    } catch {
      return null
    }
  }
  let asked: ReturnType<Io['vars']> | null = null
  const vars = () => (asked ||= io.vars())                     // asked when first needed, not at once
  const home = () => vars().then((v) => v.HOME)
  const claudeDir = () => vars().then((v) => v.CLAUDE_CONFIG_DIR || join(v.HOME, '.claude'))   // Claude Code's own folder
  let made: Promise<string> | null = null
  const cacheDir = () => (made ||= vars().then(async (v) => {
    const dir = join(v.TMPDIR || '/tmp', 'ticketboard-cache')
    await ran(['mkdir', '-p', dir])
    return dir
  }))
  // A cached answer: read when young enough (and not asked fresh), else asked again and written
  async function cached<T>(name: string, maxS: number, ask: () => Promise<T | null>): Promise<T | null> {
    const path = join(await cacheDir(), (await sha1(name)) + '.json')
    if (!fresh) {
      const st = await io.stat(path)
      if (st && (await io.now()) - st.mtimeMs < maxS * 1000) {
        try {
          return JSON.parse((await io.read(path)) || '') as T
        } catch {
          // asked again below
        }
      }
    }
    const value = await ask()
    if (value !== null) await io.write(path, JSON.stringify(value)).catch(() => {})
    return value
  }
  const gh = <T>(argv: string[], repo: string) => cached<T>(JSON.stringify([repo, ...argv]), ghCacheS, () => {
    return ghSlot(() => ran(['gh', ...argv], repo, 60000)).then((out) => (out ? JSON.parse(out) as T : null))
  })
  const config = async (key: string) => (await ran([join(await home(), '.local/bin/prw'), 'config', key], undefined, 20000))?.trim() || ''
  const root = async (cwd: string) => (await ran(['git', 'rev-parse', '--show-toplevel'], cwd))?.trim() || null
  const head = async (repo: string) => (await ran(['git', 'rev-parse', '--abbrev-ref', 'HEAD'], repo))?.trim() || ''
  const ownPid = async () => {
    // The mod runs inside this session's Claude process: a shell it starts names that process as its parent
    if (!claudePid) claudePid = Number((await ran(['/bin/sh', '-c', 'echo $PPID']))?.trim()) || -1
    return claudePid
  }
  const commits = new Map<string, Promise<string | null>>()   // a repo's ref → its commit, once per Facts
  const folders = new Map<string, Promise<[string, string]>>()  // a folder's repo and branch, once per Facts
  // Every repo's loose refs beside this one, from one `find` over all their .git folders, read once per Facts
  let looseRefs: Promise<Map<string, string[]>> | null = null
  const loose = (parent: string) => (looseRefs ||= (async () => {
    const repos = ((await io.list(parent)) || []).filter((e) => e.dir).map((e) => join(parent, e.name))
    const out = new Map<string, string[]>()
    if (!repos.length) return out
    // a folder with no .git, or no origin, makes find complain and exit 1: what it found is still printed
    const r = await io.run(['find', ...repos.flatMap((p) => [join(p, '.git/refs/heads'), join(p, '.git/refs/remotes/origin')]), '-type', 'f'], undefined, 30000)
      .catch(() => ({ code: 1, stdout: '', stderr: '' }))
    for (const line of r.stdout.split('\n').filter(Boolean)) {
      const m = /^(.*)\/\.git\/refs\/(?:heads|remotes\/origin)\/(.+)$/.exec(line)
      if (m) out.set(m[1]!, [...(out.get(m[1]!) || []), m[2]!])
    }
    return out
  })())

  return {
    root, head,
    async branches(repo) {
      const out = await ran(['git', 'for-each-ref', '--sort=-committerdate', '--format=%(refname)', 'refs/heads', 'refs/remotes/origin'], repo)
      const names: string[] = []
      for (const ref of (out || '').split(/\s+/).filter(Boolean)) {
        const name = ref.replace(/^refs\/(heads|remotes\/origin)\//, '')
        if (name !== 'HEAD' && !names.includes(name)) names.push(name)
      }
      return names
    },
    async local(repo) {
      return ((await ran(['git', 'for-each-ref', '--sort=-committerdate', '--format=%(refname:short)', 'refs/heads'], repo)) || '').split(/\s+/).filter(Boolean)
    },
    async defaultBranch(repo) {
      const out = ((await ran(['git', 'symbolic-ref', '--short', 'refs/remotes/origin/HEAD'], repo)) || '').trim()
      return out.includes('/') ? out.slice(out.indexOf('/') + 1) : 'main'
    },
    // Whether `cls` has a `method` at `ref`, kept per commit: a warm read greps nothing
    async testPresent(repo, ref, cls, method) {
      if (!repo) return null
      const at = repo + '\n' + ref
      if (!commits.has(at)) commits.set(at, ran(['git', 'rev-parse', '--verify', '--quiet', ref + '^{commit}'], repo).then((o) => o?.trim() || null))
      const sha = await commits.get(at)
      if (!sha) return null
      const found = await cached<{ present: boolean }>(JSON.stringify(['test', repo, sha, cls, method]), TEST_CACHE_S, async () => {
        const simple = cls.split('.').at(-1)!
        // no \b: git grep -E does not know it, so the end of the name is spelled out
        const files = ((await ran(['git', 'grep', '-l', '-E', '(class|object|record) ' + simple + '([^A-Za-z0-9_$]|$)', sha, '--', '*.java', '*.kt', '*.groovy'], repo)) || '')
          .split(/\s+/).filter(Boolean)
        for (const f of files) {
          const path = f.includes(':') ? f.slice(f.indexOf(':') + 1) : f
          if ((await ran(['git', 'grep', '-q', '-w', method, sha, '--', path], repo)) !== null) return { present: true }
        }
        return { present: false }
      })
      return found ? found.present : null
    },
    async siblings(r) {
      const parent = dirname(r)
      return ((await io.list(parent)) || []).filter((e) => e.dir).map((e) => join(parent, e.name)).sort((a, b) => Number(a > b) - Number(a < b))
    },
    // Branch names carrying one of `keys`, from the repo's .git folder (its refs and packed-refs): no git process, so
    // every repo of the workspace can be asked on each read
    async keyBranches(repo, keys) {
      if (!keys.length) return []
      const names = [...((await loose(dirname(repo))).get(repo) || [])]
      const packed = (await io.read(join(repo, '.git/packed-refs'))) || ''
      names.push(...[...packed.matchAll(/^\w+ refs\/(?:heads|remotes\/origin)\/(\S+)$/gm)].map((m) => m[1]!))
      return [...new Set(names.filter((n) => n !== 'HEAD' && keyOf(n, keys)))].sort((a, b) => Number(a > b) - Number(a < b))
    },
    gitInfo(cwd) {
      if (!folders.has(cwd)) {
        folders.set(cwd, (async (): Promise<[string, string]> => {
          const r = cwd && (await io.stat(cwd))?.dir ? await root(cwd) : null
          if (!r) return ['', '']
          const [url, branch] = await Promise.all([ran(['git', 'remote', 'get-url', 'origin'], r), head(r)])
          const u = (url || '').trim()
          return [u ? (u.replace(/\/+$/, '').split('/').at(-1)!.split(':').at(-1) || '').replace(/\.git$/, '') : basename(r), branch]
        })())
      }
      return folders.get(cwd)!
    },
    async prsFor(repo, branch) {
      // GitHub's head: search matches a prefix, and finds merged follow-ups whose branch is deleted
      const prs = await gh<GhPr[]>(['pr', 'list', '--state', 'all', '--search', 'head:' + branch, '--limit', '30', '--json',
        'number,state,headRefName,baseRefName,url,title,headRefOid,mergedAt'], repo) || []
      return prs.filter((p) => p.headRefName === branch || p.headRefName.startsWith(branch + '-'))
    },
    async prInfo(repo, pr): Promise<Review> {
      const m = /^https?:\/\/([^/]+)\/([^/]+)\/([^/]+)\/pull\/(\d+)/.exec(pr.url || '')
      if (!m) return prInfo({})
      return prInfo(await gh(['api', 'graphql', '--hostname', m[1]!, '-f', 'query=' + PR_QUERY, '-F', 'owner=' + m[2], '-F', 'name=' + m[3], '-F', 'number=' + m[4]], repo))
    },
    async runs(repo, branch) {
      return await gh<Run[]>(['run', 'list', '--branch', branch, '--limit', '10', '--json', 'databaseId,status,conclusion,workflowName,headSha,event'], repo) || []
    },
    // GitHub's search finds a key anywhere in a PR, its body too: only a PR whose title or branch names it is the ticket's
    async keyPrs(key) {
      const found = await gh<{ data?: { search?: { nodes?: KeyPr[] } } }>(['api', 'graphql', '-f', 'query=' + KEY_PRS, '-f', `q="${key}" type:pr`], '')
      return found && found.data ? (found.data.search?.nodes || []).filter((p) => p.url && namesKey(p.title + ' ' + p.headRefName, key)) : null
    },
    async pushRuns(repo, branch) {
      return gh<Run[]>(['run', 'list', '-R', repo, '--branch', branch, '--event', 'push', '--limit', '20', '--json',
        'databaseId,status,conclusion,workflowName,headSha,createdAt,url'], '')
    },
    // curl, for its time limit: a host off the VPN never answers
    async httpCode(url) {
      const code = ((await ran(['curl', '-s', '-o', '/dev/null', '-w', '%{http_code}', '--max-time', '20', url], undefined, 30000)) || '').trim()
      return /^[1-5]\d\d$/.test(code) ? code : ''
    },
    read: (path) => io.read(path),
    list: (dir) => io.list(dir),
    async files(r) {
      // dot folders pruned (a tickets folder keeps PR Watch's checkouts in one)
      return ((await ran(['find', r, '-name', '.*', '-prune', '-o', '-type', 'f', '-print'], undefined, 30000)) || '').split('\n').filter(Boolean)
    },
    exists: async (path) => (await io.stat(path)) !== null,
    mtime: async (path) => (await io.stat(path))?.mtimeMs ?? null,
    sessionsDir: async () => join(await claudeDir(), 'sessions'),
    ownPid,
    // One ps for all, in the C locale (sessions.ts decides which run)
    async processes(pids) {
      const found = new Map<number, { start: string; stat: string }>()
      if (!pids.length) return found
      const r = await io.run(['/usr/bin/env', 'LC_ALL=C', '/bin/ps', '-o', 'pid=,lstart=,stat=', '-p', pids.join(',')], undefined, 10000).catch(() => null)
      if (!r) {
        for (const p of await pool(pids, 6, async (p) => ((await ran(['/bin/kill', '-0', String(p)])) !== null ? p : 0))) if (p) found.set(p, { start: '', stat: '' })
        return found
      }
      for (const line of r.stdout.split('\n')) {
        const m = /^\s*(\d+)\s+(\w{3}\s+\w{3}\s+\d+\s+[\d:]+\s+\d{4})\s+(\S+)/.exec(line)
        if (m) found.set(Number(m[1]), { start: m[2]!, stat: m[3]! })
      }
      return found
    },
    nowMs: () => io.now(),
    config,
    jiraSync: async (story, cwd) => (await ran([join(await home(), '.local/bin/prw'), 'jira', 'sync', story], cwd, 120000)) !== null,
    ...jiraFacts(io, cached, config, home),
  }
}
