// `prw-dev run ui-kit`: opens the UI kit of the installed PR Watch in its own window, by running the installed `prw ui-kit`
// (the devboard's swatch-book button). The kit's address needs a token only PR Watch knows, so only it opens it.
use crate::Error;
use std::process::Command;

pub const ARGS: &str = "";
pub const HELP: &str = "the UI kit of the installed PR Watch opened in its own window (`prw ui-kit`), or brought to the front.\nExit 1 with prw's reason when it does not open.";

/// The UI kit's press
pub struct UiKit;

impl UiKit {
    /// What the press says: the words of `prw ui-kit`, or why it failed (its error text, else what it printed, else its exit code)
    pub fn answer(code: Option<i32>, out: &str, err: &str) -> Result<String, Error> {
        if code == Some(0) {
            return Ok(out.trim().to_string());
        }
        let why = [err.trim(), out.trim()].into_iter().find(|s| !s.is_empty()).map(str::to_string);
        Err(Error::Failed(why.unwrap_or_else(|| format!("prw ui-kit exit {}", code.unwrap_or(1)))))
    }

    /// Runs the installed `prw ui-kit`
    pub fn run() -> Result<String, Error> {
        let out = Command::new("prw").arg("ui-kit").output()?;
        let said = |b: &[u8]| String::from_utf8_lossy(b).to_string();
        Self::answer(out.status.code(), &said(&out.stdout), &said(&out.stderr))
    }
}
