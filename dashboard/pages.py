"""The pages the dashboard serves, put together. Each HTML file gets the tokens (ui/tokens.css), the shared style and
script (fonts.css, common.css; theme.js, common.js; then native.css, native.js: the Mac app's feel), and, where it asks for them, the start
guard (startguard.js, its own script before every other: a page that cannot start says so) and the
components: the third-party code (vendor/), then every file of dashboard/ui/ in the order below, inlined (the page's
policy runs inline code only); the setup page only the few it uses (SETUP_UI). A plugin's own parts (LATER) are not in the page: the page asks for them the first
time they show (GET /api/later?name=…, later()); the gallery has them all. Then the saved theme, so the page paints in it, the words of each switch's "?"
and a rule's switch words (bin/settings/), and the title. A page's own style and script follow the same rules as the files (served())."""
import json
import os
import re
import sys
from html import escape

HERE = os.path.dirname(os.path.abspath(__file__))
sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
sys.path.insert(0, os.path.join(os.path.dirname(HERE), "bin"))
import settings.api as settings_api  # noqa: E402

VENDORED = ("vendor/preact-htm.js",)                   # Preact with its hooks and htm (MIT, Apache-2.0): ~5 KB gzip
UI_JS = ("ui/api.js", "ui/store.js", "ui/parts.js", "ui/inplace/inplace.js", "ui/scrollhold/scrollhold.js", "ui/caret/caret.js", "ui/chat/chattext.js", "ui/foldlast/foldlast.js", "ui/pager/pager.js",   # each may use the ones before it
         "ui/tipplace/tipplace.js", "ui/realinput/realinput.js", "ui/switchhelp/switchhelp.js", "ui/shell/shell.js", "ui/headerfit/headerfit.js", "ui/bgline/bgline.js", "ui/bell/bell.js",
         "ui/thememenu/thememenu.js", "ui/themetiles/themetiles.js", "ui/motionfield/motionfield.js", "ui/sidegrip/sidegrip.js",
         "ui/cidot/cidot.js", "ui/repos/repos.js", "ui/updatejobs/updatejobs.js",
         "ui/owner/owner.js", "ui/stalemain/stalemain.js", "ui/checkpills/checkpills.js", "ui/merged/merged.js", "ui/mergedlist/mergedlist.js", "ui/rebase/rebase.js",
         "ui/mineswitches/mineswitches.js", "ui/mineflow/mineflow.js", "ui/mergeline/mergeline.js", "ui/onecommit/onecommit.js",
         "ui/whatsnew/whatsnew.js", "ui/duration/duration.js",
         "ui/pickmenu/pickmenu.js", "ui/shutdown/shutdown.js", "ui/fold/fold.js", "ui/thread/thread.js", "ui/ci/ci.js", "ui/cirunning/cirunning.js",
         "ui/telling/telling.js",
         "ui/autofix/autofix.js",
         "ui/cover/cover.js", "ui/rowcheck/rowcheck.js",
         "ui/floatmenu/floatmenu.js", "ui/checksteps/readrepo.js", "ui/checksteps/readrows.js", "ui/checksteps/checksteps.js", "ui/dropdown/dropdown.js", "ui/dropdown/dropopen.js", "ui/timefield/timefield.js",
         "ui/rulerepo/rulerepo.js", "ui/textwidth/textwidth.js", "ui/wordpick/wordpick.js", "ui/rules/rules.js", "ui/rulebuiltin/rulebuiltin.js",
         "ui/ruledrag/ruledrag.js", "ui/rulegrid/rulegrid.js", "ui/rulegroups/rulegroups.js", "ui/askrow/askrow.js", "ui/criteria/criteria.js", "ui/findings/findings.js", "ui/teamcomments/teamcomments.js",
         "ui/queuestart/queuestart.js", "ui/queuefold/queuefold.js", "ui/queuerow/queuerow.js",
         "ui/sessionline/sessionline.js", "ui/cardbar/cardbar.js", "ui/approve/approve.js",
         "ui/cardsteps/cardsteps.js", "ui/didpanel/didpanel.js", "ui/stageline/stageline.js", "ui/reviewline/reviewline.js", "ui/prrow/prrow.js", "ui/reviewrail/reviewrail.js", "ui/reviewrail/stepsweep.js", "ui/minerow/minerow.js", "ui/minesay/minesay.js", "ui/mineready/mineready.js", "ui/minemove/minemove.js", "ui/minestrip/minestrip.js", "ui/statemap/maplit.js", "ui/statemap/maprows.js", "ui/statemap/maplist.js", "ui/statemap/mapdiagram.js", "ui/statemap/statemap.js", "ui/waitmark/waitmark.js", "ui/mineitems/mineitems.js", "ui/itemwords/itemwords.js", "ui/mineowners/mineowners.js", "ui/handedwhat/handedwhat.js", "ui/mineopen/mineopen.js", "ui/readyfold/readyfold.js", "ui/mineparts/mineparts.js", "ui/minecard/minecard.js",
         "ui/recency/recency.js", "ui/needsyou/needsyou.js",
         "ui/cardfocus/cardfocus.js", "ui/nextround/nextround.js", "ui/bandfold/bandfold.js", "ui/groupskeep/groupskeep.js", "ui/tickettab/tickettab.js",
         "ui/tourspot/tourspot.js", "ui/tourexample/tourexample.js", "ui/automation/automation.js", "ui/toursettings/toursettings.js", "ui/tourmenubar/tourmenubar.js", "ui/tourchapters/tourchapters.js", "ui/tourtab/tourtab.js", "ui/tourpanel/tourpanel.js", "ui/tourtile/tourtile.js", "ui/tourplace/tourplace.js", "ui/tourpick/tourpick.js", "ui/sessions/sessions.js", "ui/health/health.js",
         "ui/logrow/logrow.js", "ui/logfollow/logfollow.js", "ui/activity/activity.js", "ui/logsheet/logsheet.js",
         "ui/reviewmodels/reviewmodels.js", "ui/modelweek/modelweek.js", "ui/workers/workers.js",
         "ui/busyask/busyask.js", "ui/configundo/configundo.js", "ui/settingssum/settingssum.js", "ui/settingsgithub/settingsgithub.js",
         "ui/instructions/instructions.js", "ui/jiramoves/jiramoves.js", "ui/mysession/mysession.js", "ui/ticketsettings/ticketsettings.js", "ui/usagetab/usagetab.js", "ui/heldpass/heldpass.js", "ui/settingssections/settingssections.js",
         "ui/minesettings/minesettings.js")
