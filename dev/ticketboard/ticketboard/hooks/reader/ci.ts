// A PR's CI and reviews: GitHub's answer as plain facts, the CI line, and the word a PR gets, worst first. Pure.
import type { Tone } from '../model.ts'
import type { Check, GhPr, Review, Run } from './facts.ts'
import { prSays } from './says.ts'

export const NO_REVIEW: Review = { head: '', checks: [], decision: '', approvals: 0, changes: 0, threads: 0, comments: 0, said: [] }

// The GraphQL query the mod's Facts asks for one PR
export const PR_QUERY = `query($owner:String!,$name:String!,$number:Int!){repository(owner:$owner,name:$name){
pullRequest(number:$number){author{login} reviewDecision
latestOpinionatedReviews(first:30){nodes{state author{login}}}
reviewThreads(first:100){nodes{id isResolved path line originalLine comments(last:1){nodes{id url body isMinimized author{login __typename}}}}}
comments(last:50){nodes{id url createdAt body isMinimized author{login __typename}}}
reviews(last:30){nodes{id url state body submittedAt author{login __typename}}}
commits(last:1){nodes{commit{oid statusCheckRollup{contexts(first:100){nodes{__typename
... on CheckRun{name status conclusion detailsUrl isRequired(pullRequestNumber:$number)}
... on StatusContext{context state description targetUrl isRequired(pullRequestNumber:$number)}}}}}}}}}}`

type Raw = Record<string, any>    // GitHub's JSON, read defensively

// GraphQL's pullRequest as plain facts: the head the checks ran on, checks as {name, bucket, required, url} (bucket as `gh pr checks` names them), the
// review decision, approvals, change requests, unresolved threads, and of those the comments to answer (unresolved,
// last word not the author's)
export function prInfo(raw: Raw | null): Review {
  const p: Raw = raw?.data?.repository?.pullRequest || {}
  if (!Object.keys(p).length) return { ...NO_REVIEW, checks: [] }
  const me = p.author?.login || ''
  const commits: Raw[] = p.commits?.nodes || []
  const commit: Raw = commits.at(-1)?.commit || {}
  const rollup: Raw = commit.statusCheckRollup || {}
  const checks: Check[] = (rollup.contexts?.nodes || []).map((c: Raw) => {
    if (c.__typename === 'StatusContext') {
      const st = c.state
      return { name: c.context || '', bucket: st === 'SUCCESS' ? 'pass' : st === 'PENDING' || st === 'EXPECTED' ? 'pending' : 'fail', required: Boolean(c.isRequired),
        url: c.targetUrl || '', note: c.description || '' }
    }
    const done = c.status === 'COMPLETED'
    const con = c.conclusion
    const bucket = !done ? 'pending' : con === 'SKIPPED' ? 'skipping' : ['SUCCESS', 'NEUTRAL'].includes(con) ? 'pass' : ['CANCELLED', 'STALE'].includes(con) ? 'cancel' : 'fail'
    return { name: c.name || '', bucket, required: Boolean(c.isRequired), url: c.detailsUrl || '' }
  })
  const reviews: Raw[] = p.latestOpinionatedReviews?.nodes || []
  const threads: Raw[] = (p.reviewThreads?.nodes || []).filter((t: Raw) => !t.isResolved)
  const last = (t: Raw) => ((t.comments?.nodes || [{}]).at(-1)?.author?.login || '')
  return {
    head: String(commit.oid || ''), checks, decision: p.reviewDecision || '',
    approvals: reviews.filter((r) => r.state === 'APPROVED').length,
    changes: reviews.filter((r) => r.state === 'CHANGES_REQUESTED').length,
    threads: threads.length, comments: threads.filter((t) => last(t) !== me).length, said: prSays(p),
  }
}

export type Ci = { state: 'failed' | 'running' | 'passed'; text: string; failed: string[]; optional: number }

// The PR's required checks (every check when none is required) plus workflow runs started by hand on its head: counts,
// the failed names, the run id. A check that is not required and failed is counted apart.
export function ciSummary(checks: Check[], runs: Run[], pr: GhPr | null): Ci | null {
  let passed = 0
  let running = 0
  let failed = 0
  const failedNames: string[] = []
  const required = checks.filter((c) => c.required)
  const optionalFailed = checks.filter((c) => required.length && !c.required && c.bucket === 'fail').map((c) => c.name || '')
  for (const c of required.length ? required : checks) {
    if (c.bucket === 'pass' || c.bucket === 'skipping') passed += 1
    if (c.bucket === 'pending') running += 1
    if (c.bucket === 'fail') {                    // 'cancel' is a check a newer push replaced, not a failure
      failed += 1
      failedNames.push(c.name || '')
    }
  }
  let runId: number | undefined
  const head = pr?.headRefOid
  const seen = new Set<string | undefined>()
  for (const r of runs) {
    if (r.event !== 'workflow_dispatch' || (head && r.headSha !== head) || seen.has(r.workflowName)) continue
    seen.add(r.workflowName)
    runId = runId || r.databaseId
    if (r.status !== 'completed') running += 1
    else if (['success', 'skipped', 'neutral'].includes(r.conclusion || '')) passed += 1
    else if (r.conclusion !== 'cancelled') {
      failed += 1
      failedNames.push(r.workflowName || '')
    }
  }
  if (!(passed || running || failed || optionalFailed.length)) return null
  let words = [passed ? `${passed} passed` : '', running ? `${running} running` : '', failed ? `${failed} failed` : ''].filter(Boolean).join(', ')
  if (failedNames.length) words += ` (${failedNames.join(', ')})`
  if (optionalFailed.length) words += ` · ${optionalFailed.length} optional ${optionalFailed.length === 1 ? 'check' : 'checks'} failed`
  return { state: failed ? 'failed' : running ? 'running' : 'passed', text: (runId ? `CI ${runId}: ` : 'CI: ') + words, failed: failedNames,
    optional: optionalFailed.length }
}

// What one open PR needs, worst first: a word, its tone, and what to do next ("%d" stands for its number)
export function prStatus(state: string, ci: Ci | null, rv: Review): [string, Tone, string] {
  const n = rv.comments || 0
  if (state === 'MERGED') return ['merged', 'green', '']
  if (ci && ci.state === 'failed') return ['CI failed', 'red', 'Fix CI on PR #%d' + (ci.failed.length ? ' (' + ci.failed.join(', ') + ')' : '')]
  if (rv.changes) return ['changes asked', 'red', 'Make the changes asked for on PR #%d']
  if (n) return [`${n} comment${n === 1 ? '' : 's'}`, 'red', `Answer ${n} comment${n === 1 ? '' : 's'} on PR #%d`]
  if (ci && ci.state === 'running') return ['CI running', 'blue', 'Wait for CI on PR #%d, then for its review']
  if (rv.decision === 'APPROVED' || (!rv.decision && rv.approvals)) return ['approved', 'green', 'Merge PR #%d']
  return ['in review', 'amber', 'Get PR #%d reviewed']
}

export const withNumber = (todo: string, n: number) => todo.replace('%d', String(n))

const SEVERITY: Record<string, number> = { 'CI failed': 0, 'changes asked': 1, 'CI running': 3, 'in review': 4, approved: 5, merged: 6 }
export const severity = (word: string) => (/comments?$/.test(word) ? 2 : SEVERITY[word] ?? 4)
