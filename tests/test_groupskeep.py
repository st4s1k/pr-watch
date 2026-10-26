"""A ticket's card on My PRs stays once drawn (dashboard/ui/groupskeep/, ui/tickettab/, ui/cardfocus/): an answer that
leaves out a running story's group does not remove it at once, a read that failed or came empty leaves the cards, and a
jump to a card not yet drawn lights it when it is, once. The scripts run in node with a stub page: no browser."""
import json
import os
import subprocess
import sys
import unittest

TESTS = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(TESTS)
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
UI = os.path.join(REPO, "dashboard", "ui")


def run(files, script):
    """The value `script` returns, as JSON, after the ui files ran in one shared scope."""
    code = ("const vm = require('vm'), fs = require('fs'); const ctx = vm.createContext({console, setTimeout: () => 0});\n"
            + "".join(f"vm.runInContext(fs.readFileSync({json.dumps(os.path.join(UI, f))}, 'utf8') + ';', ctx);\n" for f in files)
            + f"console.log(JSON.stringify(vm.runInContext({json.dumps(script)}, ctx)));")
    done = subprocess.run(["node", "-e", code], capture_output=True, text=True, timeout=60, check=False)
    if done.returncode:
        raise AssertionError(done.stderr)
    return json.loads(done.stdout)


KEEP = ["groupskeep/groupskeep.js"]


class GroupsKept(unittest.TestCase):
    def test_a_running_story_left_out_once_stays(self):
        got = run(KEEP, """(() => { const a = {S: {running: true}, T: {running: false}};
          const first = groupsKeep.next(a, {tickets: {T: {running: false}}}, {});
          return [Object.keys(first.tickets), first.misses]; })()""")
        self.assertEqual(got, [["T", "S"], {"S": 1}])

    def test_a_running_story_left_out_twice_in_a_row_goes(self):
        got = run(KEEP, """(() => { const a = {S: {running: true}};
          const one = groupsKeep.next(a, {tickets: {T: {}}}, {});
          const two = groupsKeep.next(one.tickets, {tickets: {T: {}}}, one.misses);
          return [Object.keys(two.tickets), two.misses]; })()""")
        self.assertEqual(got, [["T"], {}])

    def test_a_group_back_in_an_answer_forgets_its_miss(self):
        got = run(KEEP, """(() => { const a = {S: {running: true}};
          const one = groupsKeep.next(a, {tickets: {}}, {});
          return groupsKeep.next(one.tickets, {tickets: {S: {running: true}}}, one.misses).misses; })()""")
        self.assertEqual(got, {})

    def test_a_group_whose_story_ended_goes_at_once(self):
        got = run(KEEP, """Object.keys(groupsKeep.next({S: {running: true}}, {tickets: {S: {running: false}}}, {}).tickets)""")
        self.assertEqual(got, ["S"])
        got = run(KEEP, """groupsKeep.next({S: {running: false}}, {tickets: {T: {}}}, {}).tickets.S === undefined""")
        self.assertTrue(got)

    def test_a_read_that_failed_or_came_empty_leaves_the_cards(self):
        got = run(KEEP, """(() => { const a = {S: {running: true}};
          return [groupsKeep.next(a, null, {}).tickets === a, Object.keys(groupsKeep.next(a, {tickets: {}}, {}).tickets)]; })()""")
        self.assertEqual(got, [True, ["S"]])


class JumpWaits(unittest.TestCase):
    STUB = """var lit = [], moved = 0, found = {}; const $ = id => found[id] || null; const esc = s => s;
      const scrollHold = {moved: () => { moved++; }};
      const group = () => ({id: 'ticket-S', classList: {toggle: (c, on) => on && lit.push(c), remove() {}}, closest: () => null,
        scrollIntoView() {}});"""

    def test_a_jump_to_a_card_not_drawn_waits_then_lights_it_once(self):
        got = run(["cardfocus/cardfocus.js"], self.STUB + """
          const want = {ticket: 'S', mine: true, pr: null}, args = {mineTab: 'mine', openTerminal() {}, drawnRead: 1};
          const first = cardFocus.show(want, {}, args);
          found['ticket-S'] = group();
          const second = cardFocus.show(first, {}, args), third = cardFocus.show(second, {}, args);
          [first === want, second, third, moved]""")
        self.assertEqual(got, [True, None, None, 1])


if __name__ == "__main__":
    unittest.main()
