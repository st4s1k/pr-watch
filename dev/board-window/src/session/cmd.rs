// `prw-dev run session <label> <folder> <end file> <prompt> [flags]`: one runner session in that folder, its end written to
// the end file as JSON (a ship starts it for its fix session and reads that file: ship/world.rs). And `prw-dev run
// settings`, the settings tool (settingsline.rs). The flags of a session:
//   --size S|M|L|XL      the item's size, for the settings' "by size"
//   --retry              on Opus, high: the one more session after a failed build or fix
//   --model M --effort E its own settings, not the lane's (queue-add's fold question)
//   --plans <files>      the plan sessions this build follows, their answer files' names with a space between
//   --before <files>     the failed builds it takes over from, the same way
//   --ends <lane id>     the runner's stop: its coming ends a wait, the session not started again
//   --over <file>        that file, once there, ends a wait too (a ship's fix session whose item ended)
//   --no-wait            a session that may not start at once is not waited for (queue-add's fold question)
//   --started <file>     gets the answer file's path at each start
//   --tag <tag>          the queue.log tag, when it is not the lane's (the watchdog's)
//   --pauses <name>      the runner whose own Pause holds it, when it is not the lane's ("": none)
use super::asked::Asked;
use super::flags::Flags;
use super::world::Real;
use super::{End, Opts, Session, Settings};
use std::path::Path;

/// The words after `session`, for the help and a wrong call
pub const ARGS: &str = "<label> <folder> <end file> <prompt> [--size S|M|L|XL] [--retry] [--model M --effort E] [--plans <files>] [--before <files>] [--ends <lane id>] [--over <file>] [--item <title>] [--no-wait] [--started <file>] [--tag <tag>] [--pauses <name>]";

/// `prw-dev run session` and the way a command starts one session in its own process
pub struct SessionCmd;

impl SessionCmd {
    /// `session <label> <folder> <end file> <prompt> [flags]`: exit 0 once its end is written, 2 for a wrong call, 1 when the end
    /// cannot be written
    pub fn main(tools: &Path, args: &[String]) -> i32 {
        let ([label, folder, end, prompt], Some(a)) = (
            args.get(..4).unwrap_or_default(),
            Asked::of(args.get(4..).unwrap_or_default()),
        ) else {
            eprintln!("usage: prw-dev run session {ARGS}");
            return 2;
        };
        let mut w = Real::at(tools, Path::new(folder), a.flags);
        let mut second = Opts::second_look();
        let mut over = || {
            let late = second(); // counted at every look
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
            over: Some(&mut over),
        };
        let ended = Session::run(&mut w, prompt, label, opts);
        match std::fs::write(end, serde_json::to_string(&ended).unwrap_or_default()) {
            Ok(()) => 0,
            Err(why) => {
                eprintln!("{end}: {why}");
                1
            }
        }
    }

    /// One session of `task` named `label` in `dir`, for a command that runs in this process (the groom, the docs sweep, queue-add's
    /// fold question): the task's folders this clone's, the lane, the lock and the name in a lock from the environment, as `main`
    /// takes them
    pub fn start(tools: &Path, dir: &Path, task: &str, label: &str, opts: Opts) -> End {
        Self::start_as(tools, dir, task, label, opts, Flags::default())
    }

    /// The same with the caller's flags: another queue.log tag than the lane's, another runner whose Pause holds it (the errors
    /// loop's triage: its own tag, and no runner's Pause)
    pub fn start_as(
        tools: &Path,
        dir: &Path,
        task: &str,
        label: &str,
        opts: Opts,
        flags: Flags,
    ) -> End {
        let mut w = Real::at(tools, dir, flags);
        let task = w.fill(task);
        Session::run(&mut w, &task, label, opts)
    }
}
