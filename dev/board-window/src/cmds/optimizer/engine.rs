use super::analyze::{Analyzer, Finding};
use super::scorecard::{Scorecard, TrackedFix};
use crate::decisionlist::DecisionList;
use crate::queue::checks::Checks;
use crate::queue::devbug::DevBug;
use crate::queue::text::{slug, title_of_text};
use prw_core::trace::Line;
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::Path;

pub const DECISION: &str = "PR Watch measures itself with tracing spans, kept a week; slow parts become bugs through Errors triage (2026-11-27).";
const MAX_DIRECT_BUGS: usize = 3;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Places {
    pub tools: String,
    pub repo: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AddResult {
    pub ok: bool,
    pub id: String,
    pub said: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DigScope {
    DevOnly,
    NeedsMaintainer,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProposedItem {
    pub lane: String,
    pub slug: String,
    pub text: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DigVerdict {
    pub scope: DigScope,
    pub items: Vec<ProposedItem>,
}

pub fn reopened_topic(old: &str, new: &str) -> String {
    let state = new.lines().find(|line| line.contains("State:"));
    let facts = new.split_once("## Facts").map_or(new, |(_, facts)| facts);
    let mut put = false;
    let mut out = String::new();
    for line in old.lines() {
        match state {
            Some(state) if !put && line.contains("State:") => {
                out.push_str(state);
                put = true;
            }
            _ => out.push_str(line),
        }
        out.push('\n');
    }
    out.push_str("\n## Reopened\n");
    out.push_str(facts);
    out
}

pub trait OptimizerWorld {
    fn today(&mut self) -> String;
    fn paused(&mut self) -> bool;
    fn read_scorecard(&mut self) -> Result<Scorecard, crate::Error>;
    fn save_scorecard(&mut self, card: &Scorecard);
    fn existing_ids(&mut self) -> Vec<String>;
    fn shipped_ids(&mut self) -> BTreeMap<String, String>;
    fn version_holds_fix(&mut self, _item_id: &str, _version: &str) -> Option<bool> {
        None
    }
    fn open_trace_keys(&mut self) -> Vec<String>;
    fn decisions(&mut self) -> String;
    fn places(&mut self) -> Places;
    fn dig_bottleneck(&mut self, prompt: &str) -> Option<String>;
    fn add_tools_item(&mut self, text: &str, high_priority: bool) -> AddResult;
    fn open_waiting_topic(&mut self, topic: &str, text: &str, brief: &str) -> AddResult;
    fn close_topic(&mut self, topic: &str, note: &str);
    fn say(&mut self, line: &str);
}

pub struct OptimizerEngine;

impl OptimizerEngine {
    pub fn tools_bug_item(f: &Finding, day: &str) -> Option<(String, String, String)> {
        if f.number == 0 || !f.is_direct_bug() {
            return None;
        }
        let kind = f.kind_word();
        let title = f.title();
        let gain = f.gain();
        let text = format!(
            "**{title}** *(S · bug)* Found by the optimizer over the trace of {day}: {kind} {}, {}. `prw-dev run trace --day {day}` shows its spans.\n\
             Gain: {gain}; say the new number in the commit.\n\
             Follows: DECISIONS \"{DECISION}\"\n",
            f.what, f.number
        );
        Some((slug(&title), title, text))
    }

    pub fn topic_for(f: &Finding, day: &str, extra_note: &str) -> (String, String, String) {
        let kind = f.kind_word();
        let topic = slug(&format!("trace-{kind}-{}", f.what));
        let gain = f.gain();
        let note_block = if extra_note.is_empty() {
            String::new()
        } else {
            format!("\n{extra_note}\n")
        };
        let text = format!(
            "# {topic}\n\n\
             Trace of {day}: {} hit {gain} (budget {}).\n\
             State: open. Opened: {day}\n\
             Trace: {}\n\
             {note_block}\n\
             ## Facts\n\n\
             - Found by the optimizer over the trace of {day}: {kind} {}, {gain} (budget {}).\n\
             - `prw-dev run trace sums --day {day}` and `prw-dev run trace tokens --day {day}` show the day's spans.\n\
             - Follows: DECISIONS \"{DECISION}\"\n",
            f.what, f.budget, f.key, f.what, f.budget
        );
        let brief = format!(
            "Investigate {} ({gain}, budget {}) from trace of {day}; check prw-dev run trace sums and tokens --day {day}",
            f.what, f.budget
        );
        (topic, text, brief)
    }

    pub fn parse_verdict(answer: &str) -> DigVerdict {
        let mut scope = DigScope::NeedsMaintainer;
        let mut items = Vec::new();
        let mut open: Option<(String, String, String)> = None;
        for line in answer.lines() {
            let trimmed = line.trim();
            if let Some(rest) = trimmed.strip_prefix("SCOPE:") {
                if rest.trim().eq_ignore_ascii_case("dev-only") {
                    scope = DigScope::DevOnly;
                } else {
                    scope = DigScope::NeedsMaintainer;
                }
            } else if let Some(head) = trimmed.strip_prefix("ITEM ") {
                let mut words = head.split_whitespace();
                open = Some((
                    words.next().unwrap_or_default().to_string(),
                    words.next().unwrap_or_default().to_string(),
                    String::new(),
                ));
            } else if trimmed == "END ITEM" {
                if let Some((lane, slug_word, text)) = open.take() {
                    items.push(ProposedItem {
                        lane,
                        slug: slug_word,
                        text,
                    });
                }
            } else if let Some((_, _, text)) = open.as_mut() {
                text.push_str(line);
                text.push('\n');
            }
        }
        DigVerdict { scope, items }
    }

    pub fn is_dev_only_item(item: &ProposedItem, decisions: &str) -> bool {
        if item.lane != "tools" {
            return false;
        }
        let paths: Vec<&str> = DevBug::files_words(&item.text)
            .filter(|word| word.contains('/') || *word == "DECISIONS.md")
            .collect();
        if paths.is_empty() || !paths.iter().all(|path| path.starts_with("dev/")) {
            return false;
        }
        if !Checks::has_gain(&item.text) {
            return false;
        }
        if Checks::needs_follows(&item.text) {
            return Checks::follows_of(&item.text)
                .is_some_and(|title| Checks::decisions_has_title(decisions, &title));
        }
        true
    }

    pub fn dig_prompt(places: &Places, day: &str, top: &Finding, card: &Scorecard) -> String {
        let gain = top.gain();
        format!(
            "You are the optimizer's bottleneck dig session, and nobody is watching.\n\
             Day: {day}. Bottleneck #1: {} ({}, {gain}, budget {}).\n\
             Scorecard: {}.\n\
             Investigate the root cause in {} (and dev tools in {}). Read the settled choices first ({}).\n\
             Decide whether the fix is purely internal to dev tools (all changed files under dev/, no app UI, no DECISIONS.md) or needs maintainer input.\n\
             Reply with:\n\
             SCOPE: dev-only   (or SCOPE: needs-maintainer)\n\
             And if dev-only, up to 2 concrete tools items as:\n\
             ITEM tools <kebab-slug>\n\
             **<title>** *(S|M · behaviour|bug)* <what to change and why>\n\
             Files: <dev/... paths>\n\
             Gain: <number and unit>\n\
             Follows: DECISIONS \"<entry title>\"\n\
             END ITEM\n\
             Never edit code, commit or push. End with READY optimizer.",
            top.key,
            top.what,
            top.budget,
            card.summary_tip(),
            places.repo,
            places.tools,
            DecisionList::ask_in(Path::new(&places.repo))
        )
    }

    fn record_and_verify(
        w: &mut dyn OptimizerWorld,
        card: &mut Scorecard,
        analysis: &super::analyze::Analysis,
        day: &str,
        today: &str,
        existing: &[String],
        shipped: &BTreeMap<String, String>,
    ) -> (Vec<String>, Vec<super::scorecard::VerifiedFix>) {
        let mut trace_metrics = analysis.metrics.clone();
        if analysis.spans_day.as_deref() != Some(day) {
            trace_metrics.app = None;
            trace_metrics.app_spans_p95_ms.clear();
        }
        card.record_day(trace_metrics);
        let mut tightened = if day < today {
            card.judge_day(&analysis.metrics, &analysis.observed)
        } else {
            Vec::new()
        };
        if let Some(spans_day) = &analysis.spans_day {
            card.last_spans_day.clone_from(spans_day);
            card.record_app_day(
                spans_day,
                analysis.app.clone(),
                analysis.metrics.app_spans_p95_ms.clone(),
            );
            if analysis.app.is_some() {
                tightened.extend(card.budgets.apply_app_day(&analysis.app_observed));
            }
        }
        for change in &tightened {
            w.say(&format!("optimizer: budget tightened {change}"));
        }
        card.drop_closed(existing, shipped);
        let mut verified =
            card.verify_shipped(today, &analysis.metrics, &analysis.observed, shipped);
        if let Some(spans_day) = analysis.spans_day.as_deref() {
            if analysis.app.is_some() {
                let version = analysis.app.as_ref().and_then(|a| a.version.as_deref());
                verified.extend(card.verify_app_shipped(
                    today,
                    spans_day,
                    version,
                    &analysis.app_observed,
                    shipped,
                    |id, v| w.version_holds_fix(id, v),
                ));
            }
        }
        for v in &verified {
            let status = if v.still_over {
                "still over budget, reopening"
            } else {
                "verified"
            };
            w.say(&format!(
                "optimizer: {} ({}) {} -> {} ({status})",
                v.key, v.item_id, v.baseline, v.after
            ));
        }
        (tightened, verified)
    }

    fn shipped_without_open(
        w: &mut dyn OptimizerWorld,
        existing: &[String],
    ) -> BTreeMap<String, String> {
        let mut shipped = w.shipped_ids();
        shipped.retain(|id, _| !existing.contains(id));
        shipped
    }

    pub fn pass(
        w: &mut dyn OptimizerWorld,
        trace_text: &str,
        day: &str,
        app_spans: Option<&Value>,
        cargo_log: &str,
    ) {
        let mut card = match w.read_scorecard() {
            Ok(card) => card,
            Err(why) => {
                w.say(&format!("optimizer: {why}"));
                return;
            }
        };
        let lines: Vec<Line> = trace_text.lines().filter_map(Line::parse).collect();
        let analysis = Analyzer::analyze(
            &lines,
            day,
            &card.budgets,
            app_spans,
            &card.last_spans_day,
            cargo_log,
        );
        let today = w.today();
        let mut existing = w.existing_ids();
        let shipped = Self::shipped_without_open(w, &existing);
        let (tightened, verified) =
            Self::record_and_verify(w, &mut card, &analysis, day, &today, &existing, &shipped);

        if w.paused() {
            w.save_scorecard(&card);
            w.say("optimizer: paused, no items queued or digs started");
            return;
        }

        let mut open_keys = w.open_trace_keys();
        let mut acted = !verified.is_empty() || !tightened.is_empty();

        for finding in analysis
            .findings
            .iter()
            .filter(|f| f.is_direct_bug())
            .take(MAX_DIRECT_BUGS)
        {
            if open_keys.contains(&finding.key) || card.is_tracked_open(&finding.key) {
                continue;
            }
            let Some((id, title, text)) = Self::tools_bug_item(finding, day) else {
                continue;
            };
            if existing.contains(&id) {
                continue;
            }
            let res = w.add_tools_item(&text, false);
            w.say(&format!("optimizer: {title} {}", res.said));
            if res.ok {
                acted = true;
                existing.push(res.id.clone());
                card.tracked.push(TrackedFix {
                    key: finding.key.clone(),
                    item_id: res.id,
                    queued_day: day.to_string(),
                    baseline: finding.number,
                    allowed: finding.allowed(),
                    shipped_day: None,
                    after: None,
                    reopened: false,
                });
            }
        }

        if let Some(top) = analysis.findings.iter().find(|f| {
            !f.is_direct_bug() && !open_keys.contains(&f.key) && !card.is_tracked_open(&f.key)
        }) {
            if card.can_auto_queue(&today) {
                let places = w.places();
                let prompt = Self::dig_prompt(&places, day, top, &card);
                let mut auto_queued_any = false;
                let mut stopped_by_cap = false;
                let mut verdict_scope = None;
                let mut note = String::new();
                if let Some(answer) = w.dig_bottleneck(&prompt) {
                    let verdict = Self::parse_verdict(&answer);
                    verdict_scope = Some(verdict.scope);
                    if verdict.scope == DigScope::DevOnly {
                        let decisions = w.decisions();
                        for item in verdict
                            .items
                            .iter()
                            .filter(|item| Self::is_dev_only_item(item, &decisions))
                        {
                            if !card.can_auto_queue(&today) {
                                stopped_by_cap = true;
                                break;
                            }
                            let item_id = slug(&title_of_text(&item.text));
                            if existing.contains(&item_id) {
                                continue;
                            }
                            let res = w.add_tools_item(&item.text, true);
                            w.say(&format!("optimizer: {} {}", item.slug, res.said));
                            if res.ok {
                                auto_queued_any = true;
                                acted = true;
                                card.note_auto_queued(&today);
                                existing.push(res.id.clone());
                                card.tracked.push(TrackedFix {
                                    key: top.key.clone(),
                                    item_id: res.id,
                                    queued_day: day.to_string(),
                                    baseline: top.number,
                                    allowed: top.allowed(),
                                    shipped_day: None,
                                    after: None,
                                    reopened: false,
                                });
                            }
                        }
                    } else if verdict.scope == DigScope::NeedsMaintainer {
                        note = "Dig scope: needs maintainer (touches app, UI, or DECISIONS)."
                            .to_string();
                    }
                }
                let (topic_slug, topic_text, brief) = Self::topic_for(top, day, &note);
                if auto_queued_any {
                    w.close_topic(
                        &topic_slug,
                        &format!("Auto-queued dev-only tools fix for {} on {day}.", top.key),
                    );
                } else if !(verdict_scope == Some(DigScope::DevOnly) && stopped_by_cap) {
                    let res = w.open_waiting_topic(&topic_slug, &topic_text, &brief);
                    w.say(&format!("optimizer: {} {}", top.title(), res.said));
                    if res.ok {
                        acted = true;
                        open_keys.push(top.key.clone());
                    }
                }
            } else {
                w.say(&format!(
                    "optimizer: auto-queue cap reached for {today}, skipping dig for {}",
                    top.key
                ));
            }
        }

        w.save_scorecard(&card);
        if !acted {
            w.say(&format!("optimizer: {day} shows nothing new to act on"));
        }
    }
}
