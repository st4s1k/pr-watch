use super::*;
use std::io::Read;
use std::net::TcpListener;

/// An app over a state folder of its own, in a copy that is no checkout and no app.
fn app_over(name: &str) -> (AppAround, StateDir, PathBuf) {
    let folder = std::env::temp_dir().join(format!("prw-appshell-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    let state_dir = StateDir::new(folder.clone());
    let here = Here {
        dir: folder.clone(),
        app: None,
    };
    (AppAround::new(state_dir.clone(), &here), state_dir, folder)
}

#[test]
fn the_dashboard_runs_with_the_folders_gh_and_claude_live_in_first() {
    let path = AppAround::path(Path::new("/Users/me"), Some("/usr/bin:/bin"));
    assert_eq!(
        path,
        "/Users/me/.local/bin:/opt/homebrew/bin:/usr/local/bin:/usr/bin:/bin"
    );
}

#[test]
fn leaving_tells_serve_this_apps_pid_and_whether_its_window_was_open() {
    let (app, state_dir, folder) = app_over("leaving");
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    {
        let conn = prw_core::store::open(&state_dir.db()).unwrap();
        let keep = prw_core::keep::Keep::on(&conn);
        keep.serve_put("port", &port.to_string()).unwrap();
        keep.serve_put("token", "tok").unwrap();
    }
    let serving = std::thread::spawn(move || {
        let _ = listener.accept().unwrap(); // the look at the port
        let (mut stream, _) = listener.accept().unwrap();
        let mut request = vec![0u8; 2048];
        let read = stream.read(&mut request).unwrap();
        stream
            .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 11\r\n\r\n{\"ok\":true}")
            .unwrap();
        String::from_utf8_lossy(&request[..read]).into_owned()
    });
    app.leaving(false);
    let request = serving.join().unwrap();
    let _ = std::fs::remove_dir_all(&folder);
    assert!(
        request.starts_with("POST /api/app/leaving?t=tok HTTP/1.1"),
        "{request}"
    );
    assert!(request.contains(r#""window":"hidden""#), "{request}");
    assert!(
        request.contains(&format!(r#""pid":{}"#, std::process::id())),
        "{request}"
    );
}

#[test]
fn quit_with_no_dashboard_running_says_so_and_stops_the_keeping_of_it() {
    let (app, _, folder) = app_over("quit");
    let said = app.stop_everything().recv().unwrap();
    let _ = std::fs::remove_dir_all(&folder);
    assert_eq!(said, "prw serve is not running");
    assert!(app.shared.stopping.load(Ordering::SeqCst));
}

#[test]
fn a_failure_of_the_apps_own_is_kept_in_errors_as_reported_by_pr_watch() {
    let (app, state_dir, folder) = app_over("report");
    // the error is announced as a notification: into a file, never into the installed app
    std::env::set_var("PRW_NOTIFY_LOG", folder.join("notified.log"));
    app.report("Open at Login could not be turned on", "no bundle");
    let conn = prw_core::store::open(&state_dir.db()).unwrap();
    let kept = prw_errors::Record::list(&conn, true).unwrap();
    let _ = std::fs::remove_dir_all(&folder);
    let one = kept
        .iter()
        .find(|one| one.message == "Open at Login could not be turned on")
        .expect("the error is kept");
    assert_eq!(one.reporter, "PR Watch");
    assert_eq!(one.detail.as_deref(), Some("no bundle"));
}
