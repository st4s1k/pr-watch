// ticketboard's layout: the reader's answer laid out as cards of rows for a given width. Pure, no $.
// The look: rounded cards with padding (story, next, planning, subtasks, branches, acceptance, Jira, Slack, sessions),
// a gradient story bar, one segmented track per subtask, a dot and a word for its state, opened steps as a
// small tree, keycap buttons under the cards. Each card's rows are built in rows/; this file puts them in order.
import type { Data, Jira } from './model.ts'
import { jiraRows, slackRows } from './rows/jira.ts'
import { acceptanceCard, nextCard } from './rows/next.ts'
import { sessionRows, type Talk } from './rows/sessions.ts'
import { stackCard } from './rows/stack.ts'
import { offerNodes, openingNodes, startingNodes, STORIES_BTN, storyNodes } from './rows/stories.ts'
import { planningCard, storyCard } from './rows/story.ts'
import { subtasksCard } from './rows/subtasks.ts'
import { buttonRow, card, cardWidth, EDGE_X, EDGE_Y, fit, innerWidth, T, wrap, type BoardNode, type Row, type Seg } from './rows/text.ts'

export { accSummary } from './rows/next.ts'
export { cardWidth, CARD_PAD, EDGE_X, EDGE_Y, innerWidth, rowWidth, segWidth } from './rows/text.ts'

// What the board shows besides the reader's answer: the countdown, a refresh running, the last Jira read, the view
// (board or stories), the closed stories folded or not, the talks, the cards the person opened or shut
export type View = {
  left?: number | null; checking?: boolean; jira?: Jira | null
  view?: string; showClosed?: boolean; offer?: string; talk?: Partial<Talk>; opening?: { key: string; title: string } | null; starting?: string
  fold?: Record<string, boolean>
}

// The board as nodes: cards ({ k: 'card', key, rows }) laid out for innerWidth(cols), and loose rows (the buttons)
// for cardWidth(cols). Story, then next, what to do, read first (the maintainer, 2026-10-08: "prettier, more modern,
// better UI/UX"); planning (until done), subtasks, branches, acceptance, Jira, Slack, sessions; the buttons under
// them. Jira and sessions are one line while nothing in them needs the person, open or shut as the person last chose
// (view.fold).
export function board(data: Data | null, cols: number, opened: string[] = [], problem = '', view: View = {}): BoardNode[] {
  const w = innerWidth(cols)
  if (view.offer) return offerNodes(view.offer, (data && data.stories) || [], w)
  if (view.opening) return openingNodes(view.opening, w)
  if (view.starting && (!data || !data.ok)) return startingNodes(view.starting, w)
  if (view.view === 'stories' && data && data.service) return storyNodes({ ...data, stories: data.stories || [] }, w, Boolean(view.showClosed), Boolean(view.checking))
  if (!data || !data.ok) {
    const nodes: BoardNode[] = [card('why', wrap(problem || (data && data.why) || 'Reading…', w).map((t, i) => ({ key: 'why' + (i || ''), segs: [T(t, { d: true })] })))]
    if (data && (data.stories || []).length) nodes.push(buttonRow([STORIES_BTN]))
    return nodes
  }
  const nodes: BoardNode[] = [storyCard(data, w, problem, view)]
  const next = nextCard(data, w)
  if (next) nodes.push(next)
  if (!data.planning.done) nodes.push(planningCard(data, w))
  if (data.subtasks.length) nodes.push(subtasksCard(data.subtasks, w, opened))
  if ((data.stack || []).length) nodes.push(stackCard(data.stack, data.subtasks, w, data.service))
  if (data.acceptance.total) nodes.push(acceptanceCard(data.acceptance, w))
  const fold = view.fold || {}
  const more: [string, Row[]][] = [
    ['jira', jiraRows(view.jira || data.jira, w, data.story.key, fold.jira)],   // the story, its subtasks, links, what is new
    ['slack', slackRows(data.slack || [], w)],                                // the thread links in the notes
    ['sessions', sessionRows(data, w, view.talk || {}, fold.sessions)],       // the other sessions on this Mac, to message
  ]
  for (const [key, rows] of more) if (rows.length) nodes.push(key === 'sessions' ? { ...card(key, rows), selected: Boolean(view.talk?.selected) } : card(key, rows))
  // Keycap buttons under the cards, in line with the cards' text
  const buttons: Seg[] = []
  if (data.buttons.work) buttons.push({ btn: { key: 'work', label: 'Open WORK.md', press: 'open:work', plain: true, hotkey: 'w' } })
  if ((data.stories || []).length) buttons.push(STORIES_BTN)
  buttons.push({ btn: { key: 'refresh', label: 'Refresh', press: 'refresh', plain: true, hotkey: 'r' } })
  nodes.push(buttonRow(buttons, view.checking))
  return nodes
}

// Every row of the board, cards opened up: for tests and for counting the pane's height
export const allRows = (nodes: BoardNode[]): Row[] => nodes.flatMap((n) => (n.k === 'card' ? n.rows : [n]))
// Where a card is in the pane's body: its first row and its height, from the top of the drawing; null when it is not
// drawn. The wheel over it, and not elsewhere, moves it once it is selected (scroll.ts)
export function cardBox(nodes: BoardNode[], cols: number, key: string): { top: number; left: number; width: number; height: number } | null {
  const i = nodes.findIndex((n) => n.k === 'card' && n.key === key)
  return i < 0 ? null : { top: tops(nodes)[i]!, left: EDGE_X, width: cardWidth(cols), height: rowsOf(nodes[i]!) }
}

const rowsOf = (n: BoardNode) => (n.k === 'card' ? n.rows.length + 2 : 1)
// Where each node starts in the pane's body: the top margin, then each node and the gap after it
export function tops(nodes: BoardNode[]): number[] {
  let top = EDGE_Y
  return nodes.map((n) => { const at = top; top += rowsOf(n) + 1; return at })
}
// How many of a node's rows are scrolled away above the pane's window, `offset` its first row
export const hiddenRows = (nodes: BoardNode[], i: number, offset: number) => Math.min(rowsOf(nodes[i]!), Math.max(0, offset - tops(nodes)[i]!))

export const height = (nodes: BoardNode[]) => 2 * EDGE_Y + nodes.reduce((h, n) => h + (n.k === 'card' ? n.rows.length + 2 : 1), 0) +
  Math.max(0, nodes.length - 1)

// The few words under the prompt
export const statusLine = (data: Data | null, jira: Jira | null) => (data && data.ok
  ? data.status + (jira && jira.ok && jira.new ? ` · ${jira.new} new on Jira` : '') : undefined)
