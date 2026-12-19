use super::*;
use crate::picture::tests::mine;
use crate::pr::table;

#[test]
fn reread_works_with_or_without_a_head_commit() {
    let mut no_head = mine();
    no_head.head = None;
    let snap = RereadSnap {
        pr_state: Pr::Fixing,
        owner: OwnerRead {
            kind: Some(Kind::Fix),
            alive: false,
            began: false,
        },
        in_folder: None,
        stopped_from: None,
        folder_head: None,
        unsaved: 0,
        picture: no_head,
        routes: AppRoutes {
            pick: false,
            your_call: true,
        },
    };
    let found_none = RereadRule::reread(&snap, &table());
    assert_eq!(found_none.to, Some(Pr::YourCall));
    assert!(found_none
        .words
        .contains("no fix session lives (none started)"));

    let with_head = RereadSnap {
        picture: mine(),
        ..snap
    };
    let found_head = RereadRule::reread(&with_head, &table());
    assert_eq!(found_head.to, Some(Pr::YourCall));
}

#[test]
fn before_your_call_moves_dead_owner_unless_still_alive() {
    let mut pic = mine();
    pic.findings = 1;
    let dead = RereadSnap {
        pr_state: Pr::Fixing,
        owner: OwnerRead {
            kind: Some(Kind::Fix),
            alive: false,
            began: true,
        },
        in_folder: None,
        stopped_from: None,
        folder_head: None,
        unsaved: 0,
        picture: pic.clone(),
        routes: AppRoutes {
            pick: false,
            your_call: true,
        },
    };
    assert_eq!(
        RereadRule::before_your_call(&dead, &table()).to,
        Some(Pr::YourCall)
    );

    let mut no_head_pic = pic.clone();
    no_head_pic.head = None;
    let dead_no_head = RereadSnap {
        picture: no_head_pic,
        owner: OwnerRead { ..dead.owner },
        routes: AppRoutes { ..dead.routes },
        in_folder: None,
        stopped_from: None,
        folder_head: None,
        ..dead
    };
    assert_eq!(
        RereadRule::before_your_call(&dead_no_head, &table()).to,
        Some(Pr::YourCall)
    );

    let alive = RereadSnap {
        owner: OwnerRead {
            alive: true,
            ..dead.owner
        },
        picture: pic,
        ..dead_no_head
    };
    assert_eq!(RereadRule::before_your_call(&alive, &table()).to, None);
}
