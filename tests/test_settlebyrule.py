"""The skills of PR Watch's sessions (pr-implement, pr-fix) settle by the same rules what rules can answer, and ask
your user only what blocks: a wrong guess would change an API, data or money. Their rule that the ticket wins over the
architecture holds ticket-workflow's words, as the jira-ticket skill carries them. Reads the skills' files.
Milliseconds."""
import os
import sys
import unittest

REPO = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
SECTION = "## What a rule settles, and the one thing you ask"
RULES = ("**The repo:**", "**The base:**", "**An unclear criterion:**", "**The ticket and the architecture differ:**",
         "**A Phase 2 item in the ticket:**", "**Out of the ticket's scope:**", "**Blocked on another ticket:**",
         "**A teammate's comment outside the ticket:**", "**A harmless style ask:**",
         "**An optional comment on an approved PR:**", "**A dispute about behaviour:**",
         "**3 rounds with the review and no agreement:**")
TICKET_WINS = "The ticket wins when it contradicts an ADR or the OpenAPI — flag the conflict, do not stall."


def flat(text):
    return " ".join(text.split())


def skill(name):
    with open(os.path.join(REPO, "skills", name, "SKILL.md"), encoding="utf-8") as source:
        return source.read()


def raw_section(name):
    text = skill(name)
    return text.split(SECTION, 1)[1].split("\n## ", 1)[0] if SECTION in text else ""


def section(name):
    """The skill's section of rules, its prose on one line."""
    return flat(raw_section(name))


def bullets(name):
    """The section's rules, each on one line."""
    return [flat(one) for one in raw_section(name).split("\n- ")[1:]]


def shared_rules(name):
    """The rules both sessions hold, each up to where its own session's steps begin (a ticket to open, a question for
    someone else): those differ by what the session does."""
    own = (" A ticket that must be opened", " ### ")
    rules = []
    for one in bullets(name):
        if one.startswith(RULES):
            for mark in own:
                one = one.split(mark, 1)[0]
            rules.append(one)
    return rules


class SettleByRule(unittest.TestCase):
    """The maintainer, 2026-10-13: "if session has to ask me something, it should be rare, because most of the cases it
    asks can be robust good practice rules"; "consistency and congruency is key"."""

    def test_each_skill_holds_each_rule(self):
        for name in ("pr-implement", "pr-fix"):
            rules = section(name)
            for rule in RULES:
                self.assertIn(rule, rules, name)

    def test_both_skills_hold_the_same_rules_word_for_word(self):
        self.assertEqual(shared_rules("pr-implement"), shared_rules("pr-fix"), "the two sessions work alike")
        self.assertEqual(len(shared_rules("pr-fix")), len(RULES))

    def test_the_ticket_wins_flag_and_go_on_in_ticket_workflows_words(self):
        self.assertIn(TICKET_WINS, flat(skill("jira-ticket")), "the words ticket-workflow and jira-ticket carry")
        for name in ("pr-implement", "pr-fix"):
            rules = section(name)
            self.assertIn("the ticket wins. Flag the conflict, do not stall", rules, name)
            self.assertIn(f"(ticket-workflow: \"{TICKET_WINS}\")", rules, name)

    def test_they_ask_only_when_nothing_answers_it_and_a_wrong_guess_changes_an_api_data_or_money(self):
        for name, ask in (("pr-implement", "`$CTL ask`"), ("pr-fix", '"your call"')):
            rules = section(name)
            self.assertIn("only when no rule here answers it and it blocks: a wrong guess would change an API, data "
                          "or money", rules, name)
            self.assertIn(ask, rules, name)
            self.assertIn("with its reason", rules, f"{name}: each choice is written with why")

    def test_pr_implement_no_longer_asks_when_a_decision_record_differs_from_the_ticket(self):
        text = flat(skill("pr-implement"))
        self.assertNotIn("ask your user before you plan on it", text)
        self.assertNotIn("A decision record or a contract wins over the ticket's wording", text)
        self.assertIn("your notes are `plan.md` for a choice", section("pr-implement"), "the conflict, said there")
        self.assertIn("in your notes and the PR's description", section("pr-implement"))

    def test_out_of_scope_and_blocked_work_leave_a_todo_naming_the_other_ticket(self):
        rules = section("pr-fix")
        self.assertIn("a `TODO(<its key>)`", rules)
        self.assertIn("a safe placeholder", rules)
        self.assertIn('"not in this PR"', rules)

    def test_a_fix_follows_the_ticket_over_the_reviewer_and_over_a_decision_record(self):
        text = flat(skill("pr-fix"))
        self.assertIn("The ticket wins over the reviewer's wording", text)
        self.assertIn("Where the record differs from the ticket, the ticket wins, flagged", text)
        self.assertIn('An ask that changes what the ticket asks is "not changed", the reply naming the ticket\'s line',
                      text)

    def test_an_optional_comment_on_an_approved_pr_is_done_when_small_else_answered_never_skipped(self):
        """The maintainer, 2026-10-16: "sometimes devs approve and leave comments at the same time, first address the
        comments then the approve, some optional fixes might be worth implementing and asking for a re-approve"."""
        for name in ("pr-implement", "pr-fix"):
            rule = next((one for one in bullets(name) if one.startswith("**An optional comment on an approved PR:**")),
                        "")
            for word in ('"nit"', '"optional"', '"could"', '"consider"'):
                self.assertIn(word, rule, f"{name}: the words that make a comment optional")
            self.assertIn("small and inside the ticket", rule, name)
            self.assertIn("folded into the one commit and pushed as any fix", rule, name)
            self.assertIn("Ask again asks the reviewer again, and Merge waits for it", rule, name)
            self.assertIn('`"not changed"`', rule, f"{name}: the reply that says why not")
            self.assertIn("the follow-up named", rule, name)
            self.assertIn("the approval stands", rule, name)
            self.assertIn("Never skipped without a reply", rule, name)

    def test_the_third_round_answers_with_the_rule_that_settles_it(self):
        text = flat(skill("pr-fix"))
        self.assertNotIn("Three rounds with no agreement go to your user", text)
        self.assertIn("Before a third round with no agreement, settle it by \"What a rule settles\"", text)
        self.assertIn("before the third, settle it by these rules: the answer names the rule and its source",
                      section("pr-fix"))


if __name__ == "__main__":
    unittest.main()