UI_CSS = ("ui/scrollhold/scrollhold.css", "ui/caret/caret.css", "ui/chat/chattext.css", "ui/foldpiece/foldindent.css", "ui/shell/shell.css", "ui/tabbar/tabbar.css", "ui/headerfit/headerfit.css", "ui/bell/bell.css", "ui/thememenu/thememenu.css",
          "ui/themetiles/themetiles.css", "ui/cidot/cidot.css", "ui/repos/repos.css", "ui/updatejobs/updatejobs.css",
          "ui/rebase/rebase.css", "ui/ci/ci.css", "ui/cirunning/cirunning.css", "ui/merged/merged.css", "ui/mergedlist/mergedlist.css", "ui/mineflow/mineflow.css",
          "ui/mergeline/mergeline.css", "ui/onecommit/onecommit.css",
          "ui/whatsnew/whatsnew.css", "ui/duration/duration.css", "ui/pickmenu/pickmenu.css", "ui/checksteps/checksteps.css", "ui/shutdown/shutdown.css", "ui/fold/fold.css",
          "ui/thread/thread.css",
          "ui/owner/owner.css", "ui/autofix/autofix.css", "ui/rowcheck/rowcheck.css", "ui/rulerepo/rulerepo.css", "ui/dropdown/dropdown.css", "ui/timefield/timefield.css", "ui/wordpick/wordpick.css",
          "ui/rules/rules.css", "ui/rulegrid/rulegrid.css", "ui/rulegroups/rulegroups.css", "ui/criteria/criteria.css", "ui/askrow/askrow.css",
          "ui/findings/findings.css", "ui/teamcomments/teamcomments.css", "ui/cardsteps/cardsteps.css", "ui/didpanel/didpanel.css", "ui/sessionline/sessionline.css",
          "ui/prrow/prrow.css", "ui/reviewline/reviewline.css", "ui/bandfold/bandfold.css", "ui/reviewrail/reviewrail.css", "ui/pager/pager.css", "ui/logrow/logrow.css",
          "ui/recent/recent.css", "ui/hairline/hairline.css", "ui/sidegrip/sidegrip.css",
          "ui/sessions/sessions.css", "ui/logsheet/logsheet.css",
          "ui/reviewmodels/reviewmodels.css", "ui/modelweek/modelweek.css", "ui/usagetab/usagetab.css", "ui/heldpass/heldpass.css", "ui/instructions/instructions.css", "ui/jiramoves/jiramoves.css", "ui/automation/automation.css", "ui/switchhelp/switchhelp.css",
          "ui/workers/workers.css", "ui/needsyou/needsyou.css", "ui/health/health.css", "ui/queuerow/queuerow.css",
          "ui/busyask/busyask.css", "ui/configundo/configundo.css", "ui/settingsgithub/settingsgithub.css", "ui/settingsfoot/settingsfoot.css", "ui/cardbar/cardbar.css",
          "ui/minerow/minerow.css", "ui/rowstate/rowstate.css", "ui/mineparts/mineparts.css", "ui/minemove/minemove.css", "ui/itemwords/itemwords.css", "ui/minestrip/minestrip.css", "ui/statemap/statemap.css", "ui/statemap/mapdiagram.css", "ui/mineopen/mineopen.css", "ui/readyfold/readyfold.css", "ui/handedwhat/handedwhat.css", "ui/waitmark/waitmark.css", "ui/nextround/nextround.css", "ui/tourpick/tourpick.css")
