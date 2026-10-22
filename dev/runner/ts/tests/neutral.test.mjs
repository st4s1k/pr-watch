// A mockup drawn into PR Watch's tracked files shows neutral names (pictures/neutral.ts, neutral.mjs): its ticket keys,
// repos, login and teammates' names (the word lists', and the logins and names in PR Watch's authors.json) are swapped
// in the page's text, never in its tags, styles or scripts, and a picture inside it is blurred. Found 2026-10-13: parts
// 1 to 4 of "My PRs' opened card ..." put real names in tests/looks/, and rules-grid's mockup kept a login from
// authors.json. Run by node's own test runner:
//   node --test runner/ts/tests/*.test.mjs
import assert from 'node:assert/strict'
import { spawnSync } from 'node:child_process'
import { mkdirSync, writeFileSync } from 'node:fs'
import { dirname, join } from 'node:path'
import { test } from 'node:test'
import { page, swap } from '../../../pictures/neutral.ts'
import { authors, configured, known, listed, pairs, WORDS } from '../../../pictures/neutral.mjs'
import { tempDir } from './tempdir.mjs'

const NONE = '/nonexistent/neutral-words.local.txt'
process.env.NEUTRAL_WORDS = NONE                     // not this Mac's own list (this file's node only)
const CONFIG = { me: 'jdoe', jira_site: 'https://corp.atlassian.net/', jira_team: 'Corp Crew',
  repos: [{ repo: 'Corp-Org/corp-svc-comet', name: 'comet' }, { repo: 'Corp-Org/corp-svc-orbit', name: 'orbit' }],
  reference_repos: ['~/Workspace/corp-architecture'] }

// A file in the test's own folder, JSON unless text; its path
const file = (dir, name, data) => {
  const path = join(dir, name)
  mkdirSync(dirname(path), { recursive: true })
  writeFileSync(path, typeof data === 'string' ? data : JSON.stringify(data))
  return path
}

test("ticket keys become the gallery's; its own keys stay", () => {
  assert.equal(swap("[XYZ-4672] waits for XYZ-3937's session · QRS-023-x · API-12, ABC-123, UTF-8", []),
    "[API-4672] waits for API-3937's session · API-023-x · API-12, ABC-123, UTF-8")
})

test('a word keeps its case, only whole words or one part of a CamelCase name match, the longest wins', () => {
  assert.equal(swap('Bruno: why? BRUNO bruno Brunella', [['Bruno', 'Lena']]), 'Lena: why? LENA lena Brunella')
  const words = [['Invoice', 'Ledger'], ['orders', 'jobs']]
  assert.equal(swap('InvoiceGradingConfig.java · nxtInvoice · borders', words), 'LedgerGradingConfig.java · nxtLedger · borders')
  assert.equal(swap('v2Invoice · Invoice2 · ORDERSService · Invoices · nxtinvoice', words),
    'v2Ledger · Ledger2 · JOBSService · Invoices · nxtinvoice')
  assert.equal(swap('Corp-Org/corp-svc-comet and comet', [['comet', 'api'], ['Corp-Org/corp-svc-comet', 'acme/api']]),
    'Acme/api and api')
})

test("the config's real words each get a neutral one; the GitHub host and its company word too", (t) => {
  const dir = tempDir(t, 'neutral')
  const found = Object.fromEntries(configured(file(dir, 'config.json', CONFIG)))
  assert.equal(found.jdoe, 'you')
  assert.equal(found['corp.atlassian.net'], 'example.atlassian.net')
  assert.equal(found['Corp Crew'], 'Team')
  assert.deepEqual([found.comet, found['corp-svc-comet'], found['Corp-Org']], ['api', 'api', 'acme'])
  assert.equal(found['Corp-Org/corp-svc-orbit'], 'acme/web')
  assert.equal(found['corp-architecture'], 'reference')
  const hosts = configured(file(dir, 'hosts.json', { github_host: 'github.corp88.com', jira_site: 'corp.atlassian.net' }))
  assert.equal(swap("Can't reach github.corp88.com · corp88 · Corp", hosts), "Can't reach github.example.com · acme · Acme")
  assert.deepEqual(configured(join(dir, 'none.json')), [])
  assert.deepEqual(configured(file(dir, 'broken.json', '{not json')), [])
})

test('a word list reads pairs, skips comments and blank lines; a key in small letters goes by it', (t) => {
  const path = file(tempDir(t, 'neutral'), 'words.txt',
    '# a comment = not a pair\n\nBruno = Lena   # a teammate\nbruno-silva = alex-kim\nXYZ = API\n')
  assert.deepEqual(listed(path), [['Bruno', 'Lena'], ['bruno-silva', 'alex-kim'], ['XYZ', 'API']])
  assert.equal(swap('channel xyz-4271-schema', listed(path)), 'channel api-4271-schema')
})

