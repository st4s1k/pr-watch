//! The private review of your own PR: nothing of it goes to GitHub. Review now moves the PR In review, the pass starts
//! like any other, and the session runs `prw review self-start` (the head, the earlier findings and the staged work it
//! reads) and `prw review self-end` (its findings file becomes items of the PR, and its done moves the PR on).
use prw_core::config::Settings;
use prw_core::prkey::PrKey;
use prw_core::settings::Repo;
use prw_core::statedir::StateDir;
use std::path::{Path, PathBuf};

use prw_core::git::Git;
use prw_core::github::Github;
use prw_core::keep;
use prw_core::session::Kind;
use prw_core::store::Connection;
use prw_core::table::Who;
use prw_core::wire::{refused, Failure};
use prw_pr::engine::{Ctx, PRIVATE};
use prw_pr::event::PrEvent;
use prw_pr::items::{self, ItemRow, FIXED_AT, SUMMARY};
use prw_pr::pr::Pr;
use prw_pr::request::PullRequest;
use prw_sessions::record::Record;
use serde::Deserialize;

use crate::closes::Close;
use crate::criteria::Criteria;
use crate::findings::{Found, Read};
use crate::pass::ReviewPass;
use crate::refschange::RefsChange;
use crate::runs::Runs;
use crate::standing::Standing;
use crate::start::Start;
use crate::textpass::TextPass;
use crate::ticketprint::{Decided, TicketPrint};
use crate::view::View;
use crate::{criteria, runs};
use prw_push::treeread::TreeRead;

/// What a recheck is told when the ticket changed since the last review.
const CHANGED_LINE: &str = "ticket: changed since the last review ({say}): read it and its parent again first; write \"acs\" again from the new text";
const DECIDED_LINE: &str = "decisions: changed since the last review ({say}): the ticket's text is the same; read the decisions above first";

/// `git range-diff` pairs each commit with its old self, however much its patch changed.
const PAIRED: &str = "--creation-factor=100";
/// How much of one staged change the review reads.
const READ_AT_MOST: usize = 20_000;

#[derive(Deserialize)]
struct Written {
    head: String,
    #[serde(default)]
    summary: String,
    #[serde(default)]
    findings: Vec<Found>,
    /// The ticket's criteria, one by one (`criteria`): the rows, the heading the ticket gives them, the ticket they are
    /// in and whether it numbers them.
    #[serde(default)]
    acs: Option<Vec<criteria::Row>>,
    #[serde(default)]
    acs_from: Option<String>,
    #[serde(default)]
    acs_key: String,
    #[serde(default)]
    acs_numbered: bool,
    /// Its verdict on each decision of the story: {id, verdict (agree, doc lag or against), says, link}.
    #[serde(default)]
    decisions: Vec<serde_json::Value>,
}

/// The private review of your own PR.
pub struct PrivateReview;

impl PrivateReview {
    /// The first words of a private review's prompt, after the skill's.
    pub fn first_words(repo: &str, gh_repo: &str, number: &str) -> String {
        format!(
        "This PR is yours: its review is private and nothing goes to GitHub. Start with `prw review self-start {repo} {number}`, \
         write the findings file it names, then end with `prw review self-end {repo} {number}`. \
         {} \
         The PR's diff is read 400 lines at a time: \
         `prw read pr {repo} {number}` shows the first, and its cut line names the next, `prw read pr {repo} {number} diff <line>`.",
        Start::not_a_checkout(repo, gh_repo, number)
    )
    }

    /// Review now on your own PR: the PR can be In review, or why it cannot be (another owner holds it). Moves nothing:
    /// the move waits for the review's start (`take_for_review`).
    pub fn can_review(ctx: &Ctx, key: &str) -> Result<(), Failure> {
        let pr = PullRequest::load(ctx, key)?;
        if pr.is_in_review() {
            return Ok(());
        }
        Self::review_mover(ctx, &pr.kept().state).map(|_| ())
    }

    /// Who moves the PR In review from `state`, or why nobody may.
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

    /// The private review of your own PR starts: the PR is In review.
    pub fn take_for_review(ctx: &mut Ctx, key: &str) -> Result<(), Failure> {
        let pr = PullRequest::load(ctx, key)?;
        if pr.is_in_review() {
            return Ok(());
        }
        let who = Self::review_mover(ctx, &pr.kept().state)?;
        pr.start_review(ctx, who, "Review now")?;
        Ok(())
    }

