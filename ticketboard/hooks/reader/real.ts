// The reader's Facts from the real world: git and gh by their commands, the files, this Mac's session files and
// processes, Jira over HTTP. Everything goes through an Io (hooks/facts.ts makes one from $; tools/compare.mjs one from
// Node), so this file holds the commands and their parsing once. gh answers are cached 30 s and Jira's 2 minutes in
// the temp folder, shared by every session; one gh call at a time per module.
import { prInfo, PR_QUERY } from './ci.ts'
import { JiraError, type Entry, type Facts, type GhPr, type JiraEvent, type JiraIssue, type Review, type Run } from './facts.ts'
import { adfFirstLine } from './jira.ts'
import { basename, dirname, join, keyOf } from './words.ts'

export type Ran = { code: number; stdout: string; stderr: string }
export type Io = {
  run(argv: string[], cwd?: string, timeoutMs?: number): Promise<Ran>      // rejects when it cannot start
  read(path: string): Promise<string | null>
  write(path: string, text: string): Promise<void>                        // whole: a temp file, then moved
  list(dir: string): Promise<Entry[] | null>
  stat(path: string): Promise<{ mtimeMs: number; dir: boolean } | null>
  fetch(url: string, headers: Record<string, string>): Promise<{ status: number; text: string }>
  vars(): Promise<{ HOME: string; TMPDIR: string; JIRA_CREDENTIALS: string }>    // '' when unset
  now(): Promise<number>
}

const GH_CACHE_S = 30
const JIRA_CACHE_S = 120
const NO_CREDENTIALS = 'No Jira credentials. Put JIRA_EMAIL and JIRA_TOKEN in ~/.config/jira/credentials.'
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

