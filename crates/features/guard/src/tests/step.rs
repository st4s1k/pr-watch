use super::*;

#[test]
fn step_of_each_kind() {
    let steps: Vec<(Kind, Option<Step>, Option<Step>)> = Kind::ALL
        .into_iter()
        .map(|kind| (kind, Step::of(kind, true), Step::of(kind, false)))
        .collect();
    assert_eq!(
        steps,
        [
            (Kind::Review, Some(Step::Review), Some(Step::Others)),
            (Kind::Fix, Some(Step::Fix), Some(Step::Fix)),
            (Kind::Conflict, Some(Step::Conflict), Some(Step::Conflict)),
            (Kind::Check, Some(Step::Check), Some(Step::Check)),
            (Kind::Plan, Some(Step::Build), Some(Step::Build)),
            (Kind::Build, Some(Step::Build), Some(Step::Build)),
            (Kind::Local, Some(Step::Build), Some(Step::Build)),
            (Kind::Chat, None, None),
            (Kind::Watch, None, None),
            (Kind::Mine, None, None),
        ]
    );
}

#[test]
fn each_steps_key_reads_back_and_a_guarded_word_is_no_step() {
    for step in Step::ALL {
        assert_eq!(Step::parse(step.key()), Some(step));
    }
    for word in Step::GUARDED {
        assert_eq!(Step::parse(word), None, "{word}");
    }
}
