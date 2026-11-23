// The engine as the mod meets it. The mod asks one program, `~/.local/bin/ticketboard`, through process.run; here the
// TypeScript reader answers for it, on a FakeFacts: its git, gh, find and the rest, its files, Jira over http and its
// variables are answered from the fixture, so a mounted pane shows the board the reader reads from it. The reader's own
// runs go into `runs` and what it writes (the gh cache) into `written`, as the program's would be seen.
// `world.fake` may be swapped mid-test (a story's files gone).
import type { On } from 'claude-code'
import type { Entry, JiraEvent } from '../hooks/reader/facts.ts'
import { build, jiraOnly } from '../hooks/reader/build.ts'
import { stampsDiffer, stampsOf } from '../hooks/reader/jira.ts'
import { probe } from '../hooks/reader/locate.ts'
import { makeFacts, type Io, type Ran } from '../hooks/reader/real.ts'
import { basename, dirname } from '../hooks/reader/words.ts'
import type { Jira } from '../hooks/model.ts'
import { message } from '../hooks/text.ts'
import { CWD, FakeFacts, TICKETS } from './fakefacts.ts'

export const HOME = '/home/dev'
export const BIN = HOME + '/.local/bin/ticketboard'
export const CREDENTIALS = HOME + '/.config/jira/credentials'
export type World = {
  fake: FakeFacts
  written: Map<string, { text: string; mtimeMs: number }>
  hold?: { run?: Promise<void>; http?: Promise<void> }   // the reader's or Jira's answers wait until the test lets go
  synced: string[]                                       // the stories whose exports the program saved, in order
  syncFails?: boolean                                    // that save fails
  fetched?: string[]                                     // the URLs asked over http
  fails?: Record<string, string>                         // a word the program fails: exit 1, this line first on stderr
  gone?: boolean                                         // there is no program on the machine: running it cannot start
}

type Stamps = Record<string, string>

const ran = (stdout: string, code = 0): Ran => ({ code, stdout, stderr: code ? 'no' : '' })
const after = (argv: readonly string[], flag: string) => argv[argv.indexOf(flag) + 1] || ''
const author = (who: string) => (who === 'you' ? { accountId: 'me', displayName: 'Me' } : { accountId: 'u-' + who, displayName: who })

// The probe's times without the card's linked tickets: a new subtask (not on the card yet) still counts as the story's.
// As jirasync.rs `own_stamps`
export function ownStamps(card: Jira, stamps: Stamps): Stamps {
  const linked = new Set(card.tickets.filter((t) => t.rel === 'linked').map((t) => t.key))
  return Object.fromEntries(Object.entries(stamps).filter(([k]) => !linked.has(k)))
}

// A save is due when the times differ from the last save, and from the last try. As jirasync.rs `sync_due`
export const syncDue = (kept: Stamps, tried: Stamps | null, own: Stamps) => stampsDiffer(kept, own) && stampsDiffer(tried ?? {}, own)

