// board.js is the reader's board on the ABC-100 fixture (tools/fixture.mjs writes it): typed as the board reads it
import type { BoardData } from '../../hooks/model.ts'

declare const BOARD: BoardData & { jira: NonNullable<BoardData['jira']> }
export default BOARD
