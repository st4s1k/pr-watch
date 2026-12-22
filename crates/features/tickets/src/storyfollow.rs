use std::collections::HashMap;

use prw_core::log::{self, OrLog};
use prw_core::ticketboard::TicketBoard;
use prw_errors::{Record, Report};
use prw_jira::{Cause, Drawn, RefusedAt, RefusedGiven, StatusEdit, Unwritten, Words, WordsUp};
use prw_store::keep;
use prw_store::store::Db;
use prw_types::failure::Failure;
use prw_types::statedir::StateDir;
use prw_types::TicketKey;
use serde_json::Value;

use crate::drawing::StoryDrawing;
use crate::drawplan::Plan;
use crate::factsof::FactsOf;
use crate::followed::Followed;
use crate::givenwords::GivenWords;
use crate::keptlines::{KeptLines, KIND};
use crate::prs::Pr;
use crate::refusedwords::RefusedWords;
use crate::rules::pullstate::PullState;
use crate::rules::storyfacts::StoryFacts;
use crate::storydue::Due;
use crate::storyrows::StoryRows;
use crate::ticket::Ticket;
use crate::unread::Unread;
use crate::unsaid::Unsaid;
use crate::wordswait::WordsWait;

const RULE: u32 = 2;
const STORIES: usize = 10;
const SOURCE: &str = "story-comment";
const NEXT_CHECK: &str = "It is tried again at the next check.";
const NEW_WORDS: &str = "Jira refused these words. It is tried again when the ticket or its pull requests change, or PR Watch is updated.";
const OTHER_WORDS: &str = "Jira refused these words. They are sent again when the ticket changes, when its session gives other words, or when PR Watch is updated.";

pub(crate) struct StoryFollow<'a> {
    pub state_dir: &'a StateDir,
    pub now: i64,
    pub limit: i64,
}

