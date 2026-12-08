use crate::cli::models::Models;
use crate::cli::providerrule::ProviderRule;
use crate::cli::providers::Providers;
use crate::cli::runson::RunsOn;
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
    pub fn plain(cli: Cli) -> Pick {
        Pick {
            cli,
            model: String::new(),
            effort: String::new(),
            why: String::new(),
        }
    }

    pub fn runs_on(&self, settings: &Settings, state_dir: &StateDir, row: &str) -> RunsOn {
        let models = Models::of(self.cli, state_dir);
        let (model, effort) = settings.model_of(self.cli, row);
        let (mut model, mut effort) = models.kept(&model, &effort);
        let default = self.cli.provider().info().default_for(row);
        if model.is_empty() {
            model = default.model.to_string();
        }
        if effort.is_empty() {
            effort = default.effort.to_string();
        }
        let base = RunsOn {
            name: model,
            effort,
        };
        models.over(base, &self.model, &self.effort)
    }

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
            return Pick::plain(default_cli);
        };
        let Some(rule_cli) = rule.provider() else {
            return Pick::plain(default_cli);
        };
        if !signed_in(rule_cli) {
            return Pick {
                why: format!(
                    "{} is signed out, running on {}",
                    rule_cli.name(),
                    default_cli.name()
                ),
                ..Pick::plain(default_cli)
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
