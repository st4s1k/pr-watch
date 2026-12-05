use super::ReleaseCut;

#[test]
fn agents_skills_does_not_ship() {
    assert!(!ReleaseCut::ships(".agents/skills.json"));
}
