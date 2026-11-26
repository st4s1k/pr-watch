use super::held::Held;
use super::world::Real;
use super::{short, World};
use crate::cmds::queuedir;
use crate::Error;
use std::path::Path;

const USAGE: &str = "usage: prw-dev run park <sha|-> <why> [title] [app|bugs|tests|tools]";

pub struct Park;

impl Park {
    pub fn run(w: &mut dyn World, sha: &str, why: &str, title: &str) -> bool {
        let build = short(sha);
        let held = Held::take(
            w,
            &format!("park of {build}"),
            &format!("pushes the park of {build}"),
        );
        Self::held(&mut *held.0, sha, why, title)
    }

    fn held(w: &mut dyn World, sha: &str, why: &str, title: &str) -> bool {
        w.fetch();
        let built = sha != "-";
        let subject = if built { w.subject(sha) } else { String::new() };
        let names: Vec<String> = [title.to_string(), subject]
            .into_iter()
            .filter(|n| !n.is_empty())
            .collect();
        let parked = if names.is_empty() {
            None
        } else {
            w.queue_parked(&names, why, &short(sha))
        };
        let Some((name, slug)) = parked else {
            let first: String = names
                .first()
                .map(|n| n.chars().take(70).collect())
                .unwrap_or_default();
            w.say(&format!("  park: no queue item matches \"{first}\""));
            return false;
        };
        if built {
            w.mark_parked(&slug, sha);
        }
        let head = w.main_head();
        w.shipped(&head);
        w.say(&format!(
            "  parked \"{name}\": {why} (dev/queue/parked; the queue goes on)"
        ));
        true
    }

    pub fn retry_alone(w: &mut Real, title: &str, why: &str) -> bool {
        let start: String = title.chars().take(40).collect();
        let held = Held::take(
            w,
            &format!("retry of {start}"),
            "puts the item back at the top",
        );
        let w = &mut *held.0;
        w.fetch();
        let folder = w.lane.folder.clone();
        let moved = w
            .q
            .exact(&folder, title)
            .into_iter()
            .next()
            .is_some_and(|name| {
                let went =
                    queuedir::run_on(&w.q, &["retry".to_string(), folder, name, why.to_string()]);
                went.map_err(|refused| w.say(&format!("  {refused}")))
                    .is_ok()
            });
        if !moved {
            w.say(&format!(
                "  retry: no queue item matches \"{}\"",
                title.chars().take(70).collect::<String>()
            ));
            return false;
        }
        let head = w.main_head();
        w.shipped(&head);
        w.say(&format!(
            "  retry alone \"{title}\": {why} (top of the queue, built alone next)"
        ));
        true
    }

    fn words(tools: &Path, args: &[String], loud: bool) -> Option<(bool, String)> {
        if !(2..=4).contains(&args.len()) {
            return None;
        }
        let word = |i: usize| args.get(i).map(String::as_str).unwrap_or("");
        let mut w = Real::at(tools, word(3));
        w.loud = loud;
        let parked = Self::run(&mut w, word(0), word(1), word(2));
        Some((parked, w.said.join("\n")))
    }

    pub fn main(tools: &Path, args: &[String]) -> i32 {
        match Self::words(tools, args, true) {
            Some((parked, _)) => i32::from(!parked),
            None => {
                eprintln!("{USAGE}");
                2
            }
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
