// The arguments of this mod's own tool, so a tool.call hook on it sees them typed
import 'claude-code'
declare module 'claude-code' {
  interface McpToolInputs {
    'mcp__ticket-settle__clear': { key?: string; name?: string; file?: string }
  }
}
