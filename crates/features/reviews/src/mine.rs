use prw_core::config::Settings;
use prw_types::prkey::PrKey;
use prw_types::settings::Repo;
use prw_types::statedir::StateDir;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use prw_core::git::said;
use prw_core::log::OrLog;
use prw_core::session::Kind;
use prw_core::table::Who;
use prw_core::GitError;
use prw_pr::engine::{Ctx, PrivateHead};
use prw_pr::event::PrEvent;
use prw_pr::forreview::ForReview;
use prw_pr::headsup::HeadsUp;
use prw_pr::items::{self, ItemRow, FIXED_AT, SUMMARY};
use prw_pr::picture::Picture;
use prw_pr::pr::Pr;
use prw_pr::request::PullRequest;
use prw_pr::treeread::TreeRead;
use prw_sessions::record::Record;
use prw_store::keep;
use prw_store::store::Db;
use prw_types::failure::{refused, Failure};
use serde::Deserialize;

use crate::closes::Close;
use crate::criteria::Criteria;
use crate::findings::{Found, Read};
use crate::parts::ReviewParts;
use crate::pass::ReviewPass;
use crate::readscope::ReadScope;
use crate::refschange::RefsChange;
use crate::runs::Runs;
use crate::standing::Standing;
use crate::start::Start;
use crate::textpass::TextPass;
use crate::ticketmark::{TicketMark, Why};
use crate::ticketprint::TicketPrint;
use crate::view::View;
use crate::{criteria, runs};

const CHANGED_LINE: &str = "ticket: changed since the last review ({say}): read it and its parent again first; write \"acs\" again from the new text";
const DECIDED_LINE: &str = "decisions: changed since the last review ({say}): the ticket's text is the same; read the decisions above first";
const EDITED_RECHECK: &str = "pass: a recheck at {at}, the head reviewed before: the code is the same, the ticket changed: check every criterion of the new text against the PR and each earlier finding; a new finding only for a criterion the PR does not meet, or for a real defect";
const DECIDED_RECHECK: &str = "pass: a recheck at {at}, the head reviewed before: the code is the same, the story's decisions changed: check each criterion and each earlier finding against them; a new finding only where the code goes against a decision, or for a real defect";

const PAIRED: &str = "--creation-factor=100";
const READ_AT_MOST: usize = 20_000;

struct Staged<'a> {
    key: &'a str,
    session: &'a str,
    rows: &'a [ItemRow],
    head: &'a str,
    short: bool,
}

#[derive(Deserialize)]
struct Written {
    head: String,
    #[serde(default)]
    summary: String,
    #[serde(default)]
    findings: Vec<Found>,
    #[serde(default)]
    acs: Option<Vec<criteria::Row>>,
    #[serde(default)]
    acs_from: Option<String>,
    #[serde(default)]
    acs_key: String,
    #[serde(default)]
    acs_numbered: bool,
    #[serde(default)]
    decisions: Vec<serde_json::Value>,
}

pub struct PrivateReview<'a> {
    pub(crate) parts: ReviewParts<'a>,
    pub(crate) close: &'a Close<'a>,
}

impl<'a> PrivateReview<'a> {
    pub fn of(parts: ReviewParts<'a>, close: &'a Close<'a>) -> Self {
        Self { parts, close }
    }

    pub fn first_words(pr: &PrKey, gh_repo: &str) -> String {
        let (repo, number) = (pr.repo(), pr.number());
        format!(
        "This PR is yours: its review is private and nothing goes to GitHub. Start with `pr-watch review self-start {repo} {number}`, \
         write the findings file it names, then end with `pr-watch review self-end {repo} {number}`. \
         {} \
         The PR's diff is read 400 lines at a time: \
         `pr-watch read pr {repo} {number}` shows the first, and its cut line names the next, `pr-watch read pr {repo} {number} diff <line>`.",
        Start::not_a_checkout(pr, gh_repo)
    )
    }

    pub fn can_review(ctx: &Ctx, key: &str) -> Result<(), Failure> {
        let pr = PullRequest::load(ctx, key)?;
        if pr.is_in_review() {
            return Ok(());
        }
        Self::review_mover(ctx, &pr.kept().state).map(|_| ())
    }

