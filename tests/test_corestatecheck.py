"""What a hand-made layout of a state machine's picture gets wrong (bin/core/statecheck.py): a state with no place, a text
wider than its box, notes taller than it, a start dot nothing enters, a member outside its group, a route or side that
names no arrow, a route that misses its boxes, an arrow through a box, two arrows on one line, words over a box, an
arrow or other words, and a group arrow whose moves have different words. Seconds."""
import os
import sys
import unittest

TESTS = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(TESTS)
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
from core import statecheck, statedraw  # noqa: E402
from core.statedraw import Box, Group, Layout  # noqa: E402
from core.statemachine import Row, Table  # noqa: E402

TABLE = Table("t", [Row((None,), "a", words="start"), Row(("a",), "b", words="go"), Row(("b",), "a", words="back"),
                    Row(("a", "b"), "c", words="done")],
              {"a": ("the app", "app"), "b": ("you", "you"), "c": ("a session", "session")})
BOXES = {"a": Box(100, 40, 120, 56), "b": Box(320, 40, 120, 56), "c": Box(210, 200, 120, 56)}
GROUPS = {"AB": Group("AB", 90, 30, 360, 80, ("a", "b"))}
LAYOUT = Layout(BOXES, GROUPS, starts={"a": (20, 68)})


class Faults(unittest.TestCase):

    def faults(self, layout=LAYOUT, table=TABLE):
        return statecheck.check([("t", table, layout)])

    def named(self, layout, words, table=TABLE):
        self.assertTrue([fault for fault in self.faults(layout, table) if words in fault], self.faults(layout, table))

    def test_a_clean_layout_has_none(self):
        self.assertEqual(self.faults(), [])

    def test_a_state_with_no_place_is_named(self):
        self.named(Layout({"a": BOXES["a"], "b": BOXES["b"]}, starts=LAYOUT.starts), "c has no place")

    def test_a_move_from_no_state_with_no_start_dot_is_named_and_does_not_raise(self):
        self.named(Layout(BOXES, GROUPS), "start dot has no place")

    def test_a_start_dot_nothing_enters_is_named(self):
        self.named(Layout(BOXES, GROUPS, starts={"a": (20, 68), "b": (20, 20)}), "a start dot for b")

    def test_an_arrow_through_a_box_is_named(self):
        self.named(Layout({**BOXES, "c": Box(250, 40, 40, 56)}, GROUPS, starts=LAYOUT.starts), "runs through c")

    def test_words_over_a_box_and_a_text_wider_than_its_box_are_named(self):
        self.named(Layout({**BOXES, "a": Box(100, 40, 40, 56)}, GROUPS, starts=LAYOUT.starts), "wider than the box of a")

    def test_notes_taller_than_the_box_are_named(self):
        self.named(Layout({**BOXES, "c": Box(210, 200, 120, 56, ("one", "two"))}, GROUPS, starts=LAYOUT.starts),
                   "notes of c are taller")

    def test_a_member_outside_its_group_is_named(self):
        self.named(Layout({**BOXES, "b": Box(500, 40, 120, 56)}, GROUPS, starts=LAYOUT.starts),
                   "b is not inside its group AB")

    def test_a_route_or_side_that_names_no_arrow_is_named(self):
        self.named(Layout(BOXES, GROUPS, starts=LAYOUT.starts, routes={("c", "a"): [(210, 228), (160, 228)]}),
                   "a route for c to a")
        self.named(Layout(BOXES, GROUPS, starts=LAYOUT.starts, sides={("c", "a"): 1}), "a side for c to a")

    def test_a_route_that_misses_its_box_is_named(self):
        layout = Layout(BOXES, GROUPS, starts=LAYOUT.starts, routes={("a", "b"): [(220, 68), (300, 68)]})
        self.named(layout, "the route a to b does not meet b")

    def test_two_arrows_on_one_line_are_named(self):
        table = Table("t", [Row(("a",), "b"), Row(("a",), "b")], {})
        both = Table("t", [Row(("a",), "c"), Row(("a",), "b")], {})
        layout = Layout({"a": Box(0, 0, 100, 56), "b": Box(200, 0, 100, 56), "c": Box(200, 0, 100, 56)})
        self.named(layout, "run on one line", both)
        self.assertEqual([fault for fault in self.faults(layout, table) if "one line" in fault], [])

    def test_words_over_an_arrow_are_named(self):
        table = Table("t", [Row(("a",), "b", words="a long word to run over"), Row(("c",), "d")], {})
        layout = Layout({"a": Box(0, 0, 100, 56), "b": Box(300, 0, 100, 56), "c": Box(150, 90, 40, 40),
                         "d": Box(150, -150, 40, 40)})
        self.named(layout, "run over the arrow c to d", table)

    def test_a_group_arrow_whose_moves_have_different_words_is_named(self):
        table = Table("t", [Row(("a",), "c", words="one"), Row(("b",), "c", words="two")], {})
        self.named(Layout(BOXES, GROUPS), "have different words", table)

    def test_a_group_s_start_dot_takes_every_member_s_start(self):
        table = Table("t", [Row((None,), "a"), Row((None,), "b"), Row(("a",), "c"), Row(("b",), "c")],
                      {"a": ("the app", "app"), "b": ("you", "you"), "c": ("a session", "session")})
        layout = Layout(BOXES, GROUPS, starts={"AB": (20, 68)})
        self.assertEqual(self.faults(layout, table), [])
        arrows = statedraw.arrows("t", table, layout)
        self.assertIn(("AB",), [(arrow.ends[1],) for arrow in arrows if arrow.ends[0] is None])
        self.assertEqual(len([arrow for arrow in arrows if arrow.ends[0] is None]), 1)

    def test_a_group_with_out_false_keeps_each_member_s_move_out(self):
        table = Table("t", [Row(("a",), "c", words="go"), Row(("b",), "c", words="go")],
                      {"a": ("the app", "app"), "b": ("you", "you"), "c": ("a session", "session")})
        group = {"AB": Group("AB", 90, 30, 360, 80, ("a", "b"), out=False)}
        ends = lambda groups: sorted((str(arrow.ends[0]), arrow.ends[1]) for arrow in  # noqa: E731
                                     statedraw.arrows("t", table, Layout(BOXES, groups)))
        self.assertEqual(ends(GROUPS), [("AB", "c")])
        self.assertEqual(ends(group), [("a", "c"), ("b", "c")])


if __name__ == "__main__":
    unittest.main()
