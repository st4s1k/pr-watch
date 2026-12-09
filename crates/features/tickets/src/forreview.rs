use prw_core::cli::Cli;
use prw_store::store::Connection;
use prw_types::statedir::StateDir;
use serde_json::Value;

use crate::Error;

pub struct ForReview<'a> {
    pub ticket: &'a str,
}

impl ForReview<'_> {
    pub fn start_lines(
        &self,
        state_dir: &StateDir,
        conn: &Connection,
        repo: &str,
        cli: Cli,
    ) -> Vec<String> {
        prw_pr::forreview::ForReview {
            ticket: self.ticket,
        }
        .start_lines(state_dir, conn, repo, cli)
    }

    pub fn decision_lines(&self, conn: &Connection) -> Vec<String> {
        prw_pr::forreview::ForReview {
            ticket: self.ticket,
        }
        .decision_lines(conn)
    }

    pub fn ask_architect(
        &self,
        conn: &mut Connection,
        pr: &str,
        verdicts: &[Value],
        now: i64,
    ) -> Result<Vec<String>, Error> {
        prw_pr::forreview::ForReview {
            ticket: self.ticket,
        }
        .ask_architect(conn, pr, verdicts, now)
        .map_err(|why| Error::Refused(why.line))
    }
}
