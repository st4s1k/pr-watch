use prw_dev::reader::cloudcompare::Compare;

const TAG: &str = "[testfix] ";

fn at(minutes: u32) -> String {
    let total = 8 * 60 + minutes;
    format!(
        "2026-12-{:02} {:02}:{:02}",
        1 + total / 1440,
        total % 1440 / 60,
        total % 60
    )
}

fn item(from: u32, took: u32, cloud: bool, ram: Option<f64>) -> Vec<String> {
    let ram = ram.map_or(String::new(), |gb| format!(" · RAM peak {gb:.1} GB"));
    let title = format!("Item at {from}");
    let mut lines = vec![format!("{} {TAG}start: {title}", at(from))];
    if cloud {
        lines.push(format!(
            "{} {TAG}  build session: cloud https://claude.ai/code/session_01AB on cloud/testfix/x-1",
            at(from + 1)
        ));
    }
    let used = if cloud {
        "about 0.6 M units · Cloud · opus · max · workflows off".to_string()
    } else {
        "0.60 M units (30 replies) · opus · max · workflows off".to_string()
    };
    lines.push(format!(
        "{} {TAG}  build session: READY abc1234 {title} · {used}{ram}",
        at(from + took - 2)
    ));
    lines.push(format!("{} {TAG}  pushed abc1234 to main", at(from + took)));
    lines
}

fn five_and_five(local_ram: Option<f64>) -> Vec<String> {
    let mut log = vec![];
    for n in 0..5 {
        log.extend(item(n * 100, 31, false, local_ram));
    }
    for n in 0..5 {
        log.extend(item(600 + n * 100, 18, true, Some(14.0)));
    }
    log.push(format!(
        "{} [bugs]   fix session: READY x · 0.1 M units",
        at(605)
    ));
    log.push(format!(
        "{} [tools]   plan session: READY y · 0.1 M units",
        at(710)
    ));
    log.push(format!(
        "{} [bugs]   fix session: READY z · 0.1 M units",
        at(715)
    ));
    log.push(format!(
        "{} [refactor]   fix session: READY z · 0.1 M units",
        at(100)
    ));
    log
}

#[test]
fn five_and_five_give_the_line() {
    let line = Compare::line(&five_and_five(Some(22.5)), TAG).unwrap();
    assert_eq!(
        line,
        "  cloud vs Mac, last 5 each: 18 min vs 31 min an item · usage: Mac 0.6 M units an item, cloud about 0.6 M units an item · Mac RAM peak 14.0 GB vs 22.5 GB"
    );
}

#[test]
fn no_ram_peaks_say_no_reading() {
    let line = Compare::line(&five_and_five(None), TAG).unwrap();
    assert!(
        line.ends_with("Mac RAM peak 14.0 GB vs no reading"),
        "{line}"
    );
}

#[test]
fn it_speaks_after_the_fifth_cloud_item_and_again_after_each_five_more() {
    let mut log = five_and_five(Some(22.5));
    let few: Vec<String> = log.iter().take(31).cloned().collect();
    assert_eq!(Compare::line(&few, TAG), None, "under five cloud items");
    let line = Compare::line(&log, TAG).unwrap();
    assert!(
        !line.contains("the week went") && !line.contains("other lanes ran"),
        "{line}"
    );
    log.push(format!("{} {TAG}{line}", at(800)));
    assert_eq!(Compare::line(&log, TAG), None, "said once for these five");
    for n in 0..5 {
        log.extend(item(900 + n * 100, 20, true, Some(15.0)));
    }
    assert!(Compare::line(&log, TAG).is_some(), "five more");
}

fn mac(units: f64, ran: &str) -> String {
    format!("2026-12-01 09:00 [tools]   build session: READY abc1234 T · {units:.2} M units (3 replies) · {ran}")
}

#[test]
fn only_the_last_five_mac_items_of_the_same_model_and_effort_count() {
    let ran = "opus · max · workflows off";
    let mut log = vec![mac(9.0, ran), mac(1.0, "sonnet · low · workflows off")];
    log.extend((0..5).map(|_| mac(0.4, ran)));
    assert_eq!(Compare::estimate(&log, ran), Some(0.4));
    assert_eq!(
        Compare::about(Compare::estimate(&log, ran)),
        "about 0.4 M units"
    );
}

#[test]
fn no_mac_item_of_that_model_and_effort_says_so() {
    let log = vec![mac(1.0, "sonnet · low · workflows off")];
    let got = Compare::about(Compare::estimate(&log, "opus · max · workflows off"));
    assert_eq!(got, "no Mac item to compare");
}

#[test]
fn a_finished_cloud_item_is_found_by_its_cloud_words() {
    assert!(Compare::line(&five_and_five(None), TAG).is_some());
}
