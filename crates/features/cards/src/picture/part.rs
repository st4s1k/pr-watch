use prw_store::registry::Registry;
use serde_json::Value;

use super::layout::Layout;
use super::pr::PrPicture;
use super::review::ReviewPicture;
use super::step::StepPicture;
use super::Map;
use crate::reviewed::Reviewed;

pub enum Part {
    Pr,
    Step,
    Review,
}

impl Part {
    pub fn layout(&self) -> &'static Layout {
        match self {
            Part::Pr => PrPicture::layout(),
            Part::Step => StepPicture::layout(),
            Part::Review => ReviewPicture::layout(),
        }
    }

    pub fn scene(&self, reg: &Registry, found_any: bool) -> Option<Value> {
        let mut review = None;
        Some(self.build_map(reg, &mut review, found_any)?.scene())
    }

    fn build_map<'a>(
        &self,
        reg: &'a Registry,
        review: &'a mut Option<prw_core::table::TableDef>,
        found_any: bool,
    ) -> Option<Map<'a>> {
        Some(match self {
            Part::Pr => Map::from_config("pr", reg.table("pr")?, self.layout()),
            Part::Step => Map::from_config("step", reg.table("step")?, self.layout()),
            Part::Review => {
                let table = review.insert(Reviewed::table_of(found_any));
                Map::from_config("review", table, self.layout())
            }
        })
    }
}

#[cfg(test)]
#[path = "tests/part.rs"]
mod tests;
