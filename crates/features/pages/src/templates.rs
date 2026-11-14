//! The pages' minijinja templates: read from their folder while developing (a debug build, or `PRW_TEMPLATES=<folder>`),
//! built again when a file changes, with the open page reloaded; the packed copy in a release (or
//! `PRW_TEMPLATES=embedded`). A name a template uses that the code does not give is an error, never a blank.
use std::path::PathBuf;

use minijinja::{path_loader, Environment, UndefinedBehavior};
use minijinja_autoreload::AutoReloader;
use serde_json::Value;
use tower_livereload::LiveReloadLayer;

use crate::Error;

/// Where the templates come from.
#[derive(Clone, Debug, PartialEq)]
pub enum Source {
    Folder(PathBuf),
    Embedded,
}

impl Source {
    /// `PRW_TEMPLATES` names a folder or `embedded`; else a debug build reads its own folder, a release the packed copy.
    pub fn chosen() -> Source {
        match std::env::var("PRW_TEMPLATES") {
            Ok(word) if word == "embedded" => Source::Embedded,
            Ok(folder) if !folder.is_empty() => Source::Folder(PathBuf::from(folder)),
            _ if cfg!(debug_assertions) => {
                Source::Folder(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("templates"))
            }
            _ => Source::Embedded,
        }
    }
}

pub struct Templates {
    reloader: AutoReloader,
    live: Option<LiveReloadLayer>,
}

impl Templates {
    pub fn new(source: Source) -> Templates {
        let live = matches!(source, Source::Folder(_)).then(LiveReloadLayer::new);
        let tell = live.as_ref().map(LiveReloadLayer::reloader);
        let reloader = AutoReloader::new(move |notifier| {
            let mut env = Environment::new();
            env.set_undefined_behavior(UndefinedBehavior::Strict);
            env.add_function("tip", Templates::tip);
            env.add_function("drawn", drawn);
            match &source {
                Source::Folder(folder) => {
                    env.set_loader(path_loader(folder));
                    notifier.set_fast_reload(true);
                    notifier.watch_path(folder, true);
                    if let Some(tell) = tell.clone() {
                        notifier.set_on_should_reload_callback(move || tell.reload());
                    }
                }
                Source::Embedded => {
                    minijinja_embed::load_templates!(env);
                }
            }
            Ok(env)
        });
        Templates { reloader, live }
    }

    /// The layer that reloads the open page: only while a folder is read.
    pub fn live(&self) -> Option<LiveReloadLayer> {
        self.live.clone()
    }

    pub fn render(&self, name: &str, context: &Value) -> Result<String, Error> {
        let said = |why: minijinja::Error| {
            let mut text = format!("template {name}: {why:#}");
            let mut cause = std::error::Error::source(&why);
            while let Some(next) = cause {
                text.push_str(&format!("\ncaused by: {next}"));
                cause = next.source();
            }
            Error::Template(text)
        };
        let env = self.reloader.acquire_env().map_err(said)?;
        env.get_template(name)
            .and_then(|template| template.render(context))
            .map_err(said)
    }

    /// The markup of one "?" after a name and its tooltip, as one piece Settings and the first run share: the explaining
    /// line's words, a More link at their end when the docs are known. A template calls `tip(words, docs, page)`;
    /// `static/tip.js` places it and opens it on a tap, `templates/help.css` draws it. `docs` is where the docs are read
    /// (empty: no More link), `page` the folder of the docs page the words belong to, like `configuration/general`.
    pub fn tip(words: &str, docs: &str, page: &str) -> minijinja::Value {
        let more = if docs.is_empty() || page.is_empty() {
            String::new()
        } else {
            format!(
                " <a class=\"more\" href=\"{}/{page}/README.md\" target=\"_blank\" rel=\"noopener\">More</a>",
                Self::escape(docs)
            )
        };
        minijinja::Value::from_safe_string(format!(
            "<span class=\"swhelp\" tabindex=\"0\" role=\"button\" aria-label=\"What it does\">?<span class=\"tip\">{}{more}</span></span>",
            Self::escape(words)
        ))
    }

    pub(crate) fn escape(text: &str) -> String {
        text.replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;")
            .replace('"', "&quot;")
    }
}

/// `drawn(text)`: markup our own code drew (a QR code, a chart), shown as it is. Only for text no one else wrote.
fn drawn(markup: String) -> minijinja::Value {
    minijinja::Value::from_safe_string(markup)
}
