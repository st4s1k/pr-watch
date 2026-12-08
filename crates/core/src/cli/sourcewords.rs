use serde::Serialize;

use crate::cli::pick::Pick;
use crate::cli::providers::Providers;
use crate::cli::Cli;
use crate::config::Settings;
use crate::session::Kind;
use prw_types::statedir::StateDir;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct SourceWords {
    pub label: String,
    pub hover: Vec<String>,
}

impl SourceWords {
    pub fn for_state(state_dir: &StateDir, settings: &Settings) -> Self {
        let net = Providers::new(state_dir);
        Self::resolve(state_dir, settings, &|cli| {
            net.login_state_for(cli).is_none()
        })
    }

    pub fn resolve(
        state_dir: &StateDir,
        settings: &Settings,
        signed_in: &dyn Fn(Cli) -> bool,
    ) -> Self {
        let default_cli = Cli::default_for(settings, signed_in);
        let mut has_other = false;
        let mut hover = Vec::with_capacity(Kind::STARTED.len());
        for kind in Kind::STARTED {
            let pick = Pick::resolve(settings, kind, signed_in);
            if pick.cli != default_cli {
                has_other = true;
            }
            let runs_on = pick.runs_on(settings, state_dir, kind.model_row());
            hover.push(Self::line(kind, pick.cli, &runs_on.name, &runs_on.effort));
        }
        let label = if has_other {
            format!("{} + {}", default_cli.name(), default_cli.other().name())
        } else {
            default_cli.name().to_string()
        };
        Self { label, hover }
    }

    pub(crate) fn line(kind: Kind, cli: Cli, model: &str, effort: &str) -> String {
        let model = if model.is_empty() {
            "default model"
        } else {
            model
        };
        let mut line = format!("{}: {}, {model}", kind.label(), cli.name());
        if !effort.is_empty() {
            line.push_str(", ");
            line.push_str(effort);
        }
        line
    }
}
