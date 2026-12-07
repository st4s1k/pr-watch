// What the tool takes and what the fresh chat is told. Pure: no $, tested without stubs.
export const CLEAR_TOOL = {
  name: 'clear',
  description: 'Clear this chat at the end of the turn and resume from the hand-over: give key and name for a ticket\'s ' +
    'hand-over in WORK.md, or file for a session with no ticket. Call it only as the Settle section of the ticket ' +
    'workflow says, after the hand-over is written and checked. Then end the turn with the one line the skill gives; ' +
    'the clear happens by itself.',
  inputSchema: {
    type: 'object' as const,
    properties: {
      key: { type: 'string', description: 'The story or subtask key, e.g. ABC-123' },
      name: { type: 'string', description: 'The name in the WORK.md heading "## Hand-over <name>", e.g. ABC-7-acme-invoices' },
      file: { type: 'string', description: 'The hand-over file of a session with no ticket, under ~/.claude/projects/' },
    },
    required: [],
  },
}

export const KEY = /^[A-Z][A-Z0-9]+-\d+$/
export const NAME = /^[A-Za-z0-9][A-Za-z0-9._-]{0,80}$/

export type Handover = { key: string; name: string } | { file: string }

// The tool's input as a hand-over, or '' with the reason to give back. Pure.
export function parse(input: { key?: unknown; name?: unknown; file?: unknown }): Handover | string {
  const file = String(input.file || '').trim()
  if (file) return parseFile(file)
  const key = String(input.key || '').trim().toUpperCase()
  const name = String(input.name || '').trim()
  if (!KEY.test(key)) return 'Give a ticket key, such as ABC-123.'
  if (!NAME.test(name)) return 'Give the hand-over name, such as ABC-7-acme-invoices.'
  return { key, name }
}

function parseFile(file: string): Handover | string {
  if (file.startsWith('/') && file.endsWith('.md') && !/\/\.\.?\//.test(file)) return { file }
  return 'Give the hand-over file: an absolute path under ~/.claude/projects/, ending in .md.'
}

// The first prompt of the cleared chat. It cannot start with "/" (the engine refuses that). The skill holds the steps.
export const resumeText = (h: Handover) =>
  'file' in h
    ? `Resume from the hand-over file ${h.file}. Read it first, then load prw-ticket-workflow and follow "With no ticket" ` +
      'in its Settle section, its Resume steps.'
    : `Resume ${h.key}. Load your ticket-workflow skill (prw-ticket-workflow when you have none) and follow the Resume steps ` +
      `of its Settle section: read the "## Hand-over ${h.name}" section in the ticket's WORK.md first.`

// What /settle and /handover run: the team's ticket-workflow when there is one (it can change the Settle section), else
// PR Watch's. A team skill may lack the no-ticket part, so the args name PR Watch's.
export const SETTLE_SKILLS = { team: 'ticket-workflow', prw: 'prw-ticket-workflow' }
const noTicket = (command: string) =>
  `With no ticket, follow the part "With no ticket" of ${SETTLE_SKILLS.prw}'s Settle section, its ${command} steps`
export const settleArgs = 'Settle now: the user typed /settle. With a ticket, follow the Settle section only. ' +
  `${noTicket('/settle')}. Then stop.`
export const handoverArgs = (dir: string | null) =>
  'Hand over now: the user typed /handover. With a ticket, follow the Settle section only. ' +
  `${noTicket('/handover')}${dir ? `; the hand-over file goes in ${dir}` : ''}. Then stop.`
export const settleSkill = (teamHas: boolean) => (teamHas ? SETTLE_SKILLS.team : SETTLE_SKILLS.prw)
