//! The failing-check pass's two words (`bin/checkpass.py` and `bin/failingchecks/` are the reference): `prw review
//! checks-start` names each failing required check of another person's PR with its run; `prw review checks-end` posts
//! the session's file (a `## <check>` section with a `Verdict:` line each) as ONE comment on the PR, a fold per check
//! under "Failing checks at <sha>", the earlier one deleted.

use prw_core::config::Settings;
use prw_core::keep;
use prw_core::prkey::PrKey;
use prw_core::settings::Repo;
use prw_core::statedir::StateDir;
use prw_core::wire::{refused, Failure};
use prw_pr::engine::Ctx;

use crate::short::Kind;

const FILE: &str = "checks.md";
/// The failing checks at `checks-start` (key: the PR), one name a line.
const NAMES: &str = "checks-names";
const MARKER: &str = "<!-- pr-watch:failing-checks-comment -->";
/// A verdict is one sentence: this only stops a runaway one.
const VERDICT_CHARS: usize = 1000;

/// The failing-check pass's two words and the comment they post.
pub struct ChecksPass;

impl ChecksPass {
    fn kind() -> &'static Kind {
        Kind::find("checks").expect("the checks kind")
    }

    fn escape(text: &str) -> String {
        text.replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;")
    }

    /// What `gh -R` takes for the watched repo named `name`; `name` itself when settings do not list it.
    pub fn gh_repo(state_dir: &StateDir, name: &str) -> String {
        Settings::of(state_dir)
            .watched()
            .iter()
            .find(|repo| repo.name == name)
            .map_or_else(|| name.to_string(), Repo::gh_arg)
    }

    pub fn start(
        ctx: &mut Ctx,
        state_dir: &StateDir,
        repo: &Repo,
        pr: &PrKey,
        session: &str,
    ) -> Result<String, Failure> {
        let key = pr.to_string();
        let number = pr.number();
        Self::kind().running(ctx, &key)?;
        let picture = ctx.picture(&key)?;
        let rows = &picture.checks.rows;
        if rows.is_empty() {
            return Ok(format!(
            "PR {number} has no failing required check now: stop with `prw review checks-end {} {number} --none`.\n",
            repo.name
        ));
        }
        let names: Vec<&str> = rows.iter().map(|row| row.name.as_str()).collect();
        keep::Keep::on(ctx.conn).note_put(NAMES, &key, &names.join("\n"))?;
        let file = Kind::file_of(state_dir, session, FILE);
        if let Some(folder) = file.parent() {
            let _ = std::fs::create_dir_all(folder);
        }
        let _ = std::fs::remove_file(&file);
        let mut out = format!(
        "PR {number} of {}: head {}, {} failing required check(s).\nWrite the findings to: {}\n\n",
        repo.repo,
        &picture.head[..picture.head.len().min(12)],
        rows.len(),
        file.display()
    );
        for row in rows {
            out.push_str(&format!(
                "=== {}\nfailed at {}: {}\n",
                row.name, row.at, row.url
            ));
            if let Some(run) = row.run() {
                out.push_str(&format!(
                    "its logs: `gh run view {run} -R {} --log-failed`\n",
                    repo.gh_arg()
                ));
            }
            out.push('\n');
        }
        Ok(out)
    }

    /// The file's sections: (check name, verdict, details), in the file's order.
    fn sections(text: &str) -> Vec<(String, String, String)> {
        let mut found: Vec<(String, Vec<&str>)> = Vec::new();
        for line in text.lines() {
            if let Some(name) = line.strip_prefix("## ") {
                found.push((name.trim().trim_matches('`').to_string(), Vec::new()));
            } else if let Some((_, lines)) = found.last_mut() {
                lines.push(line);
            }
        }
        found
            .into_iter()
            .map(|(name, lines)| {
                let lines: Vec<&str> = lines
                    .into_iter()
                    .skip_while(|l| l.trim().is_empty())
                    .collect();
                let verdict = lines
                    .first()
                    .and_then(|first| {
                        let (word, said) = first.split_once(':')?;
                        word.trim()
                            .eq_ignore_ascii_case("verdict")
                            .then(|| said.trim().to_string())
                    })
                    .unwrap_or_default();
                let details = lines.iter().skip(1).copied().collect::<Vec<_>>().join("\n");
                (name, verdict, details.trim().to_string())
            })
            .collect()
    }

    fn fold(name: &str, verdict: &str, details: &str) -> String {
        let said: String = verdict
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .chars()
            .take(VERDICT_CHARS)
            .collect();
        format!(
        "<details><summary>&nbsp;❌&nbsp;&nbsp;<b>{}</b> (required) — {}</summary>\n<br>\n\n{}\n\n</details>",
        Self::escape(name),
        Self::escape(&said),
        details.trim()
    )
    }

    /// Posts the session's file (or nothing, with `--none`) and ends the pass at once.
    pub fn end(
        ctx: &mut Ctx,
        state_dir: &StateDir,
        repo: &Repo,
        pr: &PrKey,
        session: &str,
        none: bool,
    ) -> Result<String, Failure> {
        let said = Self::post(ctx, state_dir, repo, pr, session, none)?;
        Kind::finish(ctx, state_dir, &pr.to_string(), session)?;
        Ok(said)
    }

    fn post(
        ctx: &mut Ctx,
        state_dir: &StateDir,
        repo: &Repo,
        pr: &PrKey,
        session: &str,
        none: bool,
    ) -> Result<String, Failure> {
        let key = pr.to_string();
        Self::kind().running(ctx, &key)?;
        if none {
            return Ok("failing-check pass ended; nothing posted\n".into());
        }
        let Some(names) = keep::Keep::on(ctx.conn).note_get(NAMES, &key)? else {
            return Ok("no failing check any more: nothing posted\n".into());
        };
        let file = Kind::file_of(state_dir, session, FILE);
        let text = std::fs::read_to_string(&file)
            .map_err(|_| refused(format!("no file {}: write it first", file.display())))?;
        if text.trim().is_empty() {
            return Err(refused("the file is empty"));
        }
        let read = Self::sections(&text);
        let mut folds = Vec::new();
        for name in names.lines() {
            let Some((_, verdict, details)) = read.iter().find(|(found, _, _)| found == name)
            else {
                return Err(refused(format!("no \"## {name}\" section")));
            };
            if verdict.is_empty() {
                return Err(refused(format!(
                    "the section of {name} has no \"Verdict: ...\" line first"
                )));
            }
            if details.is_empty() {
                return Err(refused(format!(
                    "the section of {name} has nothing under its verdict"
                )));
            }
            folds.push(Self::fold(name, verdict, details));
        }
        let head = ctx.picture(&key)?.head;
        let body = format!(
            "{MARKER}\n**Failing checks at `{}`**\n\n{}\n",
            &head[..head.len().min(7)],
            folds.join("\n\n")
        );
        let said = Self::kind().replace(ctx, state_dir, repo, pr, &body)?;
        keep::Keep::on(ctx.conn).note_del(NAMES, &key)?;
        Ok(said)
    }
}
