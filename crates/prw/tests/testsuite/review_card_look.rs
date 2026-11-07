//! The running review card has one look (mockups/reviewing-card-calm/a2.png): `reviewrail.js` draws a bar of four
//! equal sections, each filled by its steps, `cardsteps.js` says "working" for the running step, `stageline.js` hands
//! its facts to `cardbar.js`'s one meta line (with `sessionline.js`'s), and the card, which `index.html` builds, has one
//! column, two weights and three text sizes. The byline says just "Reviewing" and the tour's sample card
//! (`tourchapters.js`) follows. Each runs in headless Chrome against the real server.
use crate::common;

use common::browser;
use common::server::Server;
use common::PRW;
use serde_json::json;
use testkit::Sandbox;

const CONFIG: &str = r#"{"me": "me", "repos": [{"repo": "acme/api", "name": "api"}]}"#;

fn started() -> (Sandbox, Server) {
    let s = Sandbox::new(PRW);
    s.config(CONFIG);
    let server = Server::start(&s, &[]);
    (s, server)
}

/// What the scripts share: a stage as the card's line gives it, and a bar drawn into the page.
const TOOLS: &str = r#"
  const stage = (name, state, parts) => Object.assign({name, state, words: 'seen 11:15'}, parts ? {parts} : {});
  const draw = (stages, lock) => { const d = document.body.appendChild(document.createElement('div'));
    d.className = 'lockbox ok'; d.style.width = '600px'; d.innerHTML = reviewRail.html(stages, lock); return d; };
  const fills = li => { const t = li.querySelector('.strack').getBoundingClientRect();
    return [...li.querySelectorAll('.strack i')].map(i => [i.className, Math.round(i.getBoundingClientRect().width / t.width * 100)]); };
  const lock = {step: 3, of: 6, name: 'Code', detail: 'review · reading the code'};
"#;

#[test]
fn the_running_bar_has_four_sections_each_filled_by_its_steps() {
    let (_s, server) = started();
    let script = format!(
        r#"{TOOLS}
  const reading = draw([stage('Next check', 'done'), stage('Queue', 'done'), stage('Get code', 'done'),
                        stage('Review', 'now', ['done', 'done', 'now', '', '', '']), stage('Result', 'wait')], lock);
  const lis = [...reading.querySelectorAll('.secbar > li')];
  const widths = lis.map(li => Math.round(li.getBoundingClientRect().width));
  const getting = draw([stage('Next check', 'done'), stage('Queue', 'done'), stage('Get code', 'now', ['now']),
                        stage('Review', 'wait'), stage('Result', 'wait')], {{}});
  const finishing = draw([stage('Next check', 'done'), stage('Queue', 'done'), stage('Get code', 'done'),
                          stage('Review', 'now', ['done', 'done', 'done', 'done', 'done', 'now']), stage('Result', 'wait')], lock);
  const eight = draw([stage('Next check', 'done'), stage('Queue', 'done'), stage('Get code', 'done'),
                      stage('Review', 'now', Array(7).fill('done').concat('now')), stage('Result', 'wait')], lock);
  return {{labels: lis.map(li => li.querySelector('b').textContent), classes: lis.map(li => li.className),
    fills: lis.map(fills), equal: Math.max(...widths) - Math.min(...widths) <= 1,
    extras: reading.querySelectorAll('small, .rail, .bar, .split').length, words: reading.textContent,
    labelWeights: lis.map(li => getComputedStyle(li.querySelector('b')).fontWeight),
    labelSizes: [...new Set(lis.map(li => getComputedStyle(li.querySelector('b')).fontSize))],
    nowLabel: getComputedStyle(lis[1].querySelector('b')).color === getComputedStyle(reading.querySelector('.strack i.now')).backgroundColor,
    getting: [...getting.querySelectorAll('.secbar > li')].map(li => [li.className, fills(li)]),
    finishing: [...finishing.querySelectorAll('.secbar > li')].map(li => li.className),
    eight: [...eight.querySelectorAll('.secbar > li')].map(li => li.className)}};"#
    );
    let Some(got) = browser::run(&server, "/", &script) else {
        return;
    };
    assert_eq!(
        got["labels"],
        json!(["Get ready", "Read", "Find", "Finish"]),
        "{got}"
    );
    assert_eq!(
        got["classes"],
        json!(["sec done", "sec now", "sec wait", "sec wait"]),
        "{got}"
    );
    assert_eq!(
        got["fills"],
        json!([[["done", 100]], [["done", 67], ["now", 33]], [], []]),
        "Read: two of its three steps done, Code running: two thirds green, one third blue"
    );
    assert_eq!(got["equal"], true, "four equal sections: {got}");
    assert_eq!(got["extras"], 0, "no facts line, no old rail");
    let words = got["words"].as_str().unwrap();
    for gone in ["seen 11:15", "step 3 of 6", "6 steps"] {
        assert!(
            !words.contains(gone),
            "{gone} is the meta line's, not the bar's: {words}"
        );
    }
    assert_eq!(
        got["labelWeights"],
        json!(["400", "600", "400", "400"]),
        "the running label is heavier"
    );
    assert_eq!(got["labelSizes"], json!(["13px"]), "body size");
    assert_eq!(
        got["nowLabel"], true,
        "the running label is the running step's blue"
    );
    assert_eq!(
        got["getting"],
        json!([
            ["sec now", [["done", 67], ["now", 33]]],
            ["sec wait", []],
            ["sec wait", []],
            ["sec wait", []]
        ]),
        "before the review: Get ready fills by its three"
    );
    assert_eq!(
        got["finishing"],
        json!(["sec done", "sec done", "sec done", "sec now"]),
        "Verdict running: Finish runs"
    );
    assert_eq!(
        got["eight"],
        json!(["sec done", "sec done", "sec done", "sec now"]),
        "a lock of 8 steps is cut to six"
    );
}

