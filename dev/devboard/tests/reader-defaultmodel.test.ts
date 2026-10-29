// Which model and which effort "default" is, a lane each (the port of test_defaultmodel.py): the latest session of the
// lane that ran on the default says it (<answer>.model and .effort beside its .how), else Claude Code's own setting
// (settings.json under CLAUDE_CONFIG_DIR, ANTHROPIC_MODEL), else not known; and a model in words. Made-up files only.
import { expect } from 'claude-code/testing'
import { test } from './test.ts'
import type { Defaults, Settings } from '../hooks/model.ts'
import { defaults, name, versions } from '../hooks/reader/defaultmodel.ts'
import { DEFAULT } from '../hooks/settings.ts'
import { fakeIo, HOME, TOOLS } from './world.ts'

const SESSIONS = TOOLS + '/sessions'
const CLAUDE = HOME + '/claude-config'
const SETTINGS_JSON = CLAUDE + '/settings.json'

// A session's answer as run-queue.sh and live leave it: <stamp>-build.txt.how ("<how>\n<lane>\n"), with the model
// and effort Claude Code's init event said, when it said them
function answer(files: Record<string, string>, stamp: string, how: string, lane: string, model?: string, effort?: string) {
  const base = SESSIONS + '/' + stamp + '-build.txt'
  files[base + '.how'] = how + '\n' + lane + '\n'
  if (model) files[base + '.model'] = model + '\n'
  if (effort) files[base + '.effort'] = effort + '\n'
}

// The runners' settings: each lane's build model, "default" where not given
const lane = (model: string | undefined) => ({ ...DEFAULT, build: { ...DEFAULT.build, model: model ?? 'default' } })
const set = (models: Partial<Record<'' | 'bugs' | 'testfix' | 'tools' | 'rust', string>> = {}): Settings =>
  ({ '': lane(models['']), bugs: lane(models.bugs), testfix: lane(models.testfix), tools: lane(models.tools), rust: lane(models.rust) })

// A world with Claude Code's folder at CLAUDE, and ANTHROPIC_MODEL when given
const world = (files: Record<string, string>, model?: string) =>
  fakeIo({ files, env: { CLAUDE_CONFIG_DIR: CLAUDE, ...(model ? { ANTHROPIC_MODEL: model } : {}) } })
// The three older lanes' answers; the tests runner's own is tested beside them
const without = (all: Defaults) => ({ '': all[''], bugs: all.bugs, tools: all.tools })
const models = async (files: Record<string, string>, model?: string) => without((await defaults(world(files, model), SESSIONS, set())).model)
const efforts = async (files: Record<string, string>, settings = set()) => without((await defaults(world(files), SESSIONS, settings)).effort)

test('a model in words', () => {
  expect(['claude-opus-5-5', 'claude-fable-5-1', 'claude-sonnet-5-5', 'claude-haiku-4-5', 'claude-haiku-4-5-20251001',
    'claude-opus-5-5[1m]', 'opus', 'opus[1m]', ''].map(name))
    .toEqual(['Opus 5.5', 'Fable 5.1', 'Sonnet 5.5', 'Haiku 4.5', 'Haiku 4.5', 'Opus 5.5 1M', 'Opus', 'Opus 1M', ''])
})

test('the latest default session of each lane says its model', async () => {
  const files: Record<string, string> = {}
  answer(files, '20261007-010000', 'default · xhigh · workflows off', 'runner', 'claude-opus-5-1')
  answer(files, '20261007-020000', 'default · xhigh · workflows off', 'runner', 'claude-opus-5-5')
  answer(files, '20261007-030000', 'opus[1m] · max · workflows off', 'runner', 'claude-opus-5-5[1m]')    // --model
  answer(files, '20261007-040000', 'default · low · workflows off', 'bugs', 'claude-fable-5-1')
  answer(files, '20261007-050000', 'default · low · workflows off', 'bugs')                            // no init seen yet
  answer(files, '20261007-060000', 'default · low · workflows off', 'tools', 'claude-sonnet-5-5')       // the tools runner's
  expect(await models(files)).toEqual({ '': 'Opus 5.5', bugs: 'Fable 5.1', tools: 'Sonnet 5.5' })
})

test('a .how from 2026-10-15 on starts with the stage (plan, build, retry): it is read as the same', async () => {
  const files: Record<string, string> = {}
  answer(files, '20261015-010000', 'plan · default · high · workflows off', 'runner', 'claude-opus-5-5')
  answer(files, '20261015-020000', 'build · sonnet · high · workflows off', 'runner', 'claude-sonnet-5-5')    // --model
  answer(files, '20261015-030000', 'retry · opus · high · workflows off', 'bugs', 'claude-opus-5-1')
  expect(await models(files)).toEqual({ '': 'Opus 5.5', bugs: '', tools: '' })
})

test("before any such session, Claude Code's own setting says the model", async () => {
  const files: Record<string, string> = { [SETTINGS_JSON]: JSON.stringify({ model: 'claude-sonnet-5-5' }) }
  expect(await models(files)).toEqual({ '': 'Sonnet 5.5', bugs: 'Sonnet 5.5', tools: 'Sonnet 5.5' })
  expect((await models(files, 'claude-haiku-4-5'))['']).toBe('Haiku 4.5')                            // the environment before its model
  files[SETTINGS_JSON] = JSON.stringify({ model: 'claude-sonnet-5-5', env: { ANTHROPIC_MODEL: 'claude-opus-5-5' } })
  expect((await models(files, 'claude-haiku-4-5')).bugs).toBe('Opus 5.5')                            // settings.json's env before it
  answer(files, '20261007-010000', 'default · xhigh · workflows off', 'bugs', 'claude-fable-5-1')
  expect(await models(files)).toEqual({ '': 'Opus 5.5', bugs: 'Fable 5.1', tools: 'Opus 5.5' })        // a session first
})

