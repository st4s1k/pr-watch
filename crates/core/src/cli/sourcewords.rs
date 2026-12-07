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
        Self::resolve(settings, &|cli| net.login_state_for(cli).is_none())
    }

    pub fn resolve(settings: &Settings, signed_in: &dyn Fn(Cli) -> bool) -> Self {
        let default_cli = Cli::default_for(settings, signed_in);
        let mut has_other = false;
        let mut hover = Vec::with_capacity(Kind::STARTED.len());
        for kind in Kind::STARTED {
            let pick = Pick::resolve(settings, kind, signed_in);
            if pick.cli != default_cli {
                has_other = true;
            }
            let model = if pick.model.is_empty() {
                "default model"
            } else {
                pick.model.as_str()
            };
            hover.push(format!("{}: {}, {model}", kind.label(), pick.cli.name()));
        }
        let label = if has_other {
            format!("{} + {}", default_cli.name(), default_cli.other().name())
        } else {
            default_cli.name().to_string()
        };
        Self { label, hover }
    }
}
