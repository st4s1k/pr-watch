use prw_window::lastread::{
    fit_my_row, fit_review_row, AgeForm, KeptAge, MyRowFit, MyRowWidths, ReviewRowFit,
    ReviewRowWidths,
};

#[test]
fn my_row_drops_parts_right_to_left_then_shortens_age_then_cuts_state_and_calls() {
    let parts = [50.0, 40.0, 30.0, 20.0];
    let mut w = MyRowWidths {
        room: 456.0,
        dot: 10.0,
        calls: 0.0,
        state: 90.0,
        spin: 16.0,
        link: 60.0,
        parts: &parts,
        long_age: 90.0,
        short_age: 55.0,
    };
    assert_eq!(
        fit_my_row(&w),
        MyRowFit {
            kept_parts: 4,
            form: AgeForm::Long,
            calls_room: 0.0,
            state_room: 90.0,
            show_spin: true,
        }
    );

    w.room = 455.0;
    assert_eq!(
        fit_my_row(&w),
        MyRowFit {
            kept_parts: 3,
            form: AgeForm::Long,
            calls_room: 0.0,
            state_room: 90.0,
            show_spin: true,
        }
    );

    w.room = 425.0;
    assert_eq!(
        fit_my_row(&w),
        MyRowFit {
            kept_parts: 2,
            form: AgeForm::Long,
            calls_room: 0.0,
            state_room: 90.0,
            show_spin: true,
        }
    );

    w.room = 385.0;
    assert_eq!(
        fit_my_row(&w),
        MyRowFit {
            kept_parts: 1,
            form: AgeForm::Long,
            calls_room: 0.0,
            state_room: 90.0,
            show_spin: true,
        }
    );

    w.room = 276.0;
    assert_eq!(
        fit_my_row(&w),
        MyRowFit {
            kept_parts: 0,
            form: AgeForm::Long,
            calls_room: 0.0,
            state_room: 90.0,
            show_spin: true,
        }
    );

    w.room = 275.0;
    assert_eq!(
        fit_my_row(&w),
        MyRowFit {
            kept_parts: 0,
            form: AgeForm::Short,
            calls_room: 0.0,
            state_room: 90.0,
            show_spin: true,
        }
    );

    w.room = 220.0;
    assert_eq!(
        fit_my_row(&w),
        MyRowFit {
            kept_parts: 0,
            form: AgeForm::Short,
            calls_room: 0.0,
            state_room: 69.0,
            show_spin: true,
        }
    );

    w.calls = 50.0;
    w.room = 184.0;
    assert_eq!(
        fit_my_row(&w),
        MyRowFit {
            kept_parts: 0,
            form: AgeForm::Short,
            calls_room: 49.0,
            state_room: 0.0,
            show_spin: false,
        }
    );
}

#[test]
fn review_row_drops_own_age_then_author_then_shortens_age_then_cuts_the_repo() {
    let mut w = ReviewRowWidths {
        room: 330.0,
        dot: 10.0,
        repo: 20.0,
        link: 40.0,
        author: Some(70.0),
        own_age: Some(30.0),
        kept_age: Some(KeptAge {
            long: 90.0,
            short: 55.0,
        }),
        blocker: 50.0,
    };
    let whole = ReviewRowFit {
        repo_room: 20.0,
        show_author: true,
        show_own_age: true,
        form: AgeForm::Long,
    };
    assert_eq!(fit_review_row(&w), whole);

    w.room = 329.0;
    let no_own_age = ReviewRowFit {
        show_own_age: false,
        ..whole
    };
    assert_eq!(fit_review_row(&w), no_own_age);

    w.room = 289.0;
    let no_author = ReviewRowFit {
        show_author: false,
        ..no_own_age
    };
    assert_eq!(fit_review_row(&w), no_author);

    w.room = 209.0;
    let short = ReviewRowFit {
        form: AgeForm::Short,
        ..no_author
    };
    assert_eq!(fit_review_row(&w), short);

    w.room = 170.0;
    let cut = ReviewRowFit {
        repo_room: 15.0,
        ..short
    };
    assert_eq!(fit_review_row(&w), cut);
}

#[test]
fn a_review_row_with_no_age_gives_its_room_to_the_repo() {
    let fit = fit_review_row(&ReviewRowWidths {
        room: 100.0,
        dot: 10.0,
        repo: 60.0,
        link: 40.0,
        author: Some(70.0),
        own_age: None,
        kept_age: None,
        blocker: 0.0,
    });
    assert_eq!((fit.repo_room, fit.show_author), (60.0, false));
}
