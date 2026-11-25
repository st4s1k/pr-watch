// What the program (answer.rs) gives, as the board uses it. Types only, no code. The program is the source of truth:
// a field it adds is typed here when the board starts to read it.

// A colour in the reader's words; the drawing turns it into a theme key
export type Tone = 'green' | 'blue' | 'amber' | 'red' | 'dim'
export type StepState = 'done' | 'now' | 'failed' | 'todo'

export type Step = { name: string; state: StepState; fact: string }

// One piece of news the program decided (news.rs): key is what is told once, line the words; quiet is only learned on a
// first read, never told
export type NewsItem = { key: string; line: string; quiet?: true }

export type Pr = {
  number: number; url: string; state: string; title: string; follow: boolean
  ci: string; ci_state: string; ci_failed: string[]; ci_optional: number
  branch: string; base: string; status: string; tone: Tone; todo: string
  approvals: number; changes: number; comments: number; threads: number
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
// summary: the header's words (counts.rs), none from an older program
export type Acceptance = { total: number; met: number; groups: AccGroup[]; table?: boolean; summary?: string }

export type StackNode = { branch: string; number: number | null; url: string; key: string; id?: string; mine: boolean; title: string }
export type Chain = { repo: string; base: string; nodes: StackNode[] }

export type BarPart = { tone: Tone; steps: number }
// How many subtasks are in one group (needs you, running, ... to do), in the program's order, none for an empty group
export type Legend = { label: string; count: number; tone: Tone }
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
// prs: a linked ticket's PRs in any repo, absent when GitHub did not answer; tone: its status in the board's colours
// (null: plain), none from an older program
export type JiraTicket = {
  key: string; rel: string; summary?: string; status: string; assignee: string; updated: string; closed: boolean; url: string
  via?: string; how?: string; prs?: LinkedPr[]; tone?: Tone | null
}
// A linked ticket's PR. state: open, closed, merged, or a merged one's deploy: deploying, deployed, deploy failed;
// run: that deploy run's page
export type LinkedPr = { number: number; url: string; repo: string; title: string; base: string; state: string; run: string }
// comments: the card's comments of someone else, told once (news.rs), only on the card of a story that was found; open and
// blocked: the tickets still open and the blocked ones among them (counts.rs), none from an older program
export type Jira = {
  ok: boolean; why?: string; new: number; events: JiraEvent[]; tickets: JiraTicket[]; story?: string; comments?: NewsItem[]
  open?: number; blocked?: number
}

export type SlackLink = { url: string; file: string; what: string }
// A check WORK.md declares: what it gates ("AC 5"), the HTTP code it waits on, the URLs that must all answer it
export type UrlCheck = { what: string; want: string; urls: string[] }

// The numbers the headings say, counted by the program (counts.rs): the bar's share in %, the story's subtasks (0: its own
// one), the planning steps done, the open PRs, the busy sessions. The rows only draw them; none from an older program
export type Counts = { percent: number; subtasks: number; planned: number; open_prs: number; busy: number }

// What the program says the session is called (names.rs): `own` for the story shown, `due` for a session still named the old
// way (the bare number), none from an older program
export type Names = { own: string; due: string }

export type BoardData = {
  ok: true; now: string; service: string; repo: string; branch: string; pinned: boolean
  sig: string                                  // what the board shows but the time and the sessions, as the program hashes it: the same twice, nothing changed (pace.rs)
  away?: true                                  // the session's folder is no service repo: the story is read from its repo beside it
  story: { key: string; code: string; title: string; kind: string; folder: string; work: string }
  planning: { done: boolean; steps: Step[] }
  subtasks: Subtask[]
  bar: { done: number; now: number; total: number; segments: BarPart[] }
  legend: Legend[]
  counts?: Counts
  acceptance: Acceptance
  stack: Chain[]
  next: string; waits: string
  attention: PrRef[]; approved: PrRef[]
  sessions: Session[]; me: { name: string; sessionId: string } | null
  // What the program decides to tell (news.rs): the CI news and the PRs' comments (null: nothing read, or PR Watch's own
  // session), the PRs open now (URLs), and the merged ones
  news: { ci: NewsItem[] | null; comments: NewsItem[] | null; open: string[]; merged: NewsItem[] }
  closed_terminals?: number                    // sessions of closed terminals left off the Sessions card
  stories: StoryRow[]; no_story?: string[]
  jira: Jira | null
  slack: SlackLink[]
  checks?: UrlCheck[]
  buttons: { work: string }
  status: string
  names?: Names
}

// No story to draw: why, and the repo's stories to pick one from
export type NoBoard = { ok: false; sig: string; why: string; service?: string; repo?: string; stories?: StoryRow[]; no_story?: string[]; me?: BoardData['me']; names?: Names }

export type Data = BoardData | NoBoard

// A conversation with another session (peers.ts), kept in $.store
export type Msg = { dir: 'out' | 'in'; at: string; text: string }
export type Convo = { name: string; msgs: Msg[]; notice?: string; closed?: boolean }
export type Convos = Record<string, Convo>

// Which conversation a delivery belongs to, as the program says it (`ticketboard peer`): "" for key keeps nothing; the notice is
// null unless the text was a delivery notice
export type PeerSaid = { key: string; name: string; notice: string | null; text: string }
