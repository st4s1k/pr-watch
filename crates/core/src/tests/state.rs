use super::*;
use crate::session::Kind;
use crate::states;
use crate::table::{Limit, Owner};

states!(Light { Off, On, Broken });
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Flip {
    Press,
    Smash,
    Plug,
}

impl Event for Flip {
    const ALL: &'static [Flip] = &[Flip::Press, Flip::Smash, Flip::Plug];

    fn word(self) -> &'static str {
        match self {
            Flip::Press => "press",
            Flip::Smash => "smash",
            Flip::Plug => "plug",
        }
    }
}

const YOU: &[Who] = &[Who::You];
const APP: &[Who] = &[Who::App];

impl State for Light {
    type Event = Flip;
    const TABLE: &'static str = "light";
    const ALL: &'static [Light] = Light::ALL;

    fn def(self) -> StateDef {
        let waits = |id, word, end| StateDef {
            id,
            word,
            owner: if end {
                Owner::Nobody
            } else {
                Owner::Session(Kind::Fix)
            },
            limit: (!end).then_some(Limit::Wait("it is a light")),
            end,
        };
        match self {
            Light::Off => waits("off", "Off", false),
            Light::On => waits("on", "On", false),
            Light::Broken => waits("broken", "Broken", true),
        }
    }

    fn links(self) -> &'static [Link<Light>] {
        match self {
            Light::Off => const { &[link(Flip::Press, Light::On, YOU)] },
            Light::On => const { &[link(Flip::Press, Light::Off, YOU)] },
            Light::Broken => &[],
        }
    }

    fn first() -> &'static [Link<Light>] {
        const { &[link(Flip::Plug, Light::Off, APP).quiet()] }
    }

    fn shared() -> Vec<(Light, Link<Light>)> {
        vec![
            (Light::Off, link(Flip::Smash, Light::Broken, YOU).quiet()),
            (Light::On, link(Flip::Smash, Light::Broken, YOU)),
            (Light::On, link(Flip::Press, Light::Broken, APP)),
        ]
    }
}

#[test]
fn the_table_walks_every_state_and_lists_the_drawn_moves_first() {
    let table = table_of::<Light>();
    assert_eq!(table.name, "light");
    assert_eq!(table.states.len(), Light::ALL.len());
    let rows: Vec<_> = table
        .rows
        .iter()
        .map(|row| (row.from, row.event, row.to, row.drawn))
        .collect();
    assert_eq!(
        rows,
        [
            (None, "plug", "off", false),
            (Some("off"), "press", "on", true),
            (Some("on"), "press", "off", true),
            (Some("on"), "smash", "broken", true),
            (Some("off"), "smash", "broken", false),
        ]
    );
    table.check().unwrap();
    sound::<Light>().unwrap();
}

#[test]
fn a_state_reads_back_from_the_word_its_row_keeps() {
    for state in Light::ALL {
        assert_eq!(Light::parse(state.def().id), Some(*state));
    }
    assert_eq!(Light::parse("On"), None, "the page's word is not the row's");
    assert_eq!(Light::parse(""), None);
}
