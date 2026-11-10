// The world of queue-add's fold proposal (queueadd.ts propose), read and written for real: the items that share files with the new
// one (`prw-dev run overlap`, the Rust program last built, run as groomworld.mjs runs groom-check), the lane's building item, and one
// short Sonnet session whose answer is its last lines. <f>: world.mjs's folders(); <lane>: the new item's queue folder
import { spawnSync } from 'node:child_process'
import { programOf } from './boardread.mjs'
import * as queuedir from './queuedir.mjs'
import { readText } from './world.mjs'

const SETTINGS = { model: 'sonnet', effort: 'low', flows: '' }   // a question of a few minutes, not a build

export function proposeWorld(f, lane) {
  let looks = 0
  return {
    overlap: (id) => {                              // no program, or it failed: no lines, so no session
      const ran = spawnSync(programOf(f.t), ['run', 'overlap', id], { encoding: 'utf8', timeout: 60000,
        env: { ...process.env, PR_WATCH_TOOLS: f.t, PR_WATCH_REPO: f.repo } })
      return ran.status === 0 ? (ran.stdout ?? '').split('\n').filter(Boolean) : []
    },
    building: (title) => queuedir.isBuilding(lane, title),
    session: async (prompt) => {
      const { sessionIn } = await import('./sessionworld.mjs')
      const end = await sessionIn(f, f.repo)(prompt, 'queue-add', { settings: SETTINGS, over: () => looks++ > 0 })   // a Pause: not started, never waited for
      return end.answer ? readText(end.answer) : ''
    },
    print: (line) => console.log(line),
  }
}
