// Where each acceptance criterion stands, grouped by state: from WORK.md's Acceptance table (which test proves it, in
// which subtask, read against that subtask's PR, its CI and the code), or on older files from the AC items in Todo and
// the build order's lines. And the planning steps 1–6 from the story folder.
import type { AccGroup, Acceptance, Step, Tone } from '../model.ts'
import type { Facts } from './facts.ts'
import type { ReadSubtask } from './subtask.ts'
import { ranges, type AcRow, type Work } from './work.ts'
import { firstClause, join } from './words.ts'

type Group = [state: string, what: string, need: string]
const MARKS: Record<string, [string, Tone]> = { met: ['✓', 'green'], tested: ['◐', 'green'], review: ['◐', 'blue'], running: ['◐', 'blue'],
  failing: ['✗', 'red'], missing: ['!', 'amber'], drafted: ['◐', 'blue'], open: ['○', 'dim'], untested: ['○', 'amber'], ignored: ['·', 'dim'],
  waits: ['○', 'amber'], loose: ['·', 'dim'] }

// Groups in order of their state, then of their first AC; a group is keyed by its state, words and need
function grouped(groups: Map<string, [Group, number[]]>, order: string[]): AccGroup[] {
  return [...groups.values()].sort((a, b) => order.indexOf(a[0][0]) - order.indexOf(b[0][0]) || Math.min(...a[1]) - Math.min(...b[1]))
    .map(([[state, what, need], ns]) => ({ state, mark: MARKS[state]![0], tone: MARKS[state]![1], acs: ranges(ns), what, need }))
}
const add = (groups: Map<string, [Group, number[]]>, g: Group, n: number) => {
  const id = g.join('\n')
  if (!groups.has(id)) groups.set(id, [g, []])
  groups.get(id)![1].push(n)
}
const homeRows = (subs: ReadSubtask[]) => {
  const byKey = new Map<string, ReadSubtask>()
  for (const s of subs) if (!byKey.has(s.key)) byKey.set(s.key, s)   // a key's home row, when it has several repos
  return byKey
}

export async function acceptanceFromTable(facts: Facts, rows: AcRow[], subs: ReadSubtask[]): Promise<Acceptance> {
  const byKey = homeRows(subs)
  const groups = new Map<string, [Group, number[]]>()
  const met = new Set<number>()
  const nfrs: [Group, string][] = []
  for (const r of rows) {
    const s = byKey.get(r.in)
    const main = s?.prs.find((p) => !p.follow)
    const merged = Boolean(s && (s.group === 'merged' || main?.state === 'MERGED'))
    const pr = main ? ` (#${main.number})` : ''
    let g: Group
    if (r.ignored) g = ['ignored', r.ignored, '']
    else if (!r.tests.length && r.other && s) {
      // proven another way (a one-time check, a code reading): it follows its subtask's PR, marked not a test
      g = merged ? ['met', 'met in ' + s.key + pr + ', not a test', ''] : main ? ['review', 'in review in ' + s.key + pr + ', not a test', '']
        : ['open', 'to do in ' + s.key + ', not a test', '']
    } else if (!r.tests.length) g = ['untested', 'no test named yet' + (r.in ? ' (' + r.in + ')' : ''), '']
    else if (!s) g = ['open', 'its subtask is not in this story', '']
    else {
      const ref = merged ? 'origin/main' : main ? 'origin/' + main.branch : ''
      const found = ref ? await Promise.all(r.tests.map(([cls, method]) => facts.testPresent(s.repo || '', ref, cls, method))) : []
      const missing = r.tests.filter((_, i) => found[i] === false).map(([cls, method]) => cls + '#' + method)
      g = missing.length ? ['missing', 'test not found: ' + missing.join(', '), ''] : merged ? ['met', 'met in ' + s.key + pr, '']
        : main?.ci_state === 'failed' ? ['failing', 'CI failed in ' + s.key + pr, '']
        : main?.ci_state === 'running' ? ['running', 'in ' + s.key + pr + ', CI running', '']
        : main ? ['tested', 'tested in ' + s.key + pr + (main.ci_state === 'passed' ? ', CI passed' : ''), '']
        : s.drafted ? ['drafted', 'tests drafted in ' + s.key, ''] : ['open', 'to do in ' + s.key, '']
    }
    if (r.nfr) {                                       // an NFR: a line of its own, under the ACs
      nfrs.push([g, r.nfr])
      continue
    }
    if (g[0] === 'met') met.add(r.n)
    add(groups, g, r.n)
  }
  const out = grouped(groups, ['met', 'tested', 'review', 'running', 'failing', 'missing', 'drafted', 'open', 'untested', 'ignored'])
  out.push(...nfrs.map(([[state, what, need], name]) => ({ state, mark: MARKS[state]![0], tone: MARKS[state]![1], acs: 'NFR ' + name, what, need })))
  return { total: rows.filter((r) => !r.ignored && !r.nfr).length, met: met.size, groups: out, table: true }
}

// Where the ACs a subtask covers stand, from where the subtask stands
function covered(s: ReadSubtask): [string, string] {
  if (s.group === 'merged') return ['met', 'met in ' + s.key]
  const main = s.prs.find((p) => !p.follow && p.state === 'OPEN')
  if (main) return ['review', `in review in ${s.key} (#${main.number})`]
  return s.drafted ? ['drafted', 'tests drafted in ' + s.key] : ['open', 'to do in ' + s.key]
}

