use prw_action::action::{Hours, Parsed, Refs};
use prw_action::wire::Args;
use prw_settings::actions::Press;
use prw_settings::file::ConfigFile;
use prw_settings::refsread::RefRead;
use prw_types::failure::{refused, Failure, Reply};
use prw_types::statedir::StateDir;

use crate::adapters::Adapters;

pub struct SharedSettings<'a> {
    pub state_dir: &'a StateDir,
    pub adapters: &'a Adapters,
    pub args: &'a Args,
}

impl SharedSettings<'_> {
    pub fn config(&self, key: &str) -> Reply {
        ConfigFile::of(self.state_dir)
            .get(key, self.adapters.host())
            .map_err(refused)
    }

    pub fn hours(&self, said: Parsed<Hours>) -> Reply {
        Press {
            state_dir: self.state_dir,
            by: ConfigFile::by("auto-review-hours"),
        }
        .hours_said(&said?)
        .map(|line| format!("{line}\n"))
        .map_err(refused)
    }

    pub fn read_refs(&self, said: Parsed<Refs>) -> Reply {
        RefRead::of(self.state_dir, self.adapters.git())
            .with_board(Ok(self.adapters.board()))
            .with_sandboxed(RefRead::in_sandbox())
            .run(self.args.json(), &said?)
            .map_err(|(code, line)| Failure {
                code,
                line,
                store: false,
            })
    }

    pub fn writing(paths: &[&str]) -> Reply {
        prw_writing::Check::run(paths)
    }

    pub fn git_credential(&self, verb: prw_action::action::GitCredential) -> String {
        let out = prw_settings::gitcredential::GitCredential::new(self.adapters.host())
            .run(verb, std::io::stdin().lock());
        Args::write_ipc(out.as_bytes());
        String::new()
    }
}