test('with neither, the model is not known yet', async () => {
  expect(await models({})).toEqual({ '': '', bugs: '', tools: '' })
  expect((await models({ [SETTINGS_JSON]: 'not json' }))['']).toBe('')
})

test("the latest session run with no effort, on the lane's model, says the effort", async () => {
  const files: Record<string, string> = {}
  answer(files, '20261007-010000', 'default · default · workflows off', 'runner', 'claude-opus-5-5', 'high')
  answer(files, '20261007-020000', 'default · default · workflows off', 'runner', 'claude-opus-5-5', 'xhigh')
  answer(files, '20261007-030000', 'default · max · workflows off', 'runner', 'claude-opus-5-5', 'max')     // --effort
  answer(files, '20261007-040000', 'opus · default · workflows off', 'bugs', 'claude-opus-5-5', 'low')
  expect(await efforts(files)).toEqual({ '': 'xhigh', bugs: '', tools: '' })
  expect((await efforts(files, set({ bugs: 'opus' }))).bugs).toBe('low')
})

test("before any such session, Claude Code's own setting for that model says the effort", async () => {
  const files: Record<string, string> = { [SETTINGS_JSON]: JSON.stringify({ model: 'claude-opus-5-5', effortLevel: 'high',
    modelSettings: { 'claude-opus-5-5': { effortLevel: 'xhigh' } } }) }
  expect(await efforts(files)).toEqual({ '': 'xhigh', bugs: 'xhigh', tools: 'xhigh' })
  answer(files, '20261007-010000', 'default · xhigh · workflows off', 'runner', 'claude-fable-5-1')
  expect((await efforts(files))['']).toBe('high')                                                    // no entry for it: effortLevel
})

test('no model known, no effort known', async () => {
  const files = { [SETTINGS_JSON]: JSON.stringify({ effortLevel: 'high' }) }                          // for which model?
  expect(await efforts(files)).toEqual({ '': '', bugs: '', tools: '' })
  expect((await efforts(files, set({ '': 'sonnet' })))['']).toBe('')
})

// Each alias's version for the model rows: a session first, then Claude Code's cache, else absent
const cache = (rows: unknown) => JSON.stringify({ additionalModelOptionsCache: rows })
const CACHE = cache([{ value: 'fable', label: 'Fable', description: 'Fable 5.1 · Most capable for your hardest and longest-running tasks' },
  { value: 'sonnet', label: 'Sonnet', description: 'Sonnet 5.4 · Efficient for routine tasks' }])
const seen = (files: Record<string, string>) => versions(world(files), SESSIONS)

test("each alias's version: the newest session on it wins over the table", async () => {
  const files: Record<string, string> = {}
  answer(files, '20261016-010000', 'sonnet · high · workflows off', 'runner', 'claude-sonnet-4-5')
  answer(files, '20261016-020000', 'sonnet · high · workflows off', 'bugs', 'claude-sonnet-5-5')
  answer(files, '20261016-030000', 'opus[1m] · high · workflows off', 'runner', 'claude-opus-5-5[1m]')
  answer(files, '20261016-040000', 'default · high · workflows off', 'runner', 'claude-haiku-4-5')          // the default: no alias
  expect(await seen(files)).toEqual({ sonnet: { version: 'Sonnet 5.5' } })
  answer(files, '20261016-050000', 'opus · high · workflows off', 'tools', 'claude-opus-5-5[1m]')            // " 1M" is dropped
  expect((await seen(files)).opus).toEqual({ version: 'Opus 5.5' })
})

test("the cache's Fable line is used; the home's or the config folder's", async () => {
  const found = { fable: { version: 'Fable 5.1', line: 'Most capable for your hardest and longest-running tasks' },
    sonnet: { version: 'Sonnet 5.4', line: 'Efficient for routine tasks' } }
  expect(await seen({ [CLAUDE + '/.claude.json']: CACHE })).toEqual(found)
  const home = fakeIo({ files: { [HOME + '/.claude.json']: CACHE }, env: {} })
  expect(await versions(home, SESSIONS)).toEqual(found)
})

test('a session beats the cache', async () => {
  const files: Record<string, string> = { [CLAUDE + '/.claude.json']: CACHE }
  answer(files, '20261016-010000', 'sonnet · high · workflows off', 'runner', 'claude-sonnet-5-5')
  expect(((await seen(files)).sonnet)?.version).toBe('Sonnet 5.5')
  expect((await seen(files)).fable?.version).toBe('Fable 5.1')                                              // the rest from the cache
})

test('a bad .claude.json, or none: nothing', async () => {
  expect(await seen({})).toEqual({})
  expect(await seen({ [CLAUDE + '/.claude.json']: 'not json' })).toEqual({})
  expect(await seen({ [CLAUDE + '/.claude.json']: cache('nope') })).toEqual({})
  expect(await seen({ [CLAUDE + '/.claude.json']: cache([1, { label: 5 }, { label: 'Opus' }]) })).toEqual({})
})
