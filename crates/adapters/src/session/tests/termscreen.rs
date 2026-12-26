use super::*;
use proptest::prelude::*;
use serde_json::Value;
use std::fmt::Write;
use testkit::Texts;

#[test]
fn the_answer_keeps_the_newest_5000_lines_above_the_screen() {
    let mut screen = TermScreen::new(80, 10);
    let printed: Vec<String> = (0..6000).map(|n| format!("line {n}")).collect();
    screen.process(printed.join("\r\n").as_bytes());
    let answer = screen.answer(Some(""));
    let history: Vec<String> = answer["history"]
        .as_array()
        .expect("history pages")
        .iter()
        .flat_map(|page| {
            let mut shown = vt100::Parser::new(nonzero(10), nonzero(80), 0);
            shown.process(page["ansi"].as_str().unwrap().as_bytes());
            let rows: Vec<String> = shown.screen().rows(0, 80).collect();
            rows.into_iter()
                .take(usize::try_from(page["rows"].as_u64().unwrap()).unwrap())
        })
        .collect();
    assert_eq!(history.len(), 5000);
    assert_eq!(history.first().unwrap(), "line 990");
    assert_eq!(history.last().unwrap(), "line 5989");
    assert_eq!(answer["lines"], json!(printed[5990..]));
    assert_eq!(
        screen.answer(Some("")),
        answer,
        "reading it changes nothing"
    );
}

#[test]
fn a_history_too_heavy_for_one_answer_keeps_its_newest_lines() {
    let mut screen = TermScreen::new(200, 50);
    for n in 0..5100 {
        let mut words = String::new();
        for word in 0..30 {
            let _ = write!(words, "\x1b[38;2;{};{word};9mab ", n % 250);
        }
        screen.process(format!("{words}line {n}\r\n").as_bytes());
    }
    let answer = screen.answer(Some(""));
    assert!(answer.to_string().len() < 4 * 1024 * 1024);
    let newest = answer["history"].as_array().unwrap().last().unwrap();
    assert!(newest["ansi"].as_str().unwrap().contains("line 5050"));
}

fn paged(answer: &Value) -> usize {
    let rows = |page: &Value| usize::try_from(page["rows"].as_u64().unwrap()).unwrap();
    answer["history"].as_array().unwrap().iter().map(rows).sum()
}

fn print(screen: &mut TermScreen, lines: std::ops::Range<usize>) {
    for n in lines {
        screen.process(format!("line {n}\r\n").as_bytes());
    }
}

#[test]
fn a_read_since_the_last_one_carries_only_the_lines_added_after_it() {
    let mut screen = TermScreen::new(80, 10);
    print(&mut screen, 0..100);
    let first = screen.answer(Some(""));
    assert_eq!((paged(&first), &first["adds"]), (91, &json!(false)));
    let since = first["cursor"].as_str().unwrap();

    let still = screen.answer(Some(since));
    assert_eq!((paged(&still), &still["adds"]), (0, &json!(true)));

    print(&mut screen, 100..103);
    let more = screen.answer(Some(since));
    assert_eq!((paged(&more), &more["adds"]), (3, &json!(true)));
    assert_eq!(more["kept"], 94);
    assert!(more["history"][0]["ansi"]
        .as_str()
        .unwrap()
        .contains("line 91"));

    screen.set_size(120, 10);
    let sized = screen.answer(Some(since));
    assert_eq!((paged(&sized), &sized["adds"]), (94, &json!(false)));
}

#[test]
fn a_full_history_still_carries_only_its_new_lines() {
    let mut screen = TermScreen::new(80, 10);
    print(&mut screen, 0..6000);
    let since = screen.answer(Some(""))["cursor"].clone();
    print(&mut screen, 6000..6002);
    let more = screen.answer(since.as_str());
    assert_eq!((paged(&more), &more["kept"]), (2, &json!(5000)));
}

fn screens() -> BoxedStrategy<String> {
    let long = format!("Open https://login.test/oauth?code={}", "a".repeat(120));
    Texts::new()
        .pieces(&[
            "https://",
            "http://",
            "\u{1b}[31m",
            "\u{1b}]8;;x\u{7}",
            "\u{1b}\\",
            "Paste code here:",
            "Press Enter",
            "Choose",
            "\u{276f} ",
            "code >",
        ])
        .samples(&[
            "Visit https://login.test/a?b=1. then\nPaste code here: ",
            "\u{1b}[1mSelect\u{1b}[0m a method\n\u{276f} Subscription\n\u{2014} \u{e9}",
            long.as_str(),
        ])
        .strategy()
}

proptest! {
    #[test]
    fn a_terminal_screen_takes_any_bytes_and_any_cursor(text in screens(), since in screens()) {
        let mut screen = TermScreen::new(40, 6);
        screen.process(text.as_bytes());
        let _ = screen.lines();
        let _ = screen.replay();
        let _ = screen.answer(Some(&since));
        screen.process(&text.as_bytes()[text.len() / 2..]);
        let _ = screen.answer(None);
    }
}
