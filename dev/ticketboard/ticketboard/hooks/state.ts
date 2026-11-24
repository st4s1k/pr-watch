// What the module keeps between hooks, in one place. A reload (each save under --plugin-dir, /reload-plugins) starts
// it over; session.start sets it again. What must outlive a reload is in $.store: the conversations, Jira's "seen".
import { statusLine, type View } from './lines.ts'
import type { Convos, Data, Jira, Tone } from './model.ts'
import { pausedLine } from './text.ts'

export const PANE = 'ticketboard'

export const board = {
  service: '',                         // this repo's name, set once the session is in a git repo
  away: false,                         // that repo is no service repo: a story by key only, shown, and the session named
  cwd: '',
  pinned: '',                          // a key given to /ticketboard, the tool or a pick; '' follows the checked-out branch
  named: '',                           // the name this module last gave the session (/rename)
  picking: 0,                          // picks under way (a pick, /ticketboard KEY, the open tool): the name is not due yet, so nothing is told
  nameDue: '',                         // a name for the session, given on rename.ts's next tick
  restored: false,                     // the pick this session kept ($.store pick:<session id>) was looked for
  known: false,                        // a story was found: only then do the timers read
  isOpen: false,
  active: false,                       // the board was opened in this session (the pane, or a pick kept for it): only then a status line and timed reads
  data: null as Data | null,           // the reader's last answer
  problem: '',                         // why the last read failed, if it did
  inflight: null as Promise<void> | null,   // the read that runs now: one at a time
  again: false,                        // a read was asked for while one ran: one more follows it (register.tsx refresh)
  opened: [] as string[],              // subtasks whose steps are shown
  view: 'board',                       // what the pane shows: the board, or the repo's stories to pick one from
  opening: null as { key: string; title: string } | null,   // a story picked a moment ago, while it is read
  starting: '',                        // a ticket started from the board (start.ts), until its story folder is read
  offer: '',                           // a ticket the pane asks whether to start (start.ts), until a button answers
  showClosed: false,                   // the Stories view lists the closed stories too
  fold: {} as Record<string, boolean>, // a card the person opened (true) or folded (false), by card key; in $.store (fold.ts)
  nextCheck: 0,                        // clock time of the next GitHub check while the pane is open
  left: null as number | null,         // seconds until then, drawn on the pane
  checking: false,                     // a read that asks GitHub runs now
  ticks: 0,
  nowMs: 0,                            // the clock at the last tick, for what is drawn
  planned: {} as Record<string, string[]>,   // story key → planning steps seen in a session (planning.ts); in $.store
}

export const jira = {
  last: null as Jira | null,           // the last Jira read, apart from the board's own read
  seen: {} as Record<string, string>,  // the person's own "seen": ticket key → Jira updated; in $.store, for every session
  inflight: null as Promise<void> | null,
  again: false,                        // as board.again, for the Jira read
  fullAt: 0,                           // clock time the last full read began: the backstop and a failed card's retry count from it
  stamps: null as Record<string, string> | null,   // the keys and `updated` the change probe last saw when it asked for the read now on the card; none: compare with the card
}

// The pace of the reads and the hand pause (pause.ts). The waits are the program's (`ticketboard pace`, pace.rs): they are kept
// here as it answered, 0 until it has; `paused` and `since` mirror what $.store keeps for this session's board
export const pace = {
  github: 0,                           // the waits in ms: GitHub, Jira and the WORK.md URLs
  jira: 0,
  urls: 0,
  paused: false,
  since: 0,                            // the time the Pause button was pressed: what the pause line says
  askAt: 0,                            // clock time the waits may be asked for again, while there are none
  busy: false,                         // a press on Pause or Resume is being kept in $.store: the timer waits
  loadedFor: '',                       // the session id whose kept pause was read
  jiraDue: 0,                          // clock time of the next Jira probe
  closedDue: 0,                        // clock time of the next read while the pane is closed
  urlsDue: 0,                          // clock time of the next read of the URLs WORK.md's checks wait on
}

// Which reader a scheduled read was
type Reader = 'github' | 'jira' | 'urls'

// The waits after a read of `read` (none: a press, opening, Pause, Resume, the start), from the program, which counts them
// (pace.rs). One call at a time, on one chain, so each asks with the latest waits; its answer is kept, and a call that fails
// keeps the waits as they were. No waits yet: it sends none, and the program answers the lowest
let settling: Promise<void> = Promise.resolve()
export function settle(read: Reader | null, changed: boolean): Promise<void> {
  settling = settling.then(async () => {
    try {
      const { github, jira, urls } = pace
      const waits = await wire.call!('pace', board.cwd, { pace: github ? { github, jira, urls } : null, read, changed })
      Object.assign(pace, { github: waits.github, jira: waits.jira, urls: waits.urls })
    } catch {
      // the waits stay as they were
    }
  })
  return settling
}

// Until the calls made so far have given the waits: a read told them after a press asks with the waits the press reset
export const settled = () => settling

// No timed read: paused by hand, or the program has given no waits yet (an older one has no `pace`)
export const idle = () => pace.paused || !pace.github

// The next reads come one lowest wait from now (the start, Resume, the waits first given)
export function startWaits(now: number) {
  board.nextCheck = pace.closedDue = now + pace.github
  pace.jiraDue = now + pace.jira
}

// No waits yet (an older program, or its first calls failed): ask again, at most every 30 s. Once they come, the reads start
// from the lowest wait, with no press needed (the maintainer, 2026-11-09: "refresh should never stop")
const ASK_AGAIN_MS = 30000
export async function askPace(now: number) {
  if (pace.paused || pace.github || pace.busy || now < pace.askAt) return
  pace.askAt = now + ASK_AGAIN_MS
  await settle(null, false)
  if (pace.github) startWaits(now)
}

