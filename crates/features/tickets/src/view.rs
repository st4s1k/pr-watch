use prw_answers::tickets::{ReadFlags, TicketFlow, TicketRow, Tickets};
use prw_core::config::Settings;
use std::collections::{BTreeSet, HashMap, HashSet};

use prw_core::ticketboard::signedout::SignedOut;
use prw_core::ticketboard::TicketBoard;
use prw_store::store::Db;
use prw_types::clock;
use prw_types::statedir::StateDir;
use prw_types::StateVersion;
use serde_json::{json, Value};

use crate::auto::Auto;
use crate::began::Began;
use crate::children::Children;
use crate::family::{self, Family};
use crate::groups::{Groups, Unit, WAITING};
use crate::menufacts::MenuFacts;
use crate::moves::Moves;
use crate::order::Needs;
use crate::others::Others;
use crate::prs::TicketPrs;
use crate::read;
use crate::read::Read;
use crate::row::{Kept, Row};
use crate::rules::check::JIRA_REFUSED_LOGIN;
use crate::statusfolds::Folds;
use crate::storystart::StoryStart;
use crate::tabjson::TabJson;
use crate::teammate::TeammateWait;
use crate::ticket::Ticket;
use crate::triage::Triage;
use crate::typed::Typed;
use crate::wordswait::WordsWait;

#[cfg(test)]
use crate::prs::Pr;
#[cfg(test)]
use crate::row::PrRows;
#[cfg(test)]
use prw_answers::tickets::TicketGroup;

fn last_read(read: &Value) -> String {
    let time = |text: &Value| text.as_str().and_then(clock::parse).map(clock::local_time);
    let (list, failed) = (time(&read["at"]), time(&read["failedAt"]));
    if read["refused"] == true {
        return String::new();
    }
    let what = if Read::last_was_empty(read) {
        Tickets::JIRA_HAD_NO_TICKETS
    } else {
        Tickets::JIRA_DID_NOT_ANSWER
    };
    match (failed, list) {
        (Some(failed), Some(list)) => format!("{what} {failed} · as of {list}"),
        (Some(failed), None) => format!("{what} {failed}"),
        (None, Some(list)) => format!("as of {list}"),
        (None, None) => "Reading Jira…".into(),
    }
}

struct Page<'a> {
    state_dir: &'a StateDir,
    conn: &'a Db,
    prs: &'a TicketPrs,
    data: &'a Value,
    rows: &'a [&'a Value],
    steps: &'a HashMap<String, Ticket>,
    keys: &'a HashSet<&'a str>,
    by_itself: bool,
}

impl Page<'_> {
    fn lines(&self, units: &[Unit], whole: bool) -> HashMap<String, TicketRow> {
        let (state_dir, conn, prs, rows) = (self.state_dir, self.conn, self.prs, self.rows);
        let needs = Needs::of(conn, rows);
        let children = Children::of(rows);
        let heads = Tab::heads_of(rows);
        let auto = Auto { state_dir };
        let menu = MenuFacts::read(state_dir, conn);
        let (queue, most) = (auto.queue(conn, prs, self.data), auto.most());
        let refusals = auto.refusals(conn);
        let sorted = Triage::words(conn, prs, self.data);
        let families = family::all(rows);
        let teammates = TeammateWait::by_story(rows);
        let words = WordsWait::lines(conn);
        let mut lines: HashMap<String, TicketRow> = rows
            .iter()
            .map(|row| {
                let key = row["key"].as_str().unwrap_or("").to_string();
                let subtasks = families.get(&key).map_or(&[][..], Vec::as_slice);
                let family = Family::new(&key, subtasks);
                let kept = Kept {
                    head: heads.contains(key.as_str()),
                    nested: Tab::is_nested(row, self.keys),
                    parent_key: row["parent"]["key"].as_str(),
                    parent_title: row["parent"]["title"].as_str(),
                    state_dir,
                    conn,
                    me: self.data["me"].as_str().unwrap_or(""),
                    all_prs: prs,
                    prs: prs.of(&key),
                    blocker: needs.blocker(&children, self.steps, &key),
                    open_dependency: needs.open_dependency(&children, self.steps, &key),
                    active_sibling: Needs::active_sibling(&children, self.steps, &key),
                    by_itself: self.by_itself,
                    queued: queue
                        .iter()
                        .position(|one| *one == key)
                        .map(|at| (at + 1, most)),
                    refused: refusals.get(&key).map(String::as_str),
                    sorted: sorted.get(&key).map(String::as_str),
                    family,
                    stand: family.pr_line(conn, prs.own()),
                    teammate: teammates.get(&key),
                    words: words.get(&key),
                    menu: &menu,
                };
                let said = Moves::line(conn, &key, self.steps.get(&key).and_then(Ticket::step));
                (key.clone(), Row::line(row, said, &kept))
            })
            .collect();
        Groups::lift_owner(units, &mut lines);
        if whole {
            Groups::quiet_priority(&mut lines);
        }
        for story in rows.iter().filter_map(|row| row["key"].as_str()) {
            if heads.contains(story) {
                StoryStart::shown(conn, prs, &children, self.steps, &needs, story, &mut lines);
            }
        }
        lines
    }
}

