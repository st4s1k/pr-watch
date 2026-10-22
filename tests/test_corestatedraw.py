"""The state machine's picture in core (bin/core/statedraw.py): every move of a table is an arrow and every state a box,
the moves a whole group makes to one state are one arrow, the two arrows of a pair run apart, and the SVG says its
moves and boxes. What a layout gets wrong is tests/test_corestatecheck.py's. Seconds."""
import os
import re
import sys
import unittest

TESTS = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(TESTS)
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
from core import statedraw  # noqa: E402
from core.statedraw import Box, Group, Layout  # noqa: E402
from core.statemachine import Row, Table  # noqa: E402

TABLE = Table("t", [Row((None,), "a", words="start"), Row(("a",), "b", words="go"), Row(("b",), "a", words="back"),
                    Row(("a", "b"), "c", words="done")],
              {"a": ("the app", "app"), "b": ("you", "you"), "c": ("a session", "session")})
LAYOUT = Layout({"a": Box(100, 40, 120, 56), "b": Box(320, 40, 120, 56), "c": Box(210, 200, 120, 56)},
                {"AB": Group("AB", 90, 30, 360, 80, ("a", "b"))}, starts={"a": (20, 68)})


def drawn(layout=LAYOUT, table=TABLE):
    return statedraw.arrows("t", table, layout)


class Arrows(unittest.TestCase):

    def test_every_move_is_covered_by_one_arrow_and_each_arrow_covers_only_moves(self):
        covered = [pair for arrow in drawn() for pair in arrow.covers]
        self.assertEqual(sorted(covered, key=str), sorted([(None, "a"), ("a", "b"), ("b", "a"), ("a", "c"), ("b", "c")],
                                                         key=str))

    def test_a_move_every_state_of_a_group_makes_is_one_arrow_from_the_group(self):
        group = [arrow for arrow in drawn() if arrow.ends == ("AB", "c")]
        self.assertEqual(len(group), 1)
        self.assertEqual(sorted(group[0].covers), [("a", "c"), ("b", "c")])
        self.assertFalse([arrow for arrow in drawn() if arrow.ends in (("a", "c"), ("b", "c"))])

    def test_the_two_arrows_of_a_pair_run_apart(self):
        forward, back = [arrow for arrow in drawn() if arrow.ends in (("a", "b"), ("b", "a"))]
        self.assertNotEqual(forward.points[0][1], back.points[0][1])

    def test_the_two_arrows_of_a_diagonal_pair_run_apart_and_end_at_their_boxes(self):
        table = Table("d", [Row(("a",), "b", words="go"), Row(("b",), "a", words="back")],
                      {"a": ("you", "you"), "b": ("you", "you")})
        layout = Layout({"a": Box(0, 0, 100, 56), "b": Box(200, 120, 100, 56)})
        forward, back = statedraw.arrows("d", table, layout)
        self.assertNotEqual({(round(x), round(y)) for x, y in forward.points},
                            {(round(x), round(y)) for x, y in back.points})
        for (x, y), box in ((forward.points[0], layout.boxes["a"]), (forward.points[-1], layout.boxes["b"])):
            on_edge = x in (box.x, box.x + box.w) or y in (box.y, box.y + box.h)
            self.assertTrue(on_edge or any(abs(value - edge) < 0.5 for value, edge in
                                           ((x, box.x), (x, box.x + box.w), (y, box.y), (y, box.y + box.h))))

    def test_two_groups_that_both_match_draw_each_move_once(self):
        table = Table("g", [Row(("a", "b"), "e"), Row(("a", "b", "c", "d"), "e")], {})
        layout = Layout({"a": Box(0, 0, 40, 40), "b": Box(60, 0, 40, 40), "c": Box(120, 0, 40, 40),
                         "d": Box(180, 0, 40, 40), "e": Box(60, 200, 40, 40)},
                        {"AB": Group("AB", 0, 0, 100, 40, ("a", "b")), "ABCD": Group("ABCD", 0, 0, 220, 40,
                                                                                         ("a", "b", "c", "d"))})
        covered = [pair for arrow in statedraw.arrows("g", table, layout) for pair in arrow.covers]
        self.assertEqual(sorted(covered), sorted(set(covered)))


class Picture(unittest.TestCase):

    def test_one_arrow_path_per_arrow_each_naming_its_moves_and_one_box_per_state(self):
        text = statedraw.svg([("t", TABLE, LAYOUT)], (400, 300), "A test")
        self.assertEqual(len(re.findall(r'<path class="e"', text)), len(drawn()))
        self.assertIn('data-moves="a&gt;c;b&gt;c"', text)
        self.assertEqual(len(re.findall(r'data-state="t:', text)), 3)
        self.assertIn("prefers-color-scheme: dark", text)
        self.assertIn(">start</tspan>", text)

    def test_a_picture_without_its_style_keeps_its_boxes_and_arrows(self):
        """Item: "Where it is" shows the ticket's diagram: the page inlines it and styles it itself."""
        text = statedraw.svg([("t", TABLE, LAYOUT)], (400, 300), "A test", style=False)
        self.assertNotIn("<style", text)
        self.assertNotIn("prefers-color-scheme", text)
        self.assertIn('data-moves="a&gt;c;b&gt;c"', text)
        self.assertEqual(len(re.findall(r'data-state="t:', text)), 3)
        self.assertIn("<style", statedraw.svg([("t", TABLE, LAYOUT)], (400, 300), "A test"))

    def test_a_view_sets_the_pictures_box_and_its_surface(self):
        text = statedraw.svg([("t", TABLE, LAYOUT)], (400, 300), "A test", view=(10, 20, 200, 100))
        self.assertIn('viewBox="10 20 200 100" width="200" height="100"', text)
        self.assertIn('<rect class="bg" x="10" y="20" width="200" height="100"/>', text)
        whole = statedraw.svg([("t", TABLE, LAYOUT)], (400, 300), "A test")
        self.assertIn('viewBox="0 0 400 300" width="400" height="300"', whole)
        self.assertIn('<rect class="bg" width="400" height="300"/>', whole)


if __name__ == "__main__":
    unittest.main()
