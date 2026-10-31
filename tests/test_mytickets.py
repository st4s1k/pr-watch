"""My tickets in headless Chrome (the dashboard at #my-tickets; bin/tickets/ reads Jira, dashboard/ui/mytickets/ draws
it, bin/ticketfacts.py says what is on each ticket), against a stand-in Jira on this Mac (tests/test_jira.py's:
127.0.0.1, its own port, nothing leaves the Mac). The tab after My PRs, across both columns; its part is not in the
page until the tab opens; the rows under their sprint's heading, then a fold per future and past sprint and the
backlog, closed, one opened staying open as the tab draws again; your PR that names a key says so with a
link to its card; the header holds New ticket; the flow at the top turns Plan and Build; a running ticket's card is on
My PRs (its row here has only a link to it); a phone keeps key, title and what happens now; no login asks you to
connect Jira; Jira down keeps the last read, greyed. And what is on each ticket from the dashboard's side, alone. Skipped without Google Chrome."""
import http.server
import json
import os
import shutil
import sys
import tempfile
import threading
import unittest
import unittest.mock
from datetime import datetime, timedelta, timezone

TESTS = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(TESTS)
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, TESTS)
sys.path.insert(0, os.path.join(REPO, "bin"))
import browser  # noqa: E402
from core import clock, files  # noqa: E402
import ticketfacts  # noqa: E402
from sandbox import Sandbox  # noqa: E402
from test_jira import StandIn  # noqa: E402

SPRINT, POINTS = "customfield_10020", "customfield_10016"
FIELDS = [{"id": SPRINT, "name": "Sprint", "schema": {"custom": "com.pyxis.greenhopper.jira:gh-sprint"}},
          {"id": POINTS, "name": "Story point estimate", "schema": {"custom": "com.pyxis.greenhopper.jira:jsw-story-points"}}]
END = (datetime.now(timezone.utc) + timedelta(days=3)).replace(hour=12, minute=0, second=0, microsecond=0)
S42 = {"id": 42, "name": "Sprint 42", "state": "active", "endDate": END.strftime("%Y-%m-%dT%H:%M:%S.000Z")}
S43 = {"id": 43, "name": "Sprint 43", "state": "future"}
S41 = {"id": 41, "name": "Sprint 41", "state": "closed"}


def issue(key, title, status, sprints, points, priority, category="new"):
    return {"key": key, "fields": {"summary": title, "status": {"name": status, "statusCategory": {"key": category}},
                                   "issuetype": {"name": "Story"}, "priority": {"name": priority}, "issuelinks": [],
                                   "parent": {"key": "API-1", "fields": {"summary": "Payouts"}},
                                   SPRINT: sprints, POINTS: points}}


ISSUES = [issue("API-8", "Name the export by date", "To Do", [S42], 2, "Medium"),
          issue("API-7", "Retry the payment call", "In Progress", [S41, S42], 3, "High", category="indeterminate"),
          issue("API-9", "Audit log for limits", "To Do", [S43], 5, "Low"),
          issue("API-10", "Clean the old flags", "In Review", [S41], None, "Medium", category="indeterminate"),
          issue("API-6", "Name the old export", "Done", [S41], 1, "Low", category="done")]
ANSWERS = {"/rest/api/3/field": FIELDS, "/rest/api/3/status": [], "/rest/api/3/search/jql": {"issues": ISSUES, "isLast": True}}
READY = "document.querySelectorAll('.band.tickets .tkrow').length > 0"
ROWS = "[...document.querySelectorAll('.band.tickets .tkrow')].map(row => row.dataset.key)"


