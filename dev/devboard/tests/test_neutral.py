"""A mockup drawn into PR Watch's tracked files shows neutral names (pictures/neutral.py): its ticket keys, repos,
login and teammates' names (the word lists', and the logins and names in PR Watch's authors.json) are swapped in the
page's text, never in its tags, styles or scripts, and a picture inside it is blurred. Found 2026-10-13: parts 1 to 4
of "My PRs' opened card ..." put real names in tests/looks/, and rules-grid's mockup kept a login from authors.json.

    /usr/bin/python3 -m unittest discover -s dev/devboard/tests -p 'test_neutral.py'
"""
import json
import os
import shutil
import subprocess
import sys
import tempfile
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(os.path.dirname(os.path.dirname(HERE)), "pictures"))
import neutral  # noqa: E402

CONFIG = {"me": "jdoe", "jira_site": "https://corp.atlassian.net/", "jira_team": "Corp Crew",
          "repos": [{"repo": "Corp-Org/corp-svc-comet", "name": "comet"},
                    {"repo": "Corp-Org/corp-svc-orbit", "name": "orbit"}],
          "reference_repos": ["~/Workspace/corp-architecture"]}


class Words(unittest.TestCase):
    def setUp(self):
        self.dir = tempfile.mkdtemp(prefix="neutral-")
        self.addCleanup(shutil.rmtree, self.dir)
        self.addCleanup(setattr, neutral, "LOCAL", neutral.LOCAL)
        neutral.LOCAL = os.path.join(self.dir, "none.txt")         # not this Mac's own list

    def config(self, data):
        path = os.path.join(self.dir, "config.json")
        with open(path, "w") as out:
            out.write(data if isinstance(data, str) else json.dumps(data))
        return path

    def test_ticket_keys_become_the_gallerys_and_its_own_keys_stay(self):
        text = neutral.swap("[XYZ-4672] waits for XYZ-3937's session · QRS-023-x · API-12, ABC-123, UTF-8", [])
        self.assertEqual(text, "[API-4672] waits for API-3937's session · API-023-x · API-12, ABC-123, UTF-8")

    def test_a_word_keeps_its_case_and_only_whole_words_match(self):
        pairs = [("Bruno", "Lena")]
        self.assertEqual(neutral.swap("Bruno: why? BRUNO bruno Brunella", pairs),
                         "Lena: why? LENA lena Brunella")

    def test_a_word_that_is_one_part_of_a_camelcase_name_is_swapped(self):    # found 2026-10-14
        pairs = [("Billing", "Ledger"), ("orders", "jobs")]
        self.assertEqual(neutral.swap("BillingGradingConfig.java · nxtBilling · borders", pairs),
                         "LedgerGradingConfig.java · nxtLedger · borders")
        self.assertEqual(neutral.swap("v2Billing · Billing2 · ORDERSService · Billings · nxtsettlement",
                                      pairs), "v2Ledger · Ledger2 · JOBSService · Billings · nxtsettlement")

    def test_the_longest_name_wins(self):
        pairs = [("comet", "api"), ("Corp-Org/corp-svc-comet", "acme/api")]
        self.assertEqual(neutral.swap("Corp-Org/corp-svc-comet and comet", pairs), "Acme/api and api")

    def test_the_configs_real_words_each_get_a_neutral_one(self):
        pairs = dict(neutral.configured(self.config(CONFIG)))
        self.assertEqual(pairs["jdoe"], "you")
        self.assertEqual(pairs["corp.atlassian.net"], "example.atlassian.net")
        self.assertEqual(pairs["Corp Crew"], "Team")
        self.assertEqual((pairs["comet"], pairs["corp-svc-comet"], pairs["Corp-Org"]), ("api", "api", "acme"))
        self.assertEqual(pairs["Corp-Org/corp-svc-orbit"], "acme/web")
        self.assertEqual(pairs["corp-architecture"], "reference")

    def test_the_github_host_and_its_company_word_are_swapped(self):
        pairs = neutral.configured(self.config({"github_host": "github.corp88.com", "jira_site": "corp.atlassian.net"}))
        self.assertEqual(neutral.swap("Can't reach github.corp88.com · corp88 · Corp", pairs),
                         "Can't reach github.example.com · acme · Acme")

    def test_a_key_in_small_letters_goes_by_the_word_list(self):
        path = os.path.join(self.dir, "words.txt")
        with open(path, "w") as out:
            out.write("XYZ = API\n")
        self.assertEqual(neutral.swap("channel xyz-4271-schema", neutral.listed(path)), "channel api-4271-schema")

    def test_no_config_or_a_broken_one_gives_no_words(self):
        self.assertEqual(neutral.configured(os.path.join(self.dir, "none.json")), [])
        self.assertEqual(neutral.configured(self.config("{not json")), [])

    def test_the_word_list_reads_pairs_and_skips_comments_and_blank_lines(self):
        path = os.path.join(self.dir, "words.txt")
        with open(path, "w") as out:
            out.write("# a comment = not a pair\n\nBruno = Lena   # a teammate\nbruno-silva = alex-kim\n")
        self.assertEqual(neutral.listed(path), [("Bruno", "Lena"), ("bruno-silva", "alex-kim")])

    def test_the_real_words_come_from_this_macs_own_list_beside_the_shipped_one(self):
        local = os.path.join(self.dir, "neutral-words.local.txt")
        with open(local, "w") as out:
            out.write("Bruno = Lena\n")
        shipped = neutral.listed(neutral.WORDS)
        for path, more in ((local, [("Bruno", "Lena")]), (os.path.join(self.dir, "none.txt"), [])):
            with self.subTest(path=path):
                self.addCleanup(setattr, neutral, "LOCAL", neutral.LOCAL)
                neutral.LOCAL = path
                self.assertEqual(neutral.known(), shipped + more)

    def test_the_shipped_word_list_names_nobody_and_git_ignores_the_macs_own(self):
        self.assertEqual(neutral.listed(neutral.WORDS), [], "real words go in neutral-words.local.txt")
        here = os.path.dirname(neutral.WORDS)
        ignored = subprocess.run(["git", "-C", here, "check-ignore", "-q", "neutral-words.local.txt"])
        self.assertEqual(ignored.returncode, 0, "git ignores neutral-words.local.txt")

    def test_the_page_swaps_its_text_only_and_blurs_its_pictures(self):
        page = ('<html><head><style>.comet { color: red } /* Bruno */</style></head><body>'
                '<b class="comet" title="XYZ-1">comet</b> #195 · Bruno: “why?” <img src="today.png">'
                '<script>const who = "Bruno";</script> after XYZ-9</body></html>')
        made = neutral.page(page, [("comet", "api"), ("Bruno", "Lena")])
        self.assertIn('<style>.comet { color: red } /* Bruno */</style>', made)
        self.assertIn('<b class="comet" title="XYZ-1">api</b> #195 · Lena: “why?”', made)
        self.assertIn('<script>const who = "Bruno";</script> after API-9', made)
        self.assertIn("filter: blur(5px)", made[:made.index("</head>")])

    def test_a_fields_shown_value_is_swapped_and_its_other_attributes_stay(self):
        made = neutral.page('<input class="comet" value="XYZ-1 comet" placeholder="Bruno">',
                            [("comet", "api"), ("Bruno", "Lena")])
        self.assertTrue(made.endswith('<input class="comet" value="API-1 api" placeholder="Lena">'))

    def authors(self, data, me="jdoe"):
        """A config whose state folder has this authors.json; its path."""
        os.makedirs(os.path.join(self.dir, "state"), exist_ok=True)
        with open(os.path.join(self.dir, "state", "authors.json"), "w") as out:
            out.write(data if isinstance(data, str) else json.dumps(data))
        return self.config({"me": me, "state_dir": os.path.join(self.dir, "state")})

    def test_each_login_and_name_in_authors_json_gets_a_gallery_one(self):
        path = self.authors({"names": {"github.corp.com/zwong": {"name": "Zoe Wong", "at": 1},
                                       "github.corp.com/bsilva": {"name": "Bruno Silva", "at": 1},
                                       "github.corp.com/jdoe": {"name": "Jane Doe", "at": 1},
                                       "github.corp.com/kim": {"name": "kim", "at": 1}},
                             "prs": [["comet#1", "BSilva"], ["comet#2", "alee"], ["comet#3", "jdoe"]]})
        self.assertEqual(neutral.authors(path), [("alee", "dora-ivy"), ("bsilva", "ana-lee"), ("Bruno Silva", "Ana Lee"),
                                                 ("kim", "bo-reid"), ("zwong", "dan-moss"), ("Zoe Wong", "Dan Moss"),
                                                 ("Jane Doe", "you")])

    def test_a_mockup_with_a_login_from_authors_json_shows_a_gallery_login(self):
        path = self.authors({"names": {"github.corp.com/bsilva": {"name": "Bruno Silva", "at": 1}}})
        self.assertEqual(neutral.swap("Opened by Bruno Silva (bsilva) · jdoe", neutral.pairs(path)),
                         "Opened by Dora Ivy (dora-ivy) · you")

    def test_past_the_gallery_a_login_gets_a_numbered_one(self):
        names = {f"github.corp.com/user{n:02}": {"name": f"User {n:02}"} for n in range(12)}
        self.assertEqual(neutral.authors(self.authors({"names": names}))[-2:], [("user11", "user-12"),
                                                                                 ("User 11", "User 12")])

    def test_no_state_folder_no_authors_json_or_a_broken_one_gives_no_words(self):
        self.assertEqual(neutral.authors(self.config({"me": "jdoe"})), [])
        self.assertEqual(neutral.authors(self.config({"state_dir": os.path.join(self.dir, "none")})), [])
        self.assertEqual(neutral.authors(self.authors("{not json")), [])
        self.assertEqual(neutral.authors(self.authors({"names": [1], "prs": {"a": 1}})), [])

    def test_every_real_word_comes_together(self):
        path = self.authors({"names": {"github.corp.com/bsilva": {"name": "Bruno Silva"}}})
        self.assertEqual(neutral.pairs(path), [("jdoe", "you"), ("bsilva", "dora-ivy"), ("Bruno Silva", "Dora Ivy")])

    def test_a_page_with_no_head_still_gets_the_blur(self):
        self.assertTrue(neutral.page("<p>XYZ-1</p>", []).endswith("<p>API-1</p>"))
        self.assertIn("blur", neutral.page("<p>XYZ-1</p>", []))


if __name__ == "__main__":
    unittest.main()
