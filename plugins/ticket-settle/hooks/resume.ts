// What the tool takes and what the fresh chat is told. Pure: no $, tested without stubs.
export const CLEAR_TOOL = {
  name: 'clear',
  description: 'Clear this chat at the end of the turn and resume the ticket from its hand-over in WORK.md. Call it only ' +
    'as the ticket-settle skill says, after the hand-over section is written and checked. Then end the turn with the ' +
    'one line the skill gives; the clear happens by itself.',
  inputSchema: {
    type: 'object' as const,
    properties: {
      key: { type: 'string', description: 'The story or subtask key, e.g. ABC-123' },
      name: { type: 'string', description: 'The name in the WORK.md heading "## Hand-over <name>", e.g. ABC-7-acme-invoices' },
    },
    required: ['key', 'name'],
  },
}

export const KEY = /^[A-Z][A-Z0-9]+-\d+$/
export const NAME = /^[A-Za-z0-9][A-Za-z0-9._-]{0,80}$/

export type Handover = { key: string; name: string }

// The tool's input as a hand-over, or '' with the reason to give back. Pure.
export function parse(input: { key?: unknown; name?: unknown }): Handover | string {
  const key = String(input.key || '').trim().toUpperCase()
  const name = String(input.name || '').trim()
  if (!KEY.test(key)) return 'Give a ticket key, such as ABC-123.'
  if (!NAME.test(name)) return 'Give the hand-over name, such as ABC-7-acme-invoices.'
  return { key, name }
}

// The first prompt of the cleared chat. It cannot start with "/" (the engine refuses that). The skill holds the steps.
export const resumeText = (h: Handover) =>
  `Resume ${h.key}. Load your ticket-workflow skill (prw-ticket-workflow when you have none) and follow the Resume steps ` +
  `of its Settle section: read the "## Hand-over ${h.name}" section in the ticket's WORK.md first.`

// What /settle runs: the team's ticket-workflow when there is one (it can change the Settle section), else PR Watch's.
export const SETTLE_SKILLS = { team: 'ticket-workflow', prw: 'prw-ticket-workflow' }
export const settleArgs = 'Settle now: the user typed /settle. Follow the Settle section only, then stop.'
export const settleSkill = (teamHas: boolean) => (teamHas ? SETTLE_SKILLS.team : SETTLE_SKILLS.prw)
