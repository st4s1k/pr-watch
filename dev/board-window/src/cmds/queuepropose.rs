use super::groomrun::FOLD_BY_FEATURE;
use super::overlap;
use super::survived::Survived;
use crate::queue::checks::Checks;
use crate::queue::text::text_of;
use crate::queue::Queue;
use crate::session::cmd::SessionCmd;
use crate::session::{Opts, Settings};
use regex::Regex;
use std::fs;
use std::path::Path;
use std::sync::LazyLock;

pub const ARGS: &str = "<lane> <id>";
pub const HELP: &str = "the fold question for an item queue-add just wrote: a short session says whether it folds with queued items that name the same files.";

pub trait ProposeWorld {
    fn overlap(&mut self, id: &str) -> Vec<String>;
    fn building(&mut self, title: &str) -> bool;
    fn session(&mut self, prompt: &str) -> String;
    fn print(&mut self, line: &str);
}

struct Same {
    id: String,
    title: String,
}

fn sharing(w: &mut dyn ProposeWorld, lane: &str, id: &str) -> Vec<Same> {
    let line = Regex::new(&format!(r"^{}/(\S+) \((.*)\): ", regex::escape(lane)))
        .expect("a lane's name is plain words");
    let named: Vec<Same> = w
        .overlap(id)
        .iter()
        .filter_map(|l| {
            line.captures(l).map(|m| Same {
                id: m[1].to_string(),
                title: m[2].to_string(),
            })
        })
        .collect();
    named
        .into_iter()
        .filter(|same| !w.building(&same.title))
        .collect()
}

fn question(lane: &str, id: &str, text: &str, same: &[Same]) -> String {
    let named = same
        .iter()
        .map(|s| format!("{} ({})", s.id, s.title))
        .collect::<Vec<_>>()
        .join("; ");
    format!(
        "The new item {id} was just queued in the {lane} queue:\n\n{text}\n\nThese queued items of the same lane name the same files: \
{named}. Their files: {{DEV_HOME}}/queue/{lane}/<id>.json and {{DEV_HOME}}/queue/items/<id>.md. \
Read them, with the new item (read only; change nothing). Should the new item be folded with one or more of them into one item? \
{FOLD_BY_FEATURE} \
End with exactly one last line: `FOLD <S|M|L|XL> <id> <id>... · <the fold's title>` (the ids: the new item and the ones it \
folds with) or `ALONE`."
    )
}

pub fn propose(w: &mut dyn ProposeWorld, lane: &str, id: &str, text: &str) {
    static FOLD: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"^FOLD (S|M|L|XL) ((?:\S+ )+)· (.+)$").expect("a fixed pattern")
    });
    let same = sharing(w, lane, id);
    if same.is_empty() {
        return;
    }
    let answer = w.session(&question(lane, id, text, &same));
    let last = answer
        .lines()
        .map(|l| l.trim().trim_matches('`'))
        .rfind(|l| l.starts_with("FOLD ") || *l == "ALONE")
        .unwrap_or("");
    let Some(fold) = FOLD.captures(last) else {
        return w.print("queued alone");
    };
    let ids: Vec<&str> = fold[2].trim().split(' ').collect();
    let title_of = |i: &&str| {
        if *i == id {
            Some(Checks::title(text))
        } else {
            same.iter().find(|s| s.id == **i).map(|s| s.title.clone())
        }
    };
    let titles: Option<Vec<String>> = ids.iter().map(title_of).collect();
    match titles.filter(|_| ids.len() >= 2 && ids.contains(&id)) {
        Some(titles) => w.print(&format!(
            "Fold proposed: {} with {}. Ask the maintainer yes or no. On a yes, run: prw-dev run queuedir fold {lane} {} \"{}\" {}",
            &fold[3],
            titles.join("; "),
            &fold[1],
            &fold[3],
            ids.join(" ")
        )),
        None => w.print("queued alone"),
    }
}

struct Real<'a> {
    q: &'a Queue,
    lane: &'a str,
}

impl ProposeWorld for Real<'_> {
    fn overlap(&mut self, id: &str) -> Vec<String> {
        let said = overlap::run(&self.q.tools, &[id.to_string()]).unwrap_or_default();
        said.lines()
            .filter(|l| !l.is_empty())
            .map(String::from)
            .collect()
    }

    fn building(&mut self, title: &str) -> bool {
        self.q.is_building(self.lane, title)
    }

    fn session(&mut self, prompt: &str) -> String {
        let mut over = Opts::second_look();
        let settings = Settings {
            model: "sonnet".into(),
            effort: "low".into(),
            flows: String::new(),
        };
        let end = SessionCmd::start(
            &self.q.tools,
            &self.q.branch.repo,
            prompt,
            "queue-add",
            Opts {
                settings: Some(settings),
                over: Some(&mut over),
                ..Opts::default()
            },
        );
        if end.answer.is_empty() {
            String::new()
        } else {
            fs::read_to_string(&end.answer).unwrap_or_default()
        }
    }

    fn print(&mut self, line: &str) {
        println!("{line}");
    }
}

pub fn main(tools: &Path, args: &[String]) -> i32 {
    let (Some(lane), Some(id)) = (args.first(), args.get(1)) else {
        return 0;
    };
    let q = Queue::at(tools);
    let there = q
        .pairs
        .in_dir(lane)
        .into_iter()
        .chain(q.pairs.in_dir(&format!("later/{lane}")));
    if let Some(item) = there.into_iter().find(|i| i.id == *id) {
        let _ = Survived::of(|| {
            propose(
                &mut Real { q: &q, lane },
                lane,
                id,
                &text_of(&item, &q.pairs.md(&item)),
            );
        });
    }
    0
}
