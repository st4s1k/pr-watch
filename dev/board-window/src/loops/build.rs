use super::bugslook::BugsLook;
use super::buildrun::{Next, Run};
use super::nap::Nap;
use super::passworld::{LockGate, LoopEnd, PassWorld, BETWEEN};
use super::pick::Pick;
use super::plan::Ask;
use crate::reader::settings::RunsWhere;
use crate::session::End;
use crate::ship::short;

pub trait BuildWorld: PassWorld {
    fn is_commit(&mut self, sha: &str) -> bool;
    fn off_subscription(&mut self) -> bool;
    fn lane(&self) -> String;
    fn dev(&self) -> String;
    fn on_main(&mut self, sha: &str) -> bool;
    fn dev_tree(&mut self);
    fn fetch(&mut self);
    fn main_head(&mut self) -> String;
    fn new_items(&mut self) -> Vec<String>;
    fn groom(&mut self, added: &[String]);
    fn turn(&mut self, item: &str);
    fn subjects(&mut self, from: &str, to: &str) -> Vec<String>;
    fn work_at(&mut self, sha: &str) -> Vec<Pick>;
    fn pull(&mut self);
    fn prompt(&mut self) -> String;
    fn plan_prompt(&mut self) -> String;
    fn test_rules(&mut self, base: &str) -> String;
    fn ship(&mut self, sha: &str, title: &str, past: bool);
    fn resumable(&mut self) -> Option<(String, String)>;
    fn item_text(&mut self, title: &str) -> String {
        let _ = title;
        String::new()
    }
    fn first_item(&mut self, sha: &str) -> String {
        let _ = sha;
        String::new()
    }
    fn held_behind(&mut self) -> bool;
    fn follow(&mut self, sha: &str, from: &str, title: &str) -> String;
    fn shipped(&mut self) -> String;
    fn last_shipped(&mut self) -> String;
    fn replay(&mut self, sha: &str, onto: &str, from: &str) -> String;
    fn park(&mut self, sha: &str, why: &str, title: &str) -> bool;
    fn retry_alone(&mut self, title: &str, why: &str) -> bool;
    fn part_path(&mut self, item: &str, n: u32) -> String;
    fn drop_part(&mut self, item: &str, n: u32);
    fn set_aside(&mut self, base: &str);
    fn keep(&mut self);
    fn parts(&mut self, item: &str) -> usize;
    fn claim(&mut self, item: &str) -> bool;
    fn first_lifted(&mut self) -> Option<Pick>;
    fn picture_ready(&mut self, pick: &Pick) -> bool {
        let _ = pick;
        true
    }
    fn sweep(&mut self, verb: &str);
    fn recheck(&mut self, sha: &str, tests: &[String]) -> Option<Vec<String>>;
    fn drop_item(&mut self, title: &str, why: &str);
    fn later_item(&mut self, title: &str, why: &str);
    fn bugs_queued(&mut self) -> usize;
    fn mark_bugs(&mut self, n: usize);
    fn read(&mut self, path: &str) -> String;
    fn plan_file(&mut self, slug: &str) -> String;
    fn plan_path(&mut self, slug: &str) -> String;
    fn write(&mut self, path: &str, text: &str);
    fn touched(&mut self, from: &str, to: &str, paths: &[String]) -> Option<Vec<String>>;
    fn review_prompt(&mut self) -> String;
    fn review_on(&mut self, size: &str) -> String;
    fn runs_on(&mut self) -> RunsWhere {
        RunsWhere::Mac
    }
    fn cloud_tries(&mut self, prefix: &str) -> usize {
        let _ = prefix;
        0
    }
    fn commit_here(&mut self, sha: &str) -> bool {
        let _ = sha;
        false
    }
    fn on_origin(&mut self, sha: &str) -> bool {
        let _ = sha;
        true
    }
    fn local_branches(&mut self, sha: &str) -> Vec<String> {
        let _ = sha;
        vec![]
    }
    fn push_branch(&mut self, branch: &str) -> bool {
        let _ = branch;
        true
    }
    fn cloud_prompt(&mut self) -> String {
        String::new()
    }
    fn cloud_wait(&mut self) -> f64 {
        30.0
    }
    fn cloud_compare(&mut self) -> Option<String> {
        None
    }
    fn session(&mut self, task: &str, label: &str, size: &str, item: &str, ask: &Ask) -> End;
    fn ready(&mut self) -> bool;
    fn over(&mut self) -> Option<u32> {
        None
    }
    fn leave(&mut self) {}
}

pub struct BuildLoop;

impl BuildLoop {
    pub fn run(w: &mut dyn BuildWorld, first: &str) -> LoopEnd {
        let code = w.code();
        let (mut lock, mut bugs) = (LockGate::default(), BugsLook::default());
        Nap::start_wait(w);
        let mut run = Run::new(w, first);
        run.w.dev_tree();
        if !first.is_empty() {
            run.w.say(&format!(
                "shipping {} first (the next item builds on it meanwhile)",
                short(first)
            ));
            run.w.ship(first, "", false);
        }
        loop {
            match run.pass(&mut lock, &mut bugs, &code) {
                Next::End(end) => return end,
                Next::Nap => Nap::of(run.w, BETWEEN),
                Next::Again => {}
            }
        }
    }
}
