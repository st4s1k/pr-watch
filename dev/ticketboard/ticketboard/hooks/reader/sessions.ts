// This Mac's other Claude sessions (the Sessions card), the stories of this repo's local branches (the Stories view),
// and the Slack thread links in a story's notes.
import type { Session, SlackLink, StoryRow } from '../model.ts'
import type { Facts } from './facts.ts'
import { has, readXml, storyIndex, type Tickets } from './tickets.ts'
import { basename, CLOSED, escapeRe, isKey, join, keysIn, plain, pool, repoPart, trimChars } from './words.ts'

type Me = { name: string; sessionId: string } | null

const MONTHS = ['Jan', 'Feb', 'Mar', 'Apr', 'May', 'Jun', 'Jul', 'Aug', 'Sep', 'Oct', 'Nov', 'Dec']
// A process start as ps says it in the C locale ("Fri Oct  9 02:17:24 2026"), as ms read as UTC whatever its zone; null
// when it is not one. Pure.
export function psTime(text: unknown): number | null {
  const m = /^\w{3} (\w{3}) (\d+) (\d+):(\d+):(\d+) (\d{4})$/.exec(String(text || '').trim().split(/\s+/).join(' '))
  const mon = m ? MONTHS.indexOf(m[1]!) : -1
  return m && mon >= 0 ? Date.UTC(Number(m[6]), mon, Number(m[2]), Number(m[3]), Number(m[4]), Number(m[5])) : null
}

// Whether a session file's process runs now (one rule with PR Watch's bin/health/sessionlist.py and the dev board,
// agreed with pr-watch-dev 2026-10-10): it is there, not stuck exiting (ps's E: a closed IntelliJ terminal tab leaves
// it so, never reaped, and kill -0 still answers: 16 of 22 on the Sessions card) nor a zombie, and it is the process
// the file was written by. The file keeps its start in another zone (procStart, UTC), so two starts a whole number of
// quarter hours apart, within a day, are one; a reused pid started at another time. Pure.
export function runs(file: { procStart?: unknown }, proc: { start: string; stat: string } | undefined): boolean {
  if (!proc || /E|^Z/.test(proc.stat)) return false
  const kept = psTime(file.procStart)
  const now = psTime(proc.start)
  if (kept === null || now === null) return true
  const apart = Math.abs(kept - now) / 1000
  return apart % 900 === 0 && apart <= 26 * 3600
}

// Live sessions sharing a name get what tells them apart: their folder's part ("BIL-013 · billing"), and with the
// folder shared too, when each opened ("BIL-013 · opened 02:17"). Pure, but for the clock's zone.
export function told<T extends { name: string; cwd?: string; started?: number }>(list: T[]): T[] {
  const two = (n: number) => String(n).padStart(2, '0')
  return list.map((s) => {
    const same = list.filter((x) => x.name === s.name)
    if (same.length < 2) return s
    const folder = basename(s.cwd || '')
    const folders = [...new Set(same.map((x) => basename(x.cwd || '')))]
    const opened = new Date(s.started || 0)
    const parts = [s.name, ...(folders.length > 1 ? [repoPart(folder, folders)] : []),
      ...(same.filter((x) => basename(x.cwd || '') === folder).length > 1 ? [`opened ${two(opened.getHours())}:${two(opened.getMinutes())}`] : [])]
    return { ...s, name: parts.join(' · ') }
  })
}