export function answerFrom(on: On, world: World, runs: string[][], now: () => number) {
  const f = () => world.fake
  // Claude Code's session files, where the fixture keeps them
  const sessions = async (p: string) => (p.startsWith(HOME + '/.claude/sessions') ? (await f().sessionsDir()) + p.slice((HOME + '/.claude/sessions').length) : p)
  const isRepo = (p: string) => basename(p) in (f().f.refs || {}) || p in (f().f.git || {}) || (f().f.siblings || []).includes(basename(p))

  // git, gh, find, ps and the rest, as a program's answer
  async function runBody(argv: readonly string[], cwd: string): Promise<Ran> {
    const [cmd, ...rest] = argv
    if (cmd === 'git') {
      if (rest[0] === 'rev-parse' && rest[1] === '--show-toplevel') return ran(cwd + '\n')
      if (rest[0] === 'rev-parse' && rest[1] === '--abbrev-ref') return ran((basename(cwd) === f().f.repo ? f().f.head : f().f.git?.[cwd]?.[1] || '') + '\n')
      if (rest[0] === 'for-each-ref' && rest.includes('--format=%(refname)')) return ran((await f().branches(cwd)).map((n) => 'refs/heads/' + n).join('\n'))
      if (rest[0] === 'for-each-ref') return ran((await f().local()).join('\n'))
      if (rest[0] === 'symbolic-ref') return ran('origin/' + (await f().defaultBranch(cwd)) + '\n')
      if (rest[0] === 'remote') return f().f.git?.[cwd] ? ran('git@github.example:acme/' + f().f.git![cwd]![0] + '.git\n') : ran('', 2)
      return ran('', 1)
    }
    if (cmd === 'gh') {
      if (rest[0] === 'pr') return ran(JSON.stringify(await f().prsFor(cwd, after(argv, '--search').replace(/^head:/, ''))))
      if (rest[0] === 'run' && argv.includes('-R')) {
        const found = await f().pushRuns(after(argv, '-R'), after(argv, '--branch'))
        return found ? ran(JSON.stringify(found)) : ran('', 1)
      }
      if (rest[0] === 'run') return ran(JSON.stringify(await f().runs(cwd, after(argv, '--branch'))))
      const q = argv.find((a) => a.startsWith('q='))
      if (rest[0] === 'api' && q) {                 // a search by key: q="ABC-200" type:pr
        if (f().f.key_prs === null) return ran('', 1)
        return ran(JSON.stringify({ data: { search: { nodes: f().f.key_prs?.[/"([^"]+)"/.exec(q)![1]!] || [] } } }))   // as found: any mention
      }
      if (rest[0] === 'api') {
        const n = Number(argv.find((a) => a.startsWith('number='))!.slice(7))
        const rv = await f().prInfo(cwd, { number: n } as never)
        const checks = rv.checks.map((c) => ({ __typename: 'CheckRun', name: c.name, isRequired: Boolean(c.required), detailsUrl: c.url,
          status: c.bucket === 'pending' ? 'IN_PROGRESS' : 'COMPLETED', conclusion: { pass: 'SUCCESS', fail: 'FAILURE', cancel: 'CANCELLED', skipping: 'SKIPPED' }[c.bucket] || null }))
        const reviews = [...Array(rv.approvals).fill('APPROVED'), ...Array(rv.changes).fill('CHANGES_REQUESTED')].map((state) => ({ state, author: { login: 'rev' } }))
        const threads = Array.from({ length: rv.threads }, (_, i) => ({ isResolved: false, comments: { nodes: [{ author: { login: i < rv.comments ? 'rev' : 'dev-one' } }] } }))
        return ran(JSON.stringify({ data: { repository: { pullRequest: { author: { login: 'dev-one' }, reviewDecision: rv.decision,
          latestOpinionatedReviews: { nodes: reviews }, reviewThreads: { nodes: threads }, commits: { nodes: [{ commit: { oid: rv.head, statusCheckRollup: { contexts: { nodes: checks } } } }] },
          ...f().f.pulls?.[String(n)] } } } }))
      }
      return ran('', 1)
    }
    if (cmd === 'curl') {                           // -w %{http_code}: 000 and a failure when nothing answers
      const code = await f().httpCode(argv.at(-1)!)
      return code ? ran(code) : ran('000', 28)
    }
    if (cmd === 'find' && argv.includes('-prune')) return ran((await f().files(argv[1]!)).join('\n'))
    if (cmd === 'find') {                           // every repo's loose refs, from its .git folder
      const repos = [...new Set(argv.slice(1, argv.indexOf('-type')).map((p) => p.replace(/\/\.git\/.*$/, '')))]
      const lines = await Promise.all(repos.map(async (repo) => (await f().branches(repo)).map((n) => repo + '/.git/refs/heads/' + n)))
      return ran(lines.flat().join('\n'))
    }
    if (cmd === '/bin/sh') return ran(String(await f().ownPid()) + '\n')
    if (cmd === '/usr/bin/env' && argv[2] === '/bin/ps') {   // ps -o pid=,lstart=,stat= -p a,b: as the fake says
      const found = await f().processes((argv[6] || '').split(',').map(Number))
      return ran([...found].map(([p, x]) => `${String(p).padStart(5)} ${x.start}     ${x.stat}`).join('\n'))
    }
    if (cmd === 'mkdir' || cmd === '/usr/bin/open') return ran('')
    return ran('', 127)
  }

  const readText = async (path: string): Promise<string | null> => {
    const at = await sessions(path)
    return world.written.get(at)?.text ?? f().fs[at] ??
      (path === CREDENTIALS && f().f.jira ? 'JIRA_SITE=https://jira.example\nJIRA_EMAIL=dev@example.com\nJIRA_TOKEN=t\n' : null)
  }
  const listDir = async (path: string): Promise<Entry[] | null> =>
    path === dirname(CWD) ? (f().f.siblings || []).map((name) => ({ name, dir: true })) : f().list(await sessions(path))
  const statPath = async (path: string) => {
    const w = world.written.get(path)
    if (w) return { mtimeMs: w.mtimeMs, dir: false }
    if (path in f().fs) return { mtimeMs: await f().mtime(), dir: false }
    const dir = (await f().list(path)) !== null || isRepo(path) || (path.endsWith('/.git') && isRepo(path.slice(0, -5)))
    return dir ? { mtimeMs: 0, dir: true } : null
  }
  async function fetchBody(address: string) {
    const url = new URL(address)
    const json = (value: unknown, status = 200) => ({ status, text: JSON.stringify(value) })
    if (!f().f.jira) return json({ errorMessages: ['no'] }, 401)
    if (url.pathname.endsWith('/myself')) return json({ accountId: 'me' })
    if (url.pathname.endsWith('/search/jql')) {
      const jql = url.searchParams.get('jql') || ''
      const open = jql.indexOf('('), close = jql.indexOf(')', open)
      const keys = (open >= 0 && close > open ? jql.slice(open + 1, close) : '').split(',')
      const parent = /parent = (\S+)/.exec(jql)?.[1]
      if (parent) keys.push(...(f().f.jira?.children?.[parent] || []))        // the probe: the card's keys or the story's children
      return json({ issues: (await f().jiraIssues(keys)).map((i) => ({ key: i.key, fields: { summary: i.summary, issuetype: { name: i.type }, status: { name: i.status },
        assignee: i.assignee ? author(i.assignee) : null, updated: i.updated,
        issuelinks: i.links.map((k) => ({ type: { outward: i.how?.[k] || 'relates to', inward: i.how?.[k] || 'relates to' }, outwardIssue: { key: k } })) } })) })
    }
    const key = /\/issue\/([^/]+)\//.exec(url.pathname)?.[1] || ''
    const events: JiraEvent[] = await f().jiraEvents(key)
    if (url.pathname.endsWith('/changelog')) {
      return json({ isLast: true, values: events.filter((x) => x.kind === 'change').map((x) => ({ created: x.at, author: author(x.who),
        items: [{ field: x.field, fromString: x.from, toString: x.to === 'you' ? 'Me' : x.to, to: x.to === 'you' ? 'me' : undefined }] })) })
    }
    return json({ comments: events.filter((x) => x.kind === 'comment').map((x, i) => ({ created: x.at, author: author(x.who), body: x.what, id: String(i) })) })
  }

  // The reader's way out, as the mod's used to be: its runs and writes are seen by the tests
  const io: Io = {
    async run(argv, cwd) {
      runs.push([...argv])
      if (world.hold?.run) await world.hold.run
      return runBody(argv, cwd || CWD)
    },
    read: readText,
    async write(path, text) { world.written.set(path, { text, mtimeMs: now() }) },
    list: listDir,
    stat: statPath,
    async fetch(url) {
      world.fetched?.push(url)
      if (world.hold?.http) await world.hold.http
      return fetchBody(url)
    },
    vars: async () => ({ HOME, TMPDIR: '/tmp', JIRA_CREDENTIALS: '', CLAUDE_CONFIG_DIR: '' }),
    now: async () => now(),
  }

  // jirasync.rs `probed`, line for line: Jira's times now, a save when one is due, and whether the card must be read again
  async function jiraProbe(folder: string, ask: { card: Jira; stamps: Stamps | null; kept: Stamps | null; tried: Stamps | null }) {
    const story = ask.card.tickets.find((t) => t.rel === 'story')
    if (!story) throw new Error('usage')
    const facts = makeFacts(io)
    let seen: Stamps
    try {
      seen = await facts.jiraProbe(ask.card.tickets.map((t) => t.key), story.key)
    } catch (why) {
      return { ok: false, why: message(why) }
    }
    const own = ownStamps(ask.card, seen)
    const kept = ask.kept ?? ownStamps(ask.card, stampsOf(ask.card))
    if (!syncDue(kept, ask.tried, own)) return { ok: true, seen, own, sync: 'none', changed: stampsDiffer(ask.stamps ?? stampsOf(ask.card), seen) }
    world.synced.push(story.key)
    return { ok: true, seen, own, sync: world.syncFails ? 'failed' : 'saved', changed: true }
  }

  // `ticketboard <word> <folder> [<ask>]`: one JSON line, exit 0; a failure says its line on stderr, exit 1
  async function program(argv: readonly string[]): Promise<Ran> {
    const [, word = '', folder = '', text] = argv
    if (world.fails?.[word]) return { code: 1, stdout: '', stderr: world.fails[word] + '\nthe lines after the first say more\n' }
    const ask = text ? JSON.parse(text) : {}
    const facts = makeFacts(io, ask.fresh, ask.keep_s)
    try {
      if (word === 'probe') return ran(JSON.stringify(await probe(facts, folder, TICKETS)) + '\n')
      if (word === 'board') {
        const data = await build(facts, { cwd: folder, key: ask.key, tickets: TICKETS, state: '', jiraSeen: ask.seen, planned: ask.planned })
        return ran(JSON.stringify(data) + '\n')
      }
      if (word === 'jira') return ran(JSON.stringify(await jiraOnly(facts, folder, ask.key, TICKETS, ask.seen)) + '\n')
      if (word === 'jira-probe') return ran(JSON.stringify(await jiraProbe(folder, ask)) + '\n')
      return { code: 2, stdout: '', stderr: 'ticketboard probe <folder> | jira <folder> <ask> | jira-probe <folder> <ask> | board <folder> <ask>' }
    } catch (err) {
      return { code: 1, stdout: '', stderr: message(err) }
    }
  }

  on('process.run', async ($, e) => {
    const argv = [...e.argv]
    runs.push(argv)
    if (argv[0] === BIN && world.gone) throw new Error('spawn ' + BIN + ' ENOENT')   // as process.run rejects when a command cannot start
    const r = argv[0] === BIN ? await program(argv) : await runBody(argv, e.init?.cwd || CWD)
    return { value: { exitCode: r.code, stdout: r.stdout, stderr: r.stderr, isStdoutTruncated: false, isStderrTruncated: false } } as never
  })
  on('env.get', ($, e) => ({ value: { HOME, TMPDIR: '/tmp' }[e.name] }) as never)
  return program                                  // for a test that asks the program itself (program.test.ts)
}
