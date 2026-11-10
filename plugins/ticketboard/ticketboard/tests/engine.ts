// The engine as the mod's reader meets it, answered from a FakeFacts: git, gh, find and the rest through
// process.run, the files through fs, Jira over http.fetch, the variables through env.get. So a mounted pane shows the
// board the reader reads from the fixture, through the mod's own Io (hooks/facts.ts) and Facts (reader/real.ts).
// `world.fake` may be swapped mid-test (a story's files gone); what the mod writes (the gh cache) is kept in `written`.
import type { On } from 'claude-code'
import type { JiraEvent } from '../hooks/reader/facts.ts'
import { basename, dirname } from '../hooks/reader/words.ts'
import { CWD, FakeFacts, TICKETS } from './fakefacts.ts'

export const HOME = '/home/dev'
export const CREDENTIALS = HOME + '/.config/jira/credentials'
export type World = {
  fake: FakeFacts
  state?: string                                    // pr-watch's state folder, as `prw config` says it
  written: Map<string, { text: string; mtimeMs: number }>
  hold?: { run?: Promise<void>; http?: Promise<void> }   // the reader's or Jira's answers wait until the test lets go
  syncFails?: boolean                                    // `prw jira sync` exits 1
  fetched?: string[]                                     // the URLs asked over http.fetch
}

const ran = (stdout: string, exitCode = 0) => ({ value: { exitCode, stdout, stderr: exitCode ? 'no' : '', isStdoutTruncated: false, isStderrTruncated: false } }) as never
const deny = (why: string) => ({ deny: why }) as never
const after = (argv: readonly string[], flag: string) => argv[argv.indexOf(flag) + 1] || ''
const author = (who: string) => (who === 'you' ? { accountId: 'me', displayName: 'Me' } : { accountId: 'u-' + who, displayName: who })

export function answerFrom(on: On, world: World, runs: string[][], now: () => number) {
  const f = () => world.fake
  // Claude Code's session files, where the fixture keeps them
  const sessions = async (p: string) => (p.startsWith(HOME + '/.claude/sessions') ? (await f().sessionsDir()) + p.slice((HOME + '/.claude/sessions').length) : p)
  const isRepo = (p: string) => basename(p) in (f().f.refs || {}) || p in (f().f.git || {}) || (f().f.siblings || []).includes(basename(p))

  on('process.run', async ($, e) => {
    const argv = [...e.argv]
    runs.push(argv)
    if (world.hold?.run) await world.hold.run
    const cwd = e.init?.cwd || CWD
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
    if (cmd === HOME + '/.local/bin/prw' && argv[1] === 'jira' && argv[2] === 'sync') return ran('', world.syncFails ? 1 : 0)
    if (cmd === HOME + '/.local/bin/prw' && argv[1] === 'config') {
      const value = { tickets_dir: TICKETS, state_dir: world.state || '' }[argv[2] || ''] || ''
      return value ? ran(value + '\n') : ran('', 1)
    }
    if (cmd === '/bin/mv') {
      const w = world.written.get(argv[2]!)
      if (w) world.written.set(argv[3]!, w), world.written.delete(argv[2]!)
      return ran('')
    }
    if (cmd === 'mkdir' || cmd === '/usr/bin/open') return ran('')
    return ran('', 127)
  })

  on('fs.read', async ($, e) => {
    const path = await sessions(e.path)
    const text = world.written.get(path)?.text ?? f().fs[path] ??
      (e.path === CREDENTIALS && f().f.jira ? 'JIRA_SITE=https://jira.example\nJIRA_EMAIL=dev@example.com\nJIRA_TOKEN=t\n' : null)
    return text === null ? deny('no file ' + path) : { value: text } as never
  })
  on('fs.write', ($, e) => {
    world.written.set(e.path, { text: e.text, mtimeMs: now() })
    return { value: undefined } as never
  })
  on('fs.list', async ($, e) => {
    const entries = e.path === dirname(CWD) ? (f().f.siblings || []).map((name) => ({ name, dir: true })) : await f().list(await sessions(e.path))
    return entries ? { value: entries.map((x) => ({ name: x.name, kind: x.dir ? 'dir' : 'file', size: 0, mtimeMs: 0, isLink: false })) } as never : deny('no folder')
  })
  on('fs.stat', async ($, e) => {
    const w = world.written.get(e.path)
    if (w) return { value: { kind: 'file', size: 0, mtimeMs: w.mtimeMs, isLink: false } } as never
    if (e.path in f().fs) return { value: { kind: 'file', size: 0, mtimeMs: await f().mtime(), isLink: false } } as never
    const dir = (await f().list(e.path)) !== null || isRepo(e.path) || (e.path.endsWith('/.git') && isRepo(e.path.slice(0, -5)))
    return dir ? { value: { kind: 'dir', size: 0, mtimeMs: 0, isLink: false } } as never : deny('nothing at ' + e.path)
  })
  on('env.get', ($, e) => ({ value: { HOME, TMPDIR: '/tmp' }[e.name] }) as never)
  on('http.fetch', async ($, e) => {
    const url = new URL(e.url)
    world.fetched?.push(e.url)
    if (world.hold?.http) await world.hold.http
    const json = (value: unknown, status = 200) => ({ value: { status, ok: status < 400, headers: {}, text: JSON.stringify(value) } }) as never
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
  })
}
