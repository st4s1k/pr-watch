use prw_window::awake::{Activity, Awake};
use std::any::Any;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

struct Token(Arc<AtomicBool>);

impl Drop for Token {
    fn drop(&mut self) {
        self.0.store(true, Ordering::SeqCst);
    }
}

#[derive(Default)]
struct FakeActivity {
    begun: Mutex<Vec<String>>,
    ended: Arc<AtomicBool>,
}

impl Activity for FakeActivity {
    fn begin(&self, reason: &str) -> Box<dyn Any> {
        self.begun.lock().unwrap().push(reason.to_string());
        Box::new(Token(Arc::clone(&self.ended)))
    }
}

#[test]
fn start_up_takes_one_activity_and_keeps_it_until_the_app_ends() {
    let activity = FakeActivity::default();

    let awake = Awake::hold(&activity);

    assert_eq!(
        *activity.begun.lock().unwrap(),
        vec!["Watching pull requests and tickets".to_string()]
    );
    assert!(
        !activity.ended.load(Ordering::SeqCst),
        "the activity ended while the app still runs"
    );
    drop(awake);
    assert!(
        activity.ended.load(Ordering::SeqCst),
        "the app did not hold the activity it began"
    );
}
