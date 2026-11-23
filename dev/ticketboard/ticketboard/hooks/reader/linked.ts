// A linked ticket's PRs, in any repo, and where a merged one's deploy stands (ABC-4766-pricing, 2026-10-13: a blocker's
// code merges in another team's repo, then its deploy run on main puts it in dev; Jira's status says so late or never).
// Read only.
import type { LinkedPr } from '../model.ts'
import type { Facts, KeyPr, Run } from './facts.ts'
import { pool } from './words.ts'

// A merged PR's deploy is followed for 3 days; after that it says merged, and GitHub is not asked
export const DEPLOY_DAYS = 3

// `host/owner/name` of a PR's page
export const hostRepo = (url: string) => /^https?:\/\/([^/]+\/[^/]+\/[^/]+)\/pull\//.exec(url)?.[1] || ''

// Merged in the last DEPLOY_DAYS: its deploy is followed
export const followed = (pr: { state: string; mergedAt?: string }, nowMs: number) =>
  pr.state === 'MERGED' && nowMs - Date.parse(pr.mergedAt || '') < DEPLOY_DAYS * 24 * 3600 * 1000

// A PR in one word: open, closed, merged; a merged one's deploy, from its repo's push runs on its base whose workflow's
// name says deploy, started after the merge: deployed (one ended green), deploying (one runs), deploy failed (all
// ended red); merged while there is none. Pure.
export function prState(pr: Pick<KeyPr, 'state' | 'mergedAt'>, runs: Run[]): { state: string; run: string } {
  if (pr.state !== 'MERGED') return { state: pr.state.toLowerCase(), run: '' }
  const after = runs.filter((r) => /deploy/i.test(r.workflowName || '') && (r.createdAt || '') >= pr.mergedAt)
  const green = after.findLast((r) => r.conclusion === 'success')                 // the first after the merge
  const running = after.find((r) => r.status !== 'completed')
  const last = green || running || after[0]
  return { state: green ? 'deployed' : running ? 'deploying' : after.length ? 'deploy failed' : 'merged', run: last?.url || '' }
}

// Each key's PRs, newest first; a key GitHub did not answer for is left out
export async function linkedPrs(facts: Facts, keys: string[], nowMs: number): Promise<Map<string, LinkedPr[]>> {
  const found = new Map<string, LinkedPr[]>()
  await pool(keys, 4, async (key) => {
    const prs = await facts.keyPrs(key)
    if (!prs) return
    const read = await pool(prs, 4, async (p): Promise<LinkedPr | null> => {
      const repo = hostRepo(p.url)
      const runs = followed(p, nowMs) && repo ? await facts.pushRuns(repo, p.baseRefName) : []
      if (!runs) return null                                                          // no answer: not "merged" by mistake
      return { number: p.number, url: p.url, repo: repo.split('/').at(-1)!, title: p.title, base: p.baseRefName, ...prState(p, runs) }
    })
    if (read.every((p) => p)) found.set(key, (read as LinkedPr[]).sort((a, b) => b.number - a.number))
  })
  return found
}
