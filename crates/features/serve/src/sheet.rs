//! The page's files as it serves them: CSS without its comments and indents, JS without its comment lines, joined under their
//! names, in the order the page needs them. Std only: the dev tools' mock command includes this file, so a mockup gets the
//! page's own styles.
use std::fs;
use std::path::Path;

/// The page's `dashboard/` folder: reads, lights and joins its files.
pub struct Sheet<'a> {
    dir: &'a Path,
}

/// A slot of the page and the text that fills it.
pub type Slot<'a> = (&'static str, Box<dyn Fn() -> String + 'a>);

impl<'a> Sheet<'a> {
    pub const VENDORED: &'static [&'static str] = &["vendor/preact-htm.js"];
    pub const UI_JS: &'static [&'static str] = &[
        "ui/api.js",
        "ui/store.js",
        "ui/parts.js",
        "ui/inplace/inplace.js",
        "ui/scrollhold/scrollhold.js",
        "ui/caret/caret.js",
        "ui/chat/chattext.js",
        "ui/foldlast/foldlast.js",
        "ui/pager/pager.js",
        "ui/tipplace/tipplace.js",
        "ui/realinput/realinput.js",
        "ui/switchhelp/switchhelp.js",
        "ui/shell/shell.js",
        "ui/headerfit/headerfit.js",
        "ui/titlerename/titlerename.js",
        "ui/bgline/bgline.js",
        "ui/bell/bell.js",
        "ui/thememenu/thememenu.js",
        "ui/sidegrip/sidegrip.js",
        "ui/cidot/cidot.js",
        "ui/repos/repos.js",
        "ui/updatejobs/updatejobs.js",
        "ui/owner/owner.js",
        "ui/stalemain/stalemain.js",
        "ui/checkpills/checkpills.js",
        "ui/merged/merged.js",
        "ui/mergedlist/mergedlist.js",
        "ui/rebase/rebase.js",
        "ui/mineswitches/mineswitches.js",
        "ui/mineflow/mineflow.js",
        "ui/mergeline/mergeline.js",
        "ui/onecommit/onecommit.js",
        "ui/whatsnew/whatsnew.js",
        "ui/duration/duration.js",
        "ui/pickmenu/pickmenu.js",
        "ui/shutdown/shutdown.js",
        "ui/fold/fold.js",
        "ui/thread/thread.js",
        "ui/ci/ci.js",
        "ui/cirunning/cirunning.js",
        "ui/telling/telling.js",
        "ui/autofix/autofix.js",
        "ui/cover/cover.js",
        "ui/floatmenu/floatmenu.js",
        "ui/checksteps/readrepo.js",
        "ui/checksteps/readrows.js",
        "ui/checksteps/checksteps.js",
        "ui/dropdown/dropdown.js",
        "ui/dropdown/dropopen.js",
        "ui/wordpick/wordpick.js",
        "ui/askrow/askrow.js",
        "ui/criteria/criteria.js",
        "ui/findings/findings.js",
        "ui/teamcomments/teamcomments.js",
        "ui/queuestart/queuestart.js",
        "ui/queuefold/queuefold.js",
        "ui/queuerow/queuerow.js",
        "ui/sessionline/sessionline.js",
        "ui/cardbar/cardbar.js",
        "ui/quietmove/quietmove.js",
        "ui/approve/approve.js",
        "ui/cardsteps/cardsteps.js",
        "ui/didpanel/didpanel.js",
        "ui/stageline/stageline.js",
        "ui/reviewline/reviewline.js",
        "ui/prrow/prrow.js",
        "ui/reviewrail/reviewrail.js",
        "ui/reviewrail/stepsweep.js",
        "ui/minerow/minerow.js",
        "ui/minesay/minesay.js",
        "ui/mineready/mineready.js",
        "ui/minemove/minemove.js",
        "ui/minestrip/minestrip.js",
        "ui/statemap/maplit.js",
        "ui/statemap/maprows.js",
        "ui/statemap/maplist.js",
        "ui/statemap/mapdiagram.js",
        "ui/statemap/statemap.js",
        "ui/waitmark/waitmark.js",
        "ui/mineitems/mineitems.js",
        "ui/itemwords/itemwords.js",
        "ui/handedwhat/handedwhat.js",
        "ui/mineopen/mineopen.js",
        "ui/readyfold/readyfold.js",
        "ui/mineparts/mineparts.js",
        "ui/minecard/minecard.js",
        "ui/mineband/mineband.js",
        "ui/recency/recency.js",
        "ui/needsyou/needsyou.js",
        "ui/cardfocus/cardfocus.js",
        "ui/nextround/nextround.js",
        "ui/bandfold/bandfold.js",
        "ui/groupskeep/groupskeep.js",
        "ui/tickettab/tickettab.js",
        "ui/tourspot/tourspot.js",
        "ui/tourexample/tourexample.js",
        "ui/toursettings/toursettings.js",
        "ui/tourmenubar/tourmenubar.js",
        "ui/tourchapters/tourchapters.js",
        "ui/tourtab/tourtab.js",
        "ui/tourpanel/tourpanel.js",
        "ui/tourtile/tourtile.js",
        "ui/tourplace/tourplace.js",
        "ui/tourpick/tourpick.js",
        "ui/sessionlink/sessionlink.js",
        "ui/viewdialog/viewdialog.js",
        "ui/sessionview/sessionview.js",
        "ui/sessions/sessions.js",
        "ui/health/health.js",
        "ui/logrow/logrow.js",
        "ui/logfollow/logfollow.js",
        "ui/activity/activity.js",
        "ui/logsheet/logsheet.js",
        "ui/modelweek/modelweek.js",
        "ui/workers/workers.js",
        "ui/busyask/busyask.js",
        "ui/heldpass/heldpass.js",
    ];
    pub const UI_CSS: &'static [&'static str] = &[
        "ui/scrollhold/scrollhold.css",
        "ui/caret/caret.css",
        "ui/chat/chattext.css",
        "ui/foldpiece/foldindent.css",
        "ui/shell/shell.css",
        "ui/tabbar/tabbar.css",
        "ui/headerfit/headerfit.css",
        "ui/titlerename/titlerename.css",
        "ui/bell/bell.css",
        "ui/thememenu/thememenu.css",
        "ui/cidot/cidot.css",
        "ui/repos/repos.css",
        "ui/rebase/rebase.css",
        "ui/ci/ci.css",
        "ui/cirunning/cirunning.css",
        "ui/merged/merged.css",
        "ui/mergedlist/mergedlist.css",
        "ui/mineflow/mineflow.css",
        "ui/mergeline/mergeline.css",
        "ui/onecommit/onecommit.css",
        "ui/whatsnew/whatsnew.css",
        "ui/duration/duration.css",
        "ui/pickmenu/pickmenu.css",
        "ui/checksteps/checksteps.css",
        "ui/shutdown/shutdown.css",
        "ui/fold/fold.css",
        "ui/thread/thread.css",
        "ui/owner/owner.css",
        "ui/autofix/autofix.css",
        "ui/dropdown/dropdown.css",
        "ui/wordpick/wordpick.css",
        "ui/criteria/criteria.css",
        "ui/askrow/askrow.css",
        "ui/findings/findings.css",
        "ui/teamcomments/teamcomments.css",
        "ui/cardsteps/cardsteps.css",
        "ui/didpanel/didpanel.css",
        "ui/sessionline/sessionline.css",
        "ui/prrow/prrow.css",
        "ui/reviewline/reviewline.css",
        "ui/bandfold/bandfold.css",
        "ui/reviewrail/reviewrail.css",
        "ui/pager/pager.css",
        "ui/logrow/logrow.css",
        "ui/recent/recent.css",
        "ui/hairline/hairline.css",
        "ui/sidegrip/sidegrip.css",
        "ui/sessions/sessions.css",
        "ui/sessionscreen/sessionscreen.css",
        "ui/sessionlink/sessionlink.css",
        "ui/sessionview/sessionview.css",
        "ui/logsheet/logsheet.css",
        "ui/modelweek/modelweek.css",
        "ui/heldpass/heldpass.css",
        "ui/switchhelp/switchhelp.css",
        "ui/workers/workers.css",
        "ui/needsyou/needsyou.css",
        "ui/health/health.css",
        "ui/queuerow/queuerow.css",
        "ui/busyask/busyask.css",
        "ui/cardbar/cardbar.css",
        "ui/minerow/minerow.css",
        "ui/rowstate/rowstate.css",
        "ui/mineparts/mineparts.css",
        "ui/minemove/minemove.css",
        "ui/itemwords/itemwords.css",
        "ui/minestrip/minestrip.css",
        "ui/statemap/statemap.css",
        "ui/statemap/mapdiagram.css",
        "ui/mineopen/mineopen.css",
        "ui/readyfold/readyfold.css",
        "ui/handedwhat/handedwhat.css",
        "ui/waitmark/waitmark.css",
        "ui/nextround/nextround.css",
        "ui/tourpick/tourpick.css",
    ];
    pub const COMMON_CSS: &'static [&'static str] = &["fonts.css", "common.css", "native.css"];
    pub const COMMON_JS: &'static [&'static str] = &["theme.js", "common.js", "native.js"];
    pub const BUTTON_CSS: &'static str = "ui/button/button.css";

    /// A plugin's parts the page asks for the first time they show (GET /api/later?name=).
    pub const LATER: &'static [(&'static str, &'static [&'static str])] = &[
        (
            "mytickets",
            &[
                "ui/foldpiece/foldpiece.css",
                "ui/mytickets/mytickets.css",
                "ui/ticketgroups/ticketgroups.css",
                "ui/groupcard/groupcard.css",
                "ui/ticketcard/ticketcard.css",
                "ui/ticketsubs/ticketsubs.css",
                "ui/ticketstage/ticketstage.css",
                "ui/rowstate/ticketrows.css",
                "ui/tabjump/tabjump.css",
                "ui/startdialog/startdialog.css",
                "ui/answerbox/answerbox.css",
                "ui/answerround/answerround.css",
                "ui/draftfold/draftfold.css",
                "ui/jiracomment/jiracomment.css",
                "ui/jiracomments/jiracomments.css",
                "ui/ticketmenu/ticketmenu.css",
                "ui/chat/chat.css",
                "ui/draftview/draftview.css",
                "ui/newticket/newticket.css",
                "ui/ticketneeded/ticketneeded.css",
                "ui/ticketchat/ticketchat.css",
                "ui/sidechat/sidechat.css",
                "ui/ticketside/ticketside.css",
                "ui/questions/questions.css",
                "ui/foldpiece/foldpiece.js",
                "ui/answerbox/answerbox.js",
                "ui/answerround/answerround.js",
                "ui/answerbox/answerbook.js",
                "ui/draftfold/draftfold.js",
                "ui/commentbody/commentbody.js",
                "ui/jiracomment/jiracomment.js",
                "ui/jiracomments/jiracomments.js",
                "ui/chat/chatmenu.js",
                "ui/chat/chatmessage.js",
                "ui/chat/chatbox.js",
                "ui/chat/chat.js",
                "ui/sidechat/sidechat.js",
                "ui/ticketside/ticketside.js",
                "ui/ticketchat/ticketchat.js",
                "ui/draftview/draftview.js",
                "ui/newticket/newticket.js",
                "ui/ticketneeded/ticketneeded.js",
                "ui/questions/questions.js",
                "ui/statemap/mapticket.js",
                "ui/ticketsubs/ticketsubs.js",
                "ui/ticketstage/ticketstage.js",
                "ui/ticketcard/ticketcard.js",
                "ui/startdialog/startdialog.js",
                "ui/ticketmenu/ticketmenu.js",
                "ui/groupcard/groupcard.js",
                "ui/ticketgroups/ticketgroups.js",
                "ui/mytickets/mytickets.js",
            ],
        ),
        ("reviewmap", &["ui/statemap/mapreview.js"]),
        (
            "mapzoom",
            &["ui/statemap/mapzoom.css", "ui/statemap/mapzoom.js"],
        ),
        ("mapstates", &["ui/statemap/mapstates.js"]),
        ("rowstates", &["ui/rowstate/rowstates.js"]),
        ("buttonstates", &["ui/button/buttonstates.js"]),
        ("prrowstates", &["ui/prrow/prrowstates.js"]),
        ("findingsstates", &["ui/findings/findingsstates.js"]),
        ("minecardstates", &["ui/minecard/minecardstates.js"]),
        (
            "settings",
            &[
                "ui/settingsframe/settingsframe.css",
                "ui/settingsfoot/settingsfoot.css",
                "ui/settingstools/settingstools.css",
                "ui/automation/automation.css",
                "ui/reviewmodels/reviewmodels.css",
                "ui/rules/rules.css",
                "ui/rulegrid/rulegrid.css",
                "ui/instructions/instructions.css",
            ],
        ),
    ];
    pub fn new(dir: &'a Path) -> Self {
        Sheet { dir }
    }

    pub fn read(&self, name: &str) -> String {
        fs::read_to_string(self.dir.join(name)).unwrap_or_default()
    }

    /// CSS without its comments (but a `{{SLOT}}` mark) and its line indents.
    pub fn css_served(text: &str) -> String {
        let mut out = String::with_capacity(text.len());
        let mut rest = text;
        while let Some(at) = rest.find("/*") {
            out.push_str(&rest[..at]);
            let after = &rest[at + 2..];
            if after.starts_with("{{") {
                out.push_str("/*");
                rest = after;
            } else if let Some(end) = after.find("*/") {
                rest = &after[end + 2..];
            } else {
                return Self::unindented(&out);
            }
        }
        out.push_str(rest);
        Self::unindented(&out)
    }

    fn unindented(text: &str) -> String {
        text.split_inclusive('\n')
            .map(|line| line.trim_start_matches([' ', '\t']))
            .collect()
    }

    /// JS without its comment lines.
    pub fn js_served(text: &str) -> String {
        text.split_inclusive('\n')
            .filter(|line| {
                !(line.ends_with('\n') && line.trim_start_matches([' ', '\t']).starts_with("//"))
            })
            .collect()
    }

    /// A file as the page gets it: CSS and JS lighter, `vendor/` as it is.
    pub fn served(&self, name: &str) -> String {
        let text = self.read(name);
        if name.ends_with(".css") {
            Self::css_served(&text)
        } else if name.ends_with(".js") && !name.starts_with("vendor/") {
            Self::js_served(&text)
        } else {
            text
        }
    }

    pub fn joined(&self, names: &[&str]) -> String {
        names
            .iter()
            .map(|name| format!("/* {name} */\n{}", self.served(name)))
            .collect::<Vec<_>>()
            .join("\n")
    }

    /// The three style slots of a page, filled the same for the page and the mockups.
    pub fn tokens_css(&self) -> String {
        format!(
            "{}\n{}",
            self.read("ui/tokens.css"),
            self.read(Self::BUTTON_CSS)
        )
    }

    pub fn common_css(&self) -> String {
        self.joined(Self::COMMON_CSS)
    }

    pub fn ui_css(&self) -> String {
        self.joined(Self::UI_CSS)
    }

    /// The parts the plugins add later, of one file ending (`.css`, `.js`).
    pub fn all_later(end: &str) -> Vec<&'static str> {
        Self::LATER
            .iter()
            .flat_map(|(_, names)| Self::ending(names, end))
            .collect()
    }

    /// The style slots of index.html: the one list the page and the mockups both fill.
    pub fn style_slots(&self) -> Vec<Slot<'_>> {
        vec![
            ("/*{{TOKENS_CSS}}*/", Box::new(move || self.tokens_css())),
            ("/*{{COMMON_CSS}}*/", Box::new(move || self.common_css())),
            ("/*{{UI_CSS}}*/", Box::new(move || self.ui_css())),
            (
                "/*{{LATER_CSS}}*/",
                Box::new(move || self.joined(&Self::all_later(".css"))),
            ),
        ]
    }

    pub fn ending(names: &[&'static str], end: &str) -> Vec<&'static str> {
        names
            .iter()
            .copied()
            .filter(|name| name.ends_with(end))
            .collect()
    }

    /// A page's own `<style>` and `<script>` bodies follow the same rules.
    pub fn own(html: &str) -> String {
        let html = Self::body_of(html, "<style>", "</style>", Self::css_served);
        Self::body_of(&html, "<script>", "</script>", Self::js_served)
    }

    fn body_of(html: &str, open: &str, close: &str, serve: fn(&str) -> String) -> String {
        let mut out = String::with_capacity(html.len());
        let mut rest = html;
        while let Some(at) = rest.find(open) {
            let Some(end) = rest[at + open.len()..].find(close) else {
                break;
            };
            let from = at + open.len();
            out.push_str(&rest[..from]);
            out.push_str(&serve(&rest[from..from + end]));
            rest = &rest[from + end..];
        }
        out.push_str(rest);
        out
    }
}
