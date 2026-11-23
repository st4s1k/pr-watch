// The planning steps a session is seen doing, before WORK.md can say so (the maintainer, 2026-10-08: "isn't it kinda
// out of sync?": the board said "Brief the ticket" while the session had checked the architecture and was surveying
// the repo). Steps 2 to 4 leave no file until WORK.md is written, so loading the skill a step uses marks that step:
// check-architecture or check-reference the architecture, ticket-briefing the brief. Kept in $.store by story key, for
// every session, so a reload or another session on the story sees it too; the reader takes it as `planned`.
import type { On } from 'claude-code'
import { board, wire } from './state.ts'

const STORE_KEY = 'planned'
export const SKILL_STEP: Record<string, string> = { 'check-architecture': 'Architecture', 'check-reference': 'Architecture', 'ticket-briefing': 'Brief' }

const kept = (v: unknown): Record<string, string[]> => (v && typeof v === 'object' ? v as Record<string, string[]> : {})

export function registerPlanning(on: On) {
  on('session.start', { isInteractive: true }, async ($, e, next) => {
    board.planned = kept(await $.store.get(STORE_KEY).catch(() => null))
    return next(e)
  })

  on('skill.prompt', async ($, e, next) => {
    const step = SKILL_STEP[e.skill.replace(/^.*:/, '')]
    const d = board.data
    if (step && d && d.ok && !board.away && !d.planning.done && !(board.planned[d.story.key] || []).includes(step)) {
      const all = { ...kept(await $.store.get(STORE_KEY).catch(() => null)), ...board.planned }   // another session's too
      board.planned = { ...all, [d.story.key]: [...(all[d.story.key] || []), step] }
      await $.store.set(STORE_KEY, board.planned).catch(() => {})                                  // else kept until a reload
      wire.refresh()
    }
    return next(e)
  })
}
