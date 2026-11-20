use super::*;
use crate::picture::tests::mine;
use crate::picture::Checks;

#[test]
fn the_first_fact_follows_the_priority() {
    let mut p = Picture {
        conflicts: true,
        staged_fixes: true,
        staged_unread: true,
        hold_push: true,
        behind_main: true,
        change_asked: true,
        checks: Checks {
            failing: 1,
            ..Checks::default()
        },
        debate_unread: true,
        findings: 1,
        head: "new".into(),
        approvals: 1,
        ..mine()
    };
    let end = |change: fn(&mut Picture)| {
        let mut q = p.clone();
        change(&mut q);
        Fact::first(&q)
    };
    let mut order = vec![end(|q| q.merged = true), end(|q| q.closed = true)];
    for clear in 0..9 {
        order.push(Fact::first(&p));
        match clear {
            0 => p.conflicts = false,
            1 => p.staged_unread = false,
            2 => p.hold_push = false,
            3 => p.staged_fixes = false,
            4 => p.behind_main = false,
            5 => p.change_asked = false,
            6 => p.checks.failing = 0,
            7 => p.debate_unread = false,
            _ => p.findings = 0,
        }
    }
    order.push(Fact::first(&p));
    p.head = "h".into();
    p.checks.pending = 0;
    order.push(Fact::first(&p));
    p.approvals = 0;
    order.push(Fact::first(&p));
    let want: Vec<Fact> = Fact::ALL
        .into_iter()
        .filter(|f| *f != Fact::Unsure)
        .collect();
    assert_eq!(order, want);
}

#[test]
fn unsure_sits_below_the_facts_that_do_not_rest_on_mergeable() {
    let unsure = |change: fn(&mut Picture)| {
        let mut p = mine();
        p.unsure = true;
        change(&mut p);
        Fact::first(&p)
    };
    assert_eq!(unsure(|p| p.merged = true), Fact::Merged);
    assert_eq!(unsure(|p| p.closed = true), Fact::Closed);
    assert_eq!(unsure(|p| p.staged_fixes = true), Fact::StagedPush);
    assert_eq!(unsure(|p| p.behind_main = true), Fact::Unsure);
    assert_eq!(unsure(|p| p.findings = 1), Fact::Unsure);
    assert_eq!(unsure(|_| ()), Fact::Unsure);
}
