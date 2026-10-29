// Links the terminal opens on ⌘Click: a run of text with an href draws a Link inside its Text, the same width; one
// without draws none. A release's version opens its GitHub page, an item's commit its commit page (pr-watch's
// origin), a queue item's title its spec file, an error's message its record's link.
import { expect } from 'claude-code/testing'
import { test } from './test.ts'
import type { BoardData } from '../hooks/model.ts'
import { commitLink, fileLink, pageLink, releaseLink, webOf } from '../hooks/links.ts'
import { BUILDING_FLIGHT, RUNNING, SHIPPING, SHIPPING_FLIGHT, TOOLS_HELD, WITH_ERRORS } from './fixtures.ts'
const WEB = 'https://github.example.com/owner/pr-watch'
const PUSHED = { ...SHIPPING_FLIGHT, pushed: '83201e2' }                // the item on main
test("the repo's web address from its origin, any way it is written; nothing for what is no repo", () => {
  for (const origin of ['git@github.example.com:owner/pr-watch.git', 'git@github.example.com:owner/pr-watch',
    'ssh://git@github.example.com/owner/pr-watch.git', 'ssh://git@github.example.com:22/owner/pr-watch',
    'https://github.example.com/owner/pr-watch.git', 'https://user@github.example.com/owner/pr-watch/', ' https://github.example.com/owner/pr-watch\n']) {
    expect([origin, webOf(origin)]).toEqual([origin, WEB])
  }
  for (const origin of ['', '/Users/dev/repos/pr-watch', 'file:///Users/dev/pr-watch.git', 'https://github.example.com/pr-watch',
    'git@github.example.com:a/b/c']) {
    expect([origin, webOf(origin)]).toEqual([origin, ''])
  }
})

test('each link as the terminal gets it', () => {
  expect(releaseLink(WEB, 'v1.72.3')).toBe(WEB + '/releases/tag/v1.72.3')
  expect(releaseLink('', 'v1.72.3')).toBeUndefined()
  expect(commitLink(WEB, '83201e2')).toBe(WEB + '/commit/83201e2')
  expect(commitLink(WEB, 'not a sha')).toBeUndefined()
  expect(commitLink(null, '83201e2')).toBeUndefined()
  expect(fileLink('/Users/dev/My Specs/a#b.md')).toBe('file:///Users/dev/My%20Specs/a%23b.md')
  expect(fileLink('specs/a.md')).toBeUndefined()
  expect(fileLink(undefined)).toBeUndefined()
  expect(pageLink('https://example.test/pull/1')).toBe('https://example.test/pull/1')
  expect(pageLink('javascript:alert(1)')).toBeUndefined()
  expect(pageLink(null)).toBeUndefined()
})
