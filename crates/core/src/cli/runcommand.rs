use std::path::Path;

use super::headless::Headless;
use super::launch::Launch;

pub enum RunCommand<'a> {
    Launch(&'a Launch),
    Headless(&'a Headless),
    Interactive(&'a str),
    Cloud { program: &'a Path, task: &'a str },
}