pub struct Tab;

impl Tab {
    fn is_nested(row: &Value, keys: &HashSet<&str>) -> bool {
        row["parent"]["key"]
            .as_str()
            .is_some_and(|parent| keys.contains(parent))
    }

    fn heads_of<'a>(rows: &[&'a Value]) -> HashSet<&'a str> {
        rows.iter()
            .filter_map(|row| row["parent"]["key"].as_str())
            .collect()
    }

    fn units<'a>(
        rows: &'a [Value],
        children: &Children<'a>,
        keys: &HashSet<&str>,
    ) -> Vec<Unit<'a>> {
        rows.iter()
            .filter(|row| !Self::is_nested(row, keys))
            .map(|head| Unit {
                head,
                subtasks: head["key"]
                    .as_str()
                    .map_or_else(Vec::new, |key| children.under(key).to_vec()),
            })
            .collect()
    }

    pub fn answer(state_dir: &StateDir, conn: &Db, board: &dyn TicketBoard) -> Value {
        TabJson::of(&Self::read(state_dir, conn, board).0)
    }

    pub fn tickets(
        state_dir: &StateDir,
        conn: &Db,
        board: &dyn TicketBoard,
    ) -> Result<Tickets, crate::Error> {
        let (tickets, refused) = Self::read(state_dir, conn, board);
        refused.map_or(Ok(tickets), |why| {
            Err(crate::Error::Json {
                step: "a part of My tickets",
                why,
            })
        })
    }

    fn read(
        state_dir: &StateDir,
        conn: &Db,
        board: &dyn TicketBoard,
    ) -> (Tickets, Option<serde_json::Error>) {
        Typed::read(|| conn.read_step(|| Self::tickets_inner(state_dir, conn, board)))
    }

    fn tickets_inner(state_dir: &StateDir, conn: &Db, board: &dyn TicketBoard) -> Tickets {
        let site = board.site();
        let sign_in = board.sign_in();
        let mut data = Read::kept(conn);
        if data["site"].as_str() != Some(site.as_str()) {
            data = Read::failure_at(&data, &site);
        }
        let setting = Settings::of(state_dir).setting("tickets");
        let flow = TicketFlow {
            plan: setting["auto_plan"] == true,
            build: setting["auto_build"] == true,
            full: setting["auto_full"] == true,
        };
        if sign_in == Err(SignedOut::NothingSaved) {
            return Tickets {
                note: "Connect Jira to see your tickets.".into(),
                start_full: flow.full,
                flow,
                ..Tickets::default()
            };
        }
        let all = read::all(&data);
        let rows: &[Value] = data["rows"].as_array().map_or(&[], Vec::as_slice);
        let steps = Ticket::with_steps(conn, &all);
        let keys: Vec<&str> = all.iter().filter_map(|row| row["key"].as_str()).collect();
        let key_set: HashSet<&str> = keys.iter().copied().collect();
        let units = Self::units(rows, &Children::of(&all), &key_set);
        let prs = TicketPrs::read(conn);
        let lines = Page {
            state_dir,
            conn,
            prs: &prs,
            data: &data,
            rows: &all,
            steps: &steps,
            keys: &key_set,
            by_itself: flow.build,
        }
        .lines(&units, true);
        let began = Began::read(conn, &prs, &steps).keys(&all);
        let folds = Folds::kept(state_dir, conn, &data);
        let mut shown = Groups::build(&units, lines, &began, &data, &folds);
        let versions = steps
            .iter()
            .map(|(key, ticket)| (key.clone(), StateVersion(ticket.version())))
            .collect();
        for group in shown.iter_mut().filter(|group| group.id != WAITING) {
            Groups::sort_group_rows(group);
            for sprint in &mut group.sprints {
                Groups::sort_group_rows(sprint);
            }
        }
        let open = rows.iter().filter(|row| !read::done(row)).count();
        let failed = data["failedAt"].is_string();
        let note = if let Err(SignedOut::Unread(fail)) = &sign_in {
            fail.to_string()
        } else if data["refused"] == true {
            JIRA_REFUSED_LOGIN.to_string()
        } else if data["at"].is_string() && !failed && open == 0 {
            "No open ticket of yours".to_string()
        } else {
            String::new()
        };
        let questions = Others::questions(conn, &keys)
            .into_iter()
            .map(Typed::of)
            .collect();
        Tickets {
            login: true,
            read: ReadFlags {
                kept: data["at"].is_string(),
                stale: failed && !rows.is_empty(),
                refused: data["refused"] == true,
            },
            last_read: last_read(&data),
            note,
            count: open,
            waiting: Groups::waiting(&shown),
            checking: false,
            start_full: flow.full,
            flow,
            groups: shown,
            versions,
            questions,
        }
    }

    pub fn groups_of(
        state_dir: &StateDir,
        conn: &Db,
        board: &dyn TicketBoard,
        asked: &[&str],
    ) -> Value {
        conn.read_step(|| Self::groups_of_inner(state_dir, conn, board, asked))
    }

    fn signed_out_groups(site: &str, all_steps: &HashMap<String, Ticket>, asked: &[&str]) -> Value {
        let carded: BTreeSet<String> = asked
            .iter()
            .filter(|key| all_steps.get(**key).is_some_and(Ticket::on_prs_card))
            .map(std::string::ToString::to_string)
            .collect();
        let mut tickets = serde_json::Map::new();
        for key in asked.iter().map(std::string::ToString::to_string) {
            let group = json!({"key": key, "story": key, "title": "",
                "url": format!("{site}/browse/{key}"), "now": Value::Null, "card": Value::Null,
                "running": carded.contains(&key), "version": "0", "listed": false});
            tickets.insert(key, group);
        }
        json!({"ok": true, "login": false, "tickets": tickets})
    }

    fn story_map<'a>(units: &[Unit<'a>]) -> HashMap<&'a str, &'a str> {
        let mut story_of = HashMap::new();
        for unit in units {
            let story = unit.head["key"].as_str().unwrap_or("");
            story_of.insert(story, story);
            for sub in &unit.subtasks {
                if let Some(key) = sub["key"].as_str() {
                    story_of.insert(key, story);
                }
            }
        }
        story_of
    }

    fn groups_of_inner(
        state_dir: &StateDir,
        conn: &Db,
        board: &dyn TicketBoard,
        asked: &[&str],
    ) -> Value {
        let site = board.site();
        let nothing_saved = board.nothing_saved();
        let all_steps: HashMap<String, Ticket> =
            prw_store::door::Kept::table(conn, crate::flow::TABLE)
                .unwrap_or_default()
                .into_iter()
                .map(|(key, kept)| (key.clone(), Ticket::from_kept(&key, Some(kept))))
                .filter(|(_, ticket)| ticket.has_step())
                .collect();
        if nothing_saved {
            return Self::signed_out_groups(&site, &all_steps, asked);
        }
        let mut data = Read::kept(conn);
        if data["site"].as_str() != Some(site.as_str()) {
            data = Read::empty();
        }
        let all = read::all(&data);
        let rows_list: &[Value] = data["rows"].as_array().map_or(&[], Vec::as_slice);
        let all_keys: HashSet<&str> = all.iter().filter_map(|row| row["key"].as_str()).collect();
        let units = Self::units(rows_list, &Children::of(&all), &all_keys);
        let story_of = Self::story_map(&units);
        let carded: BTreeSet<String> = asked
            .iter()
            .copied()
            .chain(story_of.keys().copied())
            .filter(|key| all_steps.get(*key).is_some_and(Ticket::on_prs_card))
            .map(|key| story_of.get(key).copied().unwrap_or(key).to_string())
            .collect();
        let mut needed_stories: HashSet<&str> = HashSet::new();
        for key in asked {
            if let Some(story) = story_of.get(key) {
                needed_stories.insert(story);
            }
        }
        for story in &carded {
            if let Some(found) = story_of.get(story.as_str()) {
                needed_stories.insert(found);
            }
        }
        let subset_units: Vec<Unit> = units
            .into_iter()
            .filter(|unit| {
                unit.head["key"]
                    .as_str()
                    .is_some_and(|key| needed_stories.contains(key))
            })
            .collect();
        let mut lines: HashMap<String, TicketRow> = HashMap::new();
        if !subset_units.is_empty() {
            let subset_rows: Vec<&Value> = subset_units.iter().flat_map(Unit::rows).collect();
            lines = Page {
                state_dir,
                conn,
                prs: &TicketPrs::read(conn),
                data: &data,
                rows: &subset_rows,
                steps: &all_steps,
                keys: &all_keys,
                by_itself: Settings::of(state_dir).setting("tickets")["auto_build"] == true,
            }
            .lines(&subset_units, false);
        }
        let mut keys: Vec<String> = asked.iter().map(std::string::ToString::to_string).collect();
        keys.extend(
            asked
                .iter()
                .filter_map(|key| story_of.get(key).map(|story| (*story).to_string())),
        );
        keys.extend(carded.iter().cloned());
        let mut tickets = serde_json::Map::new();
        for key in keys {
            if tickets.contains_key(&key) {
                continue;
            }
            let listed = story_of.contains_key(key.as_str());
            let story = story_of
                .get(key.as_str())
                .map_or_else(|| key.clone(), |story| (*story).to_string());
            let head = lines.remove(&key);
            let version = all_steps
                .get(&key)
                .filter(|_| all_keys.contains(key.as_str()))
                .map_or_else(|| "0".to_string(), |ticket| ticket.version().to_string());
            let group = json!({"key": key, "story": story, "title": head.as_ref().map_or("", |head| head.title.as_str()),
                "url": head.as_ref().map_or(format!("{site}/browse/{key}"), |head| head.url.clone()),
                "now": head.as_ref().and_then(|head| head.now.as_ref()), "card": head.as_ref().and_then(|head| head.card.as_ref()),
                "running": carded.contains(&key), "version": version, "listed": listed});
            tickets.insert(key, group);
        }
        json!({"ok": true, "login": true, "tickets": tickets})
    }
}

