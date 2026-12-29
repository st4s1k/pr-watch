use std::collections::BTreeMap;

use prw_answers::tickets::{OwnerLine, Parent, Quiet, Side, TicketNote, TicketRow, Work};
use prw_pr::blockers::Blockers;
use prw_store::store::Db;
use prw_types::statedir::StateDir;
use serde_json::{json, Value};

use crate::auto::{queued, refused};
use crate::button::{Button, ButtonFlags, ButtonOffer};
use crate::card::Card;
use crate::ended::Ended;
use crate::family::Family;
use crate::groups::Groups;
use crate::menufacts::MenuFacts;
use crate::mysession::MySession;
use crate::newcomment::NewComment;
use crate::others::Others;
use crate::prs::{self, Pr, TicketPrs};
use crate::read;
use crate::stage::Stage;
use crate::steps::Steps;
use crate::teammate::TeammateWait;
use crate::typed::Typed;
use crate::who::OnTicket;
use crate::workbar::WorkBar;

const NOBODY: &str = "Nobody";
const PRIORITIES: [(&str, &str, &str); 5] = [
    ("highest", "⇈", "highest"),
    ("high", "↑", "high"),
    ("medium", "=", "medium"),
    ("low", "↓", ""),
    ("lowest", "⇊", ""),
];

pub(crate) struct Kept<'a> {
    pub head: bool,
    pub nested: bool,
    pub parent_key: Option<&'a str>,
    pub parent_title: Option<&'a str>,
    pub state_dir: &'a StateDir,
    pub conn: &'a Db,
    pub me: &'a str,
    pub all_prs: &'a TicketPrs,
    pub prs: &'a [Pr],
    pub blocker: Option<&'a str>,
    pub open_dependency: Option<&'a str>,
    pub active_sibling: Option<&'a str>,
    pub by_itself: bool,
    pub queued: Option<(usize, usize)>,
    pub refused: Option<&'a str>,
    pub sorted: Option<&'a str>,
    pub family: Family<'a>,
    pub stand: Option<String>,
    pub teammate: Option<&'a TeammateWait>,
    pub words: Option<&'a Value>,
    pub menu: &'a MenuFacts,
}

impl Kept<'_> {
    fn plan_line(&self) -> Option<Value> {
        self.refused
            .map(refused)
            .or_else(|| self.queued.map(|(place, most)| queued(place, most)))
    }
}

pub(crate) struct PrRows<'a> {
    pub conn: &'a Db,
    pub prs: &'a [Pr],
}

impl PrRows<'_> {
    pub(crate) fn of(&self, row: &Value) -> Vec<OwnerLine> {
        if row["mine"] != true || read::done(row) {
            return Vec::new();
        }
        let (open, shut): (Vec<&Pr>, Vec<&Pr>) = self.prs.iter().partition(|pr| pr.open());
        open.into_iter()
            .chain(shut)
            .map(|pr| self.one(pr))
            .collect()
    }

    fn one(&self, pr: &Pr) -> OwnerLine {
        let (tone, state, word) = if pr.merged {
            ("", "merged", "merged".to_string())
        } else if pr.closed {
            ("", "closed", "closed".to_string())
        } else {
            ("run", "open", pr.word(self.conn))
        };
        let named = format!("{} #{}", pr.short(), pr.number);
        let text = if word.is_empty() {
            named
        } else {
            format!("{named} · {word}")
        };
        Typed::of(json!({"tone": tone, "state": state, "text": text}))
    }
}

pub(crate) struct Row;