// Older WORK.md files, with no Acceptance table: the AC items in Todo, and the build order's lines for the rest
export function acceptance(subs: ReadSubtask[], total: number, covers: Record<string, number[]> = {}): Acceptance {
  const groups = new Map<string, [Group, number[]]>()
  const met = new Set<number>()
  for (const s of subs) {
    for (const a of s.acs) {
      const note = /^AC \d+\s*\(([^)]*)\)/.exec(a.text)
      const text = firstClause(a.text.replace(/^AC \d+\s*(\([^)]*\))?\s*:?\s*/, ''))
      let g: Group
      if (a.box) {
        met.add(a.n)
        g = ['met', 'met in ' + s.key, '']
      } else if (note && note[1]!.includes('need')) {
        let need = note[1]!.trim()
        if (need.includes('release') && s.version) need = 'needs ' + s.version
        g = ['waits', text, need]
      } else g = s.drafted ? ['drafted', 'tests drafted in ' + s.key, ''] : ['open', 'to do in ' + s.key, '']
      add(groups, g, a.n)
    }
  }
  const listed = new Set(subs.flatMap((s) => s.acs.map((a) => a.n)))
  const all = Math.max(total, ...listed, 0)
  // An AC with no item of its own follows the subtask whose build-order line covers it
  const byKey = homeRows(subs)
  const loose: number[] = []
  for (let n = 1; n <= all; n++) {
    if (listed.has(n)) continue
    // several lines may name it ("gates the AC 1 test"): the one that names the most ACs is the tests' subtask
    const lines = Object.entries(covers).filter(([k, ns]) => ns.includes(n) && byKey.has(k)).sort((a, b) => b[1].length - a[1].length)
    const cover = lines.length ? byKey.get(lines[0]![0]) : undefined
    if (cover) {
      const [state, what] = covered(cover)
      if (state === 'met') met.add(n)
      add(groups, [state, what, ''], n)
    } else loose.push(n)
  }
  if (loose.length) groups.set('loose', [['loose', 'in no Todo item', ''], loose])
  return { total: all, met: met.size, groups: grouped(groups, ['met', 'review', 'drafted', 'open', 'waits', 'loose']) }
}

const stamp = (ms: number) => {
  const d = new Date(ms)
  const two = (n: number) => String(n).padStart(2, '0')
  return `${d.getFullYear()}-${two(d.getMonth() + 1)}-${two(d.getDate())} ${two(d.getHours())}:${two(d.getMinutes())}`
}

// Steps 1–6 from the story folder: the exports, a briefing, WORK.md and its sections; and the steps a session was seen
// doing (`seen`, planning.ts). A brief not written is skipped once a later step is done.
export async function planning(facts: Facts, folder: string, storyKey: string, workText: string, work: Work | null, started: boolean,
  seen: readonly string[] = []): Promise<{ done: boolean; steps: Step[] }> {
  const names = new Set(((await facts.list(folder)) || []).map((e) => e.name))
  const have = (f: string) => names.has(f)
  const secs = work?.sections || []
  const has = (p: string) => secs.some((s) => s.toLowerCase().startsWith(p))
  const xmls = [...names].filter((f) => f.endsWith('.xml'))
  const said = /synced (\d{4}-\d\d-\d\d(?: \d\d:\d\d)?)/.exec(workText)
  let synced = said ? said[1]! : ''
  if (!synced && have(storyKey + '.xml')) {
    const ms = await facts.mtime(join(folder, storyKey + '.xml'))
    if (ms) synced = stamp(ms)
  }
  const briefed = have('BRIEFING.md')
  const steps: Step[] = [
    { name: 'Read', state: have(storyKey + '.xml') ? 'done' : 'todo', fact: synced ? `${xmls.length} XML exports, synced ${synced}` : 'No export yet. Run the jira-ticket skill.' },
    { name: 'Brief', state: briefed || started || seen.includes('Brief') ? 'done' : 'todo',
      fact: briefed ? 'BRIEFING.md' : started ? 'skipped' : seen.includes('Brief') ? 'briefing' : 'only when the ticket is not obvious' },
    { name: 'Architecture', state: /architecture checked/i.test(workText) || briefed || started || seen.includes('Architecture') ? 'done' : 'todo',
      fact: seen.includes('Architecture') && !/architecture checked/i.test(workText) ? 'checked' : '' },
    { name: 'Survey', state: /already in the repo|\bsurvey\b/i.test(workText) || briefed || started ? 'done' : 'todo', fact: '' },
    { name: 'Order', state: secs.some((x) => x.toLowerCase().includes('build order')) || started ? 'done' : 'todo', fact: 'WORK.md build order' },
    { name: 'WORK.md', state: work && ((has('done') && has('todo')) || started) ? 'done' : 'todo', fact: work ? 'Done, In progress, Todo' : 'not written yet' },
  ]
  const brief = steps[1]!
  if (brief.state === 'todo' && steps.slice(2).some((s) => s.state === 'done')) Object.assign(brief, { state: 'done', fact: 'skipped' })
  return { done: steps.every((s) => s.state === 'done'), steps }
}
