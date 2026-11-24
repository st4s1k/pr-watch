//! The state of a ticket's PRs, one line each, in the ticket's folder (`prs-status.txt`) for its session's status
//! line and the lines under its messages (sessions' `story`). Written at each check for each ticket whose session
//! runs, from the pictures the check kept, no Claude turn: "#107 check red", "#108 2 findings", "#110 waits on #109",
//! "#111 checks running", "#112 nothing open", "#113 merged" (a PR the last file listed that is open no more).
use std::collections::HashMap;
use std::path::{Path, PathBuf};

use prw_core::check::Round;
use prw_core::paths;
use prw_pr::engine::Ctx;
use prw_pr::items::ItemRow;
use prw_pr::picture::Picture;

use crate::prs::Pr;

/// One PR's line: its open things joined by " · ", else "nothing open". `open` maps the open PRs' branches to their
/// numbers (a PR on another's branch waits on it). `private` is how many findings the PR's private review holds open
/// (what self-end names): the count of findings is the larger of that and the threads you started, never the sum (a
/// finding posted as a thread is both).
fn line(number: &str, picture: &Picture, private: u32, open: &HashMap<String, String>) -> String {
    let found = picture.findings.max(private);
    let waiting = open
        .get(&picture.base)
        .filter(|_| picture.base != picture.branch);
    let parts = [
        match (picture.checks.failing, picture.checks.pending) {
            (0, 0) => String::new(),
            (0, _) => "checks running".into(),
            _ => "check red".into(),
        },
        match found {
            0 => String::new(),
            1 => "1 finding".into(),
            many => format!("{many} findings"),
        },
        waiting.map_or_else(String::new, |number| format!("waits on #{number}")),
    ];
    let said: Vec<&str> = parts
        .iter()
        .filter(|part| !part.is_empty())
        .map(String::as_str)
        .collect();
    format!(
        "#{number} {}",
        if said.is_empty() {
            "nothing open".into()
        } else {
            said.join(" · ")
        }
    )
}

/// The `prs-status.txt` of one ticket.
pub struct StoryLine {
    path: PathBuf,
}

impl StoryLine {
    /// The numbers the last file listed, in its order.
    fn before(&self) -> Vec<String> {
        std::fs::read_to_string(&self.path)
            .unwrap_or_default()
            .lines()
            .filter_map(|text| text.strip_prefix('#')?.split(' ').next().map(String::from))
            .collect()
    }

    /// The file of each ticket whose session runs and that has an open PR of yours; a PR the last file listed that is not
    /// open now reads "merged", "closed" (closed without a merge) or "unknown" (no longer known).
    pub(crate) fn write(round: &mut Round) {
        let ctx = Ctx::of(round);
        let (state_dir, conn) = (ctx.state_dir, &*ctx.conn);
        let all = Pr::by_ticket(conn);
        let mut running: Vec<String> = prw_sessions::record::Record::live(conn)
            .unwrap_or_default()
            .into_iter()
            .filter(|one| one.kind != prw_core::session::Kind::Chat)
            .map(|one| paths::ticket_of(&one.key).to_string())
            .filter(|key| !key.is_empty())
            .collect();
        running.sort();
        running.dedup();
        for ticket in running {
            let story = Self {
                path: prw_sessions::story::StoryLine::of(state_dir).file(&ticket),
            };
            let found: Vec<(&Pr, Picture)> = all
                .get(&ticket)
                .into_iter()
                .flatten()
                .filter(|pr| pr.open())
                .filter_map(|pr| Some((pr, pr.picture(conn)?)))
                .collect();
            let open: HashMap<String, String> = found
                .iter()
                .map(|(pr, picture)| (picture.branch.clone(), pr.number.clone()))
                .collect();
            let mut lines: Vec<String> = found
                .iter()
                .map(|(pr, picture)| {
                    let private =
                        ItemRow::open_findings(&ctx, &pr.key()).map_or(0, |rows| rows.len() as u32);
                    line(&pr.number, picture, private, &open)
                })
                .collect();
            let shown: Vec<&str> = found.iter().map(|(pr, _)| pr.number.as_str()).collect();
            lines.extend(
                story
                    .before()
                    .into_iter()
                    .filter(|number| !shown.contains(&number.as_str()))
                    .map(|number| {
                        let word = match all
                            .get(&ticket)
                            .into_iter()
                            .flatten()
                            .find(|pr| pr.number == number)
                        {
                            Some(pr) if pr.merged => "merged",
                            Some(_) => "closed",
                            None => "unknown",
                        };
                        format!("#{number} {word}")
                    }),
            );
            if !lines.is_empty() {
                // a fix session of the ticket works in its PR's folder: the ticket's own folder may not exist yet
                let path = &story.path;
                let _ = std::fs::create_dir_all(path.parent().unwrap_or(Path::new(".")));
                let _ = std::fs::write(path, lines.join("\n") + "\n");
            }
        }
    }
}
