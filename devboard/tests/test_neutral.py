"""A mockup drawn into PR Watch's tracked files shows neutral names (pictures/neutral.py): its ticket keys, repos,
login and teammates' names are swapped in the page's text, never in its tags, styles or scripts, and a picture
inside it is blurred. Found 2026-10-13: parts 1 to 4 of "My PRs' opened card ..." put real names in tests/looks/.

    /usr/bin/python3 -m unittest discover -s ~/Workspace/pr-watch-tools/devboard/tests -p 'test_neutral.py'
"""
import json
import os
import shutil
import sys
import tempfile
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(os.path.dirname(os.path.dirname(HERE)), "pictures"))
import neutral  # noqa: E402

CONFIG = {"me": "jdoe", "jira_site": "https://corp.atlassian.net/", "jira_team": "Corp Bets",
          "repos": [{"repo": "Corp-Org/corp-trading", "name": "trading"},
                    {"repo": "Corp-Org/corp-orders", "name": "orders"}],
          "reference_repos": ["~/Workspace/corp-architecture"]}


class Words(unittest.TestCase):
    def setUp(self):
        self.dir = tempfile.mkdtemp(prefix="neutral-")
        self.addCleanup(shutil.rmtree, self.dir)

    def config(self, data):
        path = os.path.join(self.dir, "config.json")
        with open(path, "w") as out:
            out.write(data if isinstance(data, str) else json.dumps(data))
        return path

    def test_ticket_keys_become_the_gallerys_and_its_own_keys_stay(self):
        text = neutral.swap("[API-4672] waits for API-3937's session · API-023-x · API-12, ABC-123, UTF-8", [])
        self.assertEqual(text, "[API-4672] waits for API-3937's session · API-023-x · API-12, ABC-123, UTF-8")

    def test_a_word_keeps_its_case_and_only_whole_words_match(self):
        pairs = [("Lena", "Lena")]
        self.assertEqual(neutral.swap("Lena: why? VALENTIN lena Lenaa", pairs),
                         "Lena: why? LENA lena Lenaa")

    def test_the_longest_name_wins(self):
        pairs = [("trading", "api"), ("Corp-Org/corp-trading", "acme/api")]
        self.assertEqual(neutral.swap("Corp-Org/corp-trading and trading", pairs), "Acme/api and api")

    def test_the_configs_real_words_each_get_a_neutral_one(self):
        pairs = dict(neutral.configured(self.config(CONFIG)))
        self.assertEqual(pairs["jdoe"], "you")
        self.assertEqual(pairs["corp.atlassian.net"], "example.atlassian.net")
        self.assertEqual(pairs["Corp Bets"], "Team")
        self.assertEqual((pairs["trading"], pairs["corp-trading"], pairs["Corp-Org"]), ("api", "api", "acme"))
        self.assertEqual(pairs["Corp-Org/corp-orders"], "acme/web")
        self.assertEqual(pairs["corp-architecture"], "reference")

    def test_the_github_host_and_its_company_word_are_swapped(self):
        pairs = neutral.configured(self.config({"github_host": "github.corp88.com", "jira_site": "corp.atlassian.net"}))
        self.assertEqual(neutral.swap("Can't reach github.corp88.com · corp88 · Corp", pairs),
                         "Can't reach github.example.com · acme · Acme")

    def test_a_key_in_small_letters_goes_by_the_shipped_word_list(self):
        self.assertEqual(neutral.swap("channel api-4271-schema", neutral.listed()), "channel api-4271-schema")

    def test_no_config_or_a_broken_one_gives_no_words(self):
        self.assertEqual(neutral.configured(os.path.join(self.dir, "none.json")), [])
        self.assertEqual(neutral.configured(self.config("{not json")), [])

    def test_the_word_list_reads_pairs_and_skips_comments_and_blank_lines(self):
        path = os.path.join(self.dir, "words.txt")
        with open(path, "w") as out:
            out.write("# a comment = not a pair\n\nLena = Lena   # a teammate\nmihail-ivanov = alex-kim\n")
        self.assertEqual(neutral.listed(path), [("Lena", "Lena"), ("alex-kim", "alex-kim")])

    def test_the_shipped_word_list_has_the_names_found_in_the_my_prs_mockup(self):
        reals = {real for real, _ in neutral.listed()}
        self.assertTrue({"Lena", "alex-kim", "Shop"} <= reals)

    def test_the_page_swaps_its_text_only_and_blurs_its_pictures(self):
        page = ('<html><head><style>.trading { color: red } /* Lena */</style></head><body>'
                '<b class="trading" title="API-1">trading</b> #195 · Lena: “why?” <img src="today.png">'
                '<script>const who = "Lena";</script> after API-9</body></html>')
        made = neutral.page(page, [("trading", "api"), ("Lena", "Lena")])
        self.assertIn('<style>.trading { color: red } /* Lena */</style>', made)
        self.assertIn('<b class="trading" title="API-1">api</b> #195 · Lena: “why?”', made)
        self.assertIn('<script>const who = "Lena";</script> after API-9', made)
        self.assertIn("filter: blur(5px)", made[:made.index("</head>")])

    def test_a_fields_shown_value_is_swapped_and_its_other_attributes_stay(self):
        made = neutral.page('<input class="trading" value="API-1 trading" placeholder="Lena">',
                            [("trading", "api"), ("Lena", "Lena")])
        self.assertTrue(made.endswith('<input class="trading" value="API-1 api" placeholder="Lena">'))

    def test_a_page_with_no_head_still_gets_the_blur(self):
        self.assertTrue(neutral.page("<p>API-1</p>", []).endswith("<p>API-1</p>"))
        self.assertIn("blur", neutral.page("<p>API-1</p>", []))


if __name__ == "__main__":
    unittest.main()
