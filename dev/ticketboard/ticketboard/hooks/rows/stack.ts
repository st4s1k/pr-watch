// The branches card: every open PR of the story as a tree per repo and default branch, chains that share their start
// sharing their lines; the root is the default branch by its real name, in blue, after its repo's name whenever the
// card holds more than one repo, and a blank line parts one tree from the next (the maintainer, 2026-10-07: "would be
// nice to have a separation between branches, or coloring, blue for main", "if we have multiple repos involved, mention
// the name of the repo always"). Pure.
import type { Chain, StackNode, Subtask } from '../model.ts'
import { prBtn, rowId, stateParts } from './prs.ts'
import { card, fit, heading, plural, spread, T, tone, widthOf, type CardNode, type Row, type Seg } from './text.ts'

type Tree = { root?: { repo: string; base: string }; node?: StackNode; repo?: string; children: Map<string, Tree> }

// `prs`: how many PRs are open, as the program counted them; none from an older program, then folded it says none
export function stackCard(chains: Chain[], subs: Subtask[], w: number, service: string, open = true, prs?: number): CardNode {
  const folded = prs === undefined ? '' : plural(prs, 'open PR')
  const rows: Row[] = [{ key: 'stack-h', segs: spread(heading('Branches', open, 10),
    [T(open ? 'Open PRs, from the default branch up' : folded, { d: true })], w) }]
  return card('stack', open ? [...rows, ...stackLines(chains, subs, w, service)] : rows)
}

function stackLines(chains: Chain[], subs: Subtask[], w: number, service: string): Row[] {
  const byKey: Record<string, Subtask> = {}
  for (const s of subs) byKey[s.key] = byKey[s.key] || s          // a key's home row
  const byId = Object.fromEntries(subs.map((s) => [rowId(s), s]))
  const root: Tree = { children: new Map() }
  const several = new Set(chains.map((c) => c.repo || service)).size > 1
  for (const c of chains) {
    const rootKey = 'base:' + (c.repo || '') + ':' + c.base
    const base = root.children.get(rootKey) || { root: { repo: several ? c.repo || service : c.repo && c.repo !== service ? c.repo : '', base: c.base }, children: new Map() }
    root.children.set(rootKey, base)
    let at = base
    for (const n of c.nodes) {
      const next = at.children.get(n.branch) || { node: n, repo: c.repo && c.repo !== service ? c.repo : '', children: new Map() }
      at.children.set(n.branch, next)
      at = next
    }
  }
  const rows: Row[] = []
  const walk = (t: Tree, lead: string, isLast: boolean) => {
    const kids = [...t.children.values()]
    if (t.root) {
      const { repo, base } = t.root
      rows.push({ key: 'stack-' + (repo ? repo + ' · ' : '') + base,
        segs: [T('⎇ ', { d: true }), ...(repo ? [T(repo, { b: true }), T(' · ', { d: true })] : []), T(base, { b: true, c: 'blue' })] })
    }
    if (t.node) {
      const n = t.node
      const sub = (n.id && byId[n.id]) || byKey[n.key]
      const right: Seg[] = sub ? [T('● ', tone(sub.tone)), T(stateParts(sub.state)[0], tone(sub.tone))] : [T('other story', { d: true })]
      const head: Seg[] = [T(lead + (isLast ? '╰─ ' : '├─ '), { d: true }),
        n.number ? prBtn({ number: n.number, url: n.url, state: 'OPEN' }, 'stack-') : T('no PR', { d: true }),
        T('  '), T(n.branch.replace(/^feature\//, ''), n.mine ? {} : { d: true })]
      const title = n.title ? [T('  '), T(fit(n.title, w - widthOf(head) - 2 - widthOf(right) - 2), { d: true })] : []
      rows.push({ key: 'stack-' + (t.repo ? t.repo + ':' : '') + n.branch, segs: spread([...head, ...title], right, w) })
    }
    const nextLead = t.node ? lead + (isLast ? '   ' : '│  ') : lead
    kids.forEach((k, i) => walk(k, nextLead, i === kids.length - 1))
  }
  ;[...root.children.values()].forEach((t, i) => {
    if (i) rows.push({ key: 'stack-gap-' + i, segs: [] })
    walk(t, '', true)
  })
  return rows
}
