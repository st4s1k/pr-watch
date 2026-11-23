// One subtask row: a subtask in one repo, its steps 7–11 and Merged (ticket-workflow) from facts: the branch exists,
// WORK.md's boxes, a draft folder, the PRs and their CI and reviews; its state in a few words, and what is next.
import type { Pr, Step, StepState, Subtask, Tone } from '../model.ts'
import { ciSummary, NO_REVIEW, prStatus, severity, withNumber, type Ci } from './ci.ts'
import type { Facts, GhPr, Review, Run } from './facts.ts'
import { followed, hostRepo, prState } from './linked.ts'
import { acNumbers, type TodoBlock, type Work } from './work.ts'
import { basename, branchStem, firstClause, join, keyOf, plain, STEPS, type StepName } from './words.ts'

export type ReadSubtask = Subtask & { acs: { n: number; box: boolean | null; text: string }[] }
export type Part = { id: string; name: string; home: boolean }
export type Job = {
  key: string; title: string; where: string; repo: string | null; current: boolean; active: boolean
  todo: Partial<TodoBlock> | null; part: Part | null
  closed?: boolean                             // its Jira export says closed (Closed, Done, Resolved, Won't do)
}

const KIND: [string, RegExp][] = [['verify', /full reactor|reactor|\bverify|BUILD SUCCESS|checkstyle/i],
  ['hand', /\bstage\b|\bstaged\b|hand over|PR text|\bpush\b|\bcommit\b/i], ['tests', /\btests?\b|\bAC \d|IT helper|undo check/i]]
export const kind = (text: string) => KIND.find(([, rx]) => rx.test(text))?.[0] || 'code'

