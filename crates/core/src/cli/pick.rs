use crate::claudenet::ClaudeNet;
use crate::cli::providerrule::ProviderRule;
use crate::cli::Cli;
use crate::config::Settings;
use crate::session::Kind;
use crate::statedir::StateDir;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pick {
    pub cli: Cli,
    pub model: String,
    pub effort: String,
    pub why: String,
}

impl Pick {
    pub fn of(settings: &Settings, repo: &str, author: &str, kind: Kind) -> Pick {
        Self::resolve(settings, repo, author, kind, &|_| true)
    }

    pub fn for_state(
        state_dir: &StateDir,
        settings: &Settings,
        repo: &str,
        author: &str,
        kind: Kind,
    ) -> Pick {
        let net = ClaudeNet::new(state_dir);
        Self::resolve(settings, repo, author, kind, &|cli| {
            net.login_state_for(cli).is_none()
        })
    }

    pub fn resolve(
        settings: &Settings,
        repo: &str,
        author: &str,
        kind: Kind,
        signed_in: &dyn Fn(Cli) -> bool,
    ) -> Pick {
        let default_cli = Cli::default_for(settings, signed_in);
        let rules = ProviderRule::list(settings);
        let best = rules
            .into_iter()
            .filter(|rule| !rule.all_any() && rule.matches(settings, repo, author, kind))
            .max_by_key(ProviderRule::specificity);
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
