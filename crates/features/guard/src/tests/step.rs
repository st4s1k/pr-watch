use super::*;

#[test]
fn step_of_each_kind() {
    let steps: Vec<(Kind, Option<StepKind>, Option<StepKind>)> = Kind::ALL
        .into_iter()
        .map(|kind| (kind, StepKind::of(kind, true), StepKind::of(kind, false)))
        .collect();
    assert_eq!(
        steps,
        [
            (Kind::Review, Some(StepKind::Review), Some(StepKind::Others)),
            (Kind::Fix, Some(StepKind::Fix), Some(StepKind::Fix)),
            (
                Kind::Conflict,
                Some(StepKind::Conflict),
                Some(StepKind::Conflict)
            ),
            (Kind::Check, Some(StepKind::Check), Some(StepKind::Check)),
            (Kind::Plan, Some(StepKind::Build), Some(StepKind::Build)),
            (Kind::Build, Some(StepKind::Build), Some(StepKind::Build)),
            (Kind::Local, Some(StepKind::Build), Some(StepKind::Build)),
            (Kind::Chat, None, None),
            (Kind::Watch, None, None),
            (Kind::Mine, None, None),
        ]
    );
}

#[test]
fn each_steps_key_reads_back_and_a_guarded_word_is_no_step() {
    for step in StepKind::ALL {
        assert_eq!(StepKind::parse(step.key()), Some(step));
    }
    for word in StepKind::GUARDED {
        assert_eq!(StepKind::parse(word), None, "{word}");
    }
}
