// The reader's Facts answered from the fixture: git and gh from facts.json (refs per
// repo, PRs per branch or per repo, checks, reviews, runs), files from tests/fixture/ under /fixture, sessions and Jira
// from facts.json. A test changes either with `with`: facts merged, files added, changed or removed (null).
import { JiraError, type Check, type Entry, type Facts, type GhPr, type JiraEvent, type JiraIssue, type KeyPr, type Review, type Run } from '../hooks/reader/facts.ts'
import { NO_REVIEW } from '../hooks/reader/ci.ts'
import { basename, dirname, join, keyOf, namesKey } from '../hooks/reader/words.ts'
import DATA from './fixture/data.js'

export type FactsFile = {
  repo?: string; head?: string; local?: string[]; refs?: Record<string, string[]>
  prs?: Record<string, Omit<GhPr, 'headRefName'>>; repo_prs?: Record<string, Record<string, Omit<GhPr, 'headRefName'>>>
  checks?: Record<string, Check[]>; reviews?: Record<string, Partial<Review>>; runs?: Record<string, Run[]>
  pulls?: Record<string, Record<string, unknown>>     // a PR number's GraphQL fields (threads, comments, reviews) as GitHub gives them
  tests?: string[]; default_branch?: Record<string, string>; siblings?: string[]
  sessions_dir?: string; own_pid?: number; alive?: number[]; now_ms?: number; git?: Record<string, [string, string]>
  exiting?: number[]                                  // processes stuck exiting: there for kill -0, not running
  starts?: Record<string, string>                     // a pid's start as ps says it; else STARTED
  jira?: { issues?: Record<string, JiraIssue>; events?: Record<string, JiraEvent[]>; children?: Record<string, string[]> } | null   // children: a story's subtasks, as Jira's parent = KEY finds them
  key_prs?: Record<string, KeyPr[]> | null             // a ticket key's PRs in any repo; null: GitHub does not answer
  push_runs?: Record<string, Run[]>                    // by host/owner/name: its runs of pushes to main, newest first
  http_codes?: Record<string, string>                  // a URL's status code to a plain GET; none: no answer
}

export const ROOT = '/fixture'
export const TICKETS = ROOT + '/tickets'
export const CWD = '/work/acme-invoices'

export const STARTED = 'Fri Oct  9 02:17:24 2026'           // when the fixture's processes started, as ps says it

export class FakeFacts implements Facts {
  readonly f: FactsFile
  readonly fs: Record<string, string>
  constructor(f: FactsFile = DATA.facts, fs: Record<string, string> = DATA.files) {   // plain fields: Node loads this file too
    this.f = f
    this.fs = fs
  }

  // A copy with facts merged in, and files added, changed or (null) removed
  with(facts: Partial<FactsFile> = {}, files: Record<string, string | null> = {}): FakeFacts {
    const fs = { ...this.fs }
    for (const [path, text] of Object.entries(files)) {
      if (text === null) delete fs[path]
      else fs[path] = text
    }
    return new FakeFacts({ ...this.f, ...facts }, fs)
  }

  // A copy with one file's text changed by `change`
  edit(path: string, change: (text: string) => string): FakeFacts {
    return this.with({}, { [path]: change(this.fs[path] ?? '') })
  }

  async root(cwd: string) { return cwd }
  async head(repo: string) { return basename(repo) === this.f.repo ? this.f.head || '' : '' }
  async branches(repo: string) { return this.f.refs?.[basename(repo)] || [] }
  async local() { return this.f.local || [] }
  async defaultBranch(repo: string) { return this.f.default_branch?.[basename(repo)] || 'main' }
  async testPresent(_repo: string, _ref: string, cls: string, method: string) { return (this.f.tests || []).includes(cls + '#' + method) }
  async siblings(root: string) { return (this.f.siblings || []).map((n) => join(dirname(root), n)) }
  async keyBranches(repo: string, keys: string[]) { return (await this.branches(repo)).filter((n) => keyOf(n, keys)).sort((a, b) => Number(a > b) - Number(a < b)) }
  async gitInfo(cwd: string): Promise<[string, string]> { return this.f.git?.[cwd] || ['', ''] }
  async prsFor(repo: string, branch: string) {
    const prs = this.f.repo_prs?.[basename(repo)] ?? this.f.prs ?? {}
    return Object.entries(prs).filter(([b]) => b === branch || b.startsWith(branch + '-')).map(([b, p]) => ({ ...p, headRefName: b }) as GhPr)
  }
  async prInfo(_repo: string, pr: GhPr): Promise<Review> {
    return { ...NO_REVIEW, checks: this.f.checks?.[String(pr.number)] || [], ...this.f.reviews?.[String(pr.number)] }
  }
  async runs(_repo: string, branch: string) { return this.f.runs?.[branch] || [] }
  async read(path: string) { return this.fs[path] ?? null }
  async list(dir: string): Promise<Entry[] | null> {
    const prefix = dir.replace(/\/+$/, '') + '/'
    const out = new Map<string, boolean>()
    for (const p of Object.keys(this.fs)) {
      if (!p.startsWith(prefix)) continue
      const rest = p.slice(prefix.length)
      out.set(rest.split('/')[0]!, rest.includes('/'))
    }
    return out.size ? [...out].map(([name, isDir]) => ({ name, dir: isDir })) : null
  }
  async files(root: string) {
    const prefix = root.replace(/\/+$/, '') + '/'
    return Object.keys(this.fs).filter((p) => p.startsWith(prefix) && !p.slice(prefix.length).split('/').some((s) => s.startsWith('.'))).sort((a, b) => Number(a > b) - Number(a < b))
  }
  async exists(path: string) {
    return path in this.fs || (await this.list(path)) !== null || basename(path) in (this.f.refs || {}) || path in (this.f.git || {})
  }
  async mtime() { return this.f.now_ms || 0 }
  async sessionsDir() { const d = this.f.sessions_dir || 'nowhere'; return d.startsWith('/') ? d : join(ROOT, d) }
  async ownPid() { return this.f.own_pid ?? -1 }
  async processes(pids: number[]) {
    const { alive = [], exiting = [], starts = {} } = this.f
    return new Map(pids.filter((p) => alive.includes(p) || exiting.includes(p))
      .map((p) => [p, { start: starts[p] || STARTED, stat: exiting.includes(p) ? '?Es' : 'S+' }] as const))
  }
  async nowMs() { return this.f.now_ms || 0 }
  async config() { return '' }
  async jiraSync() { return true }
  async keyPrs(key: string) { return this.f.key_prs === null ? null : (this.f.key_prs?.[key] || []).filter((p) => namesKey(p.title + ' ' + p.headRefName, key)) }
  async pushRuns(repo: string, _branch: string) { return this.f.key_prs === null ? null : this.f.push_runs?.[repo] || [] }
  async httpCode(url: string) { return this.f.http_codes?.[url] || '' }
  async jiraSite() { return 'https://jira.example' }
  async jiraIssues(keys: string[]) {
    if (!this.f.jira) throw new JiraError('No Jira credentials.')
    return Object.entries(this.f.jira.issues || {}).filter(([k]) => keys.includes(k)).map(([, i]) => i)
  }
  async jiraProbe(keys: string[], parent: string) {
    if (!this.f.jira) throw new JiraError('No Jira credentials.')
    const wanted = [...keys, ...(this.f.jira.children?.[parent] || [])]
    return Object.fromEntries(Object.entries(this.f.jira.issues || {}).filter(([k]) => wanted.includes(k)).map(([k, i]) => [k, i.updated]))
  }
  async jiraEvents(key: string) { return this.f.jira?.events?.[key] || [] }
}