#[test]
fn the_stages_facts_go_to_the_meta_line() {
    let (_s, server) = started();
    let script = r#"
  const helpers = {};
  const at = m => new Date(Date.now() - m * 60000).toISOString();
  const pr = {repo: 'api', number: 69, head: '05cea1e' + '0'.repeat(33), autoHandled: true,
    background: {phase: 'reviewing', startedAt: at(6), queuedAt: at(9),
                 progress: {step: 3, of: 6, name: 'Code', detail: 'no ticket · reading the code'}}};
  const stages = stageLine.stages(pr, stageProps(pr, 'prs'));
  return {facts: stageLine.facts(stages), words: stages.map(s => s.words).join(' | ')};"#;
    let Some(got) = browser::run(&server, "/", script) else {
        return;
    };
    let facts = got["facts"].as_array().unwrap();
    assert_eq!(facts.len(), 3, "seen, waited, the head: {got}");
    assert!(facts[0].as_str().unwrap().starts_with("seen "), "{got}");
    assert_eq!(facts[1], "waited 3 min", "{got}");
    assert_eq!(facts[2], "05cea1e", "{got}");
    assert!(
        !got["words"].as_str().unwrap().contains("step 3 of 6"),
        "{got}"
    );
}

#[test]
fn the_running_step_says_working() {
    let (_s, server) = started();
    let script = r#"
  const mk = (name, state, actions) => ({name, what: 'w', state, actions});
  const lock = {step: 4, of: 6, name: 'Find', steps: [mk('Lock', 'done', 3), mk('Ticket', 'skipped'), mk('Code', 'working', 4),
    mk('Find', 'waiting'), mk('Comments', 'waiting'), mk('Verdict', 'waiting')]};
  const box = html => { const d = document.createElement('div'); d.innerHTML = html; return d; };
  const full = box(cardSteps.running('api#158', lock));
  const lean = box(cardSteps.running('api#158', lock, false));
  return {states: [...full.querySelectorAll('.cstep .csstate')].map(e => e.textContent),
    leanMore: lean.querySelectorAll('.cstep').length + ':' + lean.querySelectorAll('.csmore, [data-csdid]').length,
    did: cardSteps.didRunning('api#158')};"#;
    let Some(got) = browser::run(&server, "/", script) else {
        return;
    };
    let states = got["states"].as_array().unwrap();
    assert_eq!(states[0], "done · 3 actions", "{got}");
    assert_eq!(states[2], "working", "no count on the running step: {got}");
    assert_eq!(
        got["leanMore"], "6:0",
        "What it did is in the control row: {got}"
    );
    assert!(
        got["did"]
            .as_str()
            .unwrap()
            .contains("data-csdid=\"api#158\""),
        "{got}"
    );
}

