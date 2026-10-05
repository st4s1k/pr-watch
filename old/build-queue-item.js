export const meta = {
  name: 'build-queue-item',
  description: 'Build one pr-watch queue item in its own worktree: build, one reviewer, skeptic for high findings, fix (max 2 rounds)',
  phases: [
    { title: 'Build', detail: 'one builder in the item worktree' },
    { title: 'Review', detail: 'one reviewer: behaviour and tests, read-only' },
    { title: 'Verify', detail: 'skeptic for high findings' },
    { title: 'Fix', detail: 'one writer' },
  ],
}

const A = args || {}
const WT = A.wt, SCR = A.scr, KEY = A.key
const SHOOT = '/Users/dev/Workspace/pr-watch-tools/shoot.py'
if (!WT || !SCR || !A.spec) return { error: 'args need wt, scr, spec' }

const RULES = `
Hard rules (pr-watch, a local PR watcher: Python, gh CLI, a localhost dashboard):
- Work ONLY in the git worktree ${WT} (branch ${A.branch || KEY}). Absolute paths; cd there first. NEVER write in /Users/dev/Workspace/pr-watch (the user's running app), /Users/dev/Workspace/pr-watch-test (frozen test copy) or any other /Users/dev/Workspace/pr-watch-* folder (other builds run there).
- No git commit, push, checkout, reset, stash or clean. Leave changes uncommitted.
- Do NOT edit WORK.md or CHANGELOG.md (the maintainer's session applies them at push time). Instead write the CHANGELOG section for this change to ${SCR}/changelog.md: "### <short title>" (it goes under "## Unreleased") then 1-4 bullets starting **Added** / **Changed** / **Fixed**, in the style of the existing sections in ${WT}/CHANGELOG.md (plain words, what the user sees). If the change settles a product rule, write the DECISIONS.md text to ${SCR}/decisions.md (bold rule sentence + "Why:" line, like ${WT}/DECISIONS.md) and say where it goes. README.md: update the lines this change makes wrong or incomplete, nothing else.
- Keep the machine cool: always run tests as "TEST_JOBS=4 ${WT}/tests/run.sh ...", never two test runs at once, and never the full suite unless the item says so.
- Tests only through ${WT}/tests/run.sh <module...> with the fake gh (tests/fake-gh) and fake launchctl in temp HOMEs (tests/sandbox.py): nothing may reach real GitHub, the real LaunchAgent, or the real ~/.claude. Time-based features use the injectable clock, no long sleeps. Run only the modules you touch${A.tests ? ` (expected: ${A.tests})` : ''}; not the full suite (the maintainer's session runs it in a frozen copy). /usr/bin/python3 is the Python.
- Headless Chrome only via tests/browser.py (mock keychain, basic password store, own profile) or ${SHOOT} (screenshots: run with /usr/bin/python3 from ${WT}; --help; one invocation = one sandbox, all --state shots you list; --scan for contrast). Output under ${SCR}/<your folder>; look at PNGs with the Read tool.
- Product rules (DECISIONS.md in the worktree): everything from the dashboard (a feature that sends the user to a terminal is not finished: add the UI path in the same change; terminal commands stay a second way); the review advises, it does not rule; no personal or company strings in tracked files except support.json and presets/default-presets.json.
- Code and comments in the style of the surrounding code: plain words, same density; no dead code, no debug leftovers.
- Temporary files under ${SCR}.`

const BUILD_SCHEMA = {
  type: 'object',
  properties: {
    summary: { type: 'string' }, files_changed: { type: 'array', items: { type: 'string' } },
    tests: { type: 'string', description: 'result lines of the module runs' },
    shots: { type: 'string', description: 'screenshot folder if the UI changed, else empty' },
    open_questions: { type: 'array', items: { type: 'string' } },
  },
  required: ['summary', 'files_changed', 'tests', 'shots', 'open_questions'],
}
const FINDINGS = {
  type: 'object',
  properties: {
    findings: { type: 'array', items: { type: 'object', properties: {
      id: { type: 'string' }, title: { type: 'string' }, severity: { type: 'string', enum: ['high', 'medium', 'low'] },
      where: { type: 'string' }, evidence: { type: 'string' }, fix: { type: 'string' },
    }, required: ['id', 'title', 'severity', 'where', 'evidence', 'fix'] } },
    checked: { type: 'string' },
  },
  required: ['findings', 'checked'],
}
const VERDICTS = {
  type: 'object',
  properties: { verdicts: { type: 'array', items: { type: 'object', properties: { id: { type: 'string' }, real: { type: 'boolean' }, reason: { type: 'string' } }, required: ['id', 'real', 'reason'] } } },
  required: ['verdicts'],
}
const FIX_SCHEMA = {
  type: 'object',
  properties: {
    fixed: { type: 'array', items: { type: 'object', properties: { id: { type: 'string' }, what: { type: 'string' } }, required: ['id', 'what'] } },
    skipped: { type: 'array', items: { type: 'object', properties: { id: { type: 'string' }, why: { type: 'string' } }, required: ['id', 'why'] } },
    tests: { type: 'string' },
  },
  required: ['fixed', 'skipped', 'tests'],
}