    fn review_mover(ctx: &Ctx, state: &str) -> Result<Who<'static>, Failure> {
        let table = ctx.table()?;
        [Who::You, Who::App]
            .into_iter()
            .find(|who| PrEvent::between(table, state, Pr::InReview.id(), *who).is_some())
            .ok_or_else(|| {
                refused(format!(
                    "it is {}: its review waits for that",
                    ctx.word(state)
                ))
            })
    }

    pub fn take_for_review(ctx: &mut Ctx, key: &str) -> Result<(), Failure> {
        let pr = PullRequest::load(ctx, key)?;
        if pr.is_in_review() {
            return Ok(());
        }
        let who = Self::review_mover(ctx, &pr.kept().state)?;
        pr.start_review(ctx, who, "Review now")?;
        Ok(())
    }

    fn review_job(ctx: &Ctx, key: &str, session: &str) -> Result<String, Failure> {
        let kept = PullRequest::load(ctx, key)?.into_kept();
        if !ctx.picture(key)?.mine {
            return Err(refused(format!(
                "{key} is not your PR: its review is not private"
            )));
        }
        if kept.job.starts_with("review-") {
            Ok(kept.job)
        } else if session
            .parse()
            .ok()
            .and_then(|sid| Record::get(ctx.conn, &sid).ok().flatten())
            .is_some_and(|one| one.kind == Kind::Review)
        {
            Ok(format!("review-{session}"))
        } else {
            Err(refused(format!(
                "no review runs on {key}: it is {}",
                ctx.word(&kept.state)
            )))
        }
    }

    fn yours(ctx: &Ctx, ticket: Option<&prw_types::TicketKey>) -> String {
        let found = ticket.and_then(|ticket| Record::story_of(ctx.conn, ticket).ok().flatten());
        found.map_or_else(|| "nobody".into(), |session| session.id.to_string())
    }

    fn places(ctx: &Ctx, key: &str, rows: &[ItemRow]) -> Result<Vec<String>, Failure> {
        let mut found: Vec<String> = Vec::new();
        for row in rows
            .iter()
            .filter(|row| matches!(row.state.as_str(), "fixed_locally" | "staged"))
        {
            found.extend(
                keep::Keep::on(ctx.conn).note_get(FIXED_AT, &format!("{key}/{}", row.item))?,
            );
        }
        found.extend(
            keep::Keep::on(ctx.conn)
                .staged(key)?
                .map(|staged| staged.folder),
        );
        found.sort();
        found.dedup();
        Ok(found)
    }

    fn change_in(&self, place: &str, base: Option<&str>) -> (String, bool) {
        let at = Path::new(place);
        let text = if at.is_dir() {
            let against = base.filter(|head| !head.is_empty()).unwrap_or("HEAD");
            self.parts
                .git
                .ok_or(GitError::NoGit)
                .and_then(|git| {
                    git.diff_working(at, against)
                        .map_err(|failed| GitError::Git(said(failed)))
                })
                .unwrap_or_else(|why| format!("({why})"))
        } else {
            std::fs::read_to_string(at).unwrap_or_else(|why| format!("({place}: {why})"))
        };
        match text.char_indices().nth(READ_AT_MOST) {
            Some((end, _)) => (
                format!("{}\n(cut at {READ_AT_MOST} characters)", &text[..end]),
                true,
            ),
            None => (text, false),
        }
    }

    fn file_of(state_dir: &StateDir, session: &str) -> PathBuf {
        state_dir.join("jobs").join(session).join("findings.json")
    }

    fn hand_reads(state_dir: &StateDir, session: &str, places: &[String]) -> Result<(), Failure> {
        let id: prw_types::SessionId = session.parse()?;
        let file = state_dir.session_reads(&id);
        prw_core::safefile::SafeFile::write(&file, places.join("\n").as_bytes())
            .map_err(|why| refused(format!("{} cannot be written: {why}", file.display())))
    }

    fn append_staged(
        &self,
        ctx: &mut Ctx,
        ask: &Staged<'_>,
        said: &mut String,
    ) -> Result<(), Failure> {
        let places = Self::places(ctx, ask.key, ask.rows)?;
        if places.is_empty() {
            said.push_str("staged work: none\n");
        }
        Self::hand_reads(self.parts.state_dir, ask.session, &places)?;
        let staged = keep::Keep::on(ctx.conn).staged(ask.key)?;
        let mut whole = !ask.short
            && places.len() == 1
            && staged.as_ref().is_some_and(|staged| {
                places.first().map(String::as_str) == Some(staged.folder.as_str())
            });
        for place in places {
            let base = staged
                .as_ref()
                .filter(|staged| staged.folder == place)
                .map(|staged| {
                    staged
                        .head
                        .as_ref()
                        .map_or("", prw_types::CommitSha::as_str)
                });
            let (change, cut) = self.change_in(&place, base);
            whole &= !cut;
            let _ = writeln!(said, "staged work in {place}:\n{change}");
        }
        match self.parts.git {
            Some(git) => TreeRead::begin(ctx, git, ask.key, ask.head, whole),
            None => TreeRead::forget(ctx, ask.key),
        }
    }

    pub fn start(
        &self,
        ctx: &mut Ctx,
        key: &str,
        session: &str,
        ticket_lines: impl FnOnce(&Db, &str, &str) -> Vec<String>,
    ) -> Result<String, Failure> {
        let state_dir = self.parts.state_dir;
        Self::review_job(ctx, key, session)?;
        Runs::begin(ctx, key, session, runs::PRIVATE_FIRST)?;
        Close::pass_began(ctx, key)?;
        let picture = ctx.picture(key)?;
        let mark = TicketMark::of(ctx.conn, key)?;
        let refs_marked = RefsChange::marked(ctx.conn, key).is_some();
        let text_edited = TextPass::marked(ctx.conn, key).is_some();
        let refs_due = RefsChange::begin(
            ctx,
            state_dir,
            self.parts.git,
            key,
            session,
            picture.head_str(),
            mark.is_some() || text_edited,
        )?;
        let text_only = TextPass::begin(ctx, key, mark.is_some() || refs_marked)?;
        let short = text_only || refs_due.as_ref().is_some_and(|(only, _)| *only);
        let ticket = picture
            .ticket
            .as_ref()
            .map_or("", prw_types::TicketKey::as_str);
        TicketPrint::of(self.parts.board.clone().ok()).take(ctx, key, ticket, short)?;
        let rows = ItemRow::list(ctx, key)?;
        let earlier: Vec<&ItemRow> = rows.iter().filter(|row| row.kind == "finding").collect();
        let mut said = format!(
        "{key}: private review, nothing goes to GitHub\nhead: {}\nbase: {}\n{}ticket: {}\nfindings file: {}\nyou answer to: {}\n",
        picture.head_str(),
        picture.base,
        Standing(&picture).lines(),
        if ticket.is_empty() { "none" } else { ticket },
        Self::file_of(state_dir, session).display(),
        Self::yours(ctx, picture.ticket.as_ref()),
    );
        let pr_key: PrKey = key.parse()?;
        if !short {
            let scope = ReadScope::of_running(ctx, &picture, mark.as_ref())?;
            if let Some(watched) = pr_key
                .repo_name()
                .and_then(|name| Settings::of(state_dir).repo(&name))
            {
                for line in self.recheck_lines(
                    &watched,
                    &pr_key,
                    &picture,
                    &scope,
                    !earlier.is_empty() || mark.is_some() || refs_marked || text_edited,
                ) {
                    let _ = writeln!(said, "{line}");
                }
            }
            let again = mark.as_ref().is_some_and(|mark| mark.why == Why::Edited);
            for line in Criteria::start_lines(ctx, key, ticket, again) {
                let _ = writeln!(said, "{line}");
            }
        }
        for line in ticket_lines(ctx.conn, ticket, pr_key.repo()) {
            let _ = writeln!(said, "{line}");
        }
        if let Some(mark) = mark {
            let line = match mark.why {
                Why::Edited => CHANGED_LINE,
                Why::Decided => DECIDED_LINE,
            };
            said.push_str(&format!("{line}\n").replace("{say}", &mark.said));
        }
        if let Some((true, ref line)) = refs_due {
            let _ = writeln!(said, "{line}");
        }
        if text_only {
            said.push_str(&TextPass::start_lines(ctx, key, &earlier)?);
        } else if short {
            let _ = writeln!(
                said,
                "earlier findings: {} stay as they are; name none of them \"earlier\" or \"fixed\"",
                earlier.len()
            );
        } else if earlier.is_empty() {
            said.push_str("earlier findings: none\n");
        } else {
            said.push_str("earlier findings:\n");
            for row in earlier {
                let _ = writeln!(said, "{}", Found::line(ctx, key, row)?);
            }
        }
        said.push_str(&Found::debating_lines(ctx, key)?);
        if let Some((false, ref line)) = refs_due {
            let _ = writeln!(said, "{line}");
        }
        self.append_staged(
            ctx,
            &Staged {
                key,
                session,
                rows: &rows,
                head: picture.head_str(),
                short,
            },
            &mut said,
        )?;
        Ok(said)
    }

    pub fn end<E: std::fmt::Display>(
        &self,
        ctx: &mut Ctx,
        key: &str,
        session: &str,
        file: Option<&str>,
        ask_architect: impl FnOnce(
            &mut Db,
            &str,
            &str,
            (&[serde_json::Value], i64),
        ) -> Result<Vec<String>, E>,
    ) -> Result<String, Failure> {
        let state_dir = self.parts.state_dir;
        let job = Self::review_job(ctx, key, session)?;
        let file = file.map_or_else(|| Self::file_of(state_dir, session), PathBuf::from);
        let text = std::fs::read_to_string(&file)
            .map_err(|why| refused(format!("{} cannot be read: {why}", file.display())))?;
        let written: Written = serde_json::from_str(&text)
            .map_err(|why| refused(format!("{} does not read: {why}", file.display())))?;
        let head = ctx.picture(key)?.head_str().to_string();
        if written.head != head {
            return Err(refused(format!(
                "{key} is at {head} now, the file read {}: review the new head",
                written.head
            )));
        }
        let refs_only = RefsChange::only(ctx, key)?;
        let text_only = TextPass::only(ctx, key)?;
        let read = match (text_only, refs_only) {
            (true, _) => Read::Text,
            (false, true) => Read::References,
            (false, false) => Read::Code,
        };
        let ticket_opt = ctx.picture(key)?.ticket;
        let ticket = ticket_opt.as_ref().map_or("", prw_types::TicketKey::as_str);
        let mut found = written.findings;
        let table = match read {
            Read::Code => Criteria::next(
                ctx,
                key,
                ticket,
                &criteria::Draft {
                    acs: written.acs,
                    from: written.acs_from,
                    key: written.acs_key,
                    numbered: written.acs_numbered,
                },
                &mut found,
            )?,
            Read::References | Read::Text => None,
        };
        let mut pass = Found::keep_all(ctx, key, &job, &found, read)?;
        if read == Read::Code {
            let picture = ctx.picture(key)?;
            let mark = TicketMark::of(ctx.conn, key)?;
            let scope = ReadScope::of_running(ctx, &picture, mark.as_ref())?;
            pass.recheck = scope.is_recheck();
            pass.previous = scope.reviewed().unwrap_or_default().to_string();
            pass.keep(ctx.conn, key)?;
        }
        Self::note_tree(ctx, key, &found, read)?;
        if let Some(table) = &table {
            Criteria::keep_table(ctx, key, table)?;
        }
        let asked = ask_architect(ctx.conn, ticket, key, (&written.decisions, ctx.now));
        match asked {
        Ok(ids) if !ids.is_empty() => prw_core::log::action(&format!(
            "{key}: the review found the architecture against a decision of {ticket}: asked the architect ({})",
            ids.join(", ")
        )),
        Ok(_) => {}
        Err(why) => prw_core::log::action(&format!("{key}: no question for the architect: {why}")),
    }
        if read == Read::Code {
            let lines = ForReview { ticket }.heads_up(ctx.conn, &written.decisions);
            HeadsUp(lines).keep(ctx.conn, key)?;
        }
        PrivateHead::set(ctx.conn, key, &head)?;
        ReviewPass::of(key).settle(ctx, session, &head)?;
        if read == Read::Code || keep::Keep::on(ctx.conn).note_get(SUMMARY, key)?.is_none() {
            keep::Keep::on(ctx.conn).note_put(SUMMARY, key, &written.summary)?;
        }
        let open = ItemRow::open_findings(ctx, key)?;
        let word = if open.is_empty() {
            "nothing"
        } else {
            "findings"
        };
        PullRequest::done(ctx, key, word, &job)?;
        RefsChange::finish(ctx, state_dir, key, session, &head)?;
        TextPass::finish(ctx, key)?;
        TicketPrint::finish(ctx, key)?;
        Runs::end(
            ctx,
            key,
            &runs::Ended {
                session,
                head: &head,
                private: true,
                how: runs::How::Finished {
                    findings: open.len(),
                },
            },
        )
        .or_log("end review run");
        View::write(ctx, state_dir, self.close)?;
        Ok(format!(
            "{key}: reviewed at {head}, {} open, {} already there{}\n",
            open.len(),
            ItemRow::already_there(ctx, key)?.len(),
            Self::named(&open)
        ))
    }

    fn note_tree(ctx: &Ctx, key: &str, found: &[Found], read: Read) -> Result<(), Failure> {
        if read != Read::Code {
            return TreeRead::forget(ctx, key);
        }
        let unnamed: Vec<String> = ItemRow::list(ctx, key)?
            .into_iter()
            .filter(|row| row.kind == "finding" && row.state == "staged")
            .filter(|row| found.iter().all(|one| one.earlier != row.item))
            .map(|row| row.item)
            .collect();
        TreeRead::end(ctx, key, &unnamed)
    }

    fn named(open: &[items::ItemRow]) -> String {
        let each: Vec<String> = open
            .iter()
            .map(|row| format!("{} ({})", row.item, row.word))
            .collect();
        if each.is_empty() {
            String::new()
        } else {
            format!(": {}", each.join(", "))
        }
    }
    fn short_sha(sha: &str) -> &str {
        &sha[..sha.len().min(7)]
    }

    fn whole_line(head: &str, reviewed: Option<&str>, found: bool) -> String {
        match reviewed {
            Some(reviewed) => {
                let last = if reviewed == head {
                    "the head reviewed before".into()
                } else {
                    format!("the last review read {}", Self::short_sha(reviewed))
                };
                format!(
                    "pass: a full review: Review now at {}, {last}: review the whole PR as a first review",
                    Self::short_sha(head)
                )
            }
            None if found => "pass: a full review again: the last review's head is not kept; review the whole PR and check each earlier finding listed below".into(),
            None => "pass: a full review: the first private review of this PR".into(),
        }
    }

    pub fn recheck_lines(
        &self,
        repo: &Repo,
        pr: &PrKey,
        picture: &Picture,
        scope: &ReadScope,
        found: bool,
    ) -> Vec<String> {
        let (base, head) = (picture.base.as_str(), picture.head_str());
        let number = pr.number();
        let since = match scope {
            ReadScope::Whole { reviewed } => {
                return vec![Self::whole_line(head, reviewed.as_deref(), found)];
            }
            ReadScope::SameHead { reviewed, why } => {
                let line = match why {
                    Why::Edited => EDITED_RECHECK,
                    Why::Decided => DECIDED_RECHECK,
                };
                return vec![line.replace("{at}", Self::short_sha(reviewed))];
            }
            ReadScope::SincePush { reviewed } => reviewed,
        };
        let pass = format!("pass: a recheck since {}", Self::short_sha(since));
        let ahead = self
            .parts
            .host
            .and_then(|host| {
                host.compare(repo, pr.number(), &since.parse().ok()?, &head.parse().ok()?)
                    .ok()
            })
            .is_some_and(|status| status == "ahead" || status == "identical");
        let range = if ahead {
            format!(
            "range: `pr-watch read pr {} {number} range {since} {head}` (what changed since the last review)",
            repo.name
        )
        } else {
            format!("range: git range-diff {PAIRED} origin/{base} {since} {head} (the PR's commits at the last review against its commits now, each paired with its old self however much its patch changed: rebased or rewritten since)")
        };
        vec![pass, range]
    }
}

#[cfg(test)]
#[path = "tests/mine.rs"]
mod tests;
