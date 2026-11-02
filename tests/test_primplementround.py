"""The pr-implement skill asks every blocking question in one round, each with a recommended answer a "yes" accepts,
and looks facts up instead of asking them (both copies: skills/ and skills-prw/). Reads the skills' files. Milliseconds."""
import os
import sys
import unittest

REPO = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
import ticketctl  # noqa: E402
from tickets import work  # noqa: E402


class AskRound(unittest.TestCase):

    def skills(self):
        for folder in ("skills", "skills-prw"):
            with open(os.path.join(REPO, folder, "pr-implement", "SKILL.md"), encoding="utf-8") as source:
                yield " ".join(source.read().split())

    def test_the_skill_asks_in_one_round_with_a_recommended_answer_and_looks_facts_up(self):
        for text in self.skills():
            for said in ("Ask every blocking question in one round, never one by one",
                         "A question that depends on an earlier answer waits for the next round",
                         '--recommended "<answer>"', 'worded so that a "yes" accepts it',
                         "Look up facts, never ask them"):
                self.assertIn(said, text)

    def test_ask_words_make_a_round_of_questions_with_their_answers(self):
        words = ["Which repo?", "--recommended", "Use api.", "--why", "The ticket names it.", "Voided only?"]
        self.assertEqual(ticketctl.round_of(words), [
            {"question": "Which repo?", "recommended": "Use api.", "why": "The ticket names it."},
            {"question": "Voided only?"}])
        for wrong in ([], ["--why", "x"], ["Which?", "--recommended"]):
            self.assertIsNone(ticketctl.round_of(wrong))

    def test_a_round_is_one_line_and_each_question_keeps_its_answer(self):
        text, kept = work.round_of([{"question": "Which repo?", "recommended": "Use api.", "why": "Named."},
                                    {"question": "Voided only?"}])
        self.assertEqual(text, "1. Which repo? 2. Voided only?")
        self.assertEqual(kept[1], {"question": "Voided only?", "recommended": "", "why": ""})
        with self.assertRaises(ValueError):
            work.round_of([])


if __name__ == "__main__":
    unittest.main()
