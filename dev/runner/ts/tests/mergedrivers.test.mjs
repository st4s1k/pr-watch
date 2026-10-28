// The merge drivers a replay picks with (runner/ts/mergedrivers.ts): the ratchet's counts add up from both sides, a key
// one side added or removed follows that side, written as Python's tests write it; CHANGELOG.md keeps main's file and
// adds the item's new Unreleased sections on top. Made-up files only. Run by node's own test runner
// (devboard/check.sh runner):
//   node --test runner/ts/tests/*.test.mjs
import assert from 'node:assert/strict'
import { test } from 'node:test'
import { changelogMerge, pythonJson, ratchetMerge } from '../mergedrivers.ts'

test("the ratchet: both sides' changes add up; a key one side added or removed follows that side", () => {
  const base = { files: { 'a.py': 100, 'b.py': 50, gone: 5 }, loose: 197 }
  const ours = { files: { 'a.py': 110, 'b.py': 50, gone: 5, new: 7 }, loose: 196 }
  const theirs = { files: { 'a.py': 90, 'b.py': 40 }, loose: 195 }
  assert.deepEqual(ratchetMerge(base, ours, theirs), { files: { 'a.py': 100, 'b.py': 40, new: 7 }, loose: 194 })
  assert.equal(ratchetMerge(undefined, 3, 5), 5)                       // no base: the larger
  assert.equal(ratchetMerge('x', 'y', 'x'), 'y')                       // not a count: the side that changed it
})

test("the ratchet's file is written as Python's json.dump(indent=2, sort_keys=True) writes it", () => {
  assert.equal(pythonJson({ b: [1, { z: true, a: null }], a: 'é', c: {}, d: [] }, 2),
    '{\n  "a": "\\u00e9",\n  "b": [\n    1,\n    {\n      "a": null,\n      "z": true\n    }\n  ],\n  "c": {},\n  "d": []\n}')
})

test("CHANGELOG.md: main's file with the item's new Unreleased sections on top, a release in between kept", () => {
  const base = '# Changelog\n\n## v1.0.0\n\n- one\n'
  const main = '# Changelog\n\n## v1.1.0\n\n### Shipped\n\nS.\n\n## v1.0.0\n\n- one\n'
  const item = '# Changelog\n\n## Unreleased\n\n### New thing\n\nN.\n\n## v1.0.0\n\n- one\n'
  assert.equal(changelogMerge(base, main, item), '# Changelog\n\n## Unreleased\n\n### New thing\n\nN.\n\n## v1.1.0\n\n### Shipped\n\nS.\n\n' +
    '## v1.0.0\n\n- one\n')
  const mainOpen = '# Changelog\n\n## Unreleased\n\n### Mine\n\nM.\n\n## v1.0.0\n\n- one\n'
  assert.equal(changelogMerge(base, mainOpen, item), '# Changelog\n\n## Unreleased\n\n### New thing\n\nN.\n\n### Mine\n\nM.\n\n' +
    '## v1.0.0\n\n- one\n')
  assert.equal(changelogMerge(item, main, item), main)                  // nothing new on the item's side
  // the section is already in a release of main's file: it lands once, not twice
  const held = '# Changelog\n\n## v1.1.0\n\n### New thing\n\nN.\n\n## v1.0.0\n\n- one\n'
  assert.equal(changelogMerge(base, held, item), held)
  const twice = changelogMerge(base, main, item)
  assert.equal(changelogMerge(base, twice, item), twice)
})