impl Row {
    fn tone(row: &Value) -> &'static str {
        let name = row["status"].as_str().unwrap_or("").to_lowercase();
        match row["category"].as_str().unwrap_or("") {
            read::TODO => "todo",
            read::DONE => "done",
            read::PROGRESS if name.contains("review") => "rev",
            read::PROGRESS if name.contains("block") => "block",
            read::PROGRESS => "prog",
            _ => "",
        }
    }

    fn points(value: &Value) -> String {
        match value.as_f64() {
            Some(one) if (one - 1.0).abs() < f64::EPSILON => "1 pt".into(),
            Some(many) => format!("{many} pts"),
            None => String::new(),
        }
    }

    fn priority(name: &str) -> (String, &'static str) {
        PRIORITIES
            .iter()
            .find(|(word, ..)| *word == name.trim().to_lowercase())
            .map_or((name.to_string(), ""), |(_, arrow, tone)| {
                (format!("{arrow} {name}"), tone)
            })
    }

    fn text(value: &Value) -> String {
        value.as_str().unwrap_or_default().to_string()
    }

    fn side(row: &Value, me: &str, decisions: Vec<Value>) -> Side {
        let parent = row["parent"].as_object().map(|parent| {
            let key = parent["key"].as_str().unwrap_or("");
            let base = row["url"]
                .as_str()
                .unwrap_or("")
                .rsplit_once('/')
                .map_or("", |(base, _)| base);
            Parent {
                key: key.to_string(),
                title: Self::text(&parent["title"]),
                url: format!("{base}/{key}"),
            }
        });
        let assignee = if row["mine"] == true {
            me
        } else {
            row["assignee"]
                .as_str()
                .filter(|n| !n.is_empty())
                .unwrap_or(NOBODY)
        };
        Side {
            kind: Self::text(&row["type"]),
            sprint: Self::text(&row["sprint"]["name"]),
            points: row["points"]
                .as_f64()
                .map_or(String::new(), |one| format!("{one}")),
            assignee: assignee.to_string(),
            parent,
            doc: row["descriptionDoc"].clone(),
            decisions: decisions.into_iter().map(Typed::of).collect(),
            extra: BTreeMap::new(),
        }
    }

    pub(crate) fn on_my_prs(prs: &[Pr]) -> Option<OwnerLine> {
        let open = prs::open(prs)?;
        Some(Typed::of(
            json!({"kind": "pr", "text": format!("PR #{}", open.number),
            "href": format!("#my-prs/{}/{}", open.repo, open.number)}),
        ))
    }

    fn now_line(
        row: &Value,
        key: &str,
        theirs: bool,
        stage_state: Option<&str>,
        card: &Value,
        kept: &Kept,
    ) -> Value {
        let ended = Ended {
            state_dir: kept.state_dir,
        };
        if let Some(wait) = kept.teammate.filter(|_| theirs) {
            json!({"kind": "waits", "tone": "", "label": "", "text": wait.text(), "href": wait.url})
        } else if theirs {
            let whose = row["assignee"]
                .as_str()
                .filter(|name| !name.is_empty())
                .or(kept.sorted)
                .unwrap_or(NOBODY);
            json!({"kind": "theirs", "tone": "", "text": whose, "title": "Not yours: PR Watch leaves it alone"})
        } else if let Some(line) = ended.line(kept.conn, kept.all_prs, key) {
            line
        } else if let Some(line) = Card::asking(card, key) {
            line
        } else if let Some(line) = kept.words.filter(|_| !read::done(row) && !kept.nested) {
            line.clone()
        } else if !read::done(row) && prs::shown(kept.prs).is_some() {
            Stage::pr_line(kept.conn, kept.prs, stage_state)
                .or_else(|| Self::on_my_prs(kept.prs).map(|line| json!(line)))
                .unwrap_or(Value::Null)
        } else if let Some(wait) = kept.teammate.filter(|_| stage_state.is_none()) {
            json!({"kind": "waits", "tone": "", "label": "", "text": wait.text(), "href": wait.url})
        } else if !read::done(row)
            && stage_state.is_none()
            && kept.prs.is_empty()
            && (Button {
                conn: kept.conn,
                key,
            })
            .no_session()
        {
            OnTicket {
                prs: kept.all_prs,
                key,
            }
            .line(kept.conn)
            .or_else(|| kept.plan_line())
            .unwrap_or(Value::Null)
        } else {
            Value::Null
        }
    }

    fn hover(row: &Value, kept: &Kept) -> String {
        [
            kept.parent_key
                .map(|key| format!("Parent {key}: {}", kept.parent_title.unwrap_or(""))),
            row["type"]
                .as_str()
                .filter(|kind| !kind.is_empty())
                .map(String::from),
        ]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(" · ")
    }

    fn button_offer(row: &Value, key: &str, stage_state: Option<&str>, kept: &Kept) -> ButtonOffer {
        Button {
            conn: kept.conn,
            key,
        }
        .resolve(
            kept.state_dir,
            row,
            stage_state,
            kept.all_prs,
            ButtonFlags {
                head: kept.head,
                nested: kept.nested && row["subtask"] == true,
                by_itself: kept.by_itself,
                open_dependency: kept.open_dependency,
                active_sibling: kept.active_sibling,
            },
        )
    }

    pub(crate) fn line(row: &Value, said: Option<Value>, kept: &Kept) -> TicketRow {
        let (priority, ptone) = Self::priority(row["priority"].as_str().unwrap_or(""));
        let theirs = row["mine"] != true;
        let key = row["key"].as_str().unwrap_or("");
        let stage_line = Stage {
            conn: kept.conn,
            key,
            prs: kept.all_prs,
        }
        .of(
            kept.state_dir,
            Some(row),
            kept.blocker,
            kept.by_itself,
            kept.teammate,
        );
        let stage_state = stage_line
            .as_ref()
            .and_then(|one| one["state"].as_str().map(String::from));
        let card = Card {
            state_dir: kept.state_dir,
            family: &kept.family,
            prs: kept.all_prs,
        }
        .of(kept.conn, Some(row), kept.teammate);
        let now = Self::now_line(row, key, theirs, stage_state.as_deref(), &card, kept);
        let waits_for = kept
            .blocker
            .filter(|_| stage_state.as_deref() == Some("waits"));
        let steps = Steps::of(kept.state_dir, kept.conn, key);
        let bar = WorkBar {
            conn: kept.conn,
            state_dir: kept.state_dir,
            prs: kept.all_prs,
        };
        let decisions = Others {
            key: kept.parent_key.unwrap_or(key),
        }
        .shown(kept.conn);
        let offer = Self::button_offer(row, key, stage_state.as_deref(), kept);
        let mut drawn = TicketRow {
            key: key.to_string(),
            title: Self::text(&row["title"]),
            url: Self::text(&row["url"]),
            hover: Self::hover(row, kept),
            status: Self::text(&row["status"]),
            tone: Self::tone(row).into(),
            points: Self::points(&row["points"]),
            priority,
            ptone: ptone.into(),
            quiet: Quiet::default(),
            now: Typed::of(now),
            prs: PrRows {
                conn: kept.conn,
                prs: kept.prs,
            }
            .of(row),
            stage: kept
                .family
                .stage(kept.conn, stage_line, kept.stand.clone())
                .map(Typed::of),
            blocked: Blockers::of_row(row, waits_for).map(Typed::of),
            comment: (!theirs)
                .then(|| NewComment::line(kept.conn, key))
                .flatten()
                .map(Typed::of),
            later: Self::later(row),
            theirs,
            work: None,
            stop: card["stop"] == true,
            card: Typed::of(card),
            stop_ask: None,
            button: Typed::of(offer.button),
            start_held: offer.start_held,
            menu: Typed::of(MySession::menu(kept.menu, row, kept.nested)),
            jira: said.map(Typed::of),
            map: kept.family.has_steps(kept.conn),
            side: Some(Self::side(row, kept.me, decisions)),
            subtasks: Vec::new(),
            steps: (!steps.list.is_empty())
                .then(|| Typed::of(steps.shown(kept.state_dir, kept.conn, key, kept.prs))),
            turn: None,
            extra: BTreeMap::new(),
        };
        Self::said_once(
            &mut drawn,
            read::done(row),
            kept.family.subtasks().is_empty(),
        );
        Self::bar_of(
            &mut drawn,
            &kept.family,
            bar.of(&kept.family).map(Typed::of),
        );
        drawn
    }

    pub(crate) fn said_once(drawn: &mut TicketRow, done: bool, alone: bool) {
        let now_kind = drawn.now.as_ref().map(|now| now.kind.as_str());
        let now_text = drawn
            .now
            .as_ref()
            .map(|now| now.text.as_str())
            .filter(|text| !text.is_empty());
        let Some(stage) = drawn.stage.as_mut() else {
            return;
        };
        let word = Self::word_of(stage);
        let plain = !word.is_empty() && stage.text.starts_with(word);
        let repeats = match stage.state() {
            "pr" => alone && now_kind == Some("pr"),
            "done" => done,
            _ => false,
        };
        if (plain && repeats) || now_text == Some(stage.text.as_str()) {
            stage.text.clear();
        }
    }

    fn word_of(stage: &TicketNote) -> &str {
        stage.word("word")
    }

    pub(crate) fn bar_of(drawn: &mut TicketRow, family: &Family, work: Option<Work>) {
        let Some(work) = work else {
            return;
        };
        drawn.stop_ask = Typed::of(WorkBar::stop_ask(family));
        if family.subtasks().is_empty() {
            drawn.work = Some(work);
        }
    }

    fn later(row: &Value) -> String {
        let sprint = &row["sprint"];
        if sprint["state"] != "future" || row["category"] != read::TODO {
            return String::new();
        }
        let name = sprint["name"].as_str().unwrap_or("");
        match Groups::day(&sprint["start"]) {
            Some(when) => format!(
                "Starts by itself when {name} begins, {when}. Start does it now, the sprint stays."
            ),
            None => {
                format!("Starts by itself when {name} begins. Start does it now, the sprint stays.")
            }
        }
    }
}