#[cfg(test)]
fn typed_lines(lines: &HashMap<String, Value>) -> HashMap<String, TicketRow> {
    lines
        .iter()
        .map(|(key, line)| (key.clone(), Typed::of(line.clone())))
        .collect()
}

#[cfg(test)]
fn groups<'a>(
    units: &'a [Unit<'a>],
    lines: &HashMap<String, Value>,
    read: &Value,
    folds: &Folds,
) -> Vec<Value> {
    let rows: Vec<&Value> = units.iter().flat_map(Unit::rows).collect();
    let began = Began::read(&tests::memory(), &TicketPrs::default(), &HashMap::new()).keys(&rows);
    Groups::build(units, typed_lines(lines), &began, read, folds)
        .iter()
        .map(|group| json!(group))
        .collect()
}

#[cfg(test)]
fn waiting(shown: &[Value]) -> usize {
    let typed: Vec<TicketGroup> = shown.iter().cloned().map(Typed::of).collect();
    Groups::waiting(&typed)
}

#[cfg(test)]
fn on_my_prs(prs: &[Pr]) -> Option<Value> {
    Row::on_my_prs(prs).map(|line| json!(line))
}

#[cfg(test)]
fn said_once(drawn: &mut Value, done: bool, alone: bool) {
    let mut row: TicketRow = Typed::of(drawn.clone());
    Row::said_once(&mut row, done, alone);
    *drawn = json!(row);
}

#[cfg(test)]
fn lift_owner(units: &[Unit], lines: &mut HashMap<String, Value>) {
    let mut typed = typed_lines(lines);
    Groups::lift_owner(units, &mut typed);
    for (key, row) in typed {
        lines.insert(key, json!(row));
    }
}

#[cfg(test)]
fn quiet_priority(lines: &mut HashMap<String, Value>) {
    let mut typed = typed_lines(lines);
    Groups::quiet_priority(&mut typed);
    for (key, row) in typed {
        if let Some(line) = lines.get_mut(&key).filter(|_| !row.quiet.is_loud()) {
            line["quiet"] = json!(row.quiet);
        }
    }
}

#[cfg(test)]
fn bar_of(drawn: &mut Value, family: &Family, work: Option<Value>) {
    let mut row: TicketRow = Typed::of(drawn.clone());
    Row::bar_of(&mut row, family, work.map(Typed::of));
    *drawn = json!(row);
}

#[cfg(test)]
#[path = "tests/view.rs"]
mod tests;

#[cfg(test)]
#[path = "tests/viewgolden.rs"]
pub(crate) mod golden;
