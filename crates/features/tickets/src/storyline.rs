use std::collections::HashMap;
use std::path::PathBuf;

use prw_core::log::OrLog;
use prw_pr::engine::Ctx;
use prw_pr::items::ItemRow;
use prw_pr::picture::Picture;
use prw_store::check::Round;
use prw_types::prkey::PrNumber;

use crate::prs::Pr;

fn line(
    number: PrNumber,
    picture: &Picture,
    private: u32,
    open: &HashMap<String, PrNumber>,
) -> String {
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

pub struct StoryLine {
    path: PathBuf,
}

impl StoryLine {
    fn before(&self) -> Vec<String> {
        std::fs::read_to_string(&self.path)
            .unwrap_or_default()
            .lines()
            .filter_map(|text| text.strip_prefix('#')?.split(' ').next().map(String::from))
            .collect()
    }

    pub fn write(round: &mut Round) {
        prw_store::store::Db::read_step_in(round, |round| round.conn, Self::write_in);
    }

    fn write_in(round: &mut Round) {
        let ctx = Ctx::of(round);
        let (state_dir, conn) = (ctx.state_dir, &*ctx.conn);
        let all = Pr::by_ticket(conn);
        let mut running: Vec<String> = prw_sessions::record::Record::live(conn)
            .unwrap_or_default()
            .into_iter()
            .filter(|one| one.kind != prw_core::session::Kind::Chat)
            .filter_map(|one| one.key.ticket().map(ToString::to_string))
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
            let open: HashMap<String, PrNumber> = found
                .iter()
                .map(|(pr, picture)| (picture.branch.clone(), pr.number))
                .collect();
            let mut lines: Vec<String> = found
                .iter()
                .map(|(pr, picture)| {
                    let private = ItemRow::open_findings(&ctx, &pr.key())
                        .map_or(0, |rows| u32::try_from(rows.len()).unwrap_or(u32::MAX));
                    line(pr.number, picture, private, &open)
                })
                .collect();
            let shown: Vec<String> = found.iter().map(|(pr, _)| pr.number.to_string()).collect();
            lines.extend(
                story
                    .before()
                    .into_iter()
                    .filter(|number| !shown.contains(number))
                    .map(|number| {
                        let parsed = number.parse::<PrNumber>().ok();
                        let word = match parsed.and_then(|n| {
                            all.get(&ticket)
                                .into_iter()
                                .flatten()
                                .find(|pr| pr.number == n)
                        }) {
                            Some(pr) if pr.merged => "merged",
                            Some(_) => "closed",
                            None => "unknown",
                        };
                        format!("#{number} {word}")
                    }),
            );
            if !lines.is_empty() {
                let path = &story.path;
                prw_core::safefile::SafeFile::write(path, (lines.join("\n") + "\n").as_bytes())
                    .or_log("storyline");
            }
        }
    }
}
