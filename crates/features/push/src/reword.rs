use prw_pr::engine::{Ctx, STAGED_MESSAGE};
use prw_store::keep;
use prw_types::failure::{refused, usage, Failure};

pub struct Reword<'a>(pub &'a str);

impl Reword<'_> {
    pub fn read(file: &str) -> Result<String, Failure> {
        let text = std::fs::read_to_string(file)
            .map_err(|why| usage(format!("the message file {file} cannot be read: {why}")))?;
        let text = text.trim();
        if text.is_empty() {
            return Err(refused(format!("the message file {file} is empty")));
        }
        Ok(text.to_string())
    }

    pub fn keep(&self, ctx: &mut Ctx, text: &str) -> Result<(), Failure> {
        let commits = ctx.picture(self.0)?.commits;
        if commits > 1 {
            return Err(refused(format!(
                "{} has {commits} commits: fold the commits into one first, then stage the message again",
                self.0
            )));
        }
        keep::Keep::on(ctx.conn).note_put(STAGED_MESSAGE, self.0, text)
    }

    pub fn kept(&self, ctx: &Ctx) -> Result<Option<String>, Failure> {
        keep::Keep::on(ctx.conn).note_get(STAGED_MESSAGE, self.0)
    }

    pub fn forget(&self, ctx: &Ctx) -> Result<(), Failure> {
        keep::Keep::on(ctx.conn).note_del(STAGED_MESSAGE, self.0)
    }
}

#[cfg(test)]
#[path = "tests/reword.rs"]
mod tests;
