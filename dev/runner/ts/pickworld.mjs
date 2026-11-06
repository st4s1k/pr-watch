// The PickWorld of runner/ts/testpick.ts, read for real in the tests job's checkout (../pr-watch-work/test): git's
// changed files, PR Watch's own tests/changed.py and its test files.
import { spawnSync } from 'node:child_process'
import { existsSync, readdirSync } from 'node:fs'
import { join } from 'node:path'
import { splitLines } from '../../devboard/hooks/reader/io.ts'
import { git, isDir, readText } from './world.mjs'

const CLASS = /^class (\w+)\(([^)]*)\):/gm             // a class at a line's start, and its bases
const files = (folder) => (isDir(folder) ? readdirSync(folder).sort() : [])
const modules = (folder) => files(folder).filter((f) => /^test_\w+\.py$/.test(f)).map((f) => f.slice(0, -3))   // test_x

// <test>: the checkout
export function pickWorld(test) {
  return {
    changedSince: (from, sha) => {
      const ran = git(test, 'diff', '--name-only', `${from}..${sha}`)
      return ran.status === 0 ? splitLines(ran.stdout ?? '') : null
    },
    covering: (changed) => {                        // it failing: every test, so nothing is skipped by mistake
      if (!existsSync(join(test, 'tests', 'changed.py'))) return []   // the Python tests are gone: none covers a file
      const ran = spawnSync('/usr/bin/python3', ['tests/changed.py', ...changed],
        { cwd: test, encoding: 'utf8', env: { ...process.env, PYTHONDONTWRITEBYTECODE: '1' } })
      return ran.status === 0 ? splitLines(ran.stdout ?? '') : ['ALL']
    },
    everyTest: () => [
      ...modules(join(test, 'tests')),
      ...files(join(test, 'bin')).filter((f) => existsSync(join(test, 'bin', f, 'tests', '__init__.py')))
        .flatMap((f) => modules(join(test, 'bin', f, 'tests')).map((m) => `${f}.tests.${m}`)),
    ],
    pageClasses: () => {                            // one not plainly a TestCase: none, so test_pages runs whole
      const found = [...readText(join(test, 'tests', 'test_pages.py')).matchAll(CLASS)]
      return found.every((m) => /\bTestCase\b/.test(m[2])) ? found.map((m) => m[1]) : []
    },
  }
}
