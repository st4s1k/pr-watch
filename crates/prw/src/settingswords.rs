use prw_action::action::{Hours, Parsed, Refs};
use prw_action::wire::Args;
use prw_adapters::notify::HostNotifier;
use prw_core::notifier::Notifier;
use prw_core::notify::Notice;
use prw_settings::actions::Press;
use prw_settings::file::ConfigFile;
use prw_settings::permissions::Permissions;
use prw_settings::prswitches::PrSwitches;
use prw_settings::refsread::RefRead;
use prw_settings::switches::Switch;
use prw_types::failure::{refused, usage, Reply};
use prw_types::prkey::PrKey;
use std::fmt::Write as _;

use crate::app::App;

pub struct SettingsWords<'a> {
    pub(crate) app: &'a App,
    pub(crate) args: &'a Args,
}

impl SettingsWords<'_> {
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
            state_dir: self.app.state_dir(),
            by: ConfigFile::by(word),
        }
        .flip(found, on, rest.first().copied())
        .map(|line| format!("{line}\n"))
        .map_err(refused)
    }

    pub fn hours(&self, said: Parsed<Hours>) -> Reply {
        Press {
            state_dir: self.app.state_dir(),
            by: ConfigFile::by("auto-review-hours"),
        }
        .hours_said(&said?)
        .map(|line| format!("{line}\n"))
        .map_err(refused)
    }

    pub fn notify_test() -> String {
        HostNotifier.send(
            "PR Watch",
            &Notice {
                message: "Notifications work: one for each new PR event.".into(),
                ..Default::default()
            },
        );
        "test notification sent\n".into()
    }

    pub fn pr_switches(&self, pr: &PrKey) -> Reply {
        let reads = self.app.adapters().reads_or();
        let shown = PrSwitches::of(self.app.state_dir(), pr, reads)
            .with_account(self.app.adapters().account())
            .read()
            .map_err(refused)?;
        Ok(if self.args.json() {
            prw_action::wire::json(shown)
        } else {
            PrSwitches::lines(&shown)
        })
    }

    pub fn config(&self, key: &str) -> Reply {
        ConfigFile::of(self.app.state_dir())
            .get(key)
            .map_err(refused)
    }

    pub fn rules(&self) -> String {
        let rules = Permissions::rules();
        if self.args.json() {
            prw_action::wire::json(serde_json::json!({"rules": rules}))
        } else {
            rules.iter().fold(String::new(), |mut out, rule| {
                let _ = writeln!(out, "{rule}");
                out
            })
        }
    }

    pub fn read_refs(&self, said: Parsed<Refs>) -> Reply {
        RefRead::of(self.app.state_dir(), self.app.adapters().git())
            .run(self.args.json(), &said?)
            .map_err(|(code, line)| prw_types::failure::Failure { code, line })
    }
}
