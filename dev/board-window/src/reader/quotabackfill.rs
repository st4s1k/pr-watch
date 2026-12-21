use super::buildcosts::{Entry, QUOTA_VERSION};
use super::estimate::Estimate;
use super::itemcosts::{self, Costs};
use super::kept::BackfillMark;
use super::prices::Prices;
use super::quota;
use super::sessionlog::{MeasureDirs, SessionLog, SessionSpan, TimeWindow};
use super::sources::{Pool, Step, Way};
use super::Kept;
use crate::cmds::devhome::DevHome;
use std::collections::{BTreeMap, HashSet};
use std::path::Path;
use std::sync::Arc;

pub struct QuotaBackfill;

struct PoolBuildBackfill {
    window: TimeWindow,
    items: Vec<SessionSpan>,
}

struct ItemBackfill {
    id: String,
    pool: Pool,
    own: Vec<SessionSpan>,
}

struct SourceItemBackfill {
    window: TimeWindow,
    items: Vec<ItemBackfill>,
}

impl QuotaBackfill {
    fn collect_build_brackets(
        kept: &mut Kept,
        answers: &Path,
        claude: &Path,
        names: &[String],
        history: &[quota::QuotaReading],
        max_hist: i64,
        store: &mut BTreeMap<String, Entry>,
    ) -> (BTreeMap<Pool, PoolBuildBackfill>, bool) {
        let mut by_pool: BTreeMap<Pool, PoolBuildBackfill> = BTreeMap::new();
        let mut changed = false;
        let brain = SessionLog::brain_dir();
        for name in names {
            let Some((pool, checked_at, upgrading, model)) = store
                .get(name)
                .filter(|e| {
                    e.units.is_some()
                        && (e.quota_version < QUOTA_VERSION
                            || (e.quota_pct.is_none()
                                && e.quota_checked_at.is_none_or(|t| t < max_hist)))
                })
                .and_then(|e| {
                    let source = SessionLog::infer_source_kept(
                        kept,
                        name,
                        &answers.join(name),
                        &e.ready,
                        &e.source,
                        &e.model,
                    );
                    match source {
                        Step::Agy(pool, Way::Subscription) => Some((
                            pool,
                            if e.quota_version < QUOTA_VERSION {
                                None
                            } else {
                                e.quota_checked_at
                            },
                            e.quota_version < QUOTA_VERSION,
                            e.model.clone(),
                        )),
                        _ => None,
                    }
                })
            else {
                continue;
            };
            let answer = answers.join(name);
            if upgrading {
                let source = Step::Agy(pool, Way::Subscription);
                if let Some((units, _)) =
                    SessionLog::build_cost(kept, answers, &answer, claude, &brain, source, &model)
                {
                    if let Some(entry) = store.get_mut(name) {
                        entry.units = Some(units);
                        changed = true;
                    }
                }
            }
            let bounds = SessionLog::span(&answer).and_then(|(began, ended)| {
                let (b, e) = (began.as_second(), ended.as_second());
                quota::bracket_bounds(history, b, e).map(|br| (b, e, br))
            });
            let Some((began, ended, br)) = bounds else {
                if let Some(entry) = store.get_mut(name) {
                    entry.quota_checked_at = Some(max_hist);
                    entry.quota_version = QUOTA_VERSION;
                    changed = true;
                }
                continue;
            };
            if br.after <= checked_at.unwrap_or(i64::MIN) {
                if let Some(entry) = store.get_mut(name) {
                    entry.quota_checked_at = Some(max_hist);
                    entry.quota_version = QUOTA_VERSION;
                    changed = true;
                }
                continue;
            }
            let tokens = SessionLog::read_tokens(kept, &answer);
            let tw = TimeWindow::from_bracket(br);
            let entry = by_pool.entry(pool).or_insert_with(|| PoolBuildBackfill {
                window: tw,
                items: Vec::new(),
            });
            entry.window.include(tw);
            entry.items.push(SessionSpan {
                name: name.clone(),
                began,
                ended,
                tokens,
            });
        }
        (by_pool, changed)
    }

