// What the module keeps between hooks, in one place. A reload (each save under --plugin-dir, /reload-plugins) starts
// it over; session.start sets it again. What must outlive a reload is in $.store: the conversations, Jira's "seen",
// the auto-rejoin toggle.
import type { Ref } from './joins.ts'
import type { View } from './lines.ts'
import type { Convos, Data, Jira, Tone } from './model.ts'
import type { Io } from './reader/real.ts'
import { REJOINING_MS } from './timing.ts'

export const PANE = 'ticketboard'

export const board = {
  service: '',                         // this repo's name, set once the session is a service repo
  tickets: '',                         // the tickets folder (pr-watch's config, else ~/Workspace/tickets)
  stateDir: '',                        // pr-watch's state folder (its channels registry)
  cwd: '',
  pinned: '',                          // a key given to /ticketboard, the tool or a pick; '' follows the checked-out branch
  named: '',                           // the name this module last gave the session (/rename)
  nameDue: '',                         // a name for the session, given on rename.ts's next tick
  restored: false,                     // the pick this session kept ($.store pick:<session id>) was looked for
  known: false,                        // a story was found: only then do the timers read
  isOpen: false,
  data: null as Data | null,           // the reader's last answer
  problem: '',                         // why the last read failed, if it did
  inflight: null as Promise<void> | null,   // the read that runs now: one at a time
  opened: [] as string[],              // subtasks whose steps are shown
  view: 'board',                       // what the pane shows: the board, or the repo's stories to pick one from
  opening: null as { key: string; title: string } | null,   // a story picked a moment ago, while it is read
  starting: '',                        // a ticket started from the board (start.ts), until its story folder is read
  offer: '',                           // a key given to /ticketboard with no story folder: start.ts asks whether to start it
  showClosed: false,                   // the Stories view lists the closed stories too
  nextCheck: 0,                        // clock time of the next GitHub check while the pane is open
  left: null as number | null,         // seconds until then, drawn on the pane
  checking: false,                     // a read that asks GitHub runs now
  ticks: 0,
  nowMs: 0,                            // the clock at the last tick, for what is drawn
}

export const jira = {
  last: null as Jira | null,           // the last Jira read, apart from the board's own read
  seen: {} as Record<string, string>,  // the person's own "seen": ticket key → Jira updated; in $.store, for every session
  inflight: null as Promise<void> | null,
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

// The channels this session joined, opened or wrote to (joins.ts, channels.ts)
export const channels = {
  joined: [] as Ref[],
  rejoined: {} as Record<string, number>,   // channel file → clock time this board last asked the session to join it again
  auto: false,                         // rejoin by itself: off until the person turns it on; in $.store, for every session
}

// The calls one file's hooks make into another's. Each is set by the file that owns it, from its session.start, as a
// closure over its own $: the validator follows $ within one file only, so $ never crosses a file. A feature's own
// buttons and fields reach it through its own ui.press and ui.input hooks, matched by element key.
export const wire = {
  io: null as Io | null,                                   // facts.ts: the reader's way out, through $
  refresh: (): void => {},                                 // register.tsx: read the board again (a channel was joined)
  pick: async (key: string): Promise<void> => {},          // register.tsx: show this story, as a press in the Stories view
  keepPick: async (): Promise<void> => {},                 // register.tsx: keep the story shown now as the pick, name the session
  refreshJira: (): void => {},                             // jira.ts: read Jira again (a story was picked)
  afterRead: {} as Record<string, () => Promise<void>>,    // after each read, by feature (channels: rejoin what is due)
}

// The Sessions card's scrolling, as devboard's lists (scroll.ts): its first session, the ended ones unfolded, selected
// by a click in it (then it takes the wheel and the arrow keys), when, when the wheel last moved it; the pane's width
// and scroll as last drawn, for where a wheel tick lands
export const sessionsView = {
  top: 0, showEnded: false, selected: false, selectedAt: 0, lastWheel: -Infinity, cols: 0, offset: 0, bodyRows: 40,
}

// What the pane draws besides the board's data, from the state above
export const viewNow = (): View => ({
  left: board.left, checking: board.checking, auto: channels.auto, jira: jira.last, view: board.view, showClosed: board.showClosed,
  opening: board.opening, starting: board.starting,
  rejoining: Object.keys(channels.rejoined).filter((f) => board.nowMs - channels.rejoined[f]! < REJOINING_MS),
  talk: { convo: talk.convo, open: talk.open, composing: talk.composing, draft: talk.draft,
    top: sessionsView.top, showEnded: sessionsView.showEnded, selected: sessionsView.selected },
})
