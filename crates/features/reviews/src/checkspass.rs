//! The failing-check pass's two words (`bin/checkpass.py` and `bin/failingchecks/` are the reference): `prw review
//! checks-start` names each failing required check of another person's PR with its run; `prw review checks-end` posts
//! the session's file (a `## <check>` section with a `Verdict:` line each) as ONE comment on the PR, a fold per check
//! under "Failing checks at <sha>", the earlier one deleted.
use std::path::Path;

use prw_core::keep;
use prw_core::prkey::PrKey;
use prw_core::settings::Repo;
use prw_core::wire::{refused, Failure};
use prw_pr::engine::Ctx;

use crate::short::{self, Kind};
use crate::shortpost::{self, file_of, replace, running};

const FILE: &str = "checks.md";
/// The failing checks at `checks-start` (key: the PR), one name a line.
const NAMES: &str = "checks-names";
const MARKER: &str = "<!-- pr-watch:failing-checks-comment -->";
/// A verdict is one sentence: this only stops a runaway one.
const VERDICT_CHARS: usize = 1000;

fn kind() -> &'static Kind {
    short::find("checks").expect("the checks kind")
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// What `gh -R` takes: `host/owner/repo` on an Enterprise host, `owner/repo` on github.com.
fn repo_arg(repo: &Repo) -> String {
    match repo.host.as_str() {
        "" | "github.com" => repo.repo.clone(),
        host => format!("{host}/{}", repo.repo),
    }
}

/// What `gh -R` takes for the watched repo named `name`; `name` itself when settings do not list it.
pub fn gh_repo(state_dir: &Path, name: &str) -> String {
    prw_core::settings::watched(state_dir)
        .iter()
        .find(|repo| repo.name == name)
        .map_or_else(|| name.to_string(), repo_arg)
}

pub fn start(
    ctx: &mut Ctx,
    state_dir: &Path,
    (repo, number): (&Repo, u64),
    session: &str,
) -> Result<String, Failure> {
    let key = PrKey::new(&repo.name, number).to_string();
    running(ctx, kind(), &key)?;
    let picture = ctx.picture(&key)?;
    let rows = &picture.checks.rows;
    if rows.is_empty() {
        return Ok(format!(
            "PR {number} has no failing required check now: stop with `prw review checks-end {} {number} --none`.\n",
            repo.name
        ));
    }
    let names: Vec<&str> = rows.iter().map(|row| row.name.as_str()).collect();
    keep::note_put(ctx.conn, NAMES, &key, &names.join("\n"))?;
    let file = file_of(state_dir, session, FILE);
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
                repo_arg(repo)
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
        escape(name),
        escape(&said),
        details.trim()
    )
}

/// Posts the session's file (or nothing, with `--none`) and ends the pass at once.
pub fn end(
    ctx: &mut Ctx,
    state_dir: &Path,
    (repo, number): (&Repo, u64),
    (session, none): (&str, bool),
) -> Result<String, Failure> {
    let said = post(ctx, state_dir, (repo, number), (session, none))?;
    shortpost::finish(
        ctx,
        state_dir,
        &PrKey::new(&repo.name, number).to_string(),
        session,
    )?;
    Ok(said)
}

fn post(
    ctx: &mut Ctx,
    state_dir: &Path,
    (repo, number): (&Repo, u64),
    (session, none): (&str, bool),
) -> Result<String, Failure> {
    let key = PrKey::new(&repo.name, number).to_string();
    running(ctx, kind(), &key)?;
    if none {
        return Ok("failing-check pass ended; nothing posted\n".into());
    }
    let Some(names) = keep::note_get(ctx.conn, NAMES, &key)? else {
        return Ok("no failing check any more: nothing posted\n".into());
    };
    let file = file_of(state_dir, session, FILE);
    let text = std::fs::read_to_string(&file)
        .map_err(|_| refused(format!("no file {}: write it first", file.display())))?;
    if text.trim().is_empty() {
        return Err(refused("the file is empty"));
    }
    let read = sections(&text);
    let mut folds = Vec::new();
    for name in names.lines() {
        let Some((_, verdict, details)) = read.iter().find(|(found, _, _)| found == name) else {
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
        folds.push(fold(name, verdict, details));
    }
    let head = ctx.picture(&key)?.head;
    let body = format!(
        "{MARKER}\n**Failing checks at `{}`**\n\n{}\n",
        &head[..head.len().min(7)],
        folds.join("\n\n")
    );
    let said = replace(ctx, state_dir, (repo, number), (kind(), &body))?;
    keep::note_del(ctx.conn, NAMES, &key)?;
    Ok(said)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn repo(host: &str) -> Repo {
        Repo {
            repo: "acme/orders".into(),
            name: "orders".into(),
            host: host.into(),
            me: String::new(),
            folder: String::new(),
        }
    }

    #[test]
    fn the_log_command_names_the_enterprise_host_but_not_github_com() {
        assert_eq!(
            repo_arg(&repo("ghe.acme.test")),
            "ghe.acme.test/acme/orders"
        );
        assert_eq!(repo_arg(&repo("github.com")), "acme/orders");
    }
}
