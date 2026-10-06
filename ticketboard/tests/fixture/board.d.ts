// board.js is read.py --json on the ABC-100 fixture (tests/test_read.py --update writes it): typed as the board reads it
import type { BoardData } from '../../hooks/model.ts'

declare const BOARD: BoardData & { jira: NonNullable<BoardData['jira']> }
export default BOARD
