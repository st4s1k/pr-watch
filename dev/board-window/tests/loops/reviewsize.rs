use prw_dev::loops::pick::Pick;
use prw_dev::loops::plan::{Ask, Build, PlanBuild, Plans};
use prw_dev::loops::planfit::PlanFit;
use prw_dev::session::end::ResumeSid;
use prw_dev::session::{End, Session};

#[test]
fn the_second_round_steps_one_size_down_never_below_m() {
    let of = PlanBuild::review_size;
    assert_eq!(of("XL", 0), "XL");
    assert_eq!(of("XL", 1), "L");
    assert_eq!(of("L", 1), "M");
    assert_eq!(of("M", 0), "M");
    assert_eq!(of("M", 1), "M");
}

#[derive(Default)]
struct Fake {
    asked: Vec<(String, String)>,
    calls: Vec<(String, String, Ask)>,
    reviews: usize,
}

impl Plans for Fake {
    fn say(&mut self, _: &str) {}
    fn read(&mut self, _: &str) -> String {
        "a find".into()
    }
    fn write(&mut self, _: &str, _: &str) {}
    fn plan_file(&mut self) -> String {
        "plan.md".into()
    }
    fn session(&mut self, task: &str, label: &str, size: &str, ask: &Ask) -> End {
        self.asked.push((label.into(), size.into()));
        self.calls.push((label.into(), task.into(), ask.clone()));
        let result = if label == "review" {
            self.reviews += 1;
            if self.reviews == 1 {
                "READY 1 find"
            } else {
                "READY 0 finds"
            }
        } else {
            "READY abc fixed 1"
        };
        End {
            result: result.into(),
            ..End::default()
        }
    }
    fn size(&self) -> String {
        String::new()
    }
    fn plan_task(&mut self, _: &str, _: &str) -> String {
        String::new()
    }
    fn stage(&mut self, _: &str) {}
    fn pick(&self) -> Pick {
        Pick::default()
    }
    fn base(&mut self) -> String {
        String::new()
    }
    fn touched(&mut self, _: &str, _: &str, _: &[String]) -> Option<Vec<String>> {
        None
    }
}

impl Build for Fake {
    fn build_task(&mut self, _: &str) -> String {
        "BUILD PROMPT".into()
    }
    fn fresh(&mut self, _: bool) -> bool {
        true
    }
    fn review_file(&mut self) -> String {
        "review.md".into()
    }
    fn review_task(&mut self, _: &str, _: &str) -> String {
        String::new()
    }
    fn review_on(&mut self, size: &str) -> String {
        self.asked.push(("on".into(), size.into()));
        "opus high".into()
    }
}

fn run(size: &str, round: usize) -> Vec<(String, String)> {
    let mut fake = Fake::default();
    let fit = PlanFit {
        n: 1,
        total: 1,
        head: String::new(),
        list: String::new(),
    };
    let end = End {
        result: "READY abc".into(),
        ..End::default()
    };
    PlanBuild::review_rounds(
        &mut fake,
        &fit,
        ("plan", size),
        end,
        &mut Ask::default(),
        round,
    );
    fake.asked
}

fn pair(label: &str, size: &str) -> (String, String) {
    (label.into(), size.into())
}

#[test]
fn an_xl_part_fixes_at_xl_and_reviews_again_at_l() {
    let want = [
        pair("on", "XL"),
        pair("review", "XL"),
        pair("build", "XL"),
        pair("on", "L"),
        pair("review", "L"),
    ];
    assert_eq!(run("XL", 0), want);
}

#[test]
fn an_m_part_reviews_both_rounds_at_m() {
    let asked = run("M", 0);
    assert!(asked
        .iter()
        .filter(|(l, _)| l == "review")
        .all(|(_, s)| s == "M"));
    assert_eq!(asked.iter().filter(|(l, _)| l == "review").count(), 2);
}

#[test]
fn a_part_resumed_at_round_one_reviews_one_size_down_at_once() {
    assert_eq!(run("XL", 1)[..2], [pair("on", "L"), pair("review", "L")]);
}

#[test]
fn fix_round_resumes_build_sid_with_review_note_only_and_falls_back_when_empty() {
    let fit = PlanFit {
        n: 1,
        total: 1,
        head: String::new(),
        list: String::new(),
    };
    let mut with_sid = Fake::default();
    let end = End {
        result: "READY abc".into(),
        resume: Some(Box::new(ResumeSid {
            sid: "sid-42".into(),
            agy: true,
            ..ResumeSid::default()
        })),
        ..End::default()
    };
    PlanBuild::review_rounds(
        &mut with_sid,
        &fit,
        ("plan", "L"),
        end,
        &mut Ask::default(),
        0,
    );
    let (_, task, ask) = with_sid
        .calls
        .iter()
        .find(|(label, _, _)| label == "build")
        .expect("fix build call");
    assert_eq!(
        ask.resume,
        Some(ResumeSid {
            sid: "sid-42".into(),
            agy: true,
            ..ResumeSid::default()
        })
    );
    assert!(!task.contains("BUILD PROMPT"), "{task}");
    assert!(task.contains("RUNNER NOTE"), "{task}");
    assert!(
        ask.fallback_task.contains("BUILD PROMPT"),
        "{}",
        ask.fallback_task
    );
    assert!(
        ask.fallback_task.contains("RUNNER NOTE"),
        "{}",
        ask.fallback_task
    );

    let mut no_sid = Fake::default();
    let end = End {
        result: "READY abc".into(),
        ..End::default()
    };
    PlanBuild::review_rounds(
        &mut no_sid,
        &fit,
        ("plan", "L"),
        end,
        &mut Ask::default(),
        0,
    );
    let (_, task, ask) = no_sid
        .calls
        .iter()
        .find(|(label, _, _)| label == "build")
        .expect("fresh fix build call");
    assert_eq!(ask.resume, None);
    assert_eq!(ask.fallback_task, "");
    assert!(task.contains("BUILD PROMPT"), "{task}");
    assert!(task.contains("RUNNER NOTE"), "{task}");
}

#[test]
fn planned_and_reviewed_skip_single_commit_m_and_keep_l_xl_and_multipart_m() {
    for (size, multi_part, want) in [
        ("S", false, false),
        ("S", true, false),
        ("M", false, false),
        ("M", true, true),
        ("L", false, true),
        ("L", true, true),
        ("XL", false, true),
        ("XL", true, true),
    ] {
        assert_eq!(
            PlanBuild::planned(size, multi_part),
            want,
            "planned({size}, {multi_part})"
        );
        assert_eq!(
            Session::reviewed(size, multi_part),
            want,
            "reviewed({size}, {multi_part})"
        );
    }
}