// The other Claude sessions on this Mac, from Claude Code's session files: live ones only (runs()), not headless ones,
// not PR Watch's own (named "review …", or in its state folder). Each with its repo, branch, busy or idle and since
// when, a name that repeats told apart (told()); this story's repos first, then the latest active. And this session's
// own name and id, and how many sessions of closed terminals were left out (stuck exiting: the card says so).
export async function listSessions(facts: Facts, state: string, storyRepos: Set<string>): Promise<[Session[], Me, number]> {
  const dir = await facts.sessionsDir()
  const files = ((await facts.list(dir)) || []).filter((e) => !e.dir && e.name.endsWith('.json')).map((e) => e.name).sort((a, b) => Number(a > b) - Number(a < b))
  const ownPid = await facts.ownPid()
  const now = await facts.nowMs()
  let me: Me = null
  // The files first, then each folder's repo and branch, several at a time
  const read: Record<string, any>[] = []                     // session files, read defensively
  for (const f of files) {
    try {
      const s = JSON.parse((await facts.read(join(dir, f))) || '')
      if (s && Number.isInteger(s.pid)) read.push(s)
    } catch {
      // not a session file
    }
  }
  const procs = await facts.processes(read.map((s) => s.pid))
  const theirs = (s: Record<string, any>) => s.entrypoint === 'sdk-cli' || (s.kind || 'interactive') !== 'interactive' ||
    String(s.name || '').startsWith('review ') || Boolean(state && (String(s.cwd || '').replace(/\/+$/, '') + '/').startsWith(state.replace(/\/+$/, '') + '/'))
  const others: Record<string, any>[] = []
  for (const s of read.filter((x) => runs(x, procs.get(x.pid)))) {
    if (s.pid === ownPid) me = { name: s.name || '', sessionId: s.sessionId || '' }
    else if (!theirs(s)) others.push(s)
  }
  const closed = read.filter((s) => s.pid !== ownPid && !theirs(s) && /E|^Z/.test(procs.get(s.pid)?.stat || '')).length
  const out = await pool(others, 6, async (s) => {
    const [repo, branch] = await facts.gitInfo(s.cwd || '')
    const since = s.statusUpdatedAt || s.updatedAt || 0
    return { name: s.name || '', sessionId: s.sessionId || '', pid: s.pid, cwd: s.cwd || '', repo, branch, status: s.status || '',
      for_s: Math.max(0, Math.floor((now - since) / 1000)), socket: s.messagingSocketPath || '', started: s.startedAt || 0,
      updated: s.updatedAt || 0, story: Boolean(repo) && [...storyRepos].some((r) => repo === r || r.endsWith('-' + repo) || repo.endsWith('-' + r)) }
  })
  // A resumed session leaves its old file behind, sometimes with that process still alive: never this session under
  // another pid, and one entry per session, the one updated last, else started last (as PR Watch's fresher())
  const mine = me?.sessionId
  const later = (a: (typeof out)[number], b: (typeof out)[number]) => a.updated - b.updated || a.started - b.started
  const newest = new Map<string, (typeof out)[number]>()
  for (const e of out) {
    const n = newest.get(e.sessionId)
    if (e.sessionId && e.sessionId !== mine && (!n || later(e, n) > 0)) newest.set(e.sessionId, e)
  }
  const kept = told(out.filter((e) => !e.sessionId || (e.sessionId !== mine && newest.get(e.sessionId) === e)))
    .map(({ started: _, updated: __, ...e }) => e)
  kept.sort((a, b) => Number(!a.story) - Number(!b.story) || (a.for_s || 0) - (b.for_s || 0))
  return [kept, me, closed]
}

