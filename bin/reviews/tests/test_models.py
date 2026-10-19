"""Model and effort per kind of session (bin/reviews/models.py): each kind's choice and its defaults (Claude Code's
own for every kind; the old single keys as every kind's default), claude's flags, the words of a session's model,
Settings' rules with what Claude Code's own is, and the kind of a pass as it starts, from what its caller knows (a
short pass, your private review's kind, its latest pass, Review now). Plain functions. Seconds. Settings' Save and the
change log, Activity and the Sessions sheet: tests/test_reviewmodels.py."""
import os
import sys
import unittest

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(REPO, "bin"))
from reviews import api  # noqa: E402

KINDS = ["full", "recheck", "mine_first", "mine_recheck", "description", "conflict", "checks", "channel", "planning",
         "building"]


FIVE = [["default", "Default (recommended)"], ["opus", "Opus"], ["fable", "Fable"], ["sonnet", "Sonnet"],
        ["haiku", "Haiku"]]                            # /model's list, in its order


def config(**review):
    return {"auto_review": review}


def listed(choices):
    """Settings' pattern of a list's values, as bin/settings/ one_of() makes it: the rules take it from their
    caller."""
    return "^(" + "|".join(value for value, _ in choices) + ")$"


class Choice(unittest.TestCase):
    def test_a_config_with_no_models_runs_every_kind_on_claude_code_s_own_model_and_effort(self):
        """A new install: no --model and no --effort for any kind, the ticket's own session too, so a plan whose
        Claude Code runs Sonnet is not spent on Opus (the maintainer, 2026-10-13: "we settled on that for ME, doesn't
        mean it should be for everyone")."""
        self.assertEqual({kind: api.model_of(config(), kind) for kind in KINDS},
                         {kind: {"model": "default", "effort": "default"} for kind in KINDS})
        self.assertEqual({kind: api.model_chosen({}, kind)[0] for kind in KINDS}, {kind: [] for kind in KINDS},
                         "no flag for any kind, with no auto_review at all")
        self.assertEqual([kind for kind, _ in api.SESSION_KINDS], KINDS, "Settings' order")
        self.assertEqual(api.KIND_LABELS["mine_recheck"], "Your private recheck")

    def test_the_old_single_keys_are_every_kind_s_default_and_a_kind_s_own_value_wins(self):
        old = config(model="sonnet", effort="high")
        self.assertEqual({kind: api.model_of(old, kind) for kind in KINDS},
                         {kind: {"model": "sonnet", "effort": "high"} for kind in KINDS})
        mixed = config(model="sonnet", models={"full": {"model": "opus"}, "mine_recheck": {"effort": "low"}})
        self.assertEqual(api.model_of(mixed, "full"), {"model": "opus", "effort": "default"})
        self.assertEqual(api.model_of(mixed, "mine_recheck"), {"model": "sonnet", "effort": "low"})
        self.assertEqual(api.model_of(config(model="", effort=""), "mine_recheck"),
                         {"model": "default", "effort": "default"}, "empty old keys: the built-in defaults")
        self.assertEqual(api.model_defaults({"model": "opus", "effort": "low"})["mine_recheck"],
                         {"model": "opus", "effort": "low"}, "what Settings shows where a kind is left empty")

    def test_a_value_written_by_hand_that_is_no_choice_takes_the_default(self):
        hand = config(model="gpt", models={"full": {"model": "Opus", "effort": "extreme"}, "conflict": "sonnet"})
        self.assertEqual(api.model_of(hand, "full"), {"model": "default", "effort": "default"})
        self.assertEqual(api.model_of(hand, "conflict"), {"model": "default", "effort": "default"})
        self.assertEqual(api.model_of({}, "channel"), {"model": "default", "effort": "default"}, "no auto_review at all")

    def test_claude_gets_a_flag_only_for_a_model_or_effort_other_than_its_own(self):
        self.assertEqual(api.model_flags({"model": "opus", "effort": "default"}), ["--model", "opus"])
        self.assertEqual(api.model_flags({"model": "sonnet", "effort": "high"}),
                         ["--model", "sonnet", "--effort", "high"])
        self.assertEqual(api.model_flags({"model": "default", "effort": "default"}), [])
        self.assertEqual(api.model_chosen(config(), "mine_recheck"),
                         ([], {"kind": "mine_recheck", "model": "default", "effort": "default"}))
        saved = config(models={"full": {"model": "opus", "effort": "default"}, "mine_recheck": {"model": "sonnet"}})
        self.assertEqual([api.model_chosen(saved, kind)[0] for kind in ("full", "mine_recheck", "recheck")],
                         [["--model", "opus"], ["--model", "sonnet"], []], "a saved Opus or Sonnet still passes its flag")

    def test_a_session_s_model_in_words(self):
        self.assertEqual([api.model_word(record) for record in (
            {"model": "sonnet", "effort": "default"}, {"model": "opus", "effort": "xhigh"},
            {"model": "default", "effort": "low"}, {})],
            ["Sonnet", "Opus · extra high effort", "Claude Code's model · low effort", ""])

    def test_the_kind_of_a_pass_as_it_starts(self):
        """Its caller says what only the top knows: the short pass of its queue entry (bin/shortpass.py kind()), your
        private review's kind (bin/selfrecheck.py kind()), its latest pass and whether you pressed Review now."""
        read = {"head": "1", "passEndedAt": "2026-10-06T13:00:00Z"}
        self.assertEqual([api.kind_of("conflict", "recheck", read, False), api.kind_of(None, "full", None, False),
                          api.kind_of(None, "recheck", None, False), api.kind_of(None, "description", None, False),
                          api.kind_of(None, None, None, False), api.kind_of(None, None, read, False),
                          api.kind_of(None, None, read, True), api.kind_of(None, None, {"head": "1"}, False),
                          api.kind_of(None, None, False, False)],
                         ["conflict", "mine_first", "mine_recheck", "description", "full", "recheck", "full", "full",
                          "full"],
                         "someone else's PR: a recheck once a pass of this Mac read it to its end, unless you asked for"
                         " a full one; the retry of a first pass stopped at its time limit is a full review still")


