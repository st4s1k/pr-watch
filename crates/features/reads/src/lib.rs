//! The read list every chat has: `prw read list`, `prw read <address>` over the page's GET addresses with passwords and
//! tokens cut, and the reads of GitHub, Jira and a repo's code. Everything here only reads.
pub mod addresses;
pub mod cardparts;
pub mod cardsubject;
pub mod cardtext;
pub mod cardview;
pub mod cardwaits;
pub mod cut;
pub mod github;
pub mod jira;
