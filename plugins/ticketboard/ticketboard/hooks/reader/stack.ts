// Every open branch of the story as chains from its repo's default branch up, read from the PRs' bases: a PR on main is
// a chain of one, a stack a longer one, and a story may have several of each, in more than one repo. Only open PRs count
// (a merged one has left the chain); a subtask branch with no PR yet joins on the base its WORK.md names. Chains that
// are the start of a longer one are dropped.
import type { Chain, StackNode } from '../model.ts'
import type { Facts, GhPr } from './facts.ts'
import type { ReadSubtask } from './subtask.ts'
import { basename, keysIn } from './words.ts'

const DEFAULT_BRANCHES = ['main', 'master', 'develop']
type Node = StackNode & { base: string }

export async function stack(facts: Facts, subs: ReadSubtask[]): Promise<Chain[]> {
  const mine = new Map<string, ReadSubtask>()
  for (const s of subs) if (!mine.has(s.key)) mine.set(s.key, s)
  const rows = new Map(subs.map((s) => [s.repo + '\n' + s.key, s]))      // the same key may have a row in several repos
  const seen = new Map<string, Node>()
  const defaults = new Map<string, string>()
  const fallback = async (repo: string | null) => {
    if (!defaults.has(repo || '')) defaults.set(repo || '', repo ? await facts.defaultBranch(repo) : 'main')
    return defaults.get(repo || '')!
  }
  const node = async (repo: string | null, branch: string, pr?: { number: number; url: string; base?: string } | null, base = ''): Promise<Node> => {
    const id = repo + '\n' + branch
    if (seen.has(id)) return seen.get(id)!
    let p: { number: number; url: string; baseRefName?: string; base?: string } | null | undefined = pr
    if (p === undefined) p = (repo ? await facts.prsFor(repo, branch) : []).find((x: GhPr) => x.headRefName === branch && x.state === 'OPEN') || null
    const key = keysIn(branch)[0] || ''
    const sub = rows.get(repo + '\n' + key) || mine.get(key)
    const n: Node = { branch, number: p ? p.number : null, url: p?.url || '', key, id: sub ? sub.id || '' : '', mine: mine.has(key),
      title: sub ? sub.title : '', base: p?.baseRefName || p?.base || base }
    seen.set(id, n)
    return n
  }
  const chains: [string, string, Node[]][] = []
  for (const s of subs) {
    const root = await fallback(s.repo)
    const isRoot = (b: string) => !b || b === root || DEFAULT_BRANCHES.includes(b)
    const open = s.prs.filter((p) => p.state === 'OPEN')
    const starts: (typeof open[number] | null)[] = open.length ? open : s.has_branch ? [null] : []
    for (const p of starts) {
      const path = [await node(s.repo, p ? p.branch : s.branch, p ? { number: p.number, url: p.url, base: p.base } : undefined, p ? '' : s.base)]
      while (!isRoot(path[0]!.base) && path.length < 12) path.unshift(await node(s.repo, path[0]!.base))
      chains.push([basename(s.repo || ''), path[0]!.base || root, path])
    }
  }
  const names = chains.map(([r, b, c]) => [r, b, ...c.map((n) => n.branch)])
  const startsLonger = (n: string[]) => names.some((m) => m.length > n.length && n.every((x, i) => m[i] === x))
  const out: Chain[] = []
  const done = new Set<string>()
  chains.forEach(([repo, base, c], i) => {
    if (startsLonger(names[i]!)) return
    const sig = [repo, ...c.map((n) => n.branch)].join('\n')
    if (done.has(sig)) return
    done.add(sig)
    out.push({ repo, base, nodes: c.map(({ base: _, ...n }) => n) })
  })
  return out
}