// A scheduled read of `who` ended at `now`. Paused: it was a person's read, it changes nothing. A change sets all three waits
// back to their lowest and pulls the next reads in; else that wait doubles
export async function observe(who: Reader, changed: boolean, now: number) {
  if (pace.paused) return
  await settle(who, changed)
  if (changed) pull(now)
}
// A press: the waits go back to their lowest and the next reads come at most that soon
export async function press(now: number) {
  if (pace.paused) return
  await settle(null, false)
  pull(now)
}
// Each next read comes at most one wait from now: a due time is pulled in when the wait got shorter, never pushed out
function pull(now: number) {
  if (!pace.github) return                                       // no waits: nothing is due
  board.nextCheck = Math.min(board.nextCheck, now + pace.github)
  pace.closedDue = Math.min(pace.closedDue, now + pace.github)
  pace.jiraDue = Math.min(pace.jiraDue, now + pace.jira)
  pace.urlsDue = Math.min(pace.urlsDue, now + pace.urls)
}

// The URLs WORK.md's checks wait on (checks.ts): each one's last status code; in $.store under checks:<session id>
export const checks = {
  codes: {} as Record<string, string>,
  running: false,
}

export const look = {
  theme: 'dark',                       // /config's theme: the Raster colours follow it
  surface: '',
  moving: [] as { key: string; tone: Tone }[],   // the spinners the last drawing holds
  frame: 0,
}

// This session's conversations with other sessions (peers.ts, talk.ts); kept in $.store under peers:<session id>
export const talk = {
  convo: {} as Convos,
  convoFor: '',                        // the session id they were loaded for
  open: [] as string[],                // peers whose whole conversation is shown
  composing: '',                       // the peer whose message box is open
  draft: [] as string[],               // its lines so far
}

// The calls one file's hooks make into another's. Each is set by the file that owns it, from its session.start, as a
// closure over its own $: the validator follows $ within one file only, so $ never crosses a file. A feature's own
// buttons and fields reach it through its own ui.press and ui.input hooks, matched by element key.
export const wire = {
  call: null as ((word: string, folder: string, ask?: object) => Promise<any>) | null,   // program.ts: ask the program `ticketboard`; throws why it failed
  refresh: (_fresh?: boolean): void => {},                 // register.tsx: read the board again (a planning step was seen; fresh: past gh's cache)
  read: async (): Promise<void> => {},                     // register.tsx: the board's first read, awaited (the start prompt's name needs the stories)
  pick: async (key: string): Promise<void> => {},          // register.tsx: show this story, as a press in the Stories view
  keepPick: async (): Promise<void> => {},                 // register.tsx: keep the story shown now as the pick, name the session
  refreshJira: (_now?: boolean): void => {},               // jira.ts: read Jira again (a story was picked; now: Refresh, past the cache)
  tell: async (text: string): Promise<void> => {},         // notices.ts: tell Claude, as the plugin's message
  afterRead: {} as Record<string, () => Promise<void>>,    // after each read, by feature (talk: load the conversations)
}

// The Sessions card's scrolling, as devboard's lists (scroll.ts): its first session, the ended ones unfolded, selected
// by a click in it (then it takes the wheel and the arrow keys), when, when the wheel last moved it; the pane's width
// and scroll as last drawn, for where a wheel tick lands
export const sessionsView = {
  top: 0, showEnded: false, selected: false, selectedAt: 0, lastWheel: -Infinity, cols: 0, offset: 0, bodyRows: 40,
}

// This session's board was opened: its status line shows and its timers read, from the lowest waits. True when
// it was not open before: the caller reads Jira then.
export async function activate(now: number): Promise<boolean> {
  if (board.active) return false
  board.active = true
  await settle(null, false)
  pace.jiraDue = pace.closedDue = now + pace.jira
  return true
}

// The few words under the prompt: the pause, else the story's; none in a session whose board was never opened
export const shown = () => (!board.active ? undefined : pace.paused ? pausedLine(pace.since) : board.problem || statusLine(board.data, jira.last))

// Why the board shows no story; and this session's id, once a read has found it
export const why = () => board.problem || (board.data && !board.data.ok && board.data.why) || 'The board has not been read yet. Press Refresh.'
export const sessionOf = () => (board.data && board.data.me ? board.data.me.sessionId : '')

// What the pane draws besides the board's data, from the state above
export const viewNow = (): View => ({
  paused: pace.paused ? pace.since : null,
  left: board.left, checking: board.checking, jira: jira.last, checks: checks.codes, view: board.view, showClosed: board.showClosed,
  opening: board.opening, starting: board.starting, offer: board.offer, fold: board.fold,
  talk: { convo: talk.convo, open: talk.open, composing: talk.composing, draft: talk.draft,
    top: sessionsView.top, showEnded: sessionsView.showEnded, selected: sessionsView.selected },
})

// A press that changes only what the pane shows: the view, the closed stories, a subtask's steps (kept for the module's
// life). False for any other press. Changes board only.
export function viewPress(what: string): boolean {
  const at = what.indexOf(':')
  const [word, arg] = at < 0 ? [what, ''] : [what.slice(0, at), what.slice(at + 1)]
  if (word === 'view') board.view = arg
  else if (word === 'stories-closed') board.showClosed = !board.showClosed
  else if (word === 'toggle') board.opened = board.opened.includes(arg) ? board.opened.filter((k) => k !== arg) : [...board.opened, arg]
  else return false
  return true
}
