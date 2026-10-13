// board.js is the program's board on the ABC-100 fixture (its answer test writes it: UPDATE_FIXTURE=1 cargo test answer): typed as the board reads it
import type { BoardData } from '../../hooks/model.ts'

declare const BOARD: BoardData & { jira: NonNullable<BoardData['jira']> }
export default BOARD
