//! The Stages map's pictures, GET /api/map/diagram?part=pr|step and /api/map/review/diagram: `{svg, css}`, the picture
//! with no colour of its own and the class rules under `.smap svg`. The page colours it and lights a PR's way.
use prw_core::table::Registry;

use crate::picture::{self, Map};

pub enum Part {
    /// A PR's states.
    Pr,
    /// A ticket's steps.
    Step,
    /// A teammate's PR: its review pass (its own address, not a `?part=`).
    Review,
}

impl Part {
    /// The part a `?part=` names; None: there is no such part.
    pub fn named(name: &str) -> Option<Part> {
        match name {
            "pr" => Some(Part::Pr),
            "step" => Some(Part::Step),
            _ => None,
        }
    }
}

/// The picture of `part` as (svg, css), or None for a table that is not kept.
pub fn diagram(reg: &Registry, part: &Part) -> Option<(String, String)> {
    let map = match part {
        Part::Pr => Map::from_config("pr", "A PR's states", reg.table("pr")?, &picture::PR),
        Part::Step => Map::from_config(
            "step",
            "A ticket's steps",
            reg.table("step")?,
            &picture::STEP,
        ),
        Part::Review => Map::from_config(
            "review",
            "A review's states",
            reg.table("pass")?,
            &picture::PASS,
        ),
    };
    let svg = map.svg();
    Some((svg, picture::rules()))
}