// The stories of this repo's local branches, for the board's Stories view: each branch's key leads to its story folder,
// one row per story with its branches; the story shown is listed too when no branch has it. A session whose name
// carries the story's key, a subtask's key or its code (BIL-013) is on that story; any other one is on the story of its
// checked-out branch. The checked-out branch's story first, then by the newest commit; closed ones after. Returns the
// rows and the branches with no story folder.
export async function storyList(facts: Facts, tickets: Tickets, service: string, head: string, shown: string, local: string[],
  sessions: Session[]): Promise<[StoryRow[], string[]]> {
  const headKeys = new Set(keysIn(head))
  const index = storyIndex(tickets)
  const folders = new Map<string, string[]>()
  const nofolder: string[] = []
  for (const b of local) {
    const keys = keysIn(b)
    if (!keys.length) continue
    const folder = keys.map((k) => index.get(k)).find(Boolean)
    if (folder) folders.set(folder, [...(folders.get(folder) || []), b])
    else nofolder.push(b)
  }
  if (shown && index.has(shown) && !folders.has(index.get(shown)!)) folders.set(index.get(shown)!, [])
  // This service's other stories, with no local branch: to start one from the board (an epic's folder is no story)
  for (const folder of new Set(index.values())) {
    if (folder.startsWith(tickets.root + '/' + service + '/') && !folders.has(folder) && has(tickets, folder, basename(folder) + '.xml')) folders.set(folder, [])
  }
  type Row = StoryRow & { keys: Set<string>; names: Set<string>; rank: number }
  const out: Row[] = []
  let rank = 0
  for (const [folder, branches] of folders) {
    const name = basename(folder)
    const files = tickets.files.get(folder) || []
    const x = has(tickets, folder, name + '.xml') ? readXml(await facts.read(join(folder, name + '.xml'))) : null
    const h1 = has(tickets, folder, 'WORK.md') ? ((await facts.read(join(folder, 'WORK.md'))) || '').split(/\r?\n/).find((l) => l.startsWith('# '))?.slice(2).trim() || '' : ''
    const key = isKey(name) ? name : keysIn(h1)[0] || name
    const title = plain(x?.summary || '') || plain(h1.replace(/^[A-Z][A-Z0-9]+-\d+\s*[—–-]\s*/, ''))
    const code = /^([A-Z][A-Z0-9]*-\d+):/.exec(title)?.[1] || ''
    const keys = new Set([key, ...(x?.subtasks || []), ...files.filter((f) => f.endsWith('.xml') && isKey(f.slice(0, -4))).map((f) => f.slice(0, -4))])
    const status = x?.status || ''
    if (!branches.length && key !== shown && (x?.type || '').toLowerCase() === 'epic') continue
    out.push({ key, title, status, kind: (x?.type || '').toLowerCase(), subtasks: (x?.subtasks || []).length, branches, sessions: [],
      this: [...keys].some((k) => headKeys.has(k)), shown: key === shown, closed: CLOSED.has(status.toLowerCase()),
      keys, names: new Set([...keys, ...(code ? [code] : [])]), rank: branches.length ? rank : local.length })
    rank += 1
  }
  // Sessions: by name first (several sessions share one folder, so one branch), else by their branch
  const says = (text: string, k: string) => new RegExp('(?<![\\w-])' + escapeRe(k) + '(?!\\d)').test(text || '')
  for (const sess of sessions) {
    const named = out.filter((r) => [...r.names].some((k) => says(sess.name, k)))
    const on = named.length ? named : out.filter((r) => sess.repo === service && keysIn(sess.branch || '').some((k) => r.keys.has(k)))
    for (const r of on) if (!r.sessions.includes(sess.name)) r.sessions.push(sess.name)
  }
  const last = (key: string) => Number((key.match(/\d+/g) || ['0']).at(-1))
  out.sort((a, b) => Number(a.closed) - Number(b.closed) || Number(!a.this) - Number(!b.this) || a.rank - b.rank || last(b.key) - last(a.key))
  return [out.map(({ keys: _, names: __, rank: ___, ...r }) => r), nofolder]
}

const SLACK = /https:\/\/[\w.-]+\.slack\.com\/archives\/[A-Z0-9]+\/p\d+(?:\?[^\s)>\]`]*)?/g

// Slack thread links in the story folder's notes (WORK.md, SLACK-*.md, JIRA-*.md), each with its file and the words
// around it. No Slack access: the links only.
export async function slackLinks(facts: Facts, folder: string): Promise<SlackLink[]> {
  const out: SlackLink[] = []
  const seen = new Set<string>()
  const files = ((await facts.list(folder)) || []).map((e) => e.name).filter((f) => f === 'WORK.md' || /^(SLACK|JIRA)-.*\.md$/.test(f)).sort((a, b) => Number(a > b) - Number(a < b))
  for (const f of files) {
    const text = await facts.read(join(folder, f))
    for (const line of (text || '').split(/\r?\n/)) {
      for (const url of line.match(SLACK) || []) {
        if (seen.has(url)) continue
        seen.add(url)
        const words = trimChars(plain(line.split(url).join('').replace(/\[([^\]]*)\]\([^)]*\)/g, '$1')), ' -*:()[]<>')
        out.push({ url, file: f, what: words.slice(0, 80) })
      }
    }
  }
  return out
}
