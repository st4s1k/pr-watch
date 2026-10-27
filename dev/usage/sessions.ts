// The "biggest this week" rows of usage.ts: one row per session, its workflows and agents counted under it (the
// maintainer, 2026-10-22: yes). A log under <project>/<sid>/ (subagents/, workflows/<wf>/) is its session's, the same
// files sessionRows() reads for --session. Pure.
import type { Row } from './builds.ts'
import { fixed, isDict } from './py.ts'
import { who, type UsageWorld } from './logs.ts'

type Mine = { total: number; workflows: Map<string, number>; agents: Map<string, number> }

// The title a session was given: <sid>/custom-title.json, else the last "custom-title" record in <sid>.jsonl; null for none
export function titleOf(w: UsageWorld, folder: string, sid: string): string | null {
  const said = (v: unknown): string | null => {
    if (typeof v === 'string') return v.trim() || null
    if (isDict(v)) return said(v.customTitle ?? v.title)
    return null
  }
  const file = w.read(`${folder}/${sid}/custom-title.json`)
  if (file !== null) {
    try {
      const t = said(JSON.parse(file))
      if (t !== null) return t
    } catch {
      const t = said(file)                               // plain text
      if (t !== null) return t
    }
  }
  let title: string | null = null
  for (const line of (w.read(`${folder}/${sid}.jsonl`) ?? '').split('\n')) {
    if (!line.includes('custom-title')) continue
    try {
      const rec: unknown = JSON.parse(line)
      if (isDict(rec) && rec.type === 'custom-title') title = said(rec.customTitle ?? rec.title) ?? title
    } catch {
      // a line that is no record: skipped
    }
  }
  return title
}

const plural = (n: number, one: string, many: string) => `${n} ${n === 1 ? one : many}`
const sumOf = (m: Map<string, number>) => [...m.values()].reduce((a, b) => a + b, 0)

// The lines of the biggest sessions first: "105.6 M my-sync · 89.0 M in 11 workflows · 2.1 M in 5 agents"
export function sessionLines(w: UsageWorld, rows: Row[], top: number): string[] {
  const by = new Map<string, Mine & { folder: string; sid: string }>()
  for (const r of rows) {
    const rel = r.path.slice(w.root.length + 1).split('/')
    const sid = rel[1]!.replace(/\.jsonl$/u, '')
    const key = `${rel[0]}/${sid}`
    let m = by.get(key)
    if (!m) by.set(key, m = { total: 0, workflows: new Map(), agents: new Map(), folder: `${w.root}/${rel[0]}`, sid })
    m.total += r.units
    const at = rel.indexOf('workflows')
    if (rel.length <= 2) continue                      // the session's own log: only in the total
    if (at >= 0) m.workflows.set(rel[at + 1] ?? '', (m.workflows.get(rel[at + 1] ?? '') ?? 0) + r.units)
    else m.agents.set(r.path, (m.agents.get(r.path) ?? 0) + r.units)
  }
  const list = [...by.values()].sort((a, b) => b.total - a.total).slice(0, top)
  return list.map((m) => {
    const name = titleOf(w, m.folder, m.sid) ?? who(`${m.folder}/${m.sid}.jsonl`, w.root, w.home)
    const split = [
      m.workflows.size ? `${fixed(sumOf(m.workflows) / 1e6, 1)} M in ${plural(m.workflows.size, 'workflow', 'workflows')}` : '',
      m.agents.size ? `${fixed(sumOf(m.agents) / 1e6, 1)} M in ${plural(m.agents.size, 'agent', 'agents')}` : '',
    ].filter(Boolean)
    return `  ${fixed(m.total / 1e6, 1).padStart(6)} M  ${[name, ...split].join(' · ')}`
  })
}