class Rules(unittest.TestCase):
    def test_each_kind_has_two_lists_and_its_row_s_label_and_no_row_says_trial(self):
        rules = api.model_rules(listed)
        self.assertEqual(sorted(rules), sorted(f"auto_review.models.{kind}.{field}" for kind in KINDS
                                               for field in ("model", "effort")))
        recheck = rules["auto_review.models.mine_recheck.model"]
        self.assertEqual((recheck["label"], recheck["choices"], recheck["rule"], recheck["match"]),
                         ("Your private recheck", FIVE, "default, opus, fable, sonnet or haiku",
                          "^(default|opus|fable|sonnet|haiku)$"))
        self.assertEqual([key for key, rule in rules.items() if "trial" in rule], [], "the trial is gone")
        self.assertEqual(rules["auto_review.models.full.effort"]["rule"], "default, low, medium, high, xhigh or max")

    def test_each_default_choice_says_what_it_is_and_the_rules_stay(self):
        named = api.model_rules(listed, {"model": "Opus 5.5", "effort": {"default": "xhigh", "opus": "xhigh",
                                                                         "sonnet": "high"}})
        plain = api.model_rules(listed)
        self.assertEqual(named["auto_review.models.full.model"]["choices"], FIVE, "the model list says no version")
        self.assertEqual(named["auto_review.models.conflict.effort"]["choices"][0], ["default", "Default (Extra high)"],
                         "Claude Code's own model's effort, in its list's words")
        self.assertEqual(plain["auto_review.models.full.effort"]["choices"][0], ["default", "Default (Claude Code's)"])
        self.assertEqual(api.model_rules(listed, {"model": "", "effort": {"default": "high"}})
                         ["auto_review.models.full.effort"]["choices"][0], ["default", "Default (High)"])
        self.assertEqual({key: (rule["rule"], rule.get("label"), rule["match"]) for key, rule in named.items()},
                         {key: (rule["rule"], rule.get("label"), rule["match"]) for key, rule in plain.items()},
                         "only the words change: Save's rules and the rows' labels stay")

    def test_the_model_list_is_model_s_five_in_its_order_with_their_lines(self):
        """The maintainer, 2026-10-15: "why are not these models used in dropdowns ... as in /model command": Default
        (recommended), Opus, Fable, Sonnet, Haiku; the box says the name, the open list the version and the line."""
        rule = api.model_rules(listed)["auto_review.models.full.model"]
        self.assertEqual(rule["choices"], FIVE)
        self.assertEqual(rule["lines"], {
            "default": "Claude Code's", "opus": "Opus 5.5 · Best for everyday, complex tasks",
            "fable": "Fable 5.1 · Most capable for your hardest and longest-running tasks",
            "sonnet": "Sonnet 5.5 · Efficient for routine tasks", "haiku": "Haiku 5.5 · Fastest for quick answers"})
        self.assertEqual(api.NAMED_MODELS, ["opus", "fable", "sonnet", "haiku"], "the models a row names")
        known = api.model_rules(listed, {"models": {"default": "Opus 5.5 · Best", "fable": "Fable 5.2 · Test"}})
        self.assertEqual({value: line for value, line in known["auto_review.models.full.model"]["lines"].items()
                          if value in ("default", "fable", "haiku")},
                         {"default": "Opus 5.5 · Best", "fable": "Fable 5.2 · Test",
                          "haiku": "Haiku 5.5 · Fastest for quick answers"}, "what is known wins, else the table")
        self.assertNotIn("lines", api.model_rules(listed)["auto_review.models.full.effort"])

    def test_the_effort_s_default_says_the_effort_of_the_model_the_row_is_on(self):
        rules = api.model_rules(listed, {"model": "Opus 5.5", "effort": {"default": "xhigh", "opus": "xhigh",
                                                                         "sonnet": "high", "fable": "low"}})
        by_model = rules["auto_review.models.mine_recheck.effort"]["byModel"]
        defaults = {model: choices[0][1] for model, choices in by_model.items()}
        self.assertEqual(defaults, {"opus": "Default (Extra high)", "sonnet": "Default (High)",
                                    "fable": "Default (Low)", "haiku": "Default (Claude Code's)",
                                    "default": "Default (Extra high)"}, "each model a row can pick has its list")
        values = [value for value, _ in rules["auto_review.models.full.effort"]["choices"]]
        self.assertEqual([value for value, _ in by_model["sonnet"]], values, "only the Default's words change")
        odd = api.model_rules(listed, {"effort": {"opus": "extreme"}})["auto_review.models.full.effort"]["byModel"]
        self.assertEqual({model: choices[0][1] for model, choices in odd.items()},
                         {"opus": "Default (extreme)", "sonnet": "Default (Claude Code's)",
                          "fable": "Default (Claude Code's)", "haiku": "Default (Claude Code's)",
                          "default": "Default (Claude Code's)"}, "a level of another kind as it is; none known")
        self.assertNotIn("byModel", rules["auto_review.models.full.model"])

    def test_save_keeps_each_kind_filled_in_and_checks_each_value(self):
        checked = []
        kept = api.clean_models({"model": "sonnet", "effort": "extreme", "models": {"conflict": {"model": "gpt"}}},
                                lambda key, value: checked.append((key, value)))
        self.assertEqual((kept["model"], kept["effort"]), ("sonnet", ""), "an old key that is no choice is dropped")
        self.assertEqual(kept["models"]["conflict"], {"model": "gpt", "effort": "default"}, "Save's check refuses it")
        self.assertIn(("auto_review.models.conflict.model", "gpt"), checked)
        self.assertEqual(len(checked), 2 * len(KINDS), "each kind's two values")
        read = api.models_as_read({"auto_review": {"model": "sonnet", "enabled": True}})["auto_review"]
        self.assertEqual(read, {"enabled": True,
                                "models": {kind: {"model": "sonnet", "effort": "default"} for kind in KINDS}},
                         "as sessions read them: no old single keys")
        fresh = api.clean_models({}, lambda key, value: None)
        self.assertEqual(fresh["models"], {kind: {"model": "default", "effort": "default"} for kind in KINDS},
                         "a new install's first Save writes Default for every kind")

    def test_a_saved_implementing_a_ticket_fills_planning_and_building(self):
        """The row "Implementing a ticket" became two (the maintainer, 2026-10-15: "I wanna try this plan and
        implement thing on PR Watch as well"): a config saved with it reads as both rows holding its choice, and Save
        writes the two rows out, without the old one. A row of its own wins."""
        saved = config(models={"implementing": {"model": "opus", "effort": "high"}})
        self.assertEqual((api.model_of(saved, "planning"), api.model_of(saved, "building")),
                         ({"model": "opus", "effort": "high"}, {"model": "opus", "effort": "high"}))
        kept = api.clean_models(saved["auto_review"], lambda key, value: None)["models"]
        self.assertEqual((kept["planning"], kept["building"], "implementing" in kept),
                         ({"model": "opus", "effort": "high"}, {"model": "opus", "effort": "high"}, False))
        both = config(models={"implementing": {"model": "opus"}, "building": {"model": "sonnet"}})
        self.assertEqual((api.model_of(both, "planning")["model"], api.model_of(both, "building")["model"]),
                         ("opus", "sonnet"))
        self.assertEqual((api.KIND_LABELS["planning"], api.KIND_LABELS["building"]),
                         ("Planning a ticket", "Building a ticket"))


if __name__ == "__main__":
    unittest.main()
