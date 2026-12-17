use std::path::Path;
use std::process::ExitCode;

use prw_action::action::Word;
use prw_core::cli::Cli;

use crate::adapters::Adapters;
use crate::places::Places;

pub struct Front;

impl Front {
    pub fn early(raw: &[String]) -> Option<ExitCode> {
        let rest = raw.get(1..).unwrap_or_default();
        let first = raw.first().and_then(|word| Word::parse(word));
        if first == Some(Word::Libfile) {
            return Some(prw_libfile::run(rest));
        }
        if first == Some(Word::Guard) {
            match rest {
                [flag, word, limits] if flag == "--cli" => {
                    let cli = Cli::parse(word).unwrap_or(Cli::Claude);
                    return Some(prw_guard::hook_for(
                        cli,
                        limits,
                        Self::in_cache_usage,
                        Places::locate,
                        Self::is_tracked,
                        &prw_errors::ErrorLog,
                    ));
                }
                [limits] if limits.starts_with('{') => {
                    return Some(prw_guard::hook_for(
                        Cli::Claude,
                        limits,
                        Self::in_cache_usage,
                        Places::locate,
                        Self::is_tracked,
                        &prw_errors::ErrorLog,
                    ));
                }
                _ => {}
            }
        }
        None
    }

    fn in_cache_usage(path: &str, home: &str, dir: &Path) -> Option<&'static str> {
        prw_libfile::in_a_cache(path, home, dir).then_some(prw_libfile::USAGE)
    }

    fn is_tracked(script: &Path) -> bool {
        let (Some(folder), Some(name)) = (script.parent(), script.file_name()) else {
            return false;
        };
        let name = name.to_string_lossy();
        Adapters::git_tracks(folder, &name)
    }
}
