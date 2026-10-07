// tools/fixture.mjs: writes tests/fixture/data.js, the fixture's files (tickets/, sessions/) and facts.json as one
// module, under the made-up root /fixture: a test runs with no file system and cannot import .json.
//   node tools/fixture.mjs           write it again after changing the fixture
//   node tools/fixture.mjs --check   exit 1 when it is not current (check.sh)
import { readdirSync, readFileSync, statSync, writeFileSync, existsSync } from 'node:fs'
import { join, relative } from 'node:path'

const here = join(import.meta.dirname, '..', 'tests', 'fixture')
const files = {}
const walk = (dir) => {
  for (const name of readdirSync(dir).sort()) {
    const path = join(dir, name)
    if (statSync(path).isDirectory()) walk(path)
    else files['/fixture/' + relative(here, path)] = readFileSync(path, 'utf8')
  }
}
for (const top of ['tickets', 'sessions']) walk(join(here, top))
const facts = JSON.parse(readFileSync(join(here, 'facts.json'), 'utf8'))
const text = '// Written by tools/fixture.mjs from tests/fixture/{tickets,sessions,facts.json}: change those, then run it again.\n' +
  'export default ' + JSON.stringify({ files, facts }, null, 1) + '\n'
const out = join(here, 'data.js')
if (process.argv.includes('--check')) {
  const now = existsSync(out) ? readFileSync(out, 'utf8') : ''
  if (now !== text) {
    console.error('tests/fixture/data.js is not current: node tools/fixture.mjs')
    process.exit(1)
  }
} else {
  writeFileSync(out, text)
  console.log('wrote', out, Object.keys(files).length, 'files')
}
