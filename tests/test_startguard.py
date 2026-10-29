"""The start guard (dashboard/startguard.js) reports every page error to Errors, also after the page has started; its
cover line and Reload stay for a page that cannot start. The script runs in node with a stub page: no browser."""
import json
import os
import subprocess
import sys
import unittest

TESTS = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(TESTS)
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
GUARD = os.path.join(REPO, "dashboard", "startguard.js")


def run(script):
    """The value `script` returns, as JSON, after the guard ran in a stub page; `fire(type, event)` calls its listeners."""
    code = """const vm = require('vm'), fs = require('fs');
const listeners = {}, posts = [], lookups = [];
const document = {readyState: 'complete', hidden: false, body: {classList: {add() {}}, prepend() {}},
  addEventListener() {}, getElementById(id) { lookups.push(id); return null; },
  createElement: () => ({append() {}})};
const ctx = vm.createContext({console, document, URLSearchParams, location: {pathname: '/', search: ''},
  sessionStorage: {getItem: () => ''}, setTimeout: () => 1, clearTimeout() {},
  addEventListener: (type, fn) => { (listeners[type] = listeners[type] || []).push(fn); },
  fetch: (url, options) => { posts.push({url, body: JSON.parse(options.body)}); return Promise.resolve(); }});
ctx.window = ctx;
ctx.fire = (type, event) => listeners[type].forEach(fn => fn(event));
ctx.posts = posts; ctx.lookups = lookups;
vm.runInContext(fs.readFileSync(%s, 'utf8'), ctx);
console.log(JSON.stringify(vm.runInContext(%s, ctx)));""" % (json.dumps(GUARD), json.dumps(script))
    done = subprocess.run(["node", "-e", code], capture_output=True, text=True, timeout=60, check=False)
    if done.returncode:
        raise AssertionError(done.stderr)
    return json.loads(done.stdout)


class StartGuard(unittest.TestCase):
    def test_an_error_after_the_start_is_reported_with_no_cover(self):
        got = run("""(() => { pageStarted(); lookups.length = 0;
          fire('error', {message: 'card broke', error: {stack: 'at refresh'}});
          return [posts.map(p => [p.url.split('?')[0], p.body]), lookups, pageFailed()]; })()""")
        self.assertEqual(got, [[["/api/page-error", {"message": "card broke", "stack": "at refresh", "late": True, "page": "dashboard"}]],
                               [], False])

    def test_each_error_after_the_start_is_reported_and_a_rejection_too(self):
        got = run("""(() => { pageStarted();
          fire('error', {message: 'same'}); fire('error', {message: 'same'});
          fire('unhandledrejection', {reason: new Error('late')});
          return posts.map(p => p.body.message); })()""")
        self.assertEqual(got, ["same", "same", "late"])

    def test_a_resize_observer_notice_after_the_start_is_ignored(self):
        got = run("""(() => { pageStarted(); fire('error', {message: 'ResizeObserver loop limit exceeded'});
          return posts.length; })()""")
        self.assertEqual(got, 0)

    def test_before_the_start_only_the_first_error_is_reported(self):
        got = run("""(() => { fire('error', {message: 'first'}); fire('error', {message: 'second'});
          return [posts.map(p => p.body.message), pageFailed()]; })()""")
        self.assertEqual(got, [["first"], True])


if __name__ == "__main__":
    unittest.main()