LATER = {"mytickets": ("ui/foldpiece/foldpiece.css", "ui/mytickets/mytickets.css", "ui/ticketgroups/ticketgroups.css", "ui/groupcard/groupcard.css", "ui/ticketcard/ticketcard.css", "ui/ticketsubs/ticketsubs.css", "ui/ticketstage/ticketstage.css", "ui/rowstate/ticketrows.css", "ui/tabjump/tabjump.css",   # a plugin's parts: styles
                       "ui/startdialog/startdialog.css", "ui/answerbox/answerbox.css", "ui/draftfold/draftfold.css", "ui/jiracomment/jiracomment.css", "ui/jiracomments/jiracomments.css",
                       "ui/ticketmenu/ticketmenu.css", "ui/chat/chat.css", "ui/draftpreview/draftpreview.css", "ui/newticket/newticket.css", "ui/ticketneeded/ticketneeded.css", "ui/ticketchat/ticketchat.css", "ui/sidechat/sidechat.css", "ui/ticketside/ticketside.css",
                       "ui/questions/questions.css",
                       "ui/foldpiece/foldpiece.js", "ui/answerbox/answerbox.js", "ui/draftfold/draftfold.js",   # first, then a card's answer box
                       "ui/commentbody/commentbody.js", "ui/jiracomment/jiracomment.js", "ui/jiracomments/jiracomments.js",   # and a question's draft, a story's comments (a thread of comments, each body drawn from Jira's format)
                       "ui/chat/chatmenu.js", "ui/chat/chatmessage.js", "ui/chat/chatbox.js", "ui/chat/chat.js",   # a chat (bin/chat/)
                       "ui/sidechat/sidechat.js", "ui/ticketside/ticketside.js",   # the side column of My tickets: the opened ticket, the New ticket chat (and the pane a card's Chat opens beside it, sidechat.js) (before the chat it holds)
                       "ui/ticketchat/ticketchat.js",   # a ticket's chat on My PRs (bin/ticketchat/)
                       "ui/draftpreview/draftpreview.js", "ui/newticket/newticket.js",   # New ticket's preview, button and panel (bin/newticket/)
                       "ui/ticketneeded/ticketneeded.js",   # a ticket's session's ask for a ticket, under its story's row
                       "ui/questions/questions.js",   # then Questions for others (its answer box and age: the two above)
                       "ui/statemap/mapticket.js",   # a ticket's map, in the popup a My tickets row's "Stages" opens (ui/statemap/)
                       "ui/ticketsubs/ticketsubs.js",   # a story's subtasks, the part of its card
                       "ui/ticketstage/ticketstage.js",   # a row's grey stage line
                       "ui/ticketcard/ticketcard.js",   # then a row's card, Start's dialog
                       "ui/startdialog/startdialog.js",
                       "ui/ticketmenu/ticketmenu.js", "ui/groupcard/groupcard.js", "ui/ticketgroups/ticketgroups.js",   # and its ⋯ menu, My PRs' groups by ticket and a running one's card
                       "ui/mytickets/mytickets.js"),   # the tab
         "reviewmap": ("ui/statemap/mapreview.js",),   # a teammate's PR's map, in the same popup (ui/statemap/)
         "mapzoom": ("ui/statemap/mapzoom.css", "ui/statemap/mapzoom.js"),   # the diagram's zoom, loaded when Stages opens (ui/statemap/)
         "mapstates": ("ui/statemap/mapstates.js",),   # the gallery states of the map and of the row looks: only the gallery loads them
         "rowstates": ("ui/rowstate/rowstates.js",),
         "usagechart": ("ui/usagechart/usagechart.css", "ui/usagechart/usagechart.js"),   # Settings › Usage's chart, loaded when it first shows (ui/usagetab/)
         "buttonstates": ("ui/button/buttonstates.js",)}   # every button variant and size: only the gallery loads it
