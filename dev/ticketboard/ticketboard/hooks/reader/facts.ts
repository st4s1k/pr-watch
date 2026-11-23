// Everything the reader learns from outside, as one interface: git and gh, the files, the session files, Jira, the
// clock. The mod's own Facts (hooks/facts.ts) answers through $; the tests answer from the fixture (tests/fakefacts.ts).
// The reader never sees $. Types only.

import type { PrSay } from '../model.ts'

// A PR as `gh pr list --json` gives it
export type GhPr = {
  number: number; state: string; headRefName: string; baseRefName: string; url: string; title: string
  headRefOid?: string; mergedAt?: string; base?: string
}
// bucket as `gh pr checks` names it (pass, skipping, pending, fail, cancel); url: the job's or the status's own link; note:
// a status's description
export type Check = { name: string; bucket: string; required?: boolean; url?: string; note?: string }
// A PR's checks, review decision, approvals, change requests, unresolved threads and the comments to answer;
// said: each comment of someone else that waits for an answer; head: the commit the checks ran on
export type Review = { head: string; checks: Check[]; decision: string; approvals: number; changes: number; threads: number; comments: number; said: PrSay[] }
export type Run = {
  databaseId?: number; status?: string; conclusion?: string; workflowName?: string; headSha?: string; event?: string
  createdAt?: string; url?: string
}
// A PR found by a ticket's key in any repo: state OPEN, CLOSED or MERGED
export type KeyPr = { number: number; url: string; title: string; state: string; headRefName: string; baseRefName: string; mergedAt: string }

export type JiraIssue = {
  key: string; summary: string; type: string; status: string; assignee: string; updated: string
  links: string[]; how?: Record<string, string>
}
export type JiraEvent = {
  at: string; who: string; kind: 'change' | 'comment'; field?: string; from?: string; to?: string; what?: string
  url: string; via?: string[]
}
export class JiraError extends Error {}

export type Entry = { name: string; dir: boolean }

export interface Facts {
  // git, in a repo's folder
  root(cwd: string): Promise<string | null>
  head(repo: string): Promise<string>
  branches(repo: string): Promise<string[]>                 // local and origin, newest commit first
  local(repo: string): Promise<string[]>                    // local only, newest commit first
  defaultBranch(repo: string): Promise<string>
  testPresent(repo: string, ref: string, cls: string, method: string): Promise<boolean | null>
  siblings(root: string): Promise<string[]>                  // the folders beside this repo
  keyBranches(repo: string, keys: string[]): Promise<string[]>   // its branches carrying one of `keys`
  gitInfo(cwd: string): Promise<[string, string]>           // a folder's repo name and branch; ['', ''] outside git
  // gh
  prsFor(repo: string, branch: string): Promise<GhPr[]>
  prInfo(repo: string, pr: GhPr): Promise<Review>
  runs(repo: string, branch: string): Promise<Run[]>
  keyPrs(key: string): Promise<KeyPr[] | null>              // PRs in any repo whose title or branch names `key`; null: no answer
  pushRuns(repo: string, branch: string): Promise<Run[] | null>   // `host/owner/name`'s runs of pushes to `branch`, newest first
  // the web
  httpCode(url: string): Promise<string>                    // a plain GET's status code ("404"), no credentials; '' no answer
  // files
  read(path: string): Promise<string | null>                // null when it cannot be read
  list(dir: string): Promise<Entry[] | null>                // null when it is no folder
  files(root: string): Promise<string[]>                    // every file under `root`, dot folders left out, absolute
  exists(path: string): Promise<boolean>
  mtime(path: string): Promise<number | null>               // ms
  // this Mac's sessions and processes
  sessionsDir(): Promise<string>
  ownPid(): Promise<number>
  // The processes of `pids` that exist: when each started, as ps says it in the C locale ("Fri Oct  9 02:17:24 2026"),
  // and its state ("Ss+"; "?Es" stuck exiting). Without ps, kill -0 for each, start and state ''.
  processes(pids: number[]): Promise<Map<number, { start: string; stat: string }>>
  nowMs(): Promise<number>
  // the pr-watch config (tickets_dir, state_dir, jira_site); '' when it cannot say
  config(key: string): Promise<string>
  // one `prw jira sync <story>` in the repo; true when it exited 0
  jiraSync(story: string, cwd: string): Promise<boolean>
  // Jira; each rejects with JiraError when Jira cannot be read
  jiraSite(): Promise<string>
  jiraIssues(keys: string[]): Promise<JiraIssue[]>
  jiraEvents(key: string): Promise<JiraEvent[]>
  // The probe, never cached: each of `keys` and each subtask of `parent` with its `updated`, in one search
  jiraProbe(keys: string[], parent: string): Promise<Record<string, string>>
}
