// tools/fixture.mjs: writes tests/fixture/data.js, the fixture's files (tickets/, sessions/) and facts.json as one
// module, under the made-up root /fixture: a test runs with no file system and cannot import .json. The program's tests
// (crates/ticketboard, `UPDATE_FIXTURE=1 cargo test answer`) write the other two modules: board.js, its whole answer on
// that fixture, and boards.js, its answers in the made-up worlds of scenarios.json. The plugin's tests answer from those.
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
const check = process.argv.includes('--check')
const put = (name, body) => {
  const out = join(here, name)
  if (!check) return writeFileSync(out, body), console.log('Wrote', out)
  if ((existsSync(out) ? readFileSync(out, 'utf8') : '') !== body) {
    console.error('tests/fixture/' + name + ' is out of date. Run node tools/fixture.mjs.')
    process.exit(1)
  }
}
put('data.js', text)