export function makeFacts(io: Io, fresh = false): Facts {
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
  const gh = <T>(argv: string[], repo: string) => cached<T>(JSON.stringify([repo, ...argv]), GH_CACHE_S, () => {
    return ghSlot(() => ran(['gh', ...argv], repo, 60000)).then((out) => (out ? JSON.parse(out) as T : null))
  })
  const config = async (key: string) => (await ran([join(await home(), '.claude/skills/open-channel/config.sh'), key], undefined, 20000))?.trim() || ''
  const root = async (cwd: string) => (await ran(['git', 'rev-parse', '--show-toplevel'], cwd))?.trim() || null
  const head = async (repo: string) => (await ran(['git', 'rev-parse', '--abbrev-ref', 'HEAD'], repo))?.trim() || ''
  const ownPid = async () => {
    // The mod runs inside this session's Claude process: a shell it starts names that process as its parent
    if (!claudePid) claudePid = Number((await ran(['/bin/sh', '-c', 'echo $PPID']))?.trim()) || -1
    return claudePid
  }
  let login: Promise<[string, string]> | null = null
  const jiraLogin = () => (login ||= (async (): Promise<[string, string]> => {
    const path = (await vars()).JIRA_CREDENTIALS || join(await home(), '.config/jira/credentials')
    const text = await io.read(path)
    if (text === null) throw new JiraError(NO_CREDENTIALS)
    const values: Record<string, string> = {}
    for (const line of text.split(/\r?\n/)) {
      if (!line.includes('=') || line.trimStart().startsWith('#')) continue
      const [k, ...v] = line.trim().split('=')
      values[k!] = v.join('=').trim().replace(/^["']|["']$/g, '')
    }
    const site = ((await config('jira_site')) || values['JIRA_SITE'] || '').replace(/\/+$/, '')
    if (!site || !values['JIRA_EMAIL'] || !values['JIRA_TOKEN']) throw new JiraError(NO_CREDENTIALS)
    return [site, 'Basic ' + btoa(values['JIRA_EMAIL'] + ':' + values['JIRA_TOKEN'])]
  })())
  const jira = async <T>(path: string, params: Record<string, string | number>): Promise<T> => {
    const value = await cached<T>(JSON.stringify(['jira', path, Object.entries(params).sort()]), JIRA_CACHE_S, async () => {
      const [site, auth] = await jiraLogin()
      const query = new URLSearchParams(Object.entries(params).map(([k, v]) => [k, String(v)])).toString()
      try {
        const r = await io.fetch(site + path + (query ? '?' + query : ''), { Authorization: auth, Accept: 'application/json' })
        if (r.status >= 400) throw new Error('HTTP ' + r.status)
        return JSON.parse(r.text) as T
      } catch (failure) {
        throw new JiraError('Jira did not answer (' + String(failure instanceof Error ? failure.message : failure).slice(0, 100) + '). The board asks again in 2 minutes.')
      }
    })
    if (value === null) throw new JiraError('Jira did not answer. The board asks again in 2 minutes.')
    return value
  }
  const me = () => jira<{ accountId?: string }>('/rest/api/3/myself', {}).then((m) => m.accountId || '')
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
      return ((await io.list(parent)) || []).filter((e) => e.dir).map((e) => join(parent, e.name)).sort()
    },
    // Branch names carrying one of `keys`, from the repo's .git folder (its refs and packed-refs): no git process, so
    // every repo of the workspace can be asked on each read
    async keyBranches(repo, keys) {
      if (!keys.length) return []
      const names = [...((await loose(dirname(repo))).get(repo) || [])]
      const packed = (await io.read(join(repo, '.git/packed-refs'))) || ''
      names.push(...[...packed.matchAll(/^\w+ refs\/(?:heads|remotes\/origin)\/(\S+)$/gm)].map((m) => m[1]!))
      return [...new Set(names.filter((n) => n !== 'HEAD' && keyOf(n, keys)))].sort()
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
    read: (path) => io.read(path),
    list: (dir) => io.list(dir),
    async files(r) {
      // dot folders pruned (a tickets folder keeps PR Watch's checkouts in one)
      return ((await ran(['find', r, '-name', '.*', '-prune', '-o', '-type', 'f', '-print'], undefined, 30000)) || '').split('\n').filter(Boolean)
    },
    exists: async (path) => (await io.stat(path)) !== null,
    mtime: async (path) => (await io.stat(path))?.mtimeMs ?? null,
    sessionsDir: async () => join(await home(), '.claude/sessions'),
    ownPid,
    alive: async (pid) => (await ran(['/bin/kill', '-0', String(pid)])) !== null,
    // The channel files this session watches now: a process under this session's Claude process (a Monitor's shell)
    // whose command names the file. Another session's watch on the same file runs under another process.
    async watched(paths) {
      if (!paths.length) return new Set()
      const out = (await ran(['ps', '-ax', '-o', 'pid=,ppid=,command='])) || ''
      const kids = new Map<number, number[]>()
      const cmd = new Map<number, string>()
      for (const line of out.split('\n')) {
        const m = /^\s*(\d+)\s+(\d+)\s+(.*)$/.exec(line)
        if (!m) continue
        kids.set(Number(m[2]), [...(kids.get(Number(m[2])) || []), Number(m[1])])
        cmd.set(Number(m[1]), m[3]!)
      }
      const mine = new Set<number>()
      const todo = [await ownPid()]
      while (todo.length) for (const k of kids.get(todo.pop()!) || []) if (!mine.has(k)) mine.add(k), todo.push(k)
      return new Set(paths.filter((p) => [...mine].some((k) => (cmd.get(k) || '').includes(p))))
    },
    nowMs: () => io.now(),
    config,
    jiraSite: async () => (await jiraLogin())[0],
    async jiraIssues(keys): Promise<JiraIssue[]> {
      if (!keys.length) return []
      const account = await me()
      const found = await jira<{ issues?: Record<string, any>[] }>('/rest/api/3/search/jql', {
        jql: 'key in (' + [...keys].sort().join(',') + ')', fields: 'summary,issuetype,status,assignee,updated,issuelinks', maxResults: keys.length })
      return (found.issues || []).map((i) => {
        const f = i.fields || {}
        const links: string[] = []
        const how: Record<string, string> = {}
        for (const l of f.issuelinks || []) {
          const other = (l.outwardIssue || l.inwardIssue || {}).key
          if (!other) continue
          // Jira's own words, read from this issue: "implements", "is blocked by", "relates to"
          const words = (l.type || {})[l.outwardIssue ? 'outward' : 'inward'] || 'linked'
          links.push(other)
          if (!(other in how)) how[other] = words.replace(/^is\s+/, '')
        }
        return { key: i.key, summary: f.summary || '', type: f.issuetype?.name || '', status: f.status?.name || '',
          assignee: account && f.assignee?.accountId === account ? 'you' : f.assignee?.displayName || '', updated: f.updated || '', links, how }
      })
    },
    async jiraEvents(key): Promise<JiraEvent[]> {
      const account = await me()
      const site = (await jiraLogin())[0]
      const who = (a: { accountId?: string; displayName?: string } | null) => (a?.accountId === account ? 'you' : a?.displayName || '?')
      const events: JiraEvent[] = []
      for (let start = 0; ;) {
        const page = await jira<{ values?: Record<string, any>[]; isLast?: boolean }>(`/rest/api/3/issue/${key}/changelog`, { startAt: start, maxResults: 100 })
        for (const h of page.values || []) {
          for (const item of h.items || []) {
            const to = item.field === 'assignee' && account && item.to === account ? 'you' : item.toString || ''
            events.push({ at: h.created || '', who: who(h.author), kind: 'change', field: item.field || '', from: item.fromString || '', to, url: site + '/browse/' + key })
          }
        }
        if (page.isLast ?? true) break
        if (!(page.values || []).length) break
        start += page.values!.length
      }
      const comments = await jira<{ comments?: Record<string, any>[] }>(`/rest/api/3/issue/${key}/comment`, { orderBy: '-created', maxResults: 30 })
      for (const c of comments.comments || []) {
        events.push({ at: c.updated || c.created || '', who: who(c.author), kind: 'comment', what: adfFirstLine(c.body),
          url: `${site}/browse/${key}?focusedCommentId=${c.id || ''}` })
      }
      return events.sort((a, b) => (a.at < b.at ? -1 : a.at > b.at ? 1 : 0))
    },
  }
}
