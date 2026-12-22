use super::taken::Taken;
use crate::session::End;

pub trait LandRebase {
    fn take_main(&self) -> Taken;
    fn rebase_on_main(&self) -> Option<Vec<String>>;
    fn give_up(&self);
    fn settle_clash(&self, branch: &str) -> Result<(), End>;
}
