// The failed tests and checks in a suite log, as tests/run.sh writes it, for the board and the tests job (failedLines:
// runner/ts/suite.ts and bugitems.ts); it was runner/failed-tests.py's reading, gone since the shipping moved to
// TypeScript.
// A test: a "FAIL: " or "ERROR: " head, the traceback, then the exception's line, the first after the traceback that
// starts at the left. A check of tests/run.sh that is no test: its "== <name>" section ends in "FAIL <words>", with
// the file:line places it names. Names may hold any letter, as Python's \w; Python's own rules for rare control
// characters (a form feed inside an error) are not copied.
import { cut } from '../text.ts'

export const HEAD = /^(FAIL|ERROR): (\S+) \(([\p{L}\p{N}_.]+)\)/u
export const SEP = /^(-{20,}|={20,})$/
export const NOT_THE_ERROR = ['Traceback', 'During handling', 'The above exception']

export type Failure = { kind: string; test: string; klass: string; error: string }
export type Check = { name: string; words: string; where: string[] }

// A line that is the error itself: at the left, no traceback head
export const isError = (line: string) => !!line.trim() && !/^\s/.test(line) && !NOT_THE_ERROR.some((n) => line.startsWith(n))

// Each failed test once, in the log's order, with the first line of its error ("(no error line)" when none)
export function failures(lines: string[]): Failure[] {
  const found: Failure[] = []
  const seen = new Set<string>()
  let current: string[] | null = null
  let traced = false
  const close = (error: string) => {
    if (current) {
      const key = current[1] + ' ' + current[2]
      if (!seen.has(key)) {
        seen.add(key)
        found.push({ kind: current[0]!, test: current[1]!, klass: current[2]!, error })
      }
    }
    current = null
  }
  for (const line of lines) {
    const head = HEAD.exec(line)
    if (head || (current && SEP.test(line) && traced)) close('(no error line)')
    if (head) {
      current = [head[1]!, head[2]!, head[3]!]
      traced = false
    } else if (current && line.startsWith('Traceback')) traced = true
    else if (current && traced && isError(line)) close(line.trim())
  }
  close('(no error line)')
  return found
}

// Each section of tests/run.sh whose own FAIL line says it failed (a test's "FAIL: " head is not one)
export function checks(lines: string[]): Check[] {
  const found: Check[] = []
  let section: string | null = null
  let where: string[] = []
  for (const line of lines) {
    const head = /^== (.+)$/.exec(line)
    if (head) {
      section = head[1]!.trim()
      where = []
      continue
    }
    const at = /^([\p{L}\p{N}_./-]+:\d+):/u.exec(line)
    if (at && section && where.length < 6) where.push(at[1]!)
    const failed = /^FAIL (?!:)(.+)$/.exec(line)
    if (failed && section && section !== 'tests') {
      // the section's places so far and after, as failed-tests.py names them
      found.push({ name: 'check.' + section.toLowerCase().replace(/[^a-z0-9]+/g, '-').replace(/^-+|-+$/g, ''), words: failed[1]!, where })
    }
  }
  return found
}

const WIDTH = 160                                      // a longer line is cut, with "…"

// A plugin's test keeps its full name (reviews.tests.test_api.A.test_a): tests/run.sh runs that name, not reviews.test_api
// (the maintainer's item, 2026-10-25); only the top folder's own "tests." goes.
// The lines runner/failed-tests.py printed, one per failure: "<FAIL|ERROR> <module.Class.test>: <error>" for each test,
// then "FAIL check.<name>: <words> (<file:line>, …)" for each check
export function failedLines(lines: string[]): string[] {
  const tests = failures(lines).map((f) => `${f.kind} ${f.klass.replace(/^tests\./, '')}.${f.test}: ${f.error}`)
  const named = checks(lines).map((c) => `FAIL ${c.name}: ${c.words}` + (c.where.length ? ` (${c.where.join(', ')})` : ''))
  return [...tests, ...named].map((line) => cut(line, WIDTH))
}
