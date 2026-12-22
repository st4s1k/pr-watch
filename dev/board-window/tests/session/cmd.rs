use prw_dev::session::cmd::SessionCmd;
use prw_dev::session::opts::Opts;
use prw_dev::session::texts::Texts;
use std::path::Path;

#[test]
fn start_as_fills_fallback_task_when_present() {
    let tools = Path::new("/repo/dev");
    let state = Path::new("/app-state");
    let work = Path::new("/work");
    let repo = Path::new("/repo");
    let mut opts = Opts {
        fallback_task: "{TOOLS} {DEV_HOME} {STATE_DIR} ../pr-watch-work/app".into(),
        ..Opts::default()
    };
    let task = SessionCmd::fill_tasks("fix {TOOLS}", &mut opts, |text| {
        Texts::fill(text, tools, state, work, repo)
    });
    assert_eq!(task, "fix /repo/dev");
    assert!(
        !opts.fallback_task.contains("{TOOLS}")
            && !opts.fallback_task.contains("{DEV_HOME}")
            && !opts.fallback_task.contains("{STATE_DIR}")
            && !opts.fallback_task.contains("../pr-watch-work/"),
        "{}",
        opts.fallback_task
    );
    assert!(
        opts.fallback_task.contains("/repo/dev"),
        "{}",
        opts.fallback_task
    );
    assert!(
        opts.fallback_task.contains("/app-state"),
        "{}",
        opts.fallback_task
    );
    assert!(
        opts.fallback_task.contains("/work/app"),
        "{}",
        opts.fallback_task
    );
}

#[test]
fn start_as_leaves_empty_fallback_task_empty() {
    let mut calls = 0;
    let mut opts = Opts::default();
    let task = SessionCmd::fill_tasks("fix", &mut opts, |text| {
        calls += 1;
        format!("filled:{text}")
    });
    assert_eq!(task, "filled:fix");
    assert_eq!(opts.fallback_task, "");
    assert_eq!(calls, 1);
}