SETUP_UI_JS = VENDORED + ("ui/parts.js", "ui/floatmenu/floatmenu.js", "ui/dropdown/dropdown.js",   # the setup page's few
                          "ui/dropdown/dropopen.js", "ui/timefield/timefield.js",   # components: its lists and time field
                          "ui/skillhow/markdown.js", "ui/skillhow/skillhow.js", "ui/extrasrows/extrasrows.js")   # and How it works (only here)
SETUP_UI_CSS = ("ui/dropdown/dropdown.css", "ui/timefield/timefield.css", "ui/skillhow/skillhow.css")
ALL_LATER = tuple(name for names in LATER.values() for name in names)   # the gallery shows them all
BUTTON_CSS = "ui/button/button.css"   # every page, right after the tokens: the pages' own button rules sit after it and win
COMMON_CSS = ("fonts.css", "common.css", "native.css")   # every page: its fonts, the shared look, the Mac app's feel
COMMON_JS = ("theme.js", "common.js", "native.js")   # the theme first: set before the page paints


def read(name):
    with open(os.path.join(HERE, name), encoding="utf-8") as source:
        return source.read()


def css_served(text):
    """CSS without its comments (but a {{SLOT}} mark) and its line indents."""
    return re.sub(r"^[ \t]+", "", re.sub(r"/\*(?!\{\{).*?\*/", "", text, flags=re.S), flags=re.M)


def js_served(text):
    """JS without its comment lines."""
    return re.sub(r"^[ \t]*//.*\n", "", text, flags=re.M)


def served(name):
    """A file as the page gets it: a CSS file by css_served, a JS file by js_served (the page's weight); vendor/ as it is."""
    text = read(name)
    if name.endswith(".css"):
        return css_served(text)
    if name.endswith(".js") and not name.startswith("vendor/"):
        return js_served(text)
    return text


def own(html):
    """A page's own style and script follow the same rules: each bare <style> and <script> body, as served() does."""
    html = re.sub(r"(<style>)(.*?)(</style>)", lambda m: m[1] + css_served(m[2]) + m[3], html, flags=re.S)
    return re.sub(r"(<script>)(.*?)(</script>)", lambda m: m[1] + js_served(m[2]) + m[3], html, flags=re.S)


def joined(names):
    return "\n".join(f"/* {name} */\n{served(name)}" for name in names)


def of_kind(names, ending):
    return [name for name in names if name.endswith(ending)]


def later(name):
    """A plugin's parts as the page adds them: {"css", "js"}, each its files joined; None for no such plugin."""
    names = LATER.get(name)
    return {"css": joined(of_kind(names, ".css")), "js": joined(of_kind(names, ".js"))} if names else None


def later_route(query, state_dir):
    """GET /api/later?name=mytickets: later(name), or 404."""
    found = later((query.get("name") or [""])[0])
    return (200, found) if found else (404, {"ok": False, "message": "no such part"})


ROUTES = {("GET", "/api/later"): later_route}


def page(name, ui, title):
    """The page `name` (index.html, setup.html, gallery.html) as served. ui: ui.json's keys ({"theme": …});
    title: the dashboard's title."""
    html = own(read(name))
    for mark, text in (("/*{{TOKENS_CSS}}*/", lambda: read("ui/tokens.css") + "\n" + read(BUTTON_CSS)),
                       ("/*{{START_GUARD}}*/", lambda: read("startguard.js")),
                       ("/*{{COMMON_CSS}}*/", lambda: joined(COMMON_CSS)),
                       ("/*{{COMMON_JS}}*/", lambda: joined(COMMON_JS)),
                       ("/*{{UI_CSS}}*/", lambda: joined(UI_CSS)),
                       ("/*{{UI_JS}}*/", lambda: joined(VENDORED + UI_JS)),
                       ("/*{{SETUP_UI_CSS}}*/", lambda: joined(SETUP_UI_CSS)),
                       ("/*{{SETUP_UI_JS}}*/", lambda: joined(SETUP_UI_JS)),
                       ("/*{{LATER_CSS}}*/", lambda: joined(of_kind(ALL_LATER, ".css"))),
                       ("/*{{LATER_JS}}*/", lambda: joined(of_kind(ALL_LATER, ".js")))):
        if mark in html:
            html = html.replace(mark, text())
    html = html.replace("/*{{UI}}*/null", json.dumps(ui))   # the saved theme, before the page paints
    html = html.replace("/*{{SWITCH_HELP}}*/{}", json.dumps(settings_api.switch_words()))
    html = html.replace("/*{{RULE_SWITCH_WORDS}}*/{}", json.dumps(settings_api.SWITCH_WORDS))   # common.js's
    html = html.replace("/*{{RULE_PAGE}}*/{}", json.dumps(settings_api.RULE_PAGE))   # ui/rules/'s groups and words
    return html.replace("{{TITLE}}", escape(title))