@unittest.skipUnless(browser.available(), "Google Chrome is not installed")
class MyTickets(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.jira = http.server.ThreadingHTTPServer(("127.0.0.1", 0), StandIn)
        threading.Thread(target=cls.jira.serve_forever, daemon=True).start()
        cls.addClassCleanup(cls.jira.server_close)
        cls.addClassCleanup(cls.jira.shutdown)
        cls.box = Sandbox()
        cls.addClassCleanup(cls.box.close)
        installed = cls.box.install()
        assert installed.returncode == 0, installed.stdout + installed.stderr
        cls.box.repo("acme/api", lambda data: next(pr for pr in data["prs"] if pr["number"] == 199)
                     .update(title="API-7: My own change"))   # your PR names API-7
        cls.box.edit_config(lambda config: config.update(jira_site=f"http://127.0.0.1:{cls.jira.server_address[1]}"))
        cls.login = os.path.join(cls.box.home, ".config", "jira", "credentials")
        proc, base, token = cls.box.start_server(env={"FAKE_LAUNCHCTL_NO_RUN": "1", "TZ": "UTC"})
        cls.url = f"{base}/?t={token}"
        Sandbox.settled(base, token)

    def setUp(self):                                      # each test: a login, Jira's answers, no read kept yet
        StandIn.answers, StandIn.heard = dict(ANSWERS), []
        files.write_text(self.login, "JIRA_EMAIL=me@acme.com\nJIRA_TOKEN=tok\n")
        for name in ("read.json", "fields.json", "statuses.json"):   # statuses.json: kept a day, read again here
            path = os.path.join(self.box.state, "tickets", name)
            if os.path.exists(path):
                os.remove(path)

    def page(self, address, width=1240, ready=READY):
        page = browser.Browser(self.box, width=width)
        self.addCleanup(page.close)
        page.open(address)
        page.wait(ready)
        return page

    def test_the_tab_after_my_prs_across_both_columns_its_part_loaded_when_it_opens(self):
        page = self.page(self.url, ready="!!document.querySelector('[data-tab=\":tickets\"]')")
        self.assertEqual(page.js("[...document.querySelectorAll('#ownTabs .tab')].map(t => t.dataset.tab)"),
                         [":mine", ":tickets"])
        self.assertEqual(page.js("document.querySelector('[data-tab=\":tickets\"]').textContent"), "My tickets")
        self.assertEqual(page.js("[typeof myTickets, document.documentElement.outerHTML.includes('const myTickets')]"),
                         ["undefined", False], "not in the page until the tab opens")
        page.click('[data-tab=":tickets"]')
        page.wait(READY)
        self.assertEqual(page.js("[location.hash, tab, document.querySelector('.grid').classList.contains('wide'),"
                                 " getComputedStyle(document.querySelector('.side')).display]"),
                         ["#my-tickets", ":tickets", True, "none"])
        page.click('[data-tab="all"]')
        self.assertEqual(page.js("[document.querySelector('.grid').classList.contains('wide'),"
                                 " getComputedStyle(document.querySelector('.side')).display !== 'none']"), [False, True])
        self.assertEqual(page.errors(), [])

    def test_rows_under_their_sprint_your_pr_first_the_others_folded(self):
        page = self.page(self.url + "#my-tickets")
        self.assertRegex(page.js("document.querySelector('.band.tickets > h2 .mtitle').textContent"),
                         r"^My tickets 4 · read from Jira \d\d:\d\d$")
        self.assertEqual(page.js("document.querySelector('.band.tickets > h2 button').textContent"), "New ticket")
        self.assertIsNone(page.js("document.querySelector('.band.tickets > .bandnote')"), "no bare line under the heading")
        self.assertEqual(page.js("[...document.querySelectorAll('.tgroup')].map(g => [g.tagName, g.textContent])"),
                         [["DIV", f"Sprint 42 · ends {clock.day(END)} · 2"], ["DIV", "Started, outside this sprint · 1"],
                          ["DIV", "Sprint 43 · 1"], ["DIV", "Sprint 41 · 1"]])
        self.assertEqual(page.js(ROWS), ["API-7", "API-8", "API-10"],
                         "your PR first, then Jira's rank; In Review in no active sprint: Started; the others folded")
        first = "document.querySelector('.tkrow[data-key=\"API-7\"]')"
        self.assertEqual(page.js(f"(r => [r.querySelector('.tkey').textContent, r.querySelector('.otitle').textContent,"
                                 f" r.querySelector('.tkown').textContent.trim()])({first})"),
                         ["API-7 ↗", "Retry the payment call", "PR #199 · on My PRs"],
                         "key, title, owner line (status and priority moved to the side column)")
        self.assertEqual(page.js(f"(r => [r.querySelector('.otitle').title, r.querySelector('a.tkey').href,"
                                 f" r.querySelector('.why a').getAttribute('href')])({first})"),
                         ["API-1: Payouts · Story", f"http://127.0.0.1:{self.jira.server_address[1]}/browse/API-7",
                          "#my-prs/api/199"])
        for at in range(2):
            page.js(f"document.querySelectorAll('.tgroup.fold')[{at}].click()")
        self.assertEqual(page.js(ROWS), ["API-7", "API-8", "API-10", "API-9", "API-6"],
                         "a closed sprint counts as none for a ticket not done; a Done one shows under it")
        self.assertEqual(page.js("[...document.querySelectorAll('.tgroup.fold')].map(f => f.getAttribute('aria-expanded'))"),
                         ["true", "true"])
        self.assertEqual(page.js("document.querySelector('.tkrow[data-key=\"API-6\"] .tkact').textContent"), "",
                         "a Done row: no Start")
        page.click('[data-tab="all"]')
        page.click('[data-tab=":tickets"]')
        page.wait(READY)
        self.assertEqual(page.js(ROWS), ["API-7", "API-8", "API-10", "API-9", "API-6"],
                         "the folds you opened stay open when the tab draws again")
        page.click('.tkrow[data-key="API-7"] .why a')
        page.wait("tab === ':mine'")
        self.assertEqual(page.js("location.hash"), "#my-prs/api/199", "the PR's card on My PRs")
        self.assertEqual([path for _, path, _, _ in StandIn.heard], ["/rest/api/3/field", "/rest/api/3/status",
                                                                     "/rest/api/3/myself", "/rest/api/3/search/jql",
                                                                     "/rest/api/3/search/jql"],
                         "the fields, the statuses, who you are, your tickets, their subtasks")
        self.assertEqual(page.errors(), [])

    def test_the_flow_at_the_top_turns_its_switches_into_config_json_and_settings_log(self):
        """Item "Plan, Build and Ready: My tickets' flow runs by itself", part 2: under the line, ui/mineflow/'s
        stepper, Plan, Build and Fully automatic, all off, then "then My PRs: Review, Fix, Push, Merge"; each name shows its "?"
        words; a switch turns at once, through the page's act, into config.json's block "tickets" and settings.log."""
        self.addCleanup(self.box.edit_config, lambda config: config.pop("tickets", None))
        page = self.page(self.url + "#my-tickets")
        flow = "document.querySelector('.band.tickets > .flowbox > .mineflow.tkflow')"
        self.assertEqual(page.js(f"(f => [[...f.querySelectorAll('.flowstep')].map(s => [s.querySelector('b').textContent,"
                                 f" s.querySelector('b').dataset.help, s.querySelector('input').checked,"
                                 f" s.querySelector('input').hasAttribute('data-switch')]), f.querySelector('.flowtail').textContent,"
                                 f" f.previousElementSibling === null && f.parentElement.previousElementSibling.className])({flow})"),
                         [[["Plan", "ticket_plan", False, False], ["Build", "ticket_build", False, False],
                          ["Fully automatic", "ticket_full", False, False]], "then My PRs: Review, Fix, Push, Merge · stops at Plan: off", ""])
        self.assertIn("Only Start plans a ticket.", page.js("switchHelp.text('ticket_plan')"))
        page.click(".tkflow .flowstep:first-child input")
        page.wait("document.querySelector('.tkflow .flowstep').classList.contains('on')")
        page.wait("!document.querySelector('.tkflow .switch.busy')")
        self.assertEqual(json.loads(self.box.read("config.json")).get("tickets"), {"auto_plan": True})
        with open(os.path.join(self.box.state, "settings.log")) as log:
            self.assertIn("(dashboard: Plan by itself switch)", log.read().splitlines()[-1])
        page.click(".tkflow .flowstep:nth-child(2) input")
        page.wait("!document.querySelector('.tkflow .switch.busy') && document.querySelectorAll('.tkflow .flowstep.on').length === 2")
        self.assertEqual(json.loads(self.box.read("config.json"))["tickets"], {"auto_plan": True, "auto_build": True})
        self.assertEqual(page.js("[...document.querySelectorAll('.tkflow .flowlink')].map(l => l.classList.contains('on'))"),
                         [True, False], "lit between two that are on; Fully automatic is off")
        page.click(".tkflow .flowstep:first-child input")
        page.wait("!document.querySelector('.tkflow .switch.busy') && document.querySelectorAll('.tkflow .flowstep.on').length === 1")
        self.assertEqual(page.js("[...document.querySelectorAll('.tkflow .flowlink')].map(l => l.classList.contains('on'))"),
                         [False, False], "lit only between two that are on: Plan is off")
        self.assertEqual(json.loads(self.box.read("config.json"))["tickets"], {"auto_plan": False, "auto_build": True})
        self.assertEqual(page.errors(), [])

    def test_a_claim_says_so_in_dim_words_and_your_pr_stays_a_link(self):
        claims = os.path.join(self.box.state, "tickets", "claims.json")
        files.write_json(claims, {"API-8": {"by": "a terminal", "at": datetime.now(timezone.utc).strftime(clock.STAMP)}})
        self.addCleanup(os.remove, claims)
        page = self.page(self.url + "#my-tickets")
        state = "(key => (s => [s.className, s.textContent.trim(), (s.querySelector('[title]') || {}).title || ''])" \
                "(document.querySelector(`.tkrow[data-key=\"${key}\"] .pstate`)))"
        claimed = page.js(f"{state}('API-8')")
        self.assertEqual(claimed[:2], ["tkown pstate m-idle dim", "You claimed it"])
        self.assertTrue(claimed[2].endswith(" by a terminal"), claimed[2])
        self.assertEqual(page.js(f"{state}('API-7')")[:2], ["tkown pstate m-idle", "PR #199 · on My PRs"], "a link: not dim")
        self.assertEqual(page.errors(), [])

    def test_start_on_a_to_do_ticket_its_refusal_and_a_start_that_failed_says_why_amber_with_start(self):
        page = self.page(self.url + "#my-tickets")
        button = "(key => (b => b && [b.className, b.textContent])(document.querySelector(`.tkrow[data-key=\"${key}\"] .tkact button`)))"
        self.assertEqual(page.js(f"{button}('API-8')"), ["small tkbtn", "Start"], "To Do, nobody on it")
        self.assertIsNone(page.js(f"{button}('API-7')"), "your PR is on it")
        claims = os.path.join(self.box.state, "tickets", "claims.json")   # meanwhile, from a terminal: no launch
        files.write_json(claims, {"API-8": {"by": "a terminal", "at": datetime.now(timezone.utc).strftime(clock.STAMP)}})
        page.click('.tkrow[data-key="API-8"] .tkact button')
        page.wait("!!document.querySelector('#dialog.open')")
        page.click("#dlgB1")                              # the dialog's Start
        state = "(s => s && [s.className, s.textContent.trim()])(document.querySelector('.tkrow[data-key=\"API-8\"] .pstate'))"
        page.wait(f"({state} || [])[1] === 'You: You claimed it'")
        self.assertEqual(page.js(state), ["tkown pstate m-you", "You: You claimed it"], "the server's refusal, said on the row")
        self.assertIsNone(page.js(f"{button}('API-8')"))
        os.remove(claims)
        starts = os.path.join(self.box.state, "tickets", "starts.json")
        files.write_json(starts, {"API-8": {"key": "API-8", "repo": "api", "why": "the only repo PR Watch watches",
                                            "state": "failed", "at": datetime.now(timezone.utc).strftime(clock.STAMP),
                                            "error": "Claude Code or tmux is not installed"}})
        self.addCleanup(os.remove, starts)
        page = self.page(self.url + "#my-tickets")
        self.assertEqual(page.js("(r => [r.querySelector('.pstate').className, r.querySelector('.pstate').textContent.trim()])"
                                 "(document.querySelector('.tkrow[data-key=\"API-8\"]'))"),
                         ["tkown pstate m-you",
                          "You: it could not start (Claude Code or tmux is not installed). Start tries again."])
        self.assertEqual(page.js(f"{button}('API-8')"), ["small tkbtn", "Start"])
        self.assertEqual(page.js(ROWS)[0], "API-8", "it needs you: first")
        self.assertEqual(page.errors(), [])

    def test_start_opens_the_dialog_and_posts_the_choice(self):
        page = self.page(self.url + "#my-tickets")
        row = '.tkrow[data-key="API-8"] .tkact button'
        claims = os.path.join(self.box.state, "tickets", "claims.json")   # a claim refuses the start: nothing launches
        files.write_json(claims, {"API-8": {"by": "a terminal", "at": datetime.now(timezone.utc).strftime(clock.STAMP)}})
        self.addCleanup(lambda: os.path.exists(claims) and os.remove(claims))
        mode = os.path.join(self.box.state, "tickets", "startmode.json")
        page.click(row)
        page.wait("!!document.querySelector('#dialog.open .startopt')")
        got = page.js("[document.getElementById('dlgTitle').textContent,"
                      " [...document.querySelectorAll('#dialog .startopt')].map(o => [o.querySelector('b').textContent,"
                      " o.querySelector('input').checked])]")
        self.assertEqual(got, ["Start API-8 · Name the export by date",
                               [["Build it, then I decide", True], ["Fully automatic", False]]])
        page.click("#dlgB0")                              # Cancel: nothing is posted
        page.wait("!document.querySelector('#dialog.open')")
        self.assertFalse(os.path.exists(mode))
        self.assertEqual(page.js("document.querySelector('.tkrow[data-key=\"API-8\"] .tkown').textContent.trim()"),
                         "No session on it", "no press, no refusal")
        page.click(row)
        page.wait("!!document.querySelector('#dialog.open .startopt')")
        page.click("#dialog .startopt:nth-child(2) input")
        page.click("#dlgB1")
        page.wait("((s => s && s.textContent.trim())(document.querySelector('.tkrow[data-key=\"API-8\"] .tkown'))) === 'You: You claimed it'")
        self.assertEqual(files.read_json(mode), {"full": True}, "the posted choice, kept for the next dialog")
        self.assertEqual(page.errors(), [])

    def held(self, step, question=None):
        """PR Watch's session on API-8, its window running on PR Watch's tmux server: at `step`, asking `question`."""
        window, now = "pr-watch+dev-api-API-8", datetime.now(timezone.utc).strftime(clock.STAMP)
        done = self.box.run(["tmux", "-L", "pr-watch", "new-session", "-d", "-s", window, "-c", self.box.home, "sleep", "300"])
        self.assertEqual(done.returncode, 0, done.stderr)
        self.addCleanup(self.box.run, ["tmux", "-L", "pr-watch", "kill-session", "-t", "=" + window])
        starts = os.path.join(self.box.state, "tickets", "starts.json")
        files.write_json(starts, {"API-8": {"key": "API-8", "title": "Name the export by date", "repo": "api",
                                            "why": "the only repo PR Watch watches", "state": "started", "at": now,
                                            "session": "s1", "name": "API-8 · Implementing", "tmux": window, "where": "/w"}})
        self.addCleanup(os.remove, starts)
        folder = os.path.join(self.box.state, "tickets", "API-8")
        self.addCleanup(shutil.rmtree, folder, True)
        files.write_json(os.path.join(folder, "session.json"), dict({"step": step, "stepAt": now},
                                                                    **({"question": question, "askedAt": now} if question else {})))
        files.write_text(os.path.join(folder, "plan.md"), "Repo: api\nWhy this repo: the parent's PRs\n\n"
                         "- [done] The export is named by its date\n  Test: ExportTest.namesByDate\n"
                         "- [planned] A second export that day gets a number\n")
        return window

    def on_my_prs(self, page, key="API-8"):
        """The ticket's card on My PRs (a running ticket's controls are there); the page opened My tickets first:
        the groups read the tab's kept read. Returns the card's selector."""
        page.js("location.hash = '#my-prs/ticket/" + key + "'; 0")
        page.wait("tab === ':mine' && !!document.querySelector('#ticket-" + key + ".tgcard [data-tgstop]')")
        return "#ticket-" + key

    def test_a_press_on_a_ticket_that_changed_says_reload(self):
        """Step 2 of the ticket state machine: a click carries the version of the ticket's states the page showed;
        a ticket that moved since is refused with "This ticket changed: reload", a toast on its My PRs card, which keeps
        its Stop; the session runs on."""
        window = self.held("plan")
        page = self.page(self.url + "#my-tickets")
        g = self.on_my_prs(page)
        files.write_json(os.path.join(self.box.state, "tickets", "states.json"),
                         {"step": {"API-8": {"state": "plan", "version": 7, "at": "2026-10-20T10:00:00Z"}}})
        self.addCleanup(os.remove, os.path.join(self.box.state, "tickets", "states.json"))
        page.click(g + " [data-tgstop]")
        page.click("#dlgB1")                              # Stop asks first
        page.wait("document.querySelector('#toast').className.includes('bad')")
        self.assertEqual(page.js("document.querySelector('#toastText').textContent"), "This ticket changed: reload")
        page.wait("!!document.querySelector('" + g + " [data-tgstop]') && !document.querySelector('" + g + " [data-tgstop]').disabled")
        self.assertEqual(self.box.run(["tmux", "-L", "pr-watch", "has-session", "-t", "=" + window]).returncode, 0,
                         "its session still runs")

    def test_a_click_on_a_row_pr_watchs_session_holds_opens_its_card_and_stop_ends_its_session(self):
        """Item: "Start on a ticket", part 6, and "My PRs groups PRs by ticket", part 4. A running ticket's card here
        has none: the row's My PRs button jumps to it. Its question, steps, repo, criteria, Open terminal and
        Stop are on its My PRs card; Stop ends the session and the row has Resume back on My tickets."""
        window = self.held("plan", "Voided only, or Cancelled too?")
        page = self.page(self.url + "#my-tickets")
        self.assertEqual(page.js("document.querySelectorAll('.tkcard').length"), 0, "closed at first")
        page.click('.tkrow[data-key="API-8"] .otitle')
        self.assertEqual(page.js(f"[document.querySelectorAll('.tkcard').length,"
                                 f" document.querySelector('.tkrow[data-key=\"API-8\"] .tkown').textContent.trim(),"
                                 f" document.querySelector('.tkrow[data-key=\"API-8\"] .tabjump').getAttribute('href'),"
                                 f" document.querySelector('.tkrow[data-key=\"API-8\"] .tabjump').textContent]"),
                         [0, "You: answer its question before it plans the build.", "#my-prs/ticket/API-8", "My PRs"],
                         "nothing to open while its session runs: the row's My PRs button jumps to its card there")
        g = self.on_my_prs(page)
        self.assertEqual(page.js(f"[[...document.querySelectorAll('{g} .pstate > *')].map(e => e.textContent.trim()), document.querySelector('{g} .byline .repo').textContent,"
                                 f" [...document.querySelectorAll('{g} .mrbody > div')].map(d => d.textContent),"
                                 f" [...document.querySelectorAll('{g} .mstage')].map(e => [e.querySelector('b').textContent, e.classList[1] || '']),"
                                 f" [...document.querySelectorAll('{g} .cardbar button:not(.cbchat)')].map(b => b.textContent)]"),
                         [["You", "answer its question before it plans the build."], "api",
                          ["1. The export is named by its date · done", "2. A second export that day gets a number"],
                          [["Read", "done"], ["Plan", "you"], ["Build", "wait"], ["Test", "wait"], ["PR", "wait"]],
                          ["Open terminal", "Stop"]])
        page.click(g + " [data-tgstop]")
        page.click("#dlgB1")                              # Stop asks first
        page.wait(f"!document.querySelector('{g}.tgcard')")
        self.assertNotEqual(self.box.run(["tmux", "-L", "pr-watch", "has-session", "-t", "=" + window]).returncode, 0,
                            "its window closed")
        page.js("location.hash = '#my-tickets'; 0")
        state = "(document.querySelector('.tkrow[data-key=\"API-8\"] .tkown') || {}).textContent"
        page.wait(f"({state} || '').trim() === 'You: you stopped it. Resume goes on from its plan.'")
        page.click('.tkrow[data-key="API-8"] .otitle')    # the tab drew anew: closed; the ended session's card holds Resume
        page.wait("!!document.querySelector('.tkcard[data-key=\"API-8\"]')")
        card = "document.querySelector('.tkcard')"
        self.assertEqual(page.js(f"[document.querySelector('.tkrow[data-key=\"API-8\"] .tkact button').textContent,"
                                 f" [...{card}.querySelectorAll('.tbtns button')].filter(b => getComputedStyle(b).display !== 'none')"
                                 f".map(b => b.textContent), {card}.querySelectorAll('.tsay').length]"),
                         ["Resume", ["Resume"], 0], "the card says no sentence: the row's owner line does")
        enter = "(r => { r.focus(); r.dispatchEvent(new KeyboardEvent('keydown', {key: 'Enter', bubbles: true})); })" \
                "(document.querySelector('.tkrow[data-key=\"API-8\"]'))"
        page.js(enter)
        self.assertEqual(page.js("document.querySelectorAll('.tkcard').length"), 0, "Enter on the row folds it")
        page.js(enter)
        self.assertEqual(page.js("document.querySelectorAll('.tkcard').length"), 1, "and opens it again")
        page.click('.tkrow[data-key="API-8"] .otitle')
        self.assertEqual(page.js("document.querySelectorAll('.tkcard').length"), 0, "a second click folds it")
        self.assertEqual(page.js("document.querySelector('.tkrow[data-key=\"API-7\"]').tabIndex"), 0,
                         "every row opens its card: a toggle (its key is the link to Jira)")
        self.assertEqual(page.errors(), [])

    def test_your_answer_leaves_the_box_at_once_and_the_card_says_what_became_of_it(self):
        """Bug "Your answer on a ticket's card leaves the box the moment you press ⌘Return or Send": the box grows
        with what you write up to about 12 lines, then scrolls, and holds 20000 characters; Return adds a line;
        ⌘Return sends, and the box goes at once: "Your answer: <text> · sending…". Sent: the text alone, as the tab's
        answer says it. Refused: the box comes back with your text and the reason under it, in red. The gallery's
        row, each press held until the test answers it."""
        page = self.page(self.url.replace("/?", "/gallery?only=mytickets&"), ready="typeof myTickets !== 'undefined'")
        page.js("window.calls = []; window.reply = null; window.row = q => ({key: 'API-9', title: 'T', url: '#',"
                " status: 'In Progress', tone: 'prog', points: '1 pt', priority: '↓ Low', ptone: '', hover: '', now: null,"
                " button: null, menu: [], card: Object.assign({}, ticketCard.samples.asks, {questions: [Object.assign({key: 'API-9'}, q)]})});"
                " window.asks = {text: 'Which states count as void?', answer: null};"
                " window.frame = document.body.insertBefore(Object.assign(document.createElement('div'), {id: 'asked',"
                " className: 'tickets-frame'}), document.body.firstChild);"   # its own: a gallery frame keeps its cards
                " window.tab = q => myTickets.draw(frame, {answer: {login: true,"
                " note: '', stale: false, refused: false, count: 1, points: true, flow: {}, groups: [{id: 'open',"
                " title: '', note: '', fold: false, rows: [row(q)]}]}, opened: ['API-9'], local: true,"
                " onAct: (key, act, more) => new Promise(done => { calls.push([key, act, more]); reply = done; })});"
                " tab(asks); 0")
        box = "document.querySelector('#asked .tkcard .abox textarea')"
        page.wait(f"!!{box}")
        self.assertEqual(page.js(f"[{box}.maxLength, {box}.closest('.abox').querySelector('.abhint').textContent]"),
                         [20000, "Write it, or paste the thread as it is. Return adds a line; ⌘Return sends."])
        key = "(t, more) => t.dispatchEvent(new KeyboardEvent('keydown', Object.assign({key: 'Enter', bubbles: true," \
              " cancelable: true}, more)))"
        typed = "(t, text) => { t.value = text; t.dispatchEvent(new Event('input', {bubbles: true})); }"
        heights = page.js(f"(t => {{ const h = () => t.getBoundingClientRect().height, one = h();"
                          f" ({typed})(t, 'a\\nb\\nc\\nd\\ne\\nf'); const six = h();"
                          f" ({typed})(t, Array(40).fill('a line').join('\\n')); const forty = h();"
                          f" return [one, six, forty, t.scrollHeight > t.clientHeight, getComputedStyle(t).overflowY]; }})({box})")
        self.assertLess(heights[0], heights[1], "it grows with what you write")
        self.assertLess(heights[1], heights[2])
        self.assertLessEqual(heights[2], 270, "about 12 lines at most")
        self.assertEqual(heights[3:], [True, "auto"], "then it scrolls")
        page.js(f"({typed})({box}, 'Both,\\nVoided and Cancelled'); ({key})({box}, {{}}); 0")
        self.assertEqual(page.js("calls.length"), 0, "Return adds a line, never sends")
        page.js(f"({key})({box}, {{metaKey: true}}); 0")
        card = "document.querySelector('#asked .tkcard')"
        said = f"{card}.querySelector('.tq.tdim').textContent"
        page.wait(f"!!{card}.querySelector('.tq.tdim')")
        self.assertEqual(page.js(f"[calls, !!{card}.querySelector('textarea'), {said}]"),
                         [[["API-9", "answer", {"text": "Both,\nVoided and Cancelled"}]], False,
                          "Your answer: Both,\nVoided and Cancelled · sending…"], "the box went at once")
        page.js("tab({text: asks.text, answer: 'Your answer: Both,\\nVoided and Cancelled'}); reply({ok: true}); 0")
        page.wait(f"!{said}.includes('sending')")
        self.assertEqual(page.js(f"[!!{card}.querySelector('textarea'), {said}]"),
                         [False, "Your answer: Both,\nVoided and Cancelled"], "sent: the text alone")
        page.js("tab(Object.assign({}, asks, {text: 'And a suspended market?'})); 0")   # it asks again
        page.wait(f"!!{box}")
        page.js(f"({typed})({box}, 'Void it too'); {box}.closest('.abox').querySelector('button').click(); 0")
        page.wait(f"!{card}.querySelector('textarea')")
        row = "document.querySelector('#asked .tkrow[data-key=\"API-9\"] .otitle')"
        page.js(f"{row}.click(); 0")                       # the card folds while it sends, and opens again
        page.wait(f"!{card}")
        page.js(f"{row}.click(); 0")
        page.wait(f"!!{card}")
        self.assertEqual(page.js(f"[!!{card}.querySelector('textarea'), {said}]"),
                         [False, "Your answer: Void it too · sending…"], "still on its way")
        page.js("reply({ok: false, message: 'Its session did not get your answer: the session is gone'}); 0")
        page.wait(f"!!{box}")
        got = page.js(f"(w => [{box}.value, w.textContent, getComputedStyle(w).color])({card}.querySelector('.abwhy'))")
        self.assertEqual(got, ["Void it too", "Its session did not get your answer: the session is gone",
                               page.colour("--red")], "the box back with your text, the reason under it in red")
        self.assertEqual(page.errors(), [])

    def test_a_phone_reaches_a_running_ticket_s_card_on_my_prs(self):
        self.held("planned")
        page = self.page(self.url + "#my-tickets", width=390)
        shown = "(el => !!el && getComputedStyle(el).display !== 'none')"
        self.assertFalse(page.js(f"{shown}(document.querySelector('.tkrow[data-key=\"API-8\"] .tkact button.primary'))"))
        page.click('.tkrow[data-key="API-8"] .otitle')
        page.wait("!!document.querySelector('.tkcard')")
        self.assertEqual(page.js("[...document.querySelectorAll('.tkcard .tbtns button')]"
                                 ".filter(b => getComputedStyle(b).display !== 'none').map(b => b.textContent)"),
                         ["Open in Jira"])
        self.assertEqual(page.js("document.querySelector('.tkcard .tkonprs').getAttribute('href')"), "#my-prs/ticket/API-8")
        g = self.on_my_prs(page)
        self.assertEqual(page.js(f"[...document.querySelectorAll('{g} .cardbar button:not(.cbchat)')].map(b => b.textContent)"),
                         ["Open terminal", "Stop"])   # 127.0.0.1 counts as the Mac
        self.assertEqual(page.js(f"!!document.querySelector('{g} .tgchat[data-chat=\"API-8\"]')"), True,
                         "its chat is on the card: Build it comes on the plan's message there")
        self.assertEqual(page.js("document.documentElement.scrollWidth - document.documentElement.clientWidth"), 0)

    def test_a_phone_keeps_caret_key_title_and_the_owner_line(self):
        page = self.page(self.url + "#my-tickets", width=390)
        self.assertEqual(page.js("(r => [...r.children].filter(c => getComputedStyle(c).display !== 'none')"
                                 ".map(c => c.className))(document.querySelector('.tkrow[data-key=\"API-7\"]'))"),
                         ["tkc", "tkey", "tkl1", "tkl2"], "the title in the first line, the owner line under it")
        self.assertGreater(page.js("document.querySelector('.tkrow[data-key=\"API-7\"] .tkl1 > .otitle').offsetWidth"), 0,
                           "the title shows")
        self.assertEqual(page.js("document.documentElement.scrollWidth - document.documentElement.clientWidth"), 0)

    HOLD = ("const real = window.fetch; window.release = () => {}; window.fetch = (url, ...rest) => /api\\/tickets(\\/read)?(\\?|$)/.test(String(url))"
            " ? new Promise(go => { window.release = () => go(real(url, ...rest)); }) : real(url, ...rest);")
    ONE = ("[document.querySelectorAll('.ticketsbox').length, document.querySelector('.ticketsbox').children.length,"
           " document.querySelectorAll('.band.tickets').length, document.querySelectorAll('.ticketsbox .empty').length,"
           " [...document.querySelectorAll('.band.tickets .tgroup')].map(g => g.textContent).filter((t, i, all) => all.indexOf(t) !== i).length]")

    def test_a_slow_read_leaves_no_reading_line_beside_the_card(self):
        page = browser.Browser(self.box)
        self.addCleanup(page.close)
        page.open(self.url + "#my-tickets", before=self.HOLD)
        page.wait("!!document.querySelector('.ticketsbox .empty')")
        page.js("window.release()")
        page.wait(READY)
        self.assertEqual(page.js(self.ONE), [1, 1, 1, 0, 0], "one box, one card, no Reading line")
        for _ in range(5):                                 # the poll, a switch to My PRs and back
            page.click('[data-tab="all"]')
            page.click('[data-tab=":tickets"]')
            page.wait(READY)
        self.assertEqual(page.js(self.ONE), [1, 1, 1, 0, 0])
        self.assertEqual(page.errors(), [])

    def test_a_draw_that_threw_leaves_no_half_card_beside_the_next(self):
        page = self.page(self.url + "#my-tickets")
        page.js("window.boom = true; const was = myTickets.draw; myTickets.draw = (...a) => { try { return was(...a); }"
                " finally { if (window.boom) { window.boom = false; throw new Error('once'); } } };")
        page.click('[data-tab="all"]')
        page.js("try { document.querySelector('[data-tab=\":tickets\"]').click(); } catch (e) {}")
        page.click('[data-tab="all"]')
        page.click('[data-tab=":tickets"]')
        page.wait(READY)
        self.assertEqual(page.js(self.ONE)[:3], [1, 1, 1])

    def test_an_ask_that_comes_and_goes_between_draws_throws_nothing_with_the_side_chat_open_or_shut(self):
        page = self.page(self.url + "#my-tickets")
        page.js("window.drawn = (needed) => { const t = document.querySelector('.band.tickets').parentElement;"
                " myTickets.draw(t, {answer: JSON.parse(JSON.stringify(window.lastAnswer)), needed}); };"
                "window.ask = {id: 'ab12cd34', key: 'API-7', story: 'API-7', what: 'Close the check', why: 'outside', at: new Date().toISOString(),"
                " count: 1, state: 'open', say: 'A ticket is needed', from: 'From: API-7'};")
        page.js("window.lastAnswer = null; fetch('/api/tickets' + location.search).then(r => r.json()).then(a => { window.lastAnswer = a; });")
        page.wait("!!window.lastAnswer")
        for opened in (False, True):
            if opened:
                page.js("ticketSide.ask({id: 'chat1', about: 'API-7'})")
            for needed in ("[window.ask]", "[]", "[window.ask]"):
                page.js(f"drawn({needed})")
                self.assertEqual(page.js("document.querySelectorAll('.band.tickets .tkneed').length"), 1 if "ask" in needed else 0)
        self.assertEqual(page.errors(), [])

    def test_no_login_asks_you_to_connect_jira(self):
        os.remove(self.login)
        page = self.page(self.url + "#my-tickets", ready="!!document.querySelector('.band.tickets > .bandnote button')")
        self.assertEqual(page.js("[document.querySelector('.band.tickets > .bandnote span').textContent,"
                                 " document.querySelectorAll('.tkrow').length, !!document.querySelector('.tkflow')]"),
                         ["Connect Jira to see your tickets.", 0, False], "no flow either")
        page.js("window.opened = []; window.openSettings = (...at) => opened.push(at); 0")   # Settings is the server's page now
        page.click(".band.tickets > .bandnote button")
        self.assertEqual(page.js("opened"), [["jira"]], "the button opens Settings at Jira")
        self.assertEqual(StandIn.heard, [], "no login: Jira is never asked")

    def test_jira_down_keeps_the_last_read_greyed(self):
        self.page(self.url + "#my-tickets")
        path = os.path.join(self.box.state, "tickets", "read.json")
        with open(path) as source:
            kept = json.load(source)
        files.write_json(path, dict(kept, triedAt="2000-01-01T00:00:00Z"))   # older than one check
        StandIn.answers["/rest/api/3/search/jql"] = 503
        page = self.page(self.url + "#my-tickets", ready="!!document.querySelector('.band.tickets.stale')")
        self.assertRegex(page.js("document.querySelector('.band.tickets > h2 .mtread').textContent"),
                         r"^· Jira did not answer \d\d:\d\d$")
        self.assertEqual(page.js(ROWS), ["API-7", "API-8", "API-10"], "the last read stays")
        self.assertEqual(page.js("getComputedStyle(document.querySelector('.tkrow')).opacity"), "0.55")


class WhatIsOnATicket(unittest.TestCase):
    """bin/ticketfacts.py alone: your PR that names the key, your session whose branch or name does, your WORK.md
    for it in the tickets folder, a teammate's PR whose title names it; all of them kept, the row picks."""

    def setUp(self):
        self.state = tempfile.mkdtemp(prefix="mytickets-")
        self.addCleanup(shutil.rmtree, self.state, True)

    def test_a_pr_of_yours_then_a_session_of_yours(self):
        files.write_json(os.path.join(self.state, "dashboard-cards.json"), {"repos": {
            "api": {"branch": "main", "mine": [{"number": 210, "title": "Fix it", "branch": "feature/api-7-retry"},
                                               {"number": 199, "title": "API-7 and API-8: two at once", "branch": "x",
                                                "base": "main", "ci": {"state": "green", "passed": 3}}]},
            "web": {"mine": [{"number": 5, "title": "WEB-1: a page", "branch": "main-fix"}]}}})
        config = {"state_dir": self.state}
        api = {"repo": "api", "number": 199, "draft": False, "base": "main", "main": "main", "checks": "green"}
        self.assertEqual(ticketfacts.prs(config), {"API-7": {"pr": api}, "API-8": {"pr": api},
                                                 "WEB-1": {"pr": {"repo": "web", "number": 5, "draft": False,
                                                                  "base": None, "main": None, "checks": None}}},
                         "the lowest number first; its base, the repo's default branch and its checks for Ready")
        found = [{"session": "s1", "name": "API-9 notes", "cwd": "/a"}, {"session": "s2", "name": "", "cwd": "/b"},
                 {"session": "s3", "name": "API-7 fix", "cwd": "/c"}, {"session": "s4", "name": "API-5", "cwd": "/d",
                                                                       "pr_watch": True}]
        look = {"/a": ("api", "main"), "/b": ("api", "api-10-flags"), "/c": ("api", "x"), "/d": ("api", "")}.get
        self.assertEqual(ticketfacts.sessions(config, found, look), {"API-9": {"session": "API-9 notes"},
                                                                   "API-10": {"session": "a session of yours"},
                                                                   "API-7": {"session": "API-7 fix"}},
                         "never one PR Watch started")

    def test_your_work_md_and_a_teammates_pr_with_yours(self):
        tickets = os.path.join(self.state, "notes")
        for folder, work in (("api/API-1/API-1", True), ("api/API-1/API-3", False), ("web/WEB-2/WEB-4", True),
                             ("api/notes", True)):
            os.makedirs(os.path.join(tickets, folder))
            if work:
                files.write_text(os.path.join(tickets, folder, "WORK.md"), "# a ticket\n")
        files.write_json(os.path.join(self.state, "dashboard-cards.json"), {"repos": {"api": {
            "mine": [{"number": 199, "title": "API-7: mine", "branch": "x"}],
            "prs": [{"number": 211, "title": "API-7 and API-9: theirs", "author": "alex", "authorName": "Alex Doe"},
                    {"number": 205, "title": "API-9: the first", "author": "sam", "authorName": None}]}}})
        config = {"state_dir": self.state, "tickets_dir": tickets}
        self.assertEqual(ticketfacts.works(config), {"API-1": {"work": "API-1"}, "WEB-4": {"work": "WEB-4"}},
                         "a folder named after a key, with a WORK.md")
        self.assertEqual(ticketfacts.teammates(config),
                         {"API-7": {"teammate": {"repo": "api", "number": 211, "author": "Alex Doe"}},
                          "API-9": {"teammate": {"repo": "api", "number": 205, "author": "sam"}}}, "the lowest number first")
        with unittest.mock.patch.object(ticketfacts, "sessions", return_value={"API-1": {"session": "api-1"}}):
            found = ticketfacts.on(config)
        self.assertEqual(found["API-7"], {"pr": {"repo": "api", "number": 199, "draft": False, "base": None,
                                                 "main": None, "checks": None},
                                          "teammate": {"repo": "api", "number": 211, "author": "Alex Doe"}})
        self.assertEqual(found["API-1"], {"session": "api-1", "work": "API-1"}, "every kind kept: the row picks")
        self.assertEqual(ticketfacts.works({"state_dir": self.state}), {}, "no tickets folder: none")


if __name__ == "__main__":
    unittest.main()
