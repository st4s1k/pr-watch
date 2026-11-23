// boards.js is what the program answers in each made-up world (the program's tests write it: UPDATE_FIXTURE=1 cargo test
// answer), by the name of the world in scenarios.json; "<world>, <key>" is the same world with that story picked
import type { Data, Jira } from '../../hooks/model.ts'

declare const BOARDS: Record<string, { probe: Record<string, unknown>; board: Data; jira: Jira }>
export default BOARDS
