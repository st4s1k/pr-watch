use prw_pr::blockers::Blockers;
use prw_store::store::Db;
use prw_types::statedir::StateDir;
use serde_json::{json, Value};

use crate::auto::{queued, refused};
use crate::button::{Button, ButtonFlags};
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
    pub(crate) fn of(&self, row: &Value) -> Vec<Value> {
        if row["mine"] != true || read::done(row) {
            return Vec::new();
        }
        let (open, shut): (Vec<&Pr>, Vec<&Pr>) = self.prs.iter().partition(|pr| pr.open());
        open.into_iter()
            .chain(shut)
            .map(|pr| self.one(pr))
            .collect()
    }

    fn one(&self, pr: &Pr) -> Value {
        let (tone, word) = if pr.merged {
            ("", "merged".to_string())
        } else if pr.closed {
            ("", "closed".to_string())
        } else {
            ("run", pr.word(self.conn))
        };
        let named = format!("{} #{}", pr.short(), pr.number);
        let text = if word.is_empty() {
            named
        } else {
            format!("{named} · {word}")
        };
        json!({"tone": tone, "text": text})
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

    fn side(row: &Value, me: &str, decisions: &[Value]) -> Value {
        let parent = row["parent"].as_object().map(|parent| {
            let key = parent["key"].as_str().unwrap_or("");
            let base = row["url"]
                .as_str()
                .unwrap_or("")
                .rsplit_once('/')
                .map_or("", |(base, _)| base);
            json!({"key": key, "title": parent["title"], "url": format!("{base}/{key}")})
        });
        let assignee = if row["mine"] == true {
            json!(me)
        } else {
            json!(row["assignee"]
                .as_str()
                .filter(|n| !n.is_empty())
                .unwrap_or(NOBODY))
        };
        json!({"type": row["type"], "sprint": row["sprint"]["name"].as_str().unwrap_or(""),
            "points": row["points"].as_f64().map_or(String::new(), |one| format!("{one}")),
            "assignee": assignee, "parent": parent, "doc": row["descriptionDoc"], "decisions": decisions})
    }

    pub(crate) fn on_my_prs(prs: &[Pr]) -> Option<Value> {
        let open = prs::open(prs)?;
        Some(json!({"kind": "pr", "text": format!("PR #{}", open.number),
            "href": format!("#my-prs/{}/{}", open.repo, open.number)}))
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
                .or_else(|| Self::on_my_prs(kept.prs))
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

    pub(crate) fn line(row: &Value, said: Option<&Value>, kept: &Kept) -> Value {
        let hover = [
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
        .join(" · ");
        let (shown, ptone) = Self::priority(row["priority"].as_str().unwrap_or(""));
        let theirs = row["mine"] != true;
        let key = row["key"].as_str().unwrap_or("");
        let stage_line = Stage {
            conn: kept.conn,
            key,
            prs: kept.all_prs,
        }
        .of(kept.state_dir, kept.blocker, kept.by_itself, kept.teammate);
        let stage_state = stage_line
            .as_ref()
            .and_then(|one| one["state"].as_str().map(String::from));
        let card = Card {
            state_dir: kept.state_dir,
            family: &kept.family,
            prs: kept.all_prs,
        }
        .of(kept.conn, kept.teammate);
        let now = Self::now_line(row, key, theirs, stage_state.as_deref(), &card, kept);
        let mut drawn = json!({
            "key": row["key"], "title": row["title"], "url": row["url"], "hover": hover, "status": row["status"],
            "tone": Self::tone(row), "points": Self::points(&row["points"]), "priority": shown, "ptone": ptone, "now": now,
            "button": Button { conn: kept.conn, key }.of(kept.state_dir, row, stage_state.as_deref(), kept.all_prs, ButtonFlags { head: kept.head, nested: kept.nested && row["subtask"] == true, by_itself: kept.by_itself }), "card": card, "menu": MySession::menu(kept.menu, row, kept.nested), "jira": said.cloned().unwrap_or(Value::Null), "side": Self::side(row, kept.me, &Others { key: kept.parent_key.unwrap_or(key) }.shown(kept.conn)),
        });
        let waits_for = kept
            .blocker
            .filter(|_| stage_state.as_deref() == Some("waits"));
        if let Some(blocked) = Blockers::of_row(row, waits_for) {
            drawn["blocked"] = blocked;
        }
        if let Some(stage) = kept.family.stage(kept.conn, stage_line, kept.stand.clone()) {
            drawn["stage"] = stage;
        }
        Self::said_once(
            &mut drawn,
            read::done(row),
            kept.family.subtasks().is_empty(),
        );
        let steps = Steps::of(kept.state_dir, kept.conn, key);
        if !steps.list.is_empty() {
            drawn["steps"] = steps.shown(kept.state_dir, kept.conn, key, kept.prs);
        }
        let prs = PrRows {
            conn: kept.conn,
            prs: kept.prs,
        }
        .of(row);
        if !prs.is_empty() {
            drawn["prs"] = json!(prs);
        }
        if theirs {
            drawn["theirs"] = json!(true);
        }
        if !theirs {
            if let Some(line) = NewComment::line(kept.conn, key) {
                drawn["comment"] = line;
            }
        }
        if row["sprint"]["state"] == "future" && row["category"] == read::TODO {
            drawn["later"] = json!(Self::later(&row["sprint"]));
        }
        if kept.family.has_steps(kept.conn) {
            drawn["map"] = json!(true);
        }
        let bar = WorkBar {
            conn: kept.conn,
            state_dir: kept.state_dir,
            prs: kept.all_prs,
        };
        Self::bar_of(&mut drawn, &kept.family, bar.of(&kept.family));
        if drawn["card"]["stop"] == true {
            drawn["stop"] = json!(true);
        }
        let story = kept.parent_key.filter(|_| kept.nested);
        if let Some(link) = Card::on_prs(kept.conn, key, story) {
            drawn["onPrs"] = json!(link);
        }
        drawn
    }

    pub(crate) fn said_once(drawn: &mut Value, done: bool, alone: bool) {
        let stage = &drawn["stage"];
        let word = stage["word"].as_str().unwrap_or("");
        let plain = !word.is_empty()
            && stage["text"]
                .as_str()
                .is_some_and(|text| text.starts_with(word));
        let repeats = match stage["state"].as_str() {
            Some("pr") => alone && drawn["now"]["kind"] == "pr",
            Some("done") => done,
            _ => false,
        };
        if plain && repeats {
            drawn["stage"]["text"] = json!("");
        } else if let (Some(now_text), Some(stage_text)) = (
            drawn["now"]["text"].as_str().filter(|t| !t.is_empty()),
            drawn["stage"]["text"].as_str(),
        ) {
            if now_text == stage_text {
                drawn["stage"]["text"] = json!("");
            }
        }
    }

    pub(crate) fn bar_of(drawn: &mut Value, family: &Family, work: Option<Value>) {
        let Some(work) = work else {
            return;
        };
        drawn["stopAsk"] = WorkBar::stop_ask(family);
        if family.subtasks().is_empty() {
            drawn["work"] = work;
        }
    }

    fn later(sprint: &Value) -> String {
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
