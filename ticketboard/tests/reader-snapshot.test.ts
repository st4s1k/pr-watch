// The TypeScript reader gives what read.py gave on the fixture: tests/fixture/board.js, its folder written as FIXTURE
import { expect, test } from 'claude-code/testing'
import BOARD from './fixture/board.js'
import { CHANNEL, read } from './readkit.ts'

test('on the fixture, the board is the one read.py read', async () => {
  const mine = JSON.parse(JSON.stringify(await read({ joined: [{ file: CHANNEL }], jiraSeen: {} })))
  const theirs = JSON.parse(JSON.stringify(BOARD).split('FIXTURE/fixture').join('/fixture'))
  for (const k of Object.keys(theirs)) expect([k, mine[k]]).toEqual([k, theirs[k]])
  expect(Object.keys(mine).sort()).toEqual(Object.keys(theirs).sort())
})