#[test]
fn the_running_card_has_one_column_two_sizes_and_says_reviewing() {
    let (_s, server) = started();
    let script = r#"
  const mk = (name, state, actions) => ({name, what: 'w', state, actions});
  const steps = [mk('Lock', 'done', 2), mk('Ticket', 'done', 2), mk('Code', 'done', 2), mk('Find', 'working'),
                 mk('Comments', 'waiting'), mk('Verdict', 'waiting')];
  const ago = s => new Date(Date.now() - s * 1000).toISOString();
  const pr = {repo: 'api', number: 214, title: 'Add the thing', author: 'ann', turn: 'reviewing', liveLock: true,
    head: 'abcdef0123456789abcdef0123456789abcdef01', url: 'https://example.test/api/pull/214',
    lock: {step: 4, of: 6, name: 'Find', detail: 'looking for problems in 12 files', waiting: 'the verify checks', steps, actions: 7, changedAt: ago(5)},
    background: {phase: 'reviewing', queuedAt: ago(65), startedAt: ago(60)}};
  if (!state) state = {repos: [], background: {}};
  const host = document.getElementById('prs');
  host.innerHTML = '<div class="band">' + prRow.opened(pr, cardOf(pr)) + '</div>'   // a closed row opened by a click;
  const c = host.querySelector('.card');
  const own = e => !e.closest('.cbmore') && [...e.childNodes].some(n => n.nodeType === 3 && n.textContent.trim());
  const used = prop => [...new Set([...c.querySelectorAll('*')].filter(own).map(e => getComputedStyle(e)[prop]))].sort();
  return {what: c.querySelector('.lockbox .what').textContent,
    meta: c.querySelector('.cmeta').textContent,
    order: [...c.querySelectorAll('.lockbox > *')].map(e => e.className.split(' ')[0]),
    controls: [...c.querySelectorAll('.cardbar .linkbtn')].map(b => b.textContent),
    lefts: [...c.querySelectorAll('.grow .title, .cmeta, .cardbar, .bigstep, .secbar, .csteps')].map(e => Math.round(e.getBoundingClientRect().left)),
    sizes: used('fontSize'), weights: used('fontWeight'), byline: c.querySelector('.lockbox').textContent.includes('3/6')};"#;
    let Some(got) = browser::run(&server, "/", script) else {
        return;
    };
    assert_eq!(got["what"], "Reviewing", "the byline says no step: {got}");
    let meta = got["meta"].as_str().unwrap();
    assert!(
        meta.contains("seen ") && meta.contains("waited"),
        "the stages' facts are the meta line's: {meta}"
    );
    assert_eq!(
        got["order"],
        json!(["grow", "cmeta", "cardbar", "bigstep", "secbar", "waiting", "csteps"]),
        "the row, the meta line, the controls, then the step, its bar, what it waits for, the step list"
    );
    assert_eq!(got["controls"][0], "What it did", "{got}");
    let lefts = got["lefts"].as_array().unwrap();
    assert_eq!(lefts.len(), 6, "{got}");
    assert!(
        lefts.iter().all(|l| l == &lefts[0]),
        "one column: {lefts:?}"
    );
    assert_eq!(
        got["sizes"],
        json!(["13px", "14px", "15.5px"]),
        "title, body, the large step: no other size"
    );
    assert_eq!(got["weights"], json!(["400", "600"]), "two weights");
}
