// tools/fixture.mjs: writes tests/fixture/data.js, the fixture's files (tickets/, sessions/) and facts.json as one
// module, under the made-up root /fixture: a test runs with no file system and cannot import .json. Then board.js, the
// reader's whole answer on that fixture, which the mod's layout tests draw and tests/reader-snapshot.test.ts holds.
// Then boards.json, the same reader's answers in the made-up worlds of scenarios.json, which the Rust program's tests hold.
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
// The board: what tests/readkit.ts's read() gives with Jira read
const { build } = await import('../hooks/reader/build.ts')
const { FakeFacts, CWD, TICKETS } = await import('../tests/fakefacts.ts')
const fake = new FakeFacts(facts, files)
const board = await build(fake, { cwd: CWD, key: '', tickets: TICKETS, state: '', jiraSeen: {}, now: '12:52' })
put('board.js', '// Written by tools/fixture.mjs: the reader\'s board on the fixture.\nexport default ' + JSON.stringify(board, null, 1) + '\n')
// The boards the Rust reader (crates/ticketboard, `ticketboard board`) must give too: each made-up world of
// tests/fixture/scenarios.json (facts and files changed, edits to a file's text, outside git) read by this TypeScript
// reader, by name. The Rust test src/tests/answer.rs holds the same answers, so the two agree beyond the fixture.
const scenarios = JSON.parse(readFileSync(join(here, 'scenarios.json'), 'utf8'))
const boards = {}
for (const s of scenarios) {
  const world = fake.with(s.facts || {}, s.files || {})
  for (const [path, old, now] of s.edits || []) {
    if (!world.fs[path]?.includes(old)) throw new Error(s.name + ': ' + path + ' has no ' + old)
    world.fs[path] = world.fs[path].split(old).join(now)
  }
  if (s.outside_git) world.root = async () => ''
  const { key, seen, now, planned } = s.ask
  boards[s.name] = await build(world, { cwd: s.cwd || CWD, key, tickets: TICKETS, state: '', jiraSeen: seen, now, planned })
}
put('boards.json', JSON.stringify(boards, null, 1) + '\n')
