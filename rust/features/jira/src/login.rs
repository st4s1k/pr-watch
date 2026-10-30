//! `prw jira login`: asks for your Jira email and API token and saves them where only you can read them.
use std::io::{self, BufRead, Write};

use prw_core::jira;
use prw_core::wire::{usage, Reply};

fn ask(question: &str) -> Result<String, prw_core::wire::Failure> {
    print!("{question} ");
    let _ = io::stdout().flush();
    let mut line = String::new();
    io::stdin()
        .lock()
        .read_line(&mut line)
        .map_err(|why| usage(format!("nothing was read: {why}")))?;
    Ok(line.trim().to_string())
}

pub fn run() -> Reply {
    let email = ask("Your Jira work email:")?;
    let token =
        ask("Your Jira API token (https://id.atlassian.com/manage-profile/security/api-tokens):")?;
    if email.is_empty() || token.is_empty() {
        return Err(usage("the email and the token are both needed"));
    }
    let file = jira::save(&email, &token)
        .map_err(|why| usage(format!("the login was not saved: {why}")))?;
    Ok(format!(
        "\nSaved to {}, readable only by you.\n",
        file.display()
    ))
}
