// The groom's lists and scopes, pure (the maintainer, 2026-10-07: "you can even groom the queue"), for the tool's usage text and the
// groom session. The turn a started item moves on and the record's summary run in Rust (board-window/src/cmds/groom.rs).
import { laneBy, type LaneId } from '../../devboard/hooks/reader/lanetable.ts'

const state = (id: LaneId) => laneBy('id', id)!.state!      // a lane's name in queue-turns.json and the groom record (lanetable.ts)
export const LISTS = [state('app'), state('bugs'), state('refactor'), state('tools')]
export const SCOPES: Record<string, string[]> = { queues: [state('app'), state('bugs'), state('refactor')], tools: [state('tools')],
  all: LISTS }                                      // the lists one groom session looks at (all: the model sweep's, every lane)

// Whether a summary line says the session did something: any of its counts is above 0
export const acted = (line: string) => line.split(' · ').some((p) => /^[1-9]\d* /.test(p))
