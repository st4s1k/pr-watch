use prw_core::branches::Branches;
use prw_core::git::Git;
use prw_core::gitcli::GitCli;
use prw_core::github::Github;
use prw_core::prreads::PrReads;
use prw_core::prwrites::PrWrites;
use prw_core::statedir::StateDir;
use prw_push::checkout::Checkout;
use prw_push::post::Post;
use prw_push::push::Push;

#[derive(Clone, Copy)]
pub struct Fixes<'a> {
    pub(crate) state_dir: &'a StateDir,
    pub(crate) git: &'a dyn Git,
    pub(crate) reads: &'a dyn PrReads,
    pub(crate) writes: &'a dyn PrWrites,
    pub(crate) branches: &'a dyn Branches,
}

impl<'a> Fixes<'a> {
    pub fn of(state_dir: &'a StateDir, git: &'a GitCli, github: &'a Github) -> Fixes<'a> {
        Fixes {
            state_dir,
            git,
            reads: github,
            writes: github,
            branches: github,
        }
    }

    pub(crate) fn post(&self) -> Post<'a> {
        Post::of(self.writes, self.reads)
    }

    pub(crate) fn push(&self) -> Push<'a> {
        Push::of(self.git, self.writes, self.reads)
    }

    pub(crate) fn checkout(&self) -> Checkout<'a> {
        Checkout::of(self.state_dir, self.git, self.branches)
    }
}