// What a subtask waits on, from its own Todo block: a PR to merge, a version to be released
export function waitsFor(todo: Partial<TodoBlock> | null) {
  const text = todo?.text || ''
  const pr = /only after ((?:[\w.-]+ )?#\d+) merges/.exec(text)               // "platform #358": a PR in another repo
  const version = /→\s*`?(\d+\.\d+\.\d+)`?\s+once released/.exec(text) || /needs\s+`?(\d+\.\d+\.\d+)/.exec(text)
  const parts = [...(pr ? [pr[1] + ' to merge'] : []), ...(version ? ['the ' + version[1] + ' release'] : [])]
  return { pr: pr ? pr[1]! : '', version: version ? version[1]! : '', text: parts.join(', then ') }
}

export function testsFact(notes: string): string {
  const m = /(full (?:reactor run|build) green[^:]*:\s*\d+ tests)/.exec(notes)
  if (m) return plain(m[1]!)
  const n = /module tests green:[^\n]*/.exec(notes)
  return n ? plain(n[0]).slice(0, 60) : ''
}

export const stackPr = (work: Work | null, branch: string) => {
  const m = new RegExp('#(\\d+)\\s+`?' + branch.replace(/[.*+?^${}()|[\]\\]/g, '\\$&') + '`?').exec(work?.stack || '')
  return m ? '#' + m[1] : ''
}

type Follow = GhPr & { ci: Ci | null; status: [string, Tone, string] }

export async function subtask(facts: Facts, job: Job, work: Work | null, folder: string, head: string): Promise<ReadSubtask> {
  const { key, part, repo } = job
  const home = !part || part.home
  const todo: Partial<TodoBlock> = job.todo === null ? (work?.todo[key] || {}) : job.todo
  const items = (todo.items || []).filter((i) => !/^AC \d/.test(i.text))
  const acs = (todo.items || []).filter((i) => /^AC \d/.test(i.text))
  const notes = (home ? work?.progress[key] || '' : '') + '\n' + (todo.text || '')
  const names = repo ? await facts.branches(repo) : []
  // The subtask's branches here: feature/KEY and feature/KEY-<suffix>, or another stem carrying the key. Every PR of
  // each stem, open or merged; a closed one that never merged is left out.
  const ours = names.filter((n) => keyOf(n, [key]))
  const stems = ['feature/' + key, ...[...new Set(ours.map((n) => branchStem(n, key)))].filter((s) => s !== 'feature/' + key).sort((a, b) => Number(a > b) - Number(a < b))]
  const byNumber = new Map<number, GhPr>()
  for (const stem of repo ? stems : []) for (const p of await facts.prsFor(repo!, stem)) byNumber.set(p.number, p)
  const found = [...byNumber.values()].filter((p) => p.state === 'OPEN' || p.state === 'MERGED').sort((a, b) => a.number - b.number)
  // Its own branch: a stem that exists or had a PR (feature/KEY first), else the first PR's, else the oldest branch
  const heads = new Set([...ours, ...found.map((p) => p.headRefName)])
  const branch = stems.find((b) => heads.has(b)) || (found.length ? found[0]!.headRefName : ours.at(-1) || 'feature/' + key)
  const hasBranch = names.includes(branch)
  const mains = found.filter((p) => p.headRefName === branch)
  const pr = mains.length ? mains.reduce((a, b) => ((b.state === 'OPEN') > (a.state === 'OPEN') || ((b.state === 'OPEN') === (a.state === 'OPEN') && b.number > a.number) ? b : a)) : null
  const merged = pr?.state === 'MERGED'
  const others = found.filter((p) => p !== pr)
  const info = new Map<number, Review>()
  for (const p of found) if (p.state === 'OPEN') info.set(p.number, await facts.prInfo(repo!, p))
  const follows: Follow[] = []
  for (const p of others.filter((x) => x.state === 'OPEN')) {
    const ci = ciSummary(info.get(p.number)!.checks, await facts.runs(repo!, p.headRefName), p)
    follows.push({ ...p, ci, status: prStatus('OPEN', ci, info.get(p.number)!) })
  }
  const worst = follows.length ? follows.reduce((a, b) => (severity(b.status[0]) < severity(a.status[0]) ? b : a)) : null
  const follow = follows.find((f) => f.headRefName === head) || worst
  const nums = follows.map((f) => '#' + f.number).join(', ')
  const mainOpen = pr?.state === 'OPEN'
  // Closed in Jira with no PR of its own open: finished, every step done, whatever made it so (a bug fixed under other
  // tickets' PRs: ABC-4655, the board said 0/6)
  const closed = Boolean(job.closed) && !merged && !mainOpen && !follows.length
  // The steps and the row's CI are the subtask's own PR's; a follow-up's CI shows only on its own PR line
  const mainCi = mainOpen ? ciSummary(info.get(pr!.number)!.checks, await facts.runs(repo!, branch), pr) : null
  const mainStatus = mainOpen ? prStatus('OPEN', mainCi, info.get(pr!.number)!) : null
  const live: GhPr | null = mainOpen ? pr : follow
  const cis = new Map<number, Ci | null>(follows.map((f) => [f.number, f.ci]))
  // A merged PR's deploy run (checknews.ts tells it): its repo's push runs on its base, asked once for each, while it is followed
  const now = await facts.nowMs()
  const pushes = new Map<string, Run[] | null>()
  for (const p of found.filter((x) => followed(x, now) && hostRepo(x.url || ''))) {
    const at = hostRepo(p.url) + ' ' + p.baseRefName
    if (!pushes.has(at)) pushes.set(at, await facts.pushRuns(hostRepo(p.url), p.baseRefName))
  }
  if (mainOpen) cis.set(pr!.number, mainCi)
  const entry = (p: GhPr): Pr => {
    const rv = info.get(p.number) || NO_REVIEW
    const ci = cis.get(p.number) || null
    const runs = followed(p, now) ? pushes.get(hostRepo(p.url || '') + ' ' + p.baseRefName) : null
    const deploy = runs ? prState({ state: p.state, mergedAt: p.mergedAt || '' }, runs) : null
    const [word, tone, todoLine] = prStatus(p.state, ci, rv)
    return { number: p.number, url: p.url || '', state: p.state, title: plain((p.title || '').replace(/^\[[A-Z]+-\d+\]\s*/, '')),
      follow: p !== pr, ci: ci?.text || '', ci_state: ci?.state || '', ci_failed: ci?.failed || [], ci_optional: ci?.optional || 0,
      branch: p.headRefName || '', base: p.baseRefName || '', status: word, tone, todo: todoLine ? withNumber(todoLine, p.number) : '',
      approvals: rv.approvals || 0, changes: rv.changes || 0, comments: rv.comments || 0, threads: rv.threads || 0,
      ...(rv.said?.length ? { said: rv.said } : {}),
      ...(rv.head ? { head: rv.head } : {}),
      ...(rv.checks.length ? { checks: rv.checks.map((c) => ({ name: c.name, bucket: c.bucket, required: Boolean(c.required), url: c.url || '', note: c.note || '' })) } : {}),
      ...(deploy && deploy.state !== 'merged' ? { deploy } : {}) }
  }
  const prList = [...(pr ? [pr] : []), ...others].map(entry)
  const active = job.active && !closed && (!merged || Boolean(follow))
  const drafted = (home && (await facts.list(join(folder, 'draft-' + key))) !== null) || /^\**Drafted/m.test(todo.text || '')
  const base = pr?.baseRefName || todo.base || ''
  const waits = waitsFor(todo)
  const blocked = Boolean(home && work?.blocker && work.blocker.keys.includes(key))

  const by = (k: string) => items.filter((i) => kind(i.full) === k)
  const ticked = (xs: typeof items) => xs.length > 0 && xs.every((i) => i.box)
  const st = {} as Record<StepName, StepState>
  st['Branch'] = hasBranch || pr ? 'done' : 'todo'
  st['Code'] = pr || drafted || ticked(by('code')) ? 'done' : 'todo'
  st['Tests'] = pr || drafted || ticked(by('tests')) || (!by('tests').length && st['Code'] === 'done' && st['Branch'] === 'done') ? 'done' : 'todo'
  st['Verify'] = pr || ticked(by('verify')) ? 'done' : 'todo'
  st['Hand over'] = !pr ? 'todo' : mainCi?.state === 'failed' ? 'failed' : mainCi?.state === 'running' ? 'now' : 'done'
  st['Merged'] = merged ? 'done' : 'todo'
  if (merged || closed) for (const k of STEPS) st[k] = 'done'
  const waiting = !pr && (blocked || (drafted && Boolean(waits.text)))
  if (active && !pr && !waiting) {
    const k = STEPS.find((s) => st[s] === 'todo')
    if (k) st[k] = 'now'
  }
  const doneItems = items.filter((i) => i.box).length
  const facts_: Record<StepName, string> = {
    'Branch': hasBranch || pr ? branch + (base ? ' from ' + base : '') : drafted ? 'no branch yet, draft in draft-' + key + '/' : closed ? 'no branch' : 'no branch yet',
    'Code': repo && job.where ? 'in ' + basename(repo) : drafted && !pr ? 'drafted in draft-' + key + '/'
      : items.length ? `${doneItems} of ${items.length} todo items done` : '',
    'Tests': testsFact(notes),
    'Verify': /full reactor run green|full build green/.test(notes) ? 'full build passed' : '',
    'Hand over': pr ? `PR #${pr.number} into ${pr.baseRefName || ''}` + (mainCi ? ' · CI ' + mainCi.state : '') : '',
    'Merged': merged ? `#${pr!.number} merged ` + (pr!.mergedAt || '').slice(0, 10) + (follows.length ? (follows.length > 1 ? ', follow-ups ' : ', follow-up ') + nums + ' open' : '')
      : closed ? 'closed in Jira' : base && base !== 'main' && stackPr(work, base) ? 'after ' + stackPr(work, base) + ' merges' : base && base !== 'main' ? 'after ' + base + ' merges' : '',
  }
  const steps: Step[] = STEPS.map((k) => ({ name: k, state: st[k], fact: st[k] !== 'todo' || k === 'Branch' || k === 'Merged' ? facts_[k] : '' }))

  const waitsOn = waits.pr || waits.version
  const prs = live ? 'PR ' + (follows.length && !mainOpen ? nums : '#' + live.number) : ''
  const GROUP: Record<string, string> = { red: 'needs you', blue: 'running', green: 'approved', amber: 'waiting' }
  let group: string, tone: Tone, words: string, brief: string
  if (mainOpen) [group, tone, words, brief] = [GROUP[mainStatus![1]]!, mainStatus![1], mainStatus![0] + ' · ' + prs, mainStatus![0]]
  else if (merged && follows.length) [group, tone, words, brief] = ['waiting', 'amber', 'follow-ups · ' + prs, 'follow-ups open']
  else if (merged) [group, tone, words, brief] = ['merged', 'green', 'merged · PR #' + pr!.number, 'merged']
  else if (closed) [group, tone, words, brief] = ['merged', 'green', 'closed in Jira', 'closed']
  else if (blocked) [group, tone, words, brief] = ['blocked', 'amber', 'blocked · ' + (work!.blocker!.why[key] || ''), 'blocked']
  else if (waiting) [group, tone, words, brief] = ['waiting', 'amber', (drafted ? 'drafted · waits for ' : 'waits for ') + waitsOn, 'waits for ' + waitsOn]
  else if (active) {
    const now = steps.find((s) => s.state === 'now')?.name || ''
    // What is true now, not a step's name made a verb: "branching" and "handing over" read as something running
    // (the maintainer, 2026-10-09: "those states are unclear, either name them better, or add a legend")
    const NOW: Record<string, string> = { Branch: drafted ? 'drafted' : 'no branch', Code: 'coding', Tests: 'testing', Verify: 'verifying', 'Hand over': 'ready for PR' }
    words = NOW[now] || 'working'
    ;[group, tone, brief] = ['running', 'blue', words]
  } else [group, tone, words, brief] = ['to do', 'dim', 'to do', '']

  let next = ''
  if (mainOpen) next = withNumber(mainStatus![2], pr!.number)
  else if (worst) next = withNumber(worst.status[2], worst.number)
  else if (!merged && !closed) {
    const first = [...items, ...acs].find((i) => !i.box)
    next = first ? firstClause(first.text) : ''
  }
  const blocker = blocked ? work!.blocker!.said[key] || '' : ''
  if (blocked && (!next || /^see (the )?blocker/i.test(next))) {
    // "see Blocker" says nothing on its own: the blocker's plan, else its first sentence
    const plan = /\bPlan:\s*(.+)/.exec(blocker)
    next = firstClause(plan ? plan[1]! : blocker)
  }
  const shown = live || pr
  return {
    id: part ? part.id : key, part: part ? part.name : '', key, title: job.title, where: job.where, repo, current: job.current, active,
    group, tone, state: words, brief, steps, done: steps.filter((s) => s.state === 'done').length, now: steps.filter((s) => s.state === 'now').length,
    pr: shown ? { number: shown.number, url: shown.url || '', state: shown.state } : null,
    prs: prList, branch, has_branch: hasBranch, base: todo.base || '', drafted, waits: waiting ? waits.text : '', next, blocker,
    acs: acs.flatMap((a) => acNumbers(a.text).map((n) => ({ n, box: a.box, text: a.full }))), version: waits.version,
  }
}
