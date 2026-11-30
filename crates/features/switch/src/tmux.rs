use prw_core::process::Failed;
use prw_core::programs::Programs;

const WORKING: &str = "esc to interrupt";

pub struct Step {
    pub line: String,
    pub state: Option<&'static str>,
}

pub(crate) struct Tmux<'a> {
    programs: &'a dyn Programs,
}

impl<'a> Tmux<'a> {
    pub(crate) fn new(programs: &'a dyn Programs) -> Self {
        Self { programs }
    }

    fn call(&self, args: &[&str]) -> Result<String, Failed> {
        let args: Vec<String> = args.iter().copied().map(String::from).collect();
        self.programs.tmux(&args)
    }

    fn working(&self, names: &[&str]) -> Vec<String> {
        names
            .iter()
            .filter(|name| {
                self.call(&["capture-pane", "-p", "-t", &format!("={name}:")])
                    .is_ok_and(|screen| screen.contains(WORKING))
            })
            .copied()
            .map(String::from)
            .collect()
    }

    pub(crate) fn end(&self, dry: bool) -> Step {
        let Ok(listed) = self.call(&["list-sessions", "-F", "#{session_name}"]) else {
            return Step {
                line: "old tmux server: none".into(),
                state: None,
            };
        };
        let names: Vec<&str> = listed.lines().filter(|name| !name.is_empty()).collect();
        let busy = self.working(&names);
        if !busy.is_empty() {
            return Step {
                line: format!(
                    "old tmux server: left, {} still at work; it ends at prw's next start",
                    busy.join(", ")
                ),
                state: Some("waiting"),
            };
        }
        if dry {
            return Step {
                line: format!("old tmux server: would end ({} sessions)", names.len()),
                state: None,
            };
        }
        match self.call(&["kill-server"]) {
            Ok(_) => Step {
                line: format!("old tmux server: ended ({} sessions)", names.len()),
                state: Some("ended"),
            },
            Err(_) => Step {
                line: "old tmux server: not ended; tmux refused".into(),
                state: Some("waiting"),
            },
        }
    }
}

#[cfg(test)]
#[path = "tests/tmux.rs"]
mod tests;
