use super::Queue;
use crate::Error;

pub struct Landing<'a> {
    queue: &'a Queue,
}

impl<'a> Landing<'a> {
    const NOT_ON_MAIN: &'static str = "is not on main";

    pub fn of(queue: &'a Queue) -> Landing<'a> {
        Landing { queue }
    }

    fn is_on_main(&self, mark: &str) -> bool {
        self.queue
            .branch
            .git_repo(&[
                "merge-base",
                "--is-ancestor",
                &format!("{mark}^{{commit}}"),
                "origin/main",
            ])
            .ok()
    }

    pub fn check(&self, mark: &str) -> Result<(), Error> {
        if self.is_on_main(mark)
            || (self
                .queue
                .branch
                .git_repo(&["fetch", "-q", "origin", "main"])
                .ok()
                && self.is_on_main(mark))
        {
            return Ok(());
        }
        Err(Error::Refused(format!(
            "not done: its commit {mark} {}",
            Landing::NOT_ON_MAIN
        )))
    }

    pub fn done_or_park(&self, lane: &str, name: &str, mark: &str) -> Result<String, Error> {
        match self.queue.done(lane, name, mark) {
            Err(Error::Refused(why)) if why.contains(Landing::NOT_ON_MAIN) => {
                self.queue.park(lane, name, &why)?;
                self.queue.branch.save(&format!("parked: {name} ({why})"));
                Err(Error::Refused(why))
            }
            done => done,
        }
    }
}
