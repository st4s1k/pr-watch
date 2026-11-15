//! The words of Settings: the switch words (`auto-fix-on`, `auto-review-off orders`, ...), `auto-review-hours`,
//! `notify-test`, `switches <repo> <pr>`, `config <key>`, `rules` and `read refs ...`. What each does is in prw-settings.
//! `auto-review-hours` and `read refs` are parsed in prw-core (`Hours`, `Refs`).

use prw_core::action::{Hours, Parsed, Refs};
use prw_core::notify;
use prw_core::prkey::PrKey;
use prw_core::statedir::StateDir;
use prw_core::wire::{refused, usage, Args, Reply};
use prw_settings::actions::Press;
use prw_settings::file::ConfigFile;
use prw_settings::permissions::Permissions;
use prw_settings::prswitches::PrSwitches;
use prw_settings::refsread::RefRead;
use prw_settings::switches::Switch;

pub struct SettingsWords<'a> {
    pub(crate) state_dir: &'a StateDir,
    pub(crate) args: &'a Args,
}

impl SettingsWords<'_> {
    /// A switch word: `<id>-on` or `<id>-off`.
    pub fn is_switch(word: &str) -> bool {
        Switch::of_word(word).is_some()
    }

    pub fn switch(&self, word: &str, rest: &[&str]) -> Reply {
        let (found, on) =
            Switch::of_word(word).ok_or_else(|| usage(format!("{word} is not a switch")))?;
        if rest.len() > 1 {
            return Err(usage(format!("{word} [<repo>]")));
        }
        Press {
            state_dir: self.state_dir,
            by: ConfigFile::by(word),
        }
        .flip(found, on, rest.first().copied())
        .map(|line| format!("{line}\n"))
        .map_err(refused)
    }

    pub fn hours(&self, said: Parsed<Hours>) -> Reply {
        Press {
            state_dir: self.state_dir,
            by: ConfigFile::by("auto-review-hours"),
        }
        .hours_said(said?)
        .map(|line| format!("{line}\n"))
        .map_err(refused)
    }

    /// `notify-on`, `notify-off` are switch words; this is the test notification.
    pub fn notify_test() -> Reply {
        notify::send(
            "PR Watch",
            "Notifications work: one for each new PR event.",
            "",
        );
        Ok("test notification sent\n".into())
    }

    pub fn pr_switches(&self, repo: &str, number: &str) -> Reply {
        let number: u64 = number
            .parse()
            .map_err(|_| usage("switches <repo> <pr> [--json]"))?;
        let shown = PrSwitches::of(self.state_dir, &PrKey::new(repo, number))
            .read()
            .map_err(refused)?;
        Ok(if self.args.json() {
            prw_core::wire::json(shown)
        } else {
            PrSwitches::lines(&shown)
        })
    }

    pub fn config(&self, key: &str) -> Reply {
        ConfigFile::of(self.state_dir).get(key).map_err(refused)
    }

    pub fn rules(&self) -> Reply {
        let rules = Permissions::rules();
        Ok(if self.args.json() {
            prw_core::wire::json(serde_json::json!({"rules": rules}))
        } else {
            rules.iter().map(|rule| format!("{rule}\n")).collect()
        })
    }

    pub fn read_refs(&self, said: Parsed<Refs>) -> Reply {
        RefRead::of(self.state_dir)
            .run(self.args.json(), said?)
            .map_err(|(code, line)| prw_core::wire::Failure { code, line })
    }
}
