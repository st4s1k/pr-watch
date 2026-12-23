use super::git::Git;
use super::held::Held;
use super::queue::{ParkOutcome, ShipQueue};
use super::release::ShipRelease;
use super::short;
use super::world::Real;
use crate::cmds::queuedir;
use crate::Error;
use std::path::Path;

const USAGE: &str = "usage: prw-dev run park <sha|-> <why> [title] [app|bugs|tests|tools]";

pub struct Park;

impl Park {
    pub fn run(
        git: &dyn Git,
        queue: &dyn ShipQueue,
        release: &dyn ShipRelease,
        sha: &str,
        why: &str,
        title: &str,
    ) -> bool {
        let build = short(sha);
        let _held = Held::take(
            release,
            &format!("park of {build}"),
            &format!("pushes the park of {build}"),
        );
        Self::held(git, queue, release, sha, why, title)
    }

    fn held(
        git: &dyn Git,
        queue: &dyn ShipQueue,
        release: &dyn ShipRelease,
        sha: &str,
        why: &str,
        title: &str,
    ) -> bool {
        git.fetch();
        let built = sha != "-";
        let subject = if built {
            git.subject(sha)
        } else {
            String::new()
        };
        let names: Vec<String> = [title.to_string(), subject]
            .into_iter()
            .filter(|n| !n.is_empty())
            .collect();
        let parked = if names.is_empty() {
            ParkOutcome::NotFound
        } else {
            queue.queue_parked(&names, why, &short(sha))
        };
        let (name, slug) = match parked {
            ParkOutcome::Parked { title, slug } => (title, slug),
            ParkOutcome::Refused(refused) => {
                release.say(&format!("  park: {refused}"));
                return false;
            }
            ParkOutcome::NotFound => {
                let first: String = names
                    .first()
                    .map(|n| n.chars().take(70).collect())
                    .unwrap_or_default();
                release.say(&format!("  park: no queue item matches \"{first}\""));
                return false;
            }
        };
        if built {
            queue.mark_parked(&slug, sha);
        }
        let head = git.main_head();
        release.shipped(&head);
        release.say(&format!(
            "  parked \"{name}\": {why} (dev/queue/parked; the queue goes on)"
        ));
        true
    }

    pub fn retry_alone(w: &Real, title: &str, why: &str) -> bool {
        let start: String = title.chars().take(40).collect();
        let _held = Held::take(
            w,
            &format!("retry of {start}"),
            "puts the item back at the top",
        );
        Git::fetch(w);
        let folder = w.lane.folder.clone();
        let moved = w
            .q
            .exact(&folder, title)
            .into_iter()
            .next()
            .is_some_and(|name| {
                let went =
                    queuedir::run_on(&w.q, &["retry".to_string(), folder, name, why.to_string()]);
                went.map_err(|refused| ShipRelease::say(w, &format!("  {refused}")))
                    .is_ok()
            });
        if !moved {
            ShipRelease::say(
                w,
                &format!(
                    "  retry: no queue item matches \"{}\"",
                    title.chars().take(70).collect::<String>()
                ),
            );
            return false;
        }
        let head = Git::main_head(w);
        ShipRelease::shipped(w, &head);
        ShipRelease::say(
            w,
            &format!("  retry alone \"{title}\": {why} (top of the queue, built alone next)"),
        );
        true
    }

    fn words(tools: &Path, args: &[String], loud: bool) -> Option<(bool, String)> {
        if !(2..=4).contains(&args.len()) {
            return None;
        }
        let word = |i: usize| args.get(i).map_or("", String::as_str);
        let mut w = Real::at(tools, word(3));
        w.loud = loud;
        let parked = Self::run(&w, &w, &w, word(0), word(1), word(2));
        let lines = w.said.borrow().join("\n");
        Some((parked, lines))
    }

    pub fn main(tools: &Path, args: &[String]) -> i32 {
        if let Some((parked, _)) = Self::words(tools, args, true) {
            i32::from(!parked)
        } else {
            eprintln!("{USAGE}");
            2
        }
    }

    pub fn press(tools: &Path, args: &[String]) -> Result<String, Error> {
        match Self::words(tools, args, false) {
            Some((true, said)) => Ok(said.trim().to_string()),
            Some((false, said)) => Err(Error::Failed(said.trim().to_string())),
            None => Err(Error::Usage(USAGE.to_string())),
        }
    }
}
