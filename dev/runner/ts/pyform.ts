// Python's ways of printing, kept by the ports where a person, a session or a test reads the exact text: json.dumps
// with its defaults (", " and ": ", every letter past ASCII as \uXXXX), str() of a value, and str.split() and
// str.splitlines() with no arguments (their own whitespace and line ends).

const WS = /[\t\n\v\f\r \x1c-\x1f\x85\xa0\u1680\u2000-\u200a\u2028\u2029\u202f\u205f\u3000]+/
const ENDS = /\r\n|[\n\r\v\f\x1c-\x1e\x85\u2028\u2029]/

// json.dumps(value): ", " between items, ": " after a key, ensure_ascii
export function pyJson(value: unknown): string {
  if (value === null || value === undefined) return 'null'
  if (typeof value === 'string') return JSON.stringify(value).replace(/[^\x00-\x7e]/g,
    (c) => '\\u' + c.charCodeAt(0).toString(16).padStart(4, '0'))
  if (typeof value === 'number' || typeof value === 'boolean') return JSON.stringify(value)
  if (Array.isArray(value)) return '[' + value.map(pyJson).join(', ') + ']'
  if (typeof value === 'object') {
    const pairs = Object.entries(value).filter(([, v]) => v !== undefined)
    return '{' + pairs.map(([k, v]) => pyJson(k) + ': ' + pyJson(v)).join(', ') + '}'
  }
  return 'null'
}

// str(value): a text as it is, True and False, None, a number as written; a list or a record as JSON
export function pyStr(value: unknown): string {
  if (typeof value === 'string') return value
  if (typeof value === 'boolean') return value ? 'True' : 'False'
  if (value === null || value === undefined) return 'None'
  if (typeof value === 'number') return String(value)
  return pyJson(value)
}

// " ".join(text.split()): its words, one space between them
export const words = (text: string) => text.split(WS).filter(Boolean).join(' ')

const UNPRINTABLE = /[\p{Cc}\p{Cf}\p{Cs}\p{Co}\p{Cn}\p{Zl}\p{Zp}\p{Zs}]/u   // str.isprintable() says no (but a space)

// repr(text): in single quotes, or double ones when it holds a ' and no "; a backslash, its quote, the line ends and
// what does not print escaped
export function pyRepr(text: string): string {
  const q = text.includes("'") && !text.includes('"') ? '"' : "'"
  const hex = (c: number, n: number) => c.toString(16).padStart(n, '0')
  let out = ''
  for (const ch of text) {
    const c = ch.codePointAt(0)!
    if (ch === '\\' || ch === q) out += '\\' + ch
    else if (ch === '\n') out += '\\n'
    else if (ch === '\r') out += '\\r'
    else if (ch === '\t') out += '\\t'
    else if (ch !== ' ' && UNPRINTABLE.test(ch)) out += c < 0x100 ? '\\x' + hex(c, 2) : c < 0x10000 ? '\\u' + hex(c, 4) : '\\U' + hex(c, 8)
    else out += ch
  }
  return q + out + q
}

// text.splitlines()
export function splitlines(text: string): string[] {
  const lines = text.split(ENDS)
  if (lines.length && lines[lines.length - 1] === '') lines.pop()
  return text ? lines : []
}
