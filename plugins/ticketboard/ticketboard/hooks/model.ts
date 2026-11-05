// What the reader (reader/build.ts) gives, as the board uses it. Types only, no code. The reader is the source of truth:
// a field it adds is typed here when the board starts to read it.

// A colour in the reader's words; the drawing turns it into a theme key
export type Tone = 'green' | 'blue' | 'amber' | 'red' | 'dim'
export type StepState = 'done' | 'now' | 'failed' | 'todo'

export type Step = { name: string; state: StepState; fact: string }

// A comment of someone else on an open PR that waits for an answer (reader/says.ts). key: the comment's own id, what is
// told once; id: what to answer by (a thread's id for a reply); kind: thread, comment, review, or changes (a review
// that asks for them); where: file and line, '' on a comment or a review
export type PrSay = { key: string; id: string; kind: 'thread' | 'comment' | 'review' | 'changes'; by: string; where: string; text: string; url: string }

// A check of a PR's last commit (reader/ci.ts), for checknews.ts only: the card draws none of it. bucket: pass, skipping,
// pending, fail or cancel; url: the job's or the status's own page; note: a status's description
export type PrCheck = { name: string; bucket: string; required: boolean; url: string; note: string }

// A merged PR's deploy run on its base while it is followed (reader/linked.ts prState): deploying, deployed or deploy failed
export type PrDeploy = { state: string; run: string }

export type Pr = {
  number: number; url: string; state: string; title: string; follow: boolean
  ci: string; ci_state: string; ci_failed: string[]; ci_optional: number
  branch: string; base: string; status: string; tone: Tone; todo: string
  approvals: number; changes: number; comments: number; threads: number
  said?: PrSay[]                               // absent when none
  head?: string; checks?: PrCheck[]            // the commit the checks ran on, and the checks; absent when GitHub gave none
  deploy?: PrDeploy                            // a merged PR's deploy run; absent when none is followed
}

// A subtask in one repo: `id` is its key, or key@repo for a key whose Where names several repos
export type Subtask = {
  id?: string; part?: string; key: string; title: string; where: string; repo: string | null
  current: boolean; active: boolean; group: string; tone: Tone; state: string; brief: string
  steps: Step[]; done: number; now: number
  pr: { number: number; url: string; state: string } | null; prs: Pr[]
  branch: string; has_branch: boolean; base: string; drafted: boolean
  waits: string; next: string; blocker: string; version: string
}

export type AccGroup = { state: string; mark: string; tone: Tone; acs: string; what: string; need: string }
export type Acceptance = { total: number; met: number; groups: AccGroup[]; table?: boolean }

export type StackNode = { branch: string; number: number | null; url: string; key: string; id?: string; mine: boolean; title: string }
export type Chain = { repo: string; base: string; nodes: StackNode[] }

export type BarPart = { tone: Tone; steps: number }
export type PrRef = { number: number; url: string; status: string; key: string }


export type Session = {
  name: string; sessionId: string; pid?: number; cwd?: string; repo?: string; branch?: string
  status?: string; for_s?: number; socket?: string; story?: boolean; ended?: boolean
}

export type StoryRow = {
  key: string; title: string; status: string; kind: string; subtasks: number; branches: string[]
  sessions: string[]; this: boolean; shown: boolean; closed: boolean
}

export type JiraEvent = { key: string; at: string; who: string; kind?: string; what: string; url: string }
// via: the story's own ticket it hangs under in the tree (a linked ticket: the first that links it); how: Jira's words
// for that link from the linking side ("implements", "blocked by")
// prs: a linked ticket's PRs in any repo, absent when GitHub did not answer
export type JiraTicket = {
  key: string; rel: string; summary?: string; status: string; assignee: string; updated: string; closed: boolean; url: string
  via?: string; how?: string; prs?: LinkedPr[]
}
// A linked ticket's PR. state: open, closed, merged, or a merged one's deploy: deploying, deployed, deploy failed;
// run: that deploy run's page
export type LinkedPr = { number: number; url: string; repo: string; title: string; base: string; state: string; run: string }
export type Jira = { ok: boolean; why?: string; new: number; events: JiraEvent[]; tickets: JiraTicket[]; story?: string }

export type SlackLink = { url: string; file: string; what: string }
// A check WORK.md declares: what it gates ("AC 5"), the HTTP code it waits on, the URLs that must all answer it
export type UrlCheck = { what: string; want: string; urls: string[] }

export type BoardData = {
  ok: true; now: string; service: string; repo: string; branch: string; pinned: boolean
  away?: true                                  // the session's folder is no service repo: the story is read from its repo beside it
  story: { key: string; code: string; title: string; kind: string; folder: string; work: string }
  planning: { done: boolean; steps: Step[] }
  subtasks: Subtask[]
  bar: { done: number; now: number; total: number; segments: BarPart[] }
  legend: { label: string; count: number; tone: Tone }[]
  acceptance: Acceptance
  stack: Chain[]
  next: string; waits: string
  attention: PrRef[]; approved: PrRef[]
  sessions: Session[]; me: { name: string; sessionId: string } | null
  closed_terminals?: number                    // sessions of closed terminals left off the Sessions card
  stories: StoryRow[]; no_story?: string[]
  jira: Jira | null
  slack: SlackLink[]
  checks?: UrlCheck[]
  buttons: { work: string }
  status: string
}

// No story to draw: why, and the repo's stories to pick one from
export type NoBoard = { ok: false; why: string; service?: string; repo?: string; stories?: StoryRow[]; no_story?: string[]; me?: BoardData['me'] }

export type Data = BoardData | NoBoard

// A conversation with another session (peers.ts), kept in $.store
export type Msg = { dir: 'out' | 'in'; at: string; text: string }
export type Convo = { name: string; msgs: Msg[]; notice?: string; closed?: boolean }
export type Convos = Record<string, Convo>
