use crate::cli::models::Models;
use crate::cli::providerrule::ProviderRule;
use crate::cli::providers::Providers;
use crate::cli::runson::RunsOn;
use crate::cli::standing::Standing;
use crate::cli::Cli;
use crate::config::Settings;
use crate::session::Kind;
use prw_types::statedir::StateDir;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pick {
    pub cli: Cli,
    pub model: String,
    pub effort: String,
    pub executor: String,
    pub why: String,
}

impl Pick {
    pub fn plain(cli: Cli) -> Pick {
        Pick {
            cli,
            model: String::new(),
            effort: String::new(),
            executor: String::new(),
            why: String::new(),
        }
    }

    pub fn runs_on(&self, settings: &Settings, state_dir: &StateDir, row: &str) -> RunsOn {
        let models = Models::of(self.cli, state_dir);
        let saved = settings.model_of(self.cli, row);
        let (mut model, mut effort) = models.kept(&saved.name, &saved.effort);
        let default = self.cli.provider().info().default_for(row);
        if model.is_empty() {
            model = default.model.to_string();
        }
        if effort.is_empty() {
            effort = default.effort.to_string();
        }
        let executor = models.kept_executor(&model, &saved.executor);
        let base = RunsOn {
            name: model,
            effort,
            executor,
        };
        models.over(base, &self.model, &self.effort, &self.executor)
    }

    pub fn of(settings: &Settings, kind: Kind) -> Pick {
        Self::resolve(settings, kind, &|_| Standing::In)
    }

    pub fn for_state(state_dir: &StateDir, settings: &Settings, kind: Kind) -> Pick {
        let net = Providers::new(state_dir);
        Self::resolve(settings, kind, &|cli| net.standing_for(cli))
    }

    pub fn resolve(settings: &Settings, kind: Kind, standing: &dyn Fn(Cli) -> Standing) -> Pick {
        let default_cli = Cli::default_for(settings, standing);
        let rules = ProviderRule::list(settings);
        let best = rules.into_iter().find(|rule| rule.matches(kind));
        let Some(rule) = best else {
            return Pick::plain(default_cli);
        };
        let Some(rule_cli) = rule.provider() else {
            return Pick::plain(default_cli);
        };
        if standing(rule_cli).is_out() {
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
            executor: rule.executor.clone(),
            why: rule.why(rule_cli),
        }
    }
}