    pub(super) fn backfill_build_quota(
        kept: &mut Kept,
        state: &Path,
        answers: &Path,
        claude: &Path,
        names: &[String],
        store: &mut BTreeMap<String, Entry>,
    ) -> bool {
        let any_signin = names.iter().any(|name| {
            store
                .get(name)
                .filter(|e| {
                    e.units.is_some() && (e.quota_pct.is_none() || e.quota_version < QUOTA_VERSION)
                })
                .is_some_and(|e| {
                    SessionLog::infer_source_kept(
                        kept,
                        name,
                        &answers.join(name),
                        &e.ready,
                        &e.source,
                        &e.model,
                    )
                    .is_agy_signin()
                })
        });
        if !any_signin {
            return false;
        }
        let history = quota::read_history_kept(kept, state);
        let Some(max_hist) = history
            .iter()
            .filter(|r| !r.limits.is_empty())
            .map(|r| r.at)
            .max()
        else {
            return false;
        };
        let (by_pool, mut changed) =
            Self::collect_build_brackets(kept, answers, claude, names, &history, max_hist, store);
        let hist_win = SessionLog::history_window(&history);
        for (pool, group) in by_pool {
            let mut win = group.window;
            if let Some(hw) = hist_win {
                win.include(hw);
            }
            let all =
                SessionLog::pool_spans_in(kept, answers, Step::Agy(pool, Way::Subscription), win);
            let all_weighted: Vec<quota::WeightedSpan> =
                all.iter().map(SessionSpan::weighted).collect();
            let unit = quota::pool_unit(&history, pool, &all_weighted);
            for cand in &group.items {
                let entry_units = store
                    .get(&cand.name)
                    .and_then(|e| e.units)
                    .filter(|u| *u > 0.0);
                let pct = if let (Some(u), Some(pu)) = (entry_units, unit) {
                    Some(Prices::round(u / pu, 2))
                } else {
                    let own = cand.weighted();
                    let mut spans: Vec<quota::WeightedSpan> = all
                        .iter()
                        .filter(|s| s.name != cand.name)
                        .map(SessionSpan::weighted)
                        .collect();
                    spans.push(own);
                    quota::share_pct(&history, pool, own, &spans).map(|p| Prices::round(p, 2))
                };
                if let Some(entry) = store.get_mut(&cand.name) {
                    if let Some(p) = pct {
                        entry.quota_pct = Some(p);
                    }
                    entry.quota_checked_at = Some(max_hist);
                    entry.quota_version = QUOTA_VERSION;
                    changed = true;
                }
            }
        }
        changed
    }

    pub(super) fn item_spans_of(
        kept: &mut Kept,
        answers: &Path,
        sessions: &[String],
        source: Step,
    ) -> Vec<SessionSpan> {
        let mut seen = HashSet::new();
        let mut out = Vec::new();
        for name in sessions {
            let answer = answers.join(name);
            if SessionLog::infer_source_of(kept, name, &answer) != source {
                continue;
            }
            let sid = SessionLog::last_line(
                &kept
                    .read(&answers.join(format!("{name}.sid")))
                    .unwrap_or_default(),
            );
            if sid.is_empty() || !seen.insert(sid) {
                continue;
            }
            if let Some((began, ended)) = SessionLog::span(&answer) {
                out.push(SessionSpan {
                    name: name.clone(),
                    began: began.as_second(),
                    ended: ended.as_second(),
                    tokens: SessionLog::read_tokens(kept, &answer),
                });
            }
        }
        out
    }

    pub(super) fn item_quota_pct(
        history: &[quota::QuotaReading],
        all: &[SessionSpan],
        pool: Pool,
        spans: &[SessionSpan],
    ) -> Option<f64> {
        if history.is_empty() || spans.is_empty() {
            return None;
        }
        let mut sum = 0.0;
        let mut all_ok = true;
        for span in spans {
            let own = span.weighted();
            let mut weighted_all: Vec<quota::WeightedSpan> = all
                .iter()
                .filter(|s| s.name != span.name)
                .map(SessionSpan::weighted)
                .collect();
            weighted_all.push(own);
            if let Some(pct) = quota::share_pct(history, pool, own, &weighted_all) {
                sum += pct;
            } else {
                all_ok = false;
                break;
            }
        }
        if all_ok && (spans.len() < 2 || sum > 0.0) {
            return Some(Prices::round(sum, 2));
        }
        if spans.len() < 2 {
            return None;
        }
        let began = spans.iter().map(|s| s.began).min()?;
        let ended = spans.iter().map(|s| s.ended).max()?;
        let weight: f64 = spans.iter().map(|s| s.tokens).sum();
        let own = quota::WeightedSpan {
            began,
            ended,
            weight,
        };
        let mut weighted_all: Vec<quota::WeightedSpan> = all
            .iter()
            .filter(|s| !spans.iter().any(|own_s| own_s.name == s.name))
            .map(SessionSpan::weighted)
            .collect();
        weighted_all.push(own);
        quota::share_pct(history, pool, own, &weighted_all).map(|p| Prices::round(p, 2))
    }

