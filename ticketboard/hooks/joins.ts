// @ts-nocheck: not converted yet (the TypeScript upgrade, step by step)
// ticketboard's joins: which channels this session joined, opened or wrote to, from what it did. Pure, no $.
// A channel counts when the session ran `/open-channel join <name> [alias]` (typed, or the Skill tool), started a
// Monitor on a channel file (the open-channel skill's watch), or wrote one (Write, Edit, a Bash append).
// A ref is { file } or { name, alias? }; read.py finds a name's file in the open-channel registry.

const FILE = /(\/[^\s'"`]*CHANNEL[^\s'"`/]*\.md)/i
const JOIN = /\bjoin\s+([\w.-]+)(?:[ \t]+([\w.-]+))?/

const isChannelFile = (p) => typeof p === 'string' && /CHANNEL[^/]*\.md$/i.test(p)

// One tool call's channel, if it has one: `input` holds the tool's arguments (on `tool.call` they sit on the event)
export function fromToolCall(tool, input) {
  const i = input || {}
  if (tool === 'Skill' && /(^|:)open-channel$/.test(String(i.skill || ''))) {
    const m = JOIN.exec(String(i.args || ''))
    return m ? { name: m[1], ...(m[2] ? { alias: m[2] } : {}) } : null
  }
  if (tool === 'Monitor') {
    const m = FILE.exec(String(i.command || ''))
    return m ? { file: m[1] } : null
  }
  if (tool === 'Write' || tool === 'Edit' || tool === 'MultiEdit') return isChannelFile(i.file_path) ? { file: i.file_path } : null
  if (tool === 'Bash') {
    const cmd = String(i.command || '')
    const m = FILE.exec(cmd)
    return m && /(>>|tee -a|cat >)/.test(cmd) ? { file: m[1] } : null
  }
  return null
}

// A prompt the person typed: "/open-channel join <name> [alias]", raw or as the transcript keeps a slash command
export function fromUserText(text) {
  const t = String(text || '')
  const m = /\/open-channel(?:<\/command-name>[\s\S]*?<command-args>)?\s*join\s+([\w.-]+)(?:[ \t]+([\w.-]+))?/.exec(t)
  return m ? { name: m[1], ...(m[2] ? { alias: m[2] } : {}) } : null
}

// Every channel ref in a transcript ($.session.messages() rows)
export function scan(messages) {
  const refs = []
  for (const m of messages || []) {
    if (m.role === 'user') {
      const r = fromUserText(m.text)
      if (r) refs.push(r)
    }
    for (const tu of m.toolUses || []) {
      const r = fromToolCall(tu.tool, tu.input)
      if (r) refs.push(r)
    }
  }
  return refs
}

// `refs` with `ref` added, unless it is there already (an alias learned later is kept); and whether it changed
export function add(refs, ref) {
  const same = refs.findIndex((r) => (ref.file ? r.file === ref.file : r.name === ref.name))
  if (same < 0) return { refs: [...refs, ref], changed: true }
  if (ref.alias && !refs[same].alias) return { refs: refs.map((r, i) => (i === same ? { ...r, alias: ref.alias } : r)), changed: true }
  return { refs, changed: false }
}

// The open-channel skill's join, as /open-channel takes it: the channel's name and this session's side
export const joinArgs = (c) => 'join ' + c.name + (c.me ? ' ' + c.me : '')

// The same in words, the fallback when the command cannot run: a plugin's prompt may not start with "/" (2.1.289:
// "a text beginning with / would run a command as the user; run one with $.command.run")
export const joinPrompt = (c) => 'Rejoin channel ' + c.name + (c.me ? ' as ' + c.me : '') + ': use the open-channel skill to join it (' +
  'join ' + c.name + (c.me ? ' ' + c.me : '') + '): read the log, answer what waits for you, and watch it.'

// The channels to join again by themselves now: joined in this session, still open, not watched, and not asked for in
// the last `againMs`. Any branch: the session works a PR's findings in that PR's own checkout or worktree.
export const due = (joined, asked, now, againMs) => (joined || []).filter((c) => c.state === 'open' && !c.watching &&
  !(c.file in asked && now - asked[c.file] < againMs))
