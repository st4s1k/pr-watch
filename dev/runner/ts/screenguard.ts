// run-queue.sh screenguard: a PreToolUse hook on Bash and Monitor in every runner session (runner/ts/screen.ts gives
// it to claude with --settings). It refuses a command that could put something on the maintainer's screen: one that
// names NSWindow or NSApplication, or one that runs open (open -a, open on a file, a folder or a link), osascript or docker run.
// Refused: exit 2 and the reason on stderr, which Claude reads. Anything else, or input it cannot read: exit 0, the
// command runs. The maintainer, 2026-10-07, when a build's Swift probe opened a window over the terminal: "caught me
// off guard".
//
//     echo '{"tool_name": "Bash", "tool_input": {"command": "open a.html"}}' | run-queue.sh screenguard
//
// Pure: tools/screenguard.mjs reads the hook's JSON.

const TOOLS = ['Bash', 'Monitor']                          // the tools that run a shell command
const NAMED = /NSWindow|NSApplication/                      // anywhere, a heredoc's text too: a probe written by cat
const HEREDOC = /((?<!<)<<-?\s*(['"]?)(\w+)\2[^\n]*\n)[\s\S]*?(?:^\t*\3[ \t]*$|(?![\s\S]))/gm   // its text
const INNER = /(?:\b(?:ba|z)?sh(?:\s+-\w+)*\s+-\w*c|\beval)\s+(?:'([^']*)'|"((?:\\.|[^"\\])*)")/g   // runs it
const QUOTED = /"(?:\\.|[^"\\])*"|'[^']*'/g                 // "..." or '...': words, not commands
const COMMENT = /(^|\s)#.*$/gm
const PLACE = '(?:^|[;&|(){}`\\n!]|\\$\\()'                 // where a command starts
const LEAD = '(?:\\s*(?:then|do|else|if|while|until|time|nohup|sudo|command|exec|env|xargs|\\w+=\\S*|-\\S+|\\d+)(?=\\s))*'
const RUNS = new RegExp(PLACE + LEAD + '\\s*(?:\\S*/)?(open|osascript)(?=\\s|$)')   // not "--state open", not a fake's path

const DOCKER = new RegExp(PLACE + LEAD + '\\s*(?:\\S*/)?docker\\s+(?:-\\S+\\s+)*(run|create)(?=\\s|$)')   // a container of its own

// What <command> runs, as the words that start a command: a commit message or a heredoc's text runs nothing, the text
// after sh -c or eval does
const commands = (command: string) =>
  command.replace(HEREDOC, '$1').replace(INNER, (_, single?: string, double?: string) => `; ${single || double || ''} ;`)
    .replace(QUOTED, "''").replace(COMMENT, '$1')

// What <command> runs of open and osascript ('' when neither)
export const runs = (command: string) => RUNS.exec(commands(command))?.[1] ?? ''

// Why <command> is refused, or '' when it may run
export function refusal(command: string) {
  const named = NAMED.exec(command)
  if (named) {
    return `Refused: this command names ${named[0]}, which can put a window on the maintainer's screen; ` +
      'a runner session shows nothing there. To read or change code that names it, use the Read, Grep and ' +
      'Edit tools; for a commit message that names it, write the message with the Write tool into your ' +
      'scratchpad, then git commit -F <that file>.'
  }
  const ran = runs(command)
  if (ran) {
    return `Refused: ${ran} can put a window or an app on the maintainer's screen; a runner session shows ` +
      "nothing there. Check pages and pictures through PR Watch's tests/browser.py or the tools' " +
      'pictures/shoot.py, or write the check down as a note for the maintainer.'
  }
  if (DOCKER.test(commands(command))) {
    return "Refused: a build session starts no container of its own (the maintainer, 2026-10-31: an unnamed one ran on and " +
      'was found). Test on Linux only through `run-queue.sh linux-test <your build folder>`: it names the container and ' +
      'always removes it.'
  }
  return ''
}

// The hook's answer to its JSON (as read; undefined: none, or no JSON): the refusal, '' to let it run
export function guard(hook: unknown) {
  if (!hook || typeof hook !== 'object' || Array.isArray(hook)) return ''
  const h = hook as { tool_name?: unknown; tool_input?: unknown }
  const input = h.tool_input === undefined ? {} : h.tool_input
  if (!input || typeof input !== 'object' || Array.isArray(input)) return ''
  const command = (input as { command?: unknown }).command
  const tool = h.tool_name === undefined ? 'Bash' : h.tool_name
  return typeof command === 'string' && command && TOOLS.includes(String(tool)) ? refusal(command) : ''
}
