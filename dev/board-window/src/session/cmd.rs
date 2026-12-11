use super::asked::Asked;
use super::flags::Flags;
use super::world::Real;
use super::{End, Opts, Session, Settings};
use std::path::Path;

pub const ARGS: &str = "<label> <folder> <end file> <prompt> [--size S|M|L|XL] [--retry] [--model M --effort E] [--plans <files>] [--before <files>] [--ends <lane id>] [--over <file>] [--item <title>] [--no-wait] [--started <file>] [--tag <tag>] [--pauses <name>]";

pub struct SessionCmd;

impl SessionCmd {
    pub fn main(tools: &Path, args: &[String]) -> i32 {
        let ([label, folder, end, prompt], Some(a)) = (
            args.get(..4).unwrap_or_default(),
            Asked::of(args.get(4..).unwrap_or_default()),
        ) else {
            eprintln!("usage: prw-dev run session {ARGS}");
            return 2;
        };
        let w = Real::at(tools, Path::new(folder), a.flags);
        let mut second = Opts::second_look();
        let mut over = || {
            let late = second();
            (!a.over.is_empty() && Path::new(&a.over).exists()) || (a.no_wait && late)
        };
        let settings = (a.model.is_some() || a.effort.is_some()).then(|| Settings {
            model: a.model.unwrap_or_default(),
            effort: a.effort.unwrap_or_default(),
            flows: String::new(),
        });
        let opts = Opts {
            size: a.size,
            retry: a.retry,
            settings,
            plans: a.plans,
            before: a.before,
            ends: a.ends,
            item: a.item,
            no_source_wait: false,
            cloud: None,
            over: Some(&mut over),
            ..Opts::default()
        };
        let ended = Session::new(&w, &w, &w, &w, &w).run(prompt, label, opts);
        match std::fs::write(end, serde_json::to_string(&ended).unwrap_or_default()) {
            Ok(()) => 0,
            Err(why) => {
                eprintln!("{end}: {why}");
                1
            }
        }
    }

    pub fn start(tools: &Path, dir: &Path, task: &str, label: &str, opts: Opts) -> End {
        Self::start_as(tools, dir, task, label, opts, Flags::default())
    }

    pub fn start_as(
        tools: &Path,
        dir: &Path,
        task: &str,
        label: &str,
        mut opts: Opts,
        flags: Flags,
    ) -> End {
        let w = Real::at(tools, dir, flags);
        let task = Self::fill_tasks(task, &mut opts, |text| w.fill(text));
        Session::new(&w, &w, &w, &w, &w).run(&task, label, opts)
    }

    fn fill_tasks(task: &str, opts: &mut Opts, mut fill: impl FnMut(&str) -> String) -> String {
        if !opts.fallback_task.is_empty() {
            opts.fallback_task = fill(&opts.fallback_task);
        }
        fill(task)
    }
}

#[cfg(test)]
#[path = "tests/cmd.rs"]
mod tests;
