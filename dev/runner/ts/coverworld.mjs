// The coverage check's measuring (covered.ts), for real: the changed tests run by tests/run.sh in the fix folder with a
// recorder loaded into each Python process they start (a sitecustomize.py on PYTHONPATH, set by COVER_DIR); it writes the
// lines run of the changed files at exit. A report then keeps the changed lines (git diff against origin/main) that
// are code (Python's trace module knows which) and that no test ran. Code a test runs in a process of its own sandbox
// (a started dashboard) is not seen. Its folder is state/cover-*, gone after.
import { spawnSync } from 'node:child_process'
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { splitLines } from '../../devboard/hooks/reader/io.ts'
import { runTests } from './world.mjs'

// Loaded by Python at its start in every process the tests start: counts the lines run of COVER_FILES
const RECORD = `import atexit, json, os, sys, threading
if os.environ.get("COVER_DIR"):
    _want = {os.path.realpath(p) for p in json.loads(os.environ["COVER_FILES"])}
    _seen, _known = {}, {}
    def _global(frame, event, arg):
        name = frame.f_code.co_filename
        if name not in _known:
            _known[name] = os.path.realpath(name)
        path = _known[name]
        if path not in _want:
            return None
        lines = _seen.setdefault(path, set())
        lines.add(frame.f_lineno)
        def _local(frame, event, arg):
            if event == "line":
                lines.add(frame.f_lineno)
            return _local
        return _local
    def _save():
        sys.settrace(None)
        text = json.dumps({p: sorted(v) for p, v in list(_seen.items())})
        name = os.path.join(os.environ["COVER_DIR"], "%d.json" % os.getpid())
        with open(name + ".tmp", "w") as out:
            out.write(text)
        os.rename(name + ".tmp", name)               # a file is whole or not there
    sys.settrace(_global)
    threading.settrace(_global)
    atexit.register(_save)
`

// Run by /usr/bin/python3 -c: the changed code lines no process ran, "path:12-15" each
const REPORT = `import glob, json, os, re, subprocess, sys, trace
repo, hits, base = sys.argv[1:4]
seen = {}
for name in glob.glob(hits + "/*.json"):
    try:
        with open(name) as part:
            for path, lines in json.load(part).items():
                seen.setdefault(path, set()).update(lines)
    except ValueError:
        pass                                         # a file that is not whole counts as nothing run
def ranges(lines):
    out, start = [], None
    for n in lines:
        if start is not None and n == last + 1:
            last = n
            continue
        if start is not None:
            out.append(str(start) if start == last else "%d-%d" % (start, last))
        start = last = n
    if start is not None:
        out.append(str(start) if start == last else "%d-%d" % (start, last))
    return ",".join(out)
diff = subprocess.run(["git", "-C", repo, "diff", "-U0", "-M", base + "...HEAD"], capture_output=True, text=True).stdout
added = {}                                           # file -> its added lines (a moved file's moved lines are not)
for part in re.split(r"^diff --git ", diff, flags=re.M)[1:]:
    named = re.search(r"^\\+\\+\\+ b/(.*)$", part, re.M)
    if named:
        for m in re.finditer(r"^@@ -\\S+ \\+(\\d+)(?:,(\\d+))? @@", part, re.M):
            added.setdefault(named.group(1), set()).update(range(int(m.group(1)), int(m.group(1)) + int(m.group(2) or 1)))
for name in sys.argv[4:]:
    changed = added.get(name, set())
    path = os.path.realpath(os.path.join(repo, name))
    code = trace._find_executable_linenos(path)
    left = sorted(n for n in changed if n in code and n not in seen.get(path, ()))
    if left:
        print(name + ":" + ranges(left))
`

// Of the changed Python <files> in the fix folder (at the commit), the lines no test of <tests> ran; null when the
// report did not run
export function untestedLines(f, files, tests, log) {
  const dir = mkdtempSync(join(f.s, 'cover-'))
  try {
    const boot = join(dir, 'boot')
    const hits = join(dir, 'hits')
    mkdirSync(boot)
    mkdirSync(hits)
    writeFileSync(join(boot, 'sitecustomize.py'), RECORD)
    if (tests.length) runTests(log, f.fix, tests, { TEST_JOBS: '4', PYTHONPATH: boot, COVER_DIR: hits,
      COVER_FILES: JSON.stringify(files.map((p) => join(f.fix, p))) })
    const said = spawnSync('/usr/bin/python3', ['-c', REPORT, f.fix, hits, 'origin/main', ...files], { encoding: 'utf8' })
    return said.status === 0 ? splitLines(said.stdout ?? '') : null
  } finally {
    rmSync(dir, { recursive: true, force: true })
  }
}
