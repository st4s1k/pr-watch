// The reader, in the mod's own environment, gives the board tools/fixture.mjs wrote with it under Node (board.js was
// read.py's answer until 0.20.0, and the TypeScript reader matched it on the fixture and on four real stories)
import { expect, test } from 'claude-code/testing'
import BOARD from './fixture/board.js'
import { CHANNEL, read } from './readkit.ts'

test('on the fixture, the board is the one board.js holds', async () => {
  const mine = JSON.parse(JSON.stringify(await read({ joined: [{ file: CHANNEL }], jiraSeen: {} })))
  const theirs = JSON.parse(JSON.stringify(BOARD))
  for (const k of Object.keys(theirs)) expect([k, mine[k]]).toEqual([k, theirs[k]])
  expect(Object.keys(mine).sort()).toEqual(Object.keys(theirs).sort())
})