phase('Build')
const build = await agent(`You build one queue item of pr-watch: "${A.title}".
${RULES}

The item:
${A.spec}

Read the relevant code first. Implement, with tests that fail without the change. Run the touched test modules until green.${A.ui ? ' The UI changes: take ONE shoot run of the affected states, look, fix.' : ''} Write ${SCR}/changelog.md (and ${SCR}/decisions.md if a rule was settled). Return summary, files changed, test lines, shots folder, open questions only the maintainer can decide (make sensible choices yourself and list them instead of stopping).`, { label: `build:${KEY}`, phase: 'Build', schema: BUILD_SCHEMA })
if (!build) return { error: 'build agent failed' }
log(`${KEY} built: ${build.tests.slice(0, 140)}`)

const LENSES = [      // one reviewer for behaviour and tests: two lenses and Opus cost too much for what they added
  { key: 'review', prompt: `Two lenses in one pass. (A) Behaviour: does it do what the item asks, on the real system, with no surprises? Read the diff (git -C ${WT} diff) and the item. Try the risky paths in a throwaway copy (cp -R ${WT} ${SCR}/<your folder>/copy) with the sandbox/fake gh: edge cases and failure modes (errors, empty data, restarts, time boundaries, concurrency), and the user's path from the dashboard.${A.ui ? ` Look at the builder's shots (${build.shots}); take more only for a gap, in ONE shoot run.` : ''} ${A.lens || ''} (B) Tests and house rules: each behaviour has a test that fails without it (try 2 mutations in the copy: TMPDIR=$(mktemp -d) /usr/bin/python3 -m unittest tests.<module>); run ${WT}/tests/run.sh with the touched modules once; nothing reaches real GitHub/launchd/~/.claude in tests; the company-string grep in tests/run.sh passes; WORK.md and CHANGELOG.md untouched; ${SCR}/changelog.md present and in the house style; README right; no stray files (git -C ${WT} status); no dead code. Read only the parts of big files the diff touches.` },
]

const history = []
let round = 0
while (round < 2) {
  round++
  const prior = history.length ? `\nRound ${round}. Already fixed (check they hold; report only new or broken): ${JSON.stringify(history.map(h => h.fix ? h.fix.fixed : []))}` : ''
  const perLens = await pipeline(
    LENSES,
    l => agent(`You review an uncommitted change in ${WT} (branch ${A.branch || KEY}) against HEAD (git -C ${WT} diff HEAD). READ-ONLY on ${WT}.
${RULES}
The item: "${A.title}"
${A.spec}
The builder reported: ${JSON.stringify(build)}
${prior}

${l.prompt}

Only real problems with evidence. Ids ${l.key}-1... Severity: high = wrong, breaks something, unsafe, or a rule broken; medium = clearly wrong but harmless; low = polish.`,
      { label: `review:${KEY}:${l.key}:r${round}`, phase: 'Review', schema: FINDINGS }),
    (r, l) => {
      if (!r) return []
      const serious = r.findings.filter(f => f.severity === 'high')     // the skeptic only for high: the fixer checks the rest
      const lows = r.findings.filter(f => f.severity !== 'high')
      if (!serious.length) return lows
      return agent(`Skeptic: try to REFUTE each finding about the uncommitted "${A.title}" change in ${WT}: reproduce it (rerun, a copy, read the code). real=true only if reproduced and this change should fix it. One or two sentences. READ-ONLY on ${WT}.
${RULES}
Findings:
${JSON.stringify(serious, null, 1)}`, { label: `verify:${KEY}:${l.key}:r${round}`, phase: 'Verify', schema: VERDICTS })
        .then(v => (v ? serious.filter(f => v.verdicts.some(x => x.id === f.id && x.real)) : serious).concat(lows))
    },
  )
  const confirmed = perLens.filter(Boolean).flat()
  const high = confirmed.filter(f => f.severity === 'high').length
  log(`${KEY} round ${round}: ${confirmed.length} to fix (${high} high)`)
  if (!confirmed.length) { history.push({ round, confirmed: [], fix: null }); break }
  const fix = await agent(`You are the only writer on ${WT} (branch ${A.branch || KEY}, uncommitted "${A.title}"). Apply the findings (low ones only when small and clearly right; say what you skip). Rerun the touched test modules until green; update ${SCR}/changelog.md if the change's description changed.
${RULES}
The item:
${A.spec}
Findings:
${JSON.stringify(confirmed, null, 1)}`, { label: `fix:${KEY}:r${round}`, phase: 'Fix', schema: FIX_SCHEMA })
  history.push({ round, confirmed, fix })
  if (!high) break
}

return {
  key: KEY,
  build,
  rounds: history.map(h => ({ round: h.round, confirmed: (h.confirmed || []).map(f => `${f.id} [${f.severity}] ${f.title}`), fixed: h.fix ? h.fix.fixed : [], skipped: h.fix ? h.fix.skipped : [] })),
}
