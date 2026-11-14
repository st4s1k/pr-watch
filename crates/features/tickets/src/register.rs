//! The step and question tables, and the step the check runs before the rest.
use prw_core::check::Place;
use prw_core::table::Registry;

use crate::storyline::StoryLine;
use crate::{question, step, told};

pub fn register(registry: &mut Registry) {
    registry.add(step::table());
    registry.add(question::table());
    registry.add_step(Place::Before, StoryLine::write);
    registry.add_step(Place::After, told::sweep);
}

#[cfg(test)]
#[path = "tests/register.rs"]
mod tests;