impl StoryFollow<'_> {
    fn updated(rows: &StoryRows, story: &str) -> String {
        let mut stamps: Vec<&str> = match rows.own(story) {
            Some(row) => row["updated"].as_str().into_iter().collect(),
            None => rows
                .subtasks(story)
                .iter()
                .filter_map(|row| row["updated"].as_str())
                .collect(),
        };
        stamps.sort_unstable();
        stamps.last().copied().unwrap_or_default().to_string()
    }

    fn half_a_picture(
        facts: &StoryFacts,
        read_repos: Option<&HashMap<String, Vec<String>>>,
    ) -> bool {
        facts.pulls.iter().any(|pull| {
            matches!(pull.state, PullState::Open | PullState::Draft)
                && !read_repos.is_some_and(|read| read.contains_key(&pull.repo))
        })
    }

    fn due(
        &self,
        conn: &Db,
        shelf: &prw_pr::pictureshelf::PictureShelf,
        rows: &StoryRows,
        kept: Option<&KeptLines>,
        story: &str,
        prs: &HashMap<String, Vec<Pr>>,
    ) -> Option<Due> {
        let key = story.parse::<TicketKey>().ok()?;
        if StoryDrawing::skip(rows, story).is_some() {
            return None;
        }
        let updated = Self::updated(rows, story);
        let named = kept.map(|one| one.named.clone()).unwrap_or_default();
        let facts = FactsOf {
            state_dir: self.state_dir,
            conn,
            shelf,
            rows,
            prs,
            before: kept.map(|one| &one.facts),
            named: &named,
        }
        .story(story)?;
        let same = kept
            .is_some_and(|one| one.rule == RULE && one.updated == updated && one.facts == facts);
        (!same).then(|| Due {
            story: story.to_string(),
            key,
            kept: kept.cloned(),
            updated,
            facts,
            named,
        })
    }

    fn draw(
        &self,
        conn: &Db,
        shelf: &prw_pr::pictureshelf::PictureShelf,
        board: &dyn TicketBoard,
        rows: &StoryRows,
        due: &Due,
        prs: &HashMap<String, Vec<Pr>>,
    ) -> Result<(Drawn, Option<Plan>), Unwritten> {
        let drawing = StoryDrawing {
            state_dir: self.state_dir,
        };
        let before = due.kept.as_ref().map(|one| &one.facts);
        let mut seen: Option<Plan> = None;
        let me = rows.data["meId"].as_str().unwrap_or_default();
        let facts = FactsOf {
            state_dir: self.state_dir,
            conn,
            shelf,
            rows,
            prs,
            before,
            named: &[],
        };
        let drawn = StatusEdit {
            board,
            conn,
            state_dir: self.state_dir,
        }
        .draw(
            &due.key,
            me,
            |nodes| {
                let plan = drawing.plan(&facts, &due.story, nodes)?;
                let drawn = plan.drawn.clone();
                seen = Some(plan);
                drawn
            },
            || drawing.first(conn, shelf, rows, &due.facts, before),
        )?;
        Ok((drawn, seen))
    }

    fn remember(
        conn: &Db,
        kept: &mut HashMap<String, KeptLines>,
        due: Due,
        plan: Option<Plan>,
        drawn: Drawn,
    ) {
        let posted = drawn == Drawn::Posted;
        let (facts, named, qa_empty) = match plan {
            Some(plan) => (plan.facts, plan.named, plan.qa_empty),
            None => (due.facts, due.named, posted),
        };
        let note = KeptLines {
            rule: RULE,
            updated: due.updated,
            named,
            no_comment: drawn == Drawn::NoComment,
            qa_empty,
            facts,
        };
        note.put(conn, &due.story);
        if !note.facts.all_over() {
            Words::clear_qa_none(conn, &due.key);
        }
        if !note.qa_empty {
            Words::clear_qa_written(conn, &due.key);
        }
        kept.insert(due.story, note);
    }

    fn still_open(kept: &HashMap<String, KeptLines>, story: &str) -> bool {
        kept.get(story).is_some_and(|one| !one.facts.all_over())
    }

    #[cfg(test)]
    pub(crate) fn follow(
        &self,
        conn: &Db,
        board: &dyn TicketBoard,
        data: &Value,
        read_repos: Option<&HashMap<String, Vec<String>>>,
    ) -> Followed {
        self.follow_on(
            conn,
            board,
            data,
            read_repos,
            &prw_pr::pictureshelf::PictureShelf::new(),
        )
    }

    fn prs_for_stories(
        conn: &Db,
        shelf: &prw_pr::pictureshelf::PictureShelf,
        drawn: &[String],
    ) -> Option<HashMap<String, Vec<Pr>>> {
        if drawn.is_empty() {
            return Some(HashMap::new());
        }
        Unread::or_waits(
            Pr::by_ticket_checked_on(conn, shelf).map_err(Unread::PullRequests),
            "bringing the stories' status comments up to date",
        )
    }

    pub(crate) fn follow_on(
        &self,
        conn: &Db,
        board: &dyn TicketBoard,
        data: &Value,
        read_repos: Option<&HashMap<String, Vec<String>>>,
        shelf: &prw_pr::pictureshelf::PictureShelf,
    ) -> Followed {
        let mut lines = Vec::new();
        let mut tried = Vec::new();
        let mut reads = 0;
        let mut login_refused = false;
        let rows = StoryRows::new(data);
        let stories = StoryDrawing::stories(&rows.all, &[]);
        let rows = if stories.is_empty() {
            rows
        } else {
            rows.indexed()
        };
        let finishes = Ticket::finishes(self.state_dir);
        let swept = Self::sweep_or_log(conn, &rows, &stories, finishes);
        let Some((mut kept, mut refused)) = swept else {
            return Followed::default();
        };
        let drawn = if finishes { stories } else { Vec::new() };
        let mut ended: Vec<String> = drawn
            .iter()
            .filter(|story| Self::still_open(&kept, story))
            .cloned()
            .collect();
        let Some(prs) = Self::prs_for_stories(conn, shelf, &drawn) else {
            return Followed::default();
        };
        for story in &drawn {
            let Some(due) = self.due(conn, shelf, &rows, kept.get(story.as_str()), story, &prs)
            else {
                continue;
            };
            let source = format!("{SOURCE}:{story}");
            tried.push(source.clone());
            if login_refused || refused.hold(&due) {
                continue;
            }
            if Self::half_a_picture(&due.facts, read_repos) {
                continue;
            }
            if reads >= STORIES {
                continue;
            }
            reads += 1;
            match self.draw(conn, shelf, board, &rows, &due, &prs) {
                Ok((Drawn::Busy, _)) => {}
                Ok((drawn, plan)) => {
                    Record::recovered(self.state_dir, &source);
                    refused.forget(conn, story);
                    Self::remember(conn, &mut kept, due, plan, drawn);
                    lines.extend(match drawn {
                        Drawn::Edited => Some(format!(
                            "{story}: its status comment was brought up to date"
                        )),
                        Drawn::Posted => Some(format!("{story}: its status comment was posted")),
                        Drawn::Busy | Drawn::NoComment | Drawn::Same => None,
                    });
                }
                Err(fail) => {
                    let why = &fail.failure.line;
                    if fail.cause == Cause::WordsRefused {
                        lines.push(self.failed(story, &source, why, NEW_WORDS));
                        refused.put(conn, &due);
                    } else {
                        lines.push(self.failed(story, &source, why, NEXT_CHECK));
                        refused.forget(conn, story);
                    }
                    login_refused = fail.cause == Cause::LoginRefused;
                }
            }
        }
        let (unsaid, said) = self.words_up(conn, board, &rows, &mut kept, &drawn, reads);
        lines.extend(said);
        tried.extend(unsaid.still_open);
        let held = refused.stories();
        tried.extend(held.iter().map(|story| format!("{SOURCE}:{story}")));
        self.forget_failures(conn, &tried);
        ended.retain(|story| !Self::still_open(&kept, story));
        let mut followed = Followed {
            lines,
            resume: Vec::new(),
        };
        WordsWait {
            state_dir: self.state_dir,
            now: self.now,
            limit: self.limit,
        }
        .follow(conn, &drawn, &ended, finishes, &mut followed);
        followed
    }

    fn given(
        conn: &Db,
        rows: &StoryRows,
        kept: Option<&KeptLines>,
        story: &str,
    ) -> Result<Option<GivenWords>, Failure> {
        let Ok(key) = story.parse::<TicketKey>() else {
            return Ok(None);
        };
        let words = Words::read(conn, &key)?;
        let updated = Self::updated(rows, story);
        let nowhere = kept.is_some_and(|one| one.no_comment && one.updated == updated);
        if words.is_empty() || nowhere || StoryDrawing::skip(rows, story).is_some() {
            return Ok(None);
        }
        Ok(Some(GivenWords {
            refusal: RefusedGiven::read(conn, &key)?,
            key,
            source: format!("{SOURCE}:{story}"),
            updated,
            words,
        }))
    }

    fn words_up(
        &self,
        conn: &Db,
        board: &dyn TicketBoard,
        rows: &StoryRows,
        kept: &mut HashMap<String, KeptLines>,
        stories: &[String],
        reads: usize,
    ) -> (Unsaid, Vec<String>) {
        let mut lines = Vec::new();
        let up = WordsUp {
            board,
            conn,
            state_dir: self.state_dir,
        };
        let me = rows.data["meId"].as_str().unwrap_or_default();
        let mut unsaid = Unsaid {
            tried: reads,
            still_open: Vec::new(),
        };
        for story in stories {
            let given = match Self::given(conn, rows, kept.get(story.as_str()), story) {
                Ok(Some(given)) => given,
                Ok(None) => continue,
                Err(why) => {
                    lines.push(format!(
                        "{story}: its kept words cannot be read, so none are sent in this check ({why})"
                    ));
                    unsaid.still_open.push(format!("{SOURCE}:{story}"));
                    continue;
                }
            };
            let mut still_open = given.refusal.is_some();
            match &given.refusal {
                Some(refusal) if refusal.holds(&given.updated, &given.words) => {
                    if Self::lacks_error(conn, &given.source) {
                        lines.push(self.failed(story, &given.source, &refusal.why, OTHER_WORDS));
                    }
                }
                _ if unsaid.tried >= STORIES => {}
                _ => {
                    unsaid.tried += 1;
                    match up.try_put(&given.key, me) {
                        Ok(Some(_)) => {
                            still_open = false;
                            RefusedGiven::forget(conn, &given.key);
                            if given.words.for_qa() {
                                KeptLines::mark_qa_written(
                                    conn,
                                    story,
                                    kept.get_mut(story.as_str()),
                                );
                            }
                            lines.push(format!("{story}: its words went into the status comment"));
                        }
                        Ok(None) => {}
                        Err(fail) => {
                            still_open = true;
                            lines.push(self.words_failed(conn, story, &given, fail));
                        }
                    }
                }
            }
            if still_open {
                unsaid.still_open.push(given.source);
            }
        }
        (unsaid, lines)
    }

    fn words_failed(&self, conn: &Db, story: &str, given: &GivenWords, fail: Unwritten) -> String {
        let why = fail.failure.line;
        if fail.cause != Cause::WordsRefused {
            RefusedGiven::forget(conn, &given.key);
            return self.failed(story, &given.source, &why, NEXT_CHECK);
        }
        let line = self.failed(story, &given.source, &why, OTHER_WORDS);
        RefusedGiven {
            at: RefusedAt::now(&given.updated),
            words: given.words.clone(),
            why,
        }
        .put(conn, &given.key);
        line
    }

    fn failed(&self, story: &str, source: &str, why: &str, hint: &str) -> String {
        let what = format!("{story}: its status comment was not brought up to date");
        let mut error = Report::new(source, "error", &what);
        error.detail = Some(why.to_string());
        error.fix_hint = Some(hint.into());
        error.send(self.state_dir);
        what
    }

    fn lacks_error(conn: &Db, source: &str) -> bool {
        Record::list(conn, true).is_ok_and(|all| {
            !all.iter()
                .any(|one| one.source == source && one.recovered_at.is_none())
        })
    }

    fn forget_failures(&self, conn: &Db, tried: &[String]) {
        for record in Record::list(conn, false).unwrap_or_default() {
            let of_stories = record
                .source
                .split_once(':')
                .is_some_and(|(kind, _)| kind == SOURCE || kind == KIND);
            if of_stories && !tried.contains(&record.source) {
                Record::recovered(self.state_dir, &record.source);
            }
        }
    }

    fn sweep_or_log(
        conn: &Db,
        rows: &StoryRows,
        stories: &[String],
        finishes: bool,
    ) -> Option<(HashMap<String, KeptLines>, RefusedWords)> {
        Self::sweep(conn, rows, stories, finishes)
            .map_err(|why| {
                log::action(&format!(
                    "stories: left as they are at this check, their notes cannot be read: {why}"
                ));
            })
            .ok()
    }

    fn sweep(
        conn: &Db,
        rows: &StoryRows,
        stories: &[String],
        finishes: bool,
    ) -> Result<(HashMap<String, KeptLines>, RefusedWords), Failure> {
        let notes = keep::Keep::on(conn);
        let mut kept = HashMap::new();
        let mut refused = RefusedWords::default();
        for (key, text) in KeptLines::notes(conn)? {
            let story = key.split(' ').next().unwrap_or_default();
            let open =
                stories.iter().any(|one| one == story) && StoryDrawing::skip(rows, story).is_none();
            let refusal = RefusedWords::is_key(&key) || RefusedGiven::is_key(&key);
            if !open || (refusal && !finishes) {
                notes.note_del(KIND, &key).or_log("story lines note");
            } else if key == story {
                if let Some(one) = KeptLines::parse(&text) {
                    kept.insert(key, one);
                }
            } else {
                refused.take_in(&key, &text);
            }
        }
        Ok((kept, refused))
    }
}

#[cfg(test)]
#[path = "tests/storyfollow.rs"]
mod tests;
