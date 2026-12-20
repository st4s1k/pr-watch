use prw_core::cli::hookreply::HookReply;
use prw_core::cli::Cli;
use std::fs;
use std::path::Path;

pub const TASK_FILE: &str = "task.txt";
pub const GIVEN_FILE: &str = "task.given";

pub struct StageTask;

impl StageTask {
    pub fn reply(dir: &Path) -> String {
        let pending = dir.join(TASK_FILE);
        let given = dir.join(GIVEN_FILE);
        if fs::rename(&pending, &given).is_err() {
            return Self::empty();
        }
        let Ok(task) = fs::read_to_string(&given) else {
            return Self::empty();
        };
        if task.is_empty() {
            return Self::empty();
        }
        Cli::Agy
            .provider()
            .hook_reply(&HookReply::Prompt {
                story: "",
                task: &task,
            })
            .unwrap_or_else(Self::empty)
    }

    fn empty() -> String {
        Cli::Agy
            .provider()
            .hook_reply(&HookReply::Prompt {
                story: "",
                task: "",
            })
            .unwrap_or_else(|| "{}\n".to_string())
    }

    pub fn main(args: &[String]) -> i32 {
        let out = args
            .first()
            .map_or_else(Self::empty, |dir| Self::reply(Path::new(dir)));
        print!("{out}");
        0
    }
}