    /// The job of the review you run: the PR's own while In review, else the session's (a check moved the PR on while it ran).
    fn review_job(ctx: &Ctx, key: &str, session: &str) -> Result<String, Failure> {
        let kept = PullRequest::load(ctx, key)?.into_kept();
        if !ctx.picture(key)?.mine {
            return Err(refused(format!(
                "{key} is not your PR: its review is not private"
            )));
        }
        if kept.job.starts_with("review-") {
            Ok(kept.job)
        } else if Record::get(ctx.conn, session)
            .ok()
            .flatten()
            .is_some_and(|one| one.kind == Kind::Review)
        {
            // a job id starts with its kind (`done` reads it); a session's name no longer does
            Ok(format!("review-{session}"))
        } else {
            Err(refused(format!(
                "no review runs on {key}: it is {}",
                ctx.word(&kept.state)
            )))
        }
    }

    /// The session you answer to: the ticket's plan or build session that runs.
    fn yours(ctx: &Ctx, ticket: &str) -> String {
        let found = Record::story_of(ctx.conn, ticket).ok().flatten();
        found.map_or_else(|| "nobody".into(), |session| session.id)
    }

    /// Where the staged fixes of the PR are: the places its fix items name, and the worktree they were staged in.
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

    fn change_in(place: &str) -> (String, bool) {
        let at = Path::new(place);
        let text = if at.is_dir() {
            Git::find()
                .and_then(|git| {
                    git.run(at, &["diff", "HEAD"])
                        .map_err(|failed| prw_core::GitError::Git(prw_core::git::said(failed)))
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

    /// Where the session writes its findings.
    fn file_of(state_dir: &StateDir, session: &str) -> PathBuf {
        state_dir.join("jobs").join(session).join("findings.json")
    }

    /// `prw review self-start`: what the review needs, one fact a line, and the staged work it reads. `ticket_lines` gives
    /// the lines of a ticket for a PR in a repo: the review's parent hands it over, as the tickets own those words.
    pub fn start(
        ctx: &mut Ctx,
        state_dir: &StateDir,
        key: &str,
        session: &str,
        ticket_lines: impl FnOnce(&Connection, &str, &str) -> Vec<String>,
    ) -> Result<String, Failure> {
        Self::review_job(ctx, key, session)?;
        Runs::begin(ctx, key, session, runs::PRIVATE_FIRST)?;
        Close::pass_began(ctx, key)?;
        let picture = ctx.picture(key)?;
        let changed = TicketPrint::marked(ctx.conn, key);
        let decided_at = Decided::at(ctx.conn, key);
        let refs_marked = RefsChange::marked(ctx.conn, key).is_some();
        let text_edited = TextPass::marked(ctx.conn, key).is_some();
        let refs_due = RefsChange::begin(
            ctx,
            state_dir,
            key,
            session,
            &picture.head,
            changed.is_some() || text_edited,
        )?;
        let text_only = TextPass::begin(ctx, key, changed.is_some() || refs_marked)?;
        let short = text_only || refs_due.as_ref().is_some_and(|(only, _)| *only);
        if !short {
            TicketPrint::take(ctx, state_dir, key, &picture.ticket)?;
        }
        let rows = ItemRow::list(ctx, key)?;
        let earlier: Vec<&ItemRow> = rows.iter().filter(|row| row.kind == "finding").collect();
        let mut said = format!(
        "{key}: private review, nothing goes to GitHub\nhead: {}\nbase: {}\n{}ticket: {}\nfindings file: {}\nyou answer to: {}\n",
        picture.head,
        picture.base,
        Standing(&picture).lines(),
        if picture.ticket.is_empty() { "none" } else { &picture.ticket },
        Self::file_of(state_dir, session).display(),
        Self::yours(ctx, &picture.ticket),
    );
        let pr_key: PrKey = key.parse()?;
        if !short {
            // a mark took the reviewed head away; a change of the decisions alone kept it, and keeps the criteria
            let since = if picture.private_head.is_empty() {
                decided_at.as_deref().unwrap_or_default()
            } else {
                &picture.private_head
            };
            if let Some(watched) = Settings::of(state_dir).repo(pr_key.repo()) {
                for line in PrivateReview::recheck_lines(
                    &watched,
                    &pr_key,
                    &picture.base,
                    since,
                    &picture.head,
                    decided_at.is_some(),
                    !earlier.is_empty() || changed.is_some() || refs_marked || text_edited,
                ) {
                    said.push_str(&format!("{line}\n"));
                }
            }
            let again = changed.is_some() && decided_at.is_none();
            for line in Criteria::start_lines(ctx, key, &picture.ticket, again) {
                said.push_str(&format!("{line}\n"));
            }
        }
        for line in ticket_lines(ctx.conn, &picture.ticket, pr_key.repo()) {
            said.push_str(&format!("{line}\n"));
        }
        if let Some(say) = changed {
            let line = if decided_at.is_some() {
                DECIDED_LINE
            } else {
                CHANGED_LINE
            };
            said.push_str(&format!("{line}\n").replace("{say}", &say));
        }
        if let Some((true, ref line)) = refs_due {
            said.push_str(&format!("{line}\n"));
        }
        if text_only {
            said.push_str(&TextPass::start_lines(ctx, key, &earlier)?);
        } else if short {
            said.push_str(&format!(
            "earlier findings: {} stay as they are; name none of them \"earlier\" or \"fixed\"\n",
            earlier.len()
        ));
        } else if earlier.is_empty() {
            said.push_str("earlier findings: none\n");
        } else {
            said.push_str("earlier findings:\n");
            for row in earlier {
                said.push_str(&format!("{}\n", Found::line(ctx, key, row)?));
            }
        }
        said.push_str(&Found::debating_lines(ctx, key)?);
        if let Some((false, ref line)) = refs_due {
            said.push_str(&format!("{line}\n"));
        }
        let places = Self::places(ctx, key, &rows)?;
        if places.is_empty() {
            said.push_str("staged work: none\n");
        }
        let staged_at = keep::Keep::on(ctx.conn)
            .staged(key)?
            .map(|staged| staged.folder);
        let mut whole = !short && places.len() == 1 && staged_at.as_ref() == places.first();
        for place in places {
            let (change, cut) = Self::change_in(&place);
            whole &= !cut;
            said.push_str(&format!("staged work in {place}:\n{change}\n"));
        }
        match Git::find() {
            Ok(git) => TreeRead::begin(ctx, &git, key, &picture.head, whole)?,
            Err(_) => TreeRead::forget(ctx, key)?,
        }
        Ok(said)
    }

    /// `prw review self-end`: the findings file read into items, the head marked read, the job done. `ask_architect` asks
    /// the architect on a ticket about the verdicts of the review of a PR, and answers the ids asked: the review's parent
    /// hands it over, as the tickets own their questions.
    pub fn end<E: std::fmt::Display>(
        ctx: &mut Ctx,
        state_dir: &StateDir,
        key: &str,
        session: &str,
        file: Option<&str>,
        ask_architect: impl FnOnce(
            &mut Connection,
            &str,
            &str,
            (&[serde_json::Value], i64),
        ) -> Result<Vec<String>, E>,
    ) -> Result<String, Failure> {
        let job = Self::review_job(ctx, key, session)?;
        let file = file.map_or_else(|| Self::file_of(state_dir, session), PathBuf::from);
        let text = std::fs::read_to_string(&file)
            .map_err(|why| refused(format!("{} cannot be read: {why}", file.display())))?;
        let written: Written = serde_json::from_str(&text)
            .map_err(|why| refused(format!("{} does not read: {why}", file.display())))?;
        let head = ctx.picture(key)?.head;
        if written.head != head {
            return Err(refused(format!(
                "{key} is at {head} now, the file read {}: review the new head",
                written.head
            )));
        }
        let refs_only = RefsChange::finish(ctx, state_dir, key, session, &head)?;
        let text_only = TextPass::only(ctx, key)?;
        let read = match (text_only, refs_only) {
            (true, _) => Read::Text,
            (false, true) => Read::References,
            (false, false) => Read::Code,
        };
        let ticket = ctx.picture(key)?.ticket;
        let mut found = written.findings;
        let table = match read {
            Read::Code => Criteria::next(
                ctx,
                key,
                &ticket,
                criteria::Draft {
                    acs: written.acs,
                    from: written.acs_from,
                    key: written.acs_key,
                    numbered: written.acs_numbered,
                },
                &mut found,
            )?,
            Read::References | Read::Text => None,
        };
        Found::keep_all(ctx, key, &job, &found, read)?;
        Self::note_tree(ctx, key, &found, read)?;
        if let Some(table) = &table {
            Criteria::keep_table(ctx, key, table)?;
        }
        TextPass::finish(ctx, key)?;
        let asked = ask_architect(ctx.conn, &ticket, key, (&written.decisions, ctx.now));
        match asked {
        Ok(ids) if !ids.is_empty() => prw_core::log::action(&format!(
            "{key}: the review found the architecture against a decision of {ticket}: asked the architect ({})",
            ids.join(", ")
        )),
        Ok(_) => {}
        Err(why) => prw_core::log::action(&format!("{key}: no question for the architect: {why}")),
    }
        keep::Keep::on(ctx.conn).note_put(PRIVATE, key, &head)?;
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
        let how = runs::How::Finished {
            findings: open.len(),
        };
        let _ = Runs::end(
            ctx,
            key,
            &runs::Ended {
                session,
                head: &head,
                private: true,
                how,
            },
        );
        View::write(ctx, state_dir)?; // after the done: the cards read the pass as ended
        Ok(format!(
            "{key}: reviewed at {head}, {} open finding(s){}\n",
            open.len(),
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

    /// The findings still open, each with its state, as the end line names them: ": f1 (Agreed), f2 (Open)".
    fn named(open: &[items::ItemRow]) -> String {
        let each: Vec<String> = open
            .iter()
            .map(|row| format!("{} ({})", row.item, row.word))
            .collect();
        match each.is_empty() {
            true => String::new(),
            false => format!(": {}", each.join(", ")),
        }
    }
    fn short_sha(sha: &str) -> &str {
        &sha[..sha.len().min(7)]
    }

    /// What a private pass is, in the lines `self-start` prints: the first review of the PR, a full review again
    /// (Review now at a head reviewed before, or no head kept while a review was done here), or a recheck since the head the last review read, with the range to read.
    /// A recheck reads that range and the code it calls and that calls it, checks each earlier finding, and raises a new
    /// one outside the range only for a real defect. A recheck at the head reviewed before has no range: the story's
    /// decisions changed, the code did not.
    ///
    /// Why (the maintainer, 2026-10-10): after a fix the private review always found something else, because each push
    /// got a fresh full review that looked at what the last one did not.
    ///
    /// The `pass:` line, and a recheck's `range:` line. `since`: the head the last private review read (none: the PR was
    /// never reviewed here); `head`: the head now; `base`: the PR's base branch; `decided`: the story's decisions changed
    /// since that review; `found`: a review was done here (earlier findings stand, or a mark took its head away).
    pub fn recheck_lines(
        repo: &Repo,
        pr: &PrKey,
        base: &str,
        since: &str,
        head: &str,
        decided: bool,
        found: bool,
    ) -> Vec<String> {
        let number = pr.number();
        if since.is_empty() && found {
            return vec!["pass: a full review again: the last review's head is not kept; review the whole PR and check each earlier finding listed below".into()];
        }
        if since.is_empty() {
            return vec!["pass: a full review: the first private review of this PR".into()];
        }
        if since == head && decided {
            return vec![format!(
            "pass: a recheck at {}, the head reviewed before: the code is the same, the story's decisions changed: check each criterion and each earlier finding against them; a new finding only where the code goes against a decision, or for a real defect",
            Self::short_sha(since)
        )];
        }
        if since == head {
            return vec![format!(
            "pass: a full review: Review now at {}, the head reviewed before: review the whole PR as a first review",
            Self::short_sha(since)
        )];
        }
        let pass = format!("pass: a recheck since {}", Self::short_sha(since));
        let ahead = Github::find()
            .and_then(|github| github.pr(repo, pr.number()).compare(since, head))
            .is_ok_and(|status| status == "ahead" || status == "identical");
        let range = if ahead {
            format!(
            "range: `prw read pr {} {number} range {since} {head}` (what changed since the last review)",
            repo.name
        )
        } else {
            format!("range: git range-diff {PAIRED} origin/{base} {since} {head} (the PR's commits at the last review against its commits now, each paired with its old self however much its patch changed: rebased or rewritten since; a bad revision: git fetch origin first)")
        };
        vec![pass, range]
    }
}