test("the real words come from this Mac's own list beside the shipped one; the shipped one names nobody, git ignores the Mac's", (t) => {
  const dir = tempDir(t, 'neutral')
  t.after(() => (process.env.NEUTRAL_WORDS = NONE))
  process.env.NEUTRAL_WORDS = file(dir, 'neutral-words.local.txt', 'Bruno = Lena\n')
  assert.deepEqual(known(), [['Bruno', 'Lena']])
  process.env.NEUTRAL_WORDS = NONE
  assert.deepEqual(known(), [])
  assert.deepEqual(listed(WORDS), [], 'real words go in neutral-words.local.txt')
  const ignored = spawnSync('git', ['-C', dirname(WORDS), 'check-ignore', '-q', 'neutral-words.local.txt'])
  assert.equal(ignored.status, 0, 'git ignores neutral-words.local.txt')
})

test("the page swaps its text and a field's shown value only, and blurs its pictures", () => {
  const made = page('<html><head><style>.comet { color: red } /* Bruno */</style></head><body>' +
    '<b class="comet" title="XYZ-1">comet</b> #195 · Bruno: “why?” <img src="today.png">' +
    '<script>const who = "Bruno";</script> after XYZ-9</body></html>', [['comet', 'api'], ['Bruno', 'Lena']])
  assert.ok(made.includes('<style>.comet { color: red } /* Bruno */</style>'))
  assert.ok(made.includes('<b class="comet" title="XYZ-1">api</b> #195 · Lena: “why?”'))
  assert.ok(made.includes('<script>const who = "Bruno";</script> after API-9'))
  assert.ok(made.slice(0, made.indexOf('</head>')).includes('filter: blur(5px)'))
  assert.ok(page('<input class="comet" value="XYZ-1 comet" placeholder="Bruno">', [['comet', 'api'], ['Bruno', 'Lena']])
    .endsWith('<input class="comet" value="API-1 api" placeholder="Lena">'))
  const bare = page('<p>XYZ-1</p>', [])
  assert.ok(bare.endsWith('<p>API-1</p>') && bare.includes('blur'))
})

test('each login and name in authors.json gets a gallery one, yours "you"; past the gallery, a numbered one', (t) => {
  const dir = tempDir(t, 'neutral')
  const config = (data, me = 'jdoe', name = 'config.json') => {
    file(dir, 'state/authors.json', data)
    return file(dir, name, { me, state_dir: join(dir, 'state') })
  }
  assert.deepEqual(authors(config({ names: { 'github.corp.com/zwong': { name: 'Zoe Wong', at: 1 },
    'github.corp.com/bsilva': { name: 'Bruno Silva', at: 1 }, 'github.corp.com/jdoe': { name: 'Jane Doe', at: 1 },
    'github.corp.com/kim': { name: 'kim', at: 1 } },
  prs: [['comet#1', 'BSilva'], ['comet#2', 'alee'], ['comet#3', 'jdoe']] })),
  [['alee', 'dora-ivy'], ['bsilva', 'ana-lee'], ['Bruno Silva', 'Ana Lee'], ['kim', 'bo-reid'], ['zwong', 'dan-moss'],
    ['Zoe Wong', 'Dan Moss'], ['Jane Doe', 'you']])
  const one = config({ names: { 'github.corp.com/bsilva': { name: 'Bruno Silva', at: 1 } } })
  assert.equal(swap('Opened by Bruno Silva (bsilva) · jdoe', pairs(one)), 'Opened by Dora Ivy (dora-ivy) · you')
  const names = Object.fromEntries(Array.from({ length: 12 }, (_, n) => [`github.corp.com/user${String(n).padStart(2, '0')}`,
    { name: `User ${String(n).padStart(2, '0')}` }]))
  assert.deepEqual(authors(config({ names })).slice(-2), [['user11', 'user-12'], ['User 11', 'User 12']])
})

test('no state folder, no authors.json or a broken one gives no words', (t) => {
  const dir = tempDir(t, 'neutral')
  assert.deepEqual(authors(file(dir, 'a.json', { me: 'jdoe' })), [])
  assert.deepEqual(authors(file(dir, 'b.json', { state_dir: join(dir, 'none') })), [])
  file(dir, 'state/authors.json', '{not json')
  assert.deepEqual(authors(file(dir, 'c.json', { state_dir: join(dir, 'state') })), [])
  file(dir, 'state2/authors.json', { names: [1], prs: { a: 1 } })
  assert.deepEqual(authors(file(dir, 'd.json', { state_dir: join(dir, 'state2') })), [])
})
