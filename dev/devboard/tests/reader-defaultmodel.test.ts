// Which model and which effort "default" is, a lane each (the port of test_defaultmodel.py): the latest session of the
// lane that ran on the default says it (<answer>.model and .effort beside its .how), else Claude Code's own setting
// (settings.json under CLAUDE_CONFIG_DIR, ANTHROPIC_MODEL), else not known; and a model in words. Made-up files only.
import { expect } from 'claude-code/testing'
import { test } from './test.ts'
import type { Settings } from '../hooks/model.ts'
import { defaults, name } from '../hooks/reader/defaultmodel.ts'
import { DEFAULT } from '../hooks/settings.ts'
import { fakeIo, HOME, TOOLS } from './world.ts'

const SESSIONS = TOOLS + '/sessions'
const CLAUDE = HOME + '/claude-config'
const SETTINGS_JSON = CLAUDE + '/settings.json'

// A session's answer as run-queue.sh and live.py leave it: <stamp>-build.txt.how ("<how>\n<lane>\n"), with the model
// and effort Claude Code's init event said, when it said them
function answer(files: Record<string, string>, stamp: string, how: string, lane: string, model?: string, effort?: string) {
  const base = SESSIONS + '/' + stamp + '-build.txt'
  files[base + '.how'] = how + '\n' + lane + '\n'
  if (model) files[base + '.model'] = model + '\n'
  if (effort) files[base + '.effort'] = effort + '\n'
}

// The runners' settings: each lane's build model, "default" where not given
const lane = (model: string | undefined) => ({ ...DEFAULT, build: { ...DEFAULT.build, model: model ?? 'default' } })
const set = (models: Partial<Record<'' | 'bugs' | 'tools', string>> = {}): Settings =>
  ({ '': lane(models['']), bugs: lane(models.bugs), tools: lane(models.tools) })

// A world with Claude Code's folder at CLAUDE, and ANTHROPIC_MODEL when given
const world = (files: Record<string, string>, model?: string) =>
  fakeIo({ files, env: { CLAUDE_CONFIG_DIR: CLAUDE, ...(model ? { ANTHROPIC_MODEL: model } : {}) } })
const models = async (files: Record<string, string>, model?: string) => (await defaults(world(files, model), SESSIONS, set())).model
const efforts = async (files: Record<string, string>, settings = set()) => (await defaults(world(files), SESSIONS, settings)).effort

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
