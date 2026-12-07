use crate::cli::providerrule::ProviderRule;
use crate::cli::providers::Providers;
use crate::cli::Cli;
use crate::config::Settings;
use crate::session::Kind;
use prw_types::statedir::StateDir;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pick {
    pub cli: Cli,
    pub model: String,
    pub effort: String,
    pub why: String,
}

impl Pick {
    pub fn of(settings: &Settings, kind: Kind) -> Pick {
        Self::resolve(settings, kind, &|_| true)
    }

    pub fn for_state(state_dir: &StateDir, settings: &Settings, kind: Kind) -> Pick {
        let net = Providers::new(state_dir);
        Self::resolve(settings, kind, &|cli| net.login_state_for(cli).is_none())
    }

    pub fn resolve(settings: &Settings, kind: Kind, signed_in: &dyn Fn(Cli) -> bool) -> Pick {
        let default_cli = Cli::default_for(settings, signed_in);
        let rules = ProviderRule::list(settings);
        let best = rules.into_iter().find(|rule| rule.matches(kind));
        let Some(rule) = best else {
            return Pick {
                cli: default_cli,
                model: String::new(),
                effort: String::new(),
                why: String::new(),
            };
        };
        let Some(rule_cli) = rule.provider() else {
            return Pick {
                cli: default_cli,
                model: String::new(),
                effort: String::new(),
                why: String::new(),
            };
        };
        if !signed_in(rule_cli) {
            return Pick {
                cli: default_cli,
                model: String::new(),
                effort: String::new(),
                why: format!(
                    "{} is signed out, running on {}",
                    rule_cli.name(),
                    default_cli.name()
                ),
            };
        }
        Pick {
            cli: rule_cli,
            model: rule.model.clone(),
            effort: rule.effort.clone(),
            why: rule.why(rule_cli),
        }
    }
}