    pub(super) fn bracket_window(
        history: &[quota::QuotaReading],
        spans: &[SessionSpan],
        checked_at: Option<i64>,
    ) -> Option<TimeWindow> {
        if history.is_empty() || spans.is_empty() {
            return None;
        }
        let cutoff = checked_at.unwrap_or(i64::MIN);
        let mut win: Option<TimeWindow> = None;
        let mut has_new = false;
        let mut consider = |began: i64, ended: i64| {
            if let Some(b) = quota::bracket_bounds(history, began, ended) {
                let tw = TimeWindow::from_bracket(b);
                match &mut win {
                    Some(w) => w.include(tw),
                    None => win = Some(tw),
                }
                if b.after > cutoff {
                    has_new = true;
                }
            }
        };
        for s in spans {
            consider(s.began, s.ended);
        }
        if spans.len() >= 2 {
            if let (Some(b), Some(e)) = (
                spans.iter().map(|s| s.began).min(),
                spans.iter().map(|s| s.ended).max(),
            ) {
                consider(b, e);
            }
        }
        has_new.then_some(win).flatten()
    }

    fn collect_item_brackets(
        kept: &mut Kept,
        dirs: &MeasureDirs<'_>,
        history: &[quota::QuotaReading],
        max_hist: i64,
        rec: &mut Costs,
    ) -> (BTreeMap<Step, SourceItemBackfill>, bool) {
        let mut by_source: BTreeMap<Step, SourceItemBackfill> = BTreeMap::new();
        let mut changed = false;
        for (id, row) in rec.iter_mut() {
            let upgrading = row.quota_version < QUOTA_VERSION;
            if row.shipped.is_empty()
                || (!upgrading
                    && (row.real_quota_pct.is_some()
                        || row.quota_checked_at.is_some_and(|t| t >= max_hist)))
            {
                continue;
            }
            let source = row.step();
            let Step::Agy(pool, Way::Subscription) = source else {
                continue;
            };
            if upgrading {
                let cost = SessionLog::measure_sessions(kept, dirs, &row.sessions, source, None);
                if cost.units.is_some() && row.real_units != cost.units {
                    row.real_units = cost.units;
                    changed = true;
                }
            }
            let own = Self::item_spans_of(kept, dirs.answers, &row.sessions, source);
            let checked_at = if upgrading {
                None
            } else {
                row.quota_checked_at
            };
            let Some(win) = Self::bracket_window(history, &own, checked_at) else {
                row.quota_checked_at = Some(max_hist);
                row.quota_version = QUOTA_VERSION;
                changed = true;
                continue;
            };
            let group = by_source
                .entry(source)
                .or_insert_with(|| SourceItemBackfill {
                    window: win,
                    items: Vec::new(),
                });
            group.window.include(win);
            group.items.push(ItemBackfill {
                id: id.clone(),
                pool,
                own,
            });
        }
        (by_source, changed)
    }

    pub(super) fn backfill_quota(kept: &mut Kept, tools: &Path, rec: &mut Costs) -> bool {
        let needs = rec.values().any(|r| {
            !r.shipped.is_empty()
                && r.step().is_agy_signin()
                && (r.real_quota_pct.is_none() || r.quota_version < QUOTA_VERSION)
        });
        if !needs {
            return false;
        }
        let state = DevHome::of(tools).join("state");
        let history = quota::read_history_kept(kept, &state);
        let Some(max_hist) = history
            .iter()
            .filter(|r| !r.limits.is_empty())
            .map(|r| r.at)
            .max()
        else {
            return false;
        };
        let answers = DevHome::of(tools).join("sessions");
        let claude = crate::cmds::files::claude_dir();
        let brain = SessionLog::brain_dir();
        let dirs = MeasureDirs {
            answers: &answers,
            claude: &claude,
            brain: &brain,
        };
        let (by_source, mut changed) =
            Self::collect_item_brackets(kept, &dirs, &history, max_hist, rec);
        let hist_win = SessionLog::history_window(&history);
        for (source, group) in by_source {
            let mut win = group.window;
            if let Some(hw) = hist_win {
                win.include(hw);
            }
            let all = SessionLog::pool_spans_in(kept, &answers, source, win);
            let all_weighted: Vec<quota::WeightedSpan> =
                all.iter().map(SessionSpan::weighted).collect();
            let pool_unit = match source {
                Step::Agy(pool, Way::Subscription) => {
                    quota::pool_unit(&history, pool, &all_weighted)
                }
                _ => None,
            };
            for item in group.items {
                if let Some(row) = rec.get_mut(&item.id) {
                    let real_pct = match (Estimate::measured(row.real_units), pool_unit) {
                        (Some(u), Some(pu)) => Some(Prices::round(u / pu, 2)),
                        _ => Self::item_quota_pct(&history, &all, item.pool, &item.own),
                    };
                    if let Some(pct) = real_pct {
                        row.real_quota_pct = Some(pct);
                    }
                    if let (Some(eu), Some(pu)) =
                        (Estimate::measured(row.estimate_units), pool_unit)
                    {
                        row.estimate_quota_pct = Some(Prices::round(eu / pu, 2));
                    }
                    row.quota_checked_at = Some(max_hist);
                    row.quota_version = QUOTA_VERSION;
                    changed = true;
                }
            }
        }
        changed
    }

