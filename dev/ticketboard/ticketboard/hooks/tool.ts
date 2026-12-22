// The tool Claude calls when the ticket-workflow skill starts or resumes a ticket (register.tsx answers it)
export const OPEN_TOOL = {
  name: 'open',
  description: 'Open the ticket board: a pane with one Jira story\'s progress (its subtasks, their steps 7 to 11 of the ' +
    'ticket-workflow skill, the acceptance criteria, what is next and what waits), read from the story folder\'s ' +
    'WORK.md, git and gh. Call it when starting or resuming work on a ticket, with the story or subtask key, once ' +
    'the ticket\'s Jira export is in the tickets folder. Read only.',
  inputSchema: {
    type: 'object' as const,
    properties: { key: { type: 'string', description: 'The story or subtask key, e.g. ABC-123' } },
    required: ['key'],
  },
}

// Claude Code's types know only the tools of the machine that wrote them, so the board names its own
declare module 'claude-code' {
  interface McpToolInputs {
    mcp__ticketboard__open: { key: string }
  }
}

export const KEY = /^[A-Z][A-Z0-9]+-\d+$/
