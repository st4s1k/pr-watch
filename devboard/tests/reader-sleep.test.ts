// The Mac's sleep (reader/sleep.ts): the watchdog's notes read from their file, a new note kept (those of an older
// start of the Mac, past 24 h or between two with the same sleep go; a reading a little lower is drift), the minutes
// slept between two times (spread evenly between two notes, never more than the time between them), and the stuck
// rule without them (reader/hang.ts).
import { expect } from 'claude-code/testing'
import { test } from './test.ts'
import { stuck } from '../hooks/reader/hang.ts'
import { noted, notes, noteText, sleptBetween, type Note } from '../hooks/reader/sleep.ts'

const NOW = 1_800_000_000                           // seconds since 1970
const ago = (minutes: number) => new Date((NOW - minutes * 60) * 1000)
const note = (minutesAgo: number, slept: number): Note => ({ at: NOW - minutesAgo * 60, slept })

test("the notes from their file's text, a line that is no note left out, and back", () => {
  const list = notes(`${NOW - 60} 10\nhalf\n${NOW} 70\n`)
  expect(list).toEqual([{ at: NOW - 60, slept: 10 }, { at: NOW, slept: 70 }])
  expect(noteText(list)).toBe(`${NOW - 60} 10\n${NOW} 70\n`)
  expect(notes('')).toEqual([])
})

test('a new note: an older start of the Mac, past 24 h and the middle of the same sleep go', () => {
  expect(noted([note(25 * 60, 0), note(60, 900), note(30, 50)], note(0, 60))).toEqual([note(30, 50), note(0, 60)])
  expect(noted([note(3, 50), note(2, 60), note(1, 60)], note(0, 60))).toEqual([note(3, 50), note(2, 60), note(0, 60)])
  expect(noted([], note(0, 60))).toEqual([note(0, 60)])
})

test("a reading a little lower than the last note is the clock's drift: the notes stay, the last note's sleep kept", () => {
  const night = [note(400, 600), note(30, 600 + 360 * 60)]
  expect(noted(night, note(0, 600 + 360 * 60 - 1))).toEqual([...night, note(0, 600 + 360 * 60)])
  expect(noted(night, note(0, 0))).toEqual([note(0, 0)])     // far lower: the Mac started again
})

test('the minutes slept between two times: spread evenly between two notes, none outside them', () => {
  const list = [note(60, 0), note(50, 0), note(0, 48 * 60)]   // asleep 48 of the last 50 min
  expect(sleptBetween(list, ago(52), ago(0))).toBe(48)
  expect(sleptBetween(list, ago(25), ago(0))).toBe(24)
  expect(sleptBetween(list, ago(60), ago(50))).toBe(0)
  expect(sleptBetween(list, ago(90), ago(70))).toBe(0)        // before the first note
  expect(sleptBetween([note(10, 0), note(9, 3600)], ago(10), ago(9))).toBe(1)   // never more than the time between
  expect(sleptBetween([], ago(52), ago(0))).toBe(0)
})

test('a stage 52 min quiet (usually 15) is stuck awake, not with 48 min of them asleep', () => {
  const asleep = [note(53, 600), note(49, 600), note(0, 600 + 48 * 60)]
  expect(stuck(ago(0), ago(52), null, 15)).toBe(true)
  expect(stuck(ago(0), ago(52), null, 15, asleep)).toBe(false)
  expect(stuck(ago(0), ago(120), ago(52), 15, asleep)).toBe(false)   // its newest sign of life before the sleep
})
