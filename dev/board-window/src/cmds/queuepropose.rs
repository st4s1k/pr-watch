// `run-queue.sh queue-propose <lane> <id>`: the fold question for the item queue-add just wrote (queueadd.rs calls `main` in its own
// process, with the screen shared). One short Sonnet session reads the queued items of the lane that name the same files and answers
// whether the new item folds with them: the fold command is printed for the maintainer's yes (queuedir fold). The add came first: with
// no answer, a Pause or an overlap that cannot be read the item stays queued alone. Exit 0 always, also for an item that is not there.
// The twin of what runner/ts/queueadd.ts, queueaddworld.mjs and tools/queue-propose.mjs were: `propose` takes the world as a
// `ProposeWorld`; the real one is below.
use super::overlap;
use super::told::survived;
use crate::queue::checks::title;
use crate::queue::pair::{md_of, pairs_in};
use crate::queue::text::text_of;
use crate::queue::Queue;
use crate::session::cmd::start;
use crate::session::{second_look, Opts, Settings};
use regex::Regex;
use std::fs;
use std::path::Path;
use std::sync::LazyLock;

pub const ARGS: &str = "<lane> <id>";
pub const HELP: &str = "the fold question for an item queue-add just wrote: a short session says whether it folds with queued items that name the same files.";

/// What the fold question needs of the world
pub trait ProposeWorld {
    /// The lines of `run-queue.sh overlap <id>`: "<lane>/<id> (<title>): <files>"; none when it gave no answer
    fn overlap(&mut self, id: &str) -> Vec<String>;
    /// The lane builds that item now
    fn building(&mut self, title: &str) -> bool;
    /// A short session on the question; its answer's text ("" when none)
    fn session(&mut self, prompt: &str) -> String;
    fn print(&mut self, line: &str);
}

/// A queued item that shares files with the new one
struct Same {
    id: String,
    title: String,
}

/// The queued items of `lane` that share files with the new item `id`, building ones and later ones out
fn sharing(w: &mut dyn ProposeWorld, lane: &str, id: &str) -> Vec<Same> {
    let line = Regex::new(&format!(r"^{}/(\S+) \((.*)\): ", regex::escape(lane))).expect("a lane's name is plain words"); // "<lane>/<id> later (...)" is a later item: no match
    let named: Vec<Same> = w.overlap(id).iter().filter_map(|l| line.captures(l).map(|m| Same { id: m[1].to_string(), title: m[2].to_string() })).collect();
    named.into_iter().filter(|same| !w.building(&same.title)).collect()
}

/// The session's task; {TOOLS} is filled at its start
fn question(lane: &str, id: &str, text: &str, same: &[Same]) -> String {
    let named = same.iter().map(|s| format!("{} ({})", s.id, s.title)).collect::<Vec<_>>().join("; ");
    format!(
        "The new item {id} was just queued in the {lane} queue:\n\n{text}\n\nThese queued items of the same lane name the same files: \
{named}. Their files: {{TOOLS}}/queue/{lane}/<id>.json and {{TOOLS}}/queue/items/<id>.md. \
Read them, with the new item (read only; change nothing). Should the new item be folded with one or more of them into one item? \
Fold only when both change the same code (the same function, command or screen part) for the same goal, or ask the same \
thing; a file both only name is no reason. Items linked by Needs stay apart. An item is built whole in one session, up to XL. \
End with exactly one last line: `FOLD <S|M|L|XL> <id> <id>... · <the fold's title>` (the ids: the new item and the ones it \
folds with) or `ALONE`."
    )
}

/// After queue-add saved the new item `id` of `lane` (`text` its words): ask a session whether it folds with the items that share its
/// files; print the fold command for the maintainer's yes. The item stays queued alone whatever comes back
pub fn propose(w: &mut dyn ProposeWorld, lane: &str, id: &str, text: &str) {
    static FOLD: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^FOLD (S|M|L|XL) ((?:\S+ )+)· (.+)$").expect("a fixed pattern"));
    let same = sharing(w, lane, id);
    if same.is_empty() {
        return; // nothing to fold with: no session
    }
    let answer = w.session(&question(lane, id, text, &same));
    let last = answer.lines().map(|l| l.trim().trim_matches('`')).rfind(|l| l.starts_with("FOLD ") || *l == "ALONE").unwrap_or("");
    let Some(fold) = FOLD.captures(last) else { return w.print("queued alone") };
    let ids: Vec<&str> = fold[2].trim().split(' ').collect();
    let title_of = |i: &&str| if *i == id { Some(title(text)) } else { same.iter().find(|s| s.id == **i).map(|s| s.title.clone()) };
    let titles: Option<Vec<String>> = ids.iter().map(title_of).collect();
    match titles.filter(|_| ids.len() >= 2 && ids.contains(&id)) {
        Some(titles) => w.print(&format!(
            "Fold proposed: {} with {}. Ask the maintainer yes or no. On a yes, run: run-queue.sh queuedir fold {lane} {} \"{}\" {}",
            &fold[3],
            titles.join("; "),
            &fold[1],
            &fold[3],
            ids.join(" ")
        )),
        None => w.print("queued alone"),
    }
}

/// The real world of the fold question for a new item of `lane`
struct Real<'a> {
    q: &'a Queue,
    lane: &'a str,
}

impl ProposeWorld for Real<'_> {
    /// An overlap that failed: no lines, so no session
    fn overlap(&mut self, id: &str) -> Vec<String> {
        let said = overlap::run(&self.q.tools, &[id.to_string()]).unwrap_or_default();
        said.lines().filter(|l| !l.is_empty()).map(String::from).collect()
    }

    fn building(&mut self, title: &str) -> bool {
        self.q.is_building(self.lane, title)
    }

    /// A question of a few minutes, not a build: Sonnet, low. A Pause: not started, never waited for (its wait ends at the second look)
    fn session(&mut self, prompt: &str) -> String {
        let mut over = second_look();
        let settings = Settings { model: "sonnet".into(), effort: "low".into(), flows: String::new() };
        let end = start(&self.q.tools, &self.q.repo, prompt, "queue-add", Opts { settings: Some(settings), over: Some(&mut over), ..Opts::default() });
        if end.answer.is_empty() { String::new() } else { fs::read_to_string(&end.answer).unwrap_or_default() }
    }

    fn print(&mut self, line: &str) {
        println!("{line}");
    }
}

/// `queue-propose <lane> <id>`: the question for that item, when it is in the lane's queue or its later/ (a Placed-last item is there).
/// Exit 0 always
pub fn main(tools: &Path, args: &[String]) -> i32 {
    let (Some(lane), Some(id)) = (args.first(), args.get(1)) else { return 0 };
    let q = Queue::at(tools);
    let there = pairs_in(&q.root, lane).into_iter().chain(pairs_in(&q.root, &format!("later/{lane}")));
    if let Some(item) = there.into_iter().find(|i| i.id == *id) {
        // a question that broke leaves the add as it is: saved, and queue-add's own exit status
        let _ = survived(|| propose(&mut Real { q: &q, lane }, lane, id, &text_of(&item, &md_of(&q.root, &item))));
    }
    0
}
