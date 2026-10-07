// The runner's parts in TypeScript, by node: the files they read and write, then the part itself (runner/ts/*.ts,
// pure). run-queue.sh calls it through ts (runner/ts.sh):
//   node cli.mjs tests-state <file> <state> [tag] [detail]   tests-job.json after that step of the tests job
// A wrong call says how and exits 2.
import { mkdirSync, readFileSync, renameSync, writeFileSync } from 'node:fs'
import { dirname } from 'node:path'
import { testsJobFile } from '../../devboard/hooks/statefiles.ts'
import { isTestsJobStep, testsJobNext, TESTS_JOB_STEPS } from './testsjob.ts'

const USAGE = 'usage: node cli.mjs tests-state <file> <' + TESTS_JOB_STEPS.join('|') + '> [tag] [detail]'

const readJson = (path) => {                         // none or bad JSON: undefined
  try {
    return JSON.parse(readFileSync(path, 'utf8'))
  } catch {
    return undefined
  }
}

const writeWhole = (path, data) => {                 // never half a file: the board may read it any moment
  mkdirSync(dirname(path), { recursive: true })
  writeFileSync(path + '.tmp', JSON.stringify(data, null, 1))
  renameSync(path + '.tmp', path)
}

const [command, file, step, tag = '', detail = ''] = process.argv.slice(2)
if (command !== 'tests-state' || !file || !step || !isTestsJobStep(step) || process.argv.length > 7) {
  console.error(USAGE)
  process.exit(2)
}
writeWhole(file, testsJobNext(testsJobFile(readJson(file)), step, tag, detail, new Date()))
