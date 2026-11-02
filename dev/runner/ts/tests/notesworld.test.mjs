// The clone's own memory and notes going to main (notesworld.mjs) on a made-up repo: a bare origin, a clone of it, a
// second clone that moves main. Nothing real is touched.
import assert from 'node:assert/strict'
import { spawnSync } from 'node:child_process'
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import test from 'node:test'
import { NOTES_COMMIT, notesToMain } from '../notesworld.mjs'

const run = (dir, ...args) => spawnSync('git', ['-C', dir, '-c', 'user.name=t', '-c', 'user.email=t@e.x', ...args], { encoding: 'utf8' })
const put = (dir, path, text) => {
  mkdirSync(join(dir, path, '..'), { recursive: true })
  writeFileSync(join(dir, path), text)
}
const DIRS = ['dev/memory', 'dev/notes']

function world() {
  const root = mkdtempSync(join(tmpdir(), 'notesworld-'))
  const origin = join(root, 'origin.git')
  run(root, 'init', '-q', '--bare', '-b', 'main', origin)
  const clone = join(root, 'clone')
  const other = join(root, 'other')
  run(root, 'clone', '-q', origin, clone)
  put(clone, 'dev/memory/a.md', 'a\n')
  put(clone, 'dev/README.md', 'r\n')
  put(clone, 'dev/notes/n.md', 'n\n')
  run(clone, 'add', '-A')
  run(clone, 'commit', '-q', '-m', 'first')
  run(clone, 'push', '-q', 'origin', 'HEAD:main')
  run(root, 'clone', '-q', origin, other)
  const ahead = (path, text) => {                   // main moves on, from the other clone
    put(other, path, text)
    run(other, 'add', '-A')
    run(other, 'commit', '-q', '-m', 'ahead ' + path)
    run(other, 'push', '-q', 'origin', 'HEAD:main')
    run(clone, 'fetch', '-q', 'origin')
  }
  const tree = join(root, 'work', 'tools-notes')
  return { root, clone, origin, other, ahead, tree, done: () => rmSync(root, { recursive: true, force: true }) }
}

test('an edited and a new file under memory and notes: one commit holding only those, pushed; the clone then fast-forwards', () => {
  const w = world()
  try {
    w.ahead('dev/other.md', 'o\n')
    put(w.clone, 'dev/memory/a.md', 'a edited\n')
    put(w.clone, 'dev/notes/new.md', 'new\n')
    assert.equal(notesToMain(w.clone, DIRS, 'origin/main', w.tree), '')
    const main = run(w.origin, 'show', '--stat', '--format=%s', 'main').stdout
    assert.ok(main.startsWith(NOTES_COMMIT), main)
    assert.ok(main.includes('a.md') && main.includes('new.md') && !main.includes('other.md'))
    assert.equal(run(w.clone, 'status', '--porcelain').stdout, '')   // the clone's copies made way
    assert.equal(run(w.clone, 'merge', '-q', '--ff-only', 'origin/main').status, 0)
    assert.equal(readFileSync(join(w.clone, 'dev/memory/a.md'), 'utf8'), 'a edited\n')
    assert.ok(existsSync(join(w.clone, 'dev/notes/new.md')))
    assert.ok(!existsSync(w.tree))
  } finally {
    w.done()
  }
})

test('an edit elsewhere (dev/README.md) is not committed; with no notes edit nothing happens', () => {
  const w = world()
  try {
    w.ahead('dev/other.md', 'o\n')
    put(w.clone, 'dev/README.md', 'mine\n')
    assert.equal(notesToMain(w.clone, DIRS, 'origin/main', w.tree), '')
    assert.equal(run(w.clone, 'log', '-1', '--format=%s', 'origin/main').stdout.trim(), 'ahead dev/other.md')
    assert.equal(readFileSync(join(w.clone, 'dev/README.md'), 'utf8'), 'mine\n')
  } finally {
    w.done()
  }
})

test('a note both sides edited in different places: one commit with both, pushed, no wait', () => {
  const w = world()
  try {
    put(w.other, 'dev/notes/n.md', 'top\nmiddle\nbottom\n')     // a note of three lines on main
    run(w.other, 'add', '-A')
    run(w.other, 'commit', '-q', '-m', 'three lines')
    run(w.other, 'push', '-q', 'origin', 'HEAD:main')
    run(w.clone, 'pull', '-q', '--ff-only', 'origin', 'main')
    w.ahead('dev/notes/n.md', 'top main\nmiddle\nbottom\n')
    put(w.clone, 'dev/notes/n.md', 'top\nmiddle\nbottom mine\n')
    assert.equal(notesToMain(w.clone, DIRS, 'origin/main', w.tree), '')
    assert.equal(run(w.origin, 'show', 'main:dev/notes/n.md').stdout, 'top main\nmiddle\nbottom mine\n')
    assert.equal(run(w.origin, 'log', '-1', '--format=%s', 'main').stdout.trim(), NOTES_COMMIT)
    assert.ok(!existsSync(join(w.tree, '.notes-base')))
  } finally {
    w.done()
  }
})

test('the same line changed on both sides: the edit stays as it was, and the reason names the file', () => {
  const w = world()
  try {
    w.ahead('dev/notes/n.md', 'main changed\n')
    put(w.clone, 'dev/notes/n.md', 'my edit\n')
    put(w.clone, 'dev/memory/b.md', 'b\n')
    assert.equal(notesToMain(w.clone, DIRS, 'origin/main', w.tree), 'your edits to dev/notes/n.md in the clone clash with main')
    assert.equal(readFileSync(join(w.clone, 'dev/notes/n.md'), 'utf8'), 'my edit\n')
    assert.ok(existsSync(join(w.clone, 'dev/memory/b.md')))
    assert.equal(run(w.clone, 'log', '-1', '--format=%s', 'origin/main').stdout.trim(), 'ahead dev/notes/n.md')
    assert.ok(!existsSync(w.tree))
  } finally {
    w.done()
  }
})

test('dev/memory/checks.md new in the clone and on main: both rows kept', () => {
  const w = world()
  try {
    w.ahead('dev/memory/checks.md', '| Rule | By |\n| main row | hook |\n')
    put(w.clone, 'dev/memory/checks.md', '| Rule | By |\n| clone row | guard |\n')
    assert.equal(notesToMain(w.clone, DIRS, 'origin/main', w.tree), '')
    const merged = run(w.origin, 'show', 'main:dev/memory/checks.md').stdout
    assert.ok(merged.includes('main row') && merged.includes('clone row'), merged)
  } finally {
    w.done()
  }
})