    pub(super) fn backfill_sources(kept: &mut Kept, tools: &Path, rec: &mut Costs) -> bool {
        let needs = rec
            .values()
            .any(|r| r.source.is_empty() && !r.sessions.is_empty());
        if !needs {
            return false;
        }
        let answers = DevHome::of(tools).join("sessions");
        let claude = crate::cmds::files::claude_dir();
        let brain = SessionLog::brain_dir();
        let dirs = MeasureDirs {
            answers: &answers,
            claude: &claude,
            brain: &brain,
        };
        let mut sub_unit: Option<Option<f64>> = None;
        let mut changed = false;
        for row in rec.values_mut() {
            if !row.source.is_empty() || row.sessions.is_empty() {
                continue;
            }
            let Some(source) = SessionLog::infer_item_source(kept, &answers, &row.sessions) else {
                continue;
            };
            row.source = source.word().into();
            changed = true;
            if row.shipped.is_empty() {
                continue;
            }
            let missing_cost = row.real_units.is_none()
                || (source == Step::Subscription && row.real_pct.is_none())
                || (source.is_api() && row.real_usd.is_none());
            if !missing_cost {
                continue;
            }
            let unit = if source == Step::Subscription {
                *sub_unit.get_or_insert_with(|| itemcosts::week_unit(kept, tools))
            } else {
                None
            };
            let cost = SessionLog::measure_sessions(kept, &dirs, &row.sessions, source, unit);
            if row.real_units.is_none() {
                row.real_units = cost.units;
            }
            if row.real_pct.is_none() {
                row.real_pct = cost.pct;
            }
            if row.real_usd.is_none() {
                row.real_usd = cost.usd;
            }
        }
        changed
    }

    pub fn backfill_quota_now(kept: &mut Kept, tools: &Path, rec: &mut Arc<Costs>) {
        let needs = rec.values().any(|r| {
            (r.source.is_empty() && !r.sessions.is_empty())
                || (!r.shipped.is_empty()
                    && r.step().is_agy_signin()
                    && (r.real_quota_pct.is_none() || r.quota_version < QUOTA_VERSION))
        });
        if !needs {
            return;
        }
        let state = DevHome::of(tools).join("state");
        let mark_of = || BackfillMark {
            history: super::kept::mark(&state.join(quota::HISTORY_FILE)),
            costs: super::kept::mark(&itemcosts::file(tools)),
        };
        let mark = mark_of();
        if kept.quota_backfill == Some(mark) {
            return;
        }
        let rec = Arc::make_mut(rec);
        let sources_changed = Self::backfill_sources(kept, tools, rec);
        let quota_changed = Self::backfill_quota(kept, tools, rec);
        if !sources_changed && !quota_changed {
            kept.quota_backfill = Some(mark);
            return;
        }
        let _ = itemcosts::locked(tools, || {
            let mut inner = Kept::default();
            let mut fresh = itemcosts::owned(tools);
            let fresh_sources = Self::backfill_sources(&mut inner, tools, &mut fresh);
            let fresh_quota = Self::backfill_quota(&mut inner, tools, &mut fresh);
            if fresh_sources || fresh_quota {
                itemcosts::save(tools, &fresh);
            }
        });
        kept.quota_backfill = Some(mark_of());
    }
}
