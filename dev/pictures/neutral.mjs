// The neutral names' files (neutral.ts says what is swapped): neutral-words.txt (in git: its form, and no real word),
// this Mac's neutral-words.local.txt (NEUTRAL_WORDS names another), PR Watch's config (NEUTRAL_CONFIG names the tests'
// own; else the clone's, whose dev/ this is) and the authors.json in its state_dir
import { readFileSync, statSync } from 'node:fs'
import { homedir } from 'node:os'
import { dirname, join } from 'node:path'
import { fileURLToPath } from 'node:url'
import { authors as authorsOf, configured as configuredOf, listed as listedIn } from './neutral.ts'

const HERE = dirname(fileURLToPath(import.meta.url))
export const WORDS = join(HERE, 'neutral-words.txt')
export const local = () => process.env.NEUTRAL_WORDS || join(HERE, 'neutral-words.local.txt')   // this Mac's real words
export const config = () => process.env.NEUTRAL_CONFIG || join(dirname(dirname(HERE)), 'config.json')

const isFile = (path) => {
  try {
    return statSync(path).isFile()
  } catch {
    return false
  }
}

// A JSON file's object; {} when there is none, or it is broken
export function readJson(path) {
  try {
    const found = JSON.parse(readFileSync(path, 'utf8'))
    return typeof found === 'object' && found !== null && !Array.isArray(found) ? found : {}
  } catch {
    return {}
  }
}

// A word list's pairs: [real, neutral]
export const listed = (path = WORDS) => listedIn(readFileSync(path, 'utf8'))

// Every pair: neutral-words.txt's, then this Mac's own list's, when it has one
export const known = () => [...listed(WORDS), ...(isFile(local()) ? listed(local()) : [])]

// The real words in PR Watch's config, each with its neutral one; none when there is no config
export const configured = (path = config()) => configuredOf(readJson(path))

// Each login and name in PR Watch's authors.json (in the config's state_dir) with a gallery one
export function authors(path = config()) {
  const settings = readJson(path)
  const folder = settings.state_dir
  if (typeof folder !== 'string' || !folder) return []
  const home = folder.replace(/^~(?=\/|$)/, homedir())
  return authorsOf(settings, readJson(join(home, 'authors.json')))
}

// Every real word with its neutral one: the word lists', the config's and authors.json's
export const pairs = (path = config()) => [...known(), ...configured(path), ...authors(path)]
