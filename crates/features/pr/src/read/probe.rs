use std::collections::{HashMap, HashSet};

use prw_core::githost::{PrSign, RepoProbe};
use prw_core::log::OrLog;
use prw_store::keep::Keep;
use prw_store::store::Db;
use prw_types::prkey::{PrKey, PrNumber};
use prw_types::settings;
use prw_types::{GitLogin, TicketKey};
use serde::{Deserialize, Serialize};

use crate::compare::KeptCompare;
use crate::picture::Picture;
use crate::pictureshelf::PictureShelf;

pub const REPO_PROBE: &str = "repo-probe";
pub const PR_SIGN: &str = "pr-sign";
const PROBE_PAGE: u64 = 100;

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(default)]
pub struct RepoStamp {
    pub pushed_at: Option<String>,
    pub open: Vec<PrNumber>,
    pub ticket_keys: Vec<String>,
    pub branches: Vec<String>,
    pub main_runs: String,
    pub teams: Option<Vec<String>>,
    pub force_full: bool,
}

impl RepoStamp {
    pub fn sorted_teams(teams: Option<&[String]>) -> Option<Vec<String>> {
        teams.map(|list| {
            let mut out = list.to_vec();
            out.sort();
            out.dedup();
            out
        })
    }

    pub fn sorted_open(open: &[PrNumber]) -> Vec<PrNumber> {
        let mut out = open.to_vec();
        out.sort_by_key(|n| n.get());
        out.dedup();
        out
    }

    pub fn sorted_keys(keys: &[TicketKey]) -> Vec<String> {
        let mut out: Vec<String> = keys.iter().map(|k| k.as_str().to_string()).collect();
        out.sort();
        out.dedup();
        out
    }

    #[must_use]
    pub fn main_runs_of(self, kept: &RepoStamp) -> RepoStamp {
        RepoStamp {
            main_runs: kept.main_runs.clone(),
            ..self
        }
    }

    #[must_use]
    pub fn branches_of(self, kept: &RepoStamp) -> RepoStamp {
        RepoStamp {
            pushed_at: kept.pushed_at.clone(),
            open: kept.open.clone(),
            ticket_keys: kept.ticket_keys.clone(),
            branches: kept.branches.clone(),
            ..self
        }
    }
}

#[derive(Clone, Default)]
pub struct RepoProbeCache {
    pub stamp: Option<RepoStamp>,
    pub main_ci_ok: bool,
    pub pictures: HashMap<PrNumber, Picture>,
    pub signs: HashMap<PrNumber, String>,
    pub names: HashMap<GitLogin, String>,
}

impl RepoProbeCache {
    pub fn is_warm(&self) -> bool {
        self.stamp.as_ref().is_some_and(|s| !s.force_full)
    }
}

pub struct LoadedProbeCache {
    pub caches: HashMap<String, RepoProbeCache>,
    pub kept_compares: HashMap<String, KeptCompare>,
}

pub struct ProbeCache;

impl ProbeCache {
    pub fn load(
        conn: &Db,
        shelf: &PictureShelf,
        repos: &[settings::Repo],
        open: &[String],
        again: &[String],
    ) -> LoadedProbeCache {
        let keep = Keep::on(conn);
        let mut caches: HashMap<String, RepoProbeCache> = HashMap::new();
        for repo in repos {
            let stamp = keep
                .note_get(REPO_PROBE, repo.name.as_str())
                .ok()
                .flatten()
                .and_then(|text| serde_json::from_str::<RepoStamp>(&text).ok());
            let main_ci_ok = crate::mainred::Main::of(repo.name.as_str())
                .ci(conn)
                .is_some_and(|ci| ci["error"].is_null() && ci["state"].is_string());
            caches.insert(
                repo.name.to_string(),
                RepoProbeCache {
                    stamp,
                    main_ci_ok,
                    ..RepoProbeCache::default()
                },
            );
        }
        let mut kept_compares = HashMap::new();
        for key in open {
            Self::load_pr(
                conn,
                &keep,
                shelf,
                &mut caches,
                &mut kept_compares,
                key,
                true,
            );
        }
        for key in again {
            Self::load_pr(
                conn,
                &keep,
                shelf,
                &mut caches,
                &mut kept_compares,
                key,
                false,
            );
        }
        LoadedProbeCache {
            caches,
            kept_compares,
        }
    }

    fn load_pr(
        conn: &Db,
        keep: &Keep<'_, Db>,
        shelf: &PictureShelf,
        caches: &mut HashMap<String, RepoProbeCache>,
        kept_compares: &mut HashMap<String, KeptCompare>,
        key: &str,
        keep_compare: bool,
    ) {
        let Ok(parsed) = key.parse::<PrKey>() else {
            return;
        };
        let Some(picture) = shelf.kept(conn, key) else {
            return;
        };
        if keep_compare {
            if let Some(compared) = picture.compared.clone() {
                kept_compares.insert(key.to_string(), compared);
            }
        }
        let Some(cache) = caches.get_mut(parsed.repo()) else {
            return;
        };
        let number = parsed.number();
        if let Ok(login) = picture.author.parse::<GitLogin>() {
            if let Some(name) = keep.name_of(&login).ok().flatten() {
                cache.names.insert(login, name);
            }
        }
        if let Some(sign) = keep.note_get(PR_SIGN, key).ok().flatten() {
            cache.signs.insert(number, sign);
        }
        cache
            .pictures
            .entry(number)
            .or_insert_with(|| (*picture).clone());
    }

    pub fn mark_force_full(conn: &Db, repo: &str) {
        let keep = Keep::on(conn);
        let Some(text) = keep.note_get(REPO_PROBE, repo).ok().flatten() else {
            return;
        };
        let Ok(mut stamp) = serde_json::from_str::<RepoStamp>(&text) else {
            return;
        };
        stamp.force_full = true;
        if let Ok(updated) = serde_json::to_string(&stamp) {
            keep.note_put(REPO_PROBE, repo, &updated)
                .or_log("repo-probe force_full");
        }
    }
}

#[derive(Default)]
struct ClassifyState {
    seen: HashSet<PrNumber>,
    reused: Vec<ReusedPr>,
    need_full: Vec<PrNumber>,
}

impl ClassifyState {
    fn classify_known(
        &mut self,
        cache: &RepoProbeCache,
        probe: &RepoProbe,
        known: &[PrNumber],
        teams_changed: bool,
    ) {
        let open_set: HashSet<PrNumber> = probe.open.iter().copied().collect();
        for &num in known {
            if !self.seen.insert(num) {
                continue;
            }
            if !open_set.contains(&num) {
                self.need_full.push(num);
                continue;
            }
            let (Some(sign), Some(prev_pic), Some(prev_fp)) = (
                probe.prs.get(&num),
                cache.pictures.get(&num),
                cache.signs.get(&num),
            ) else {
                self.need_full.push(num);
                continue;
            };
            let forced = *prev_fp != sign.fingerprint()
                || prev_pic.flags.unsure
                || !prev_pic.hide_refused.is_empty()
                || prev_pic.team_ask.unread
                || teams_changed
                || sign.threads_total > PROBE_PAGE
                || sign.contexts_total > PROBE_PAGE;
            if forced {
                self.need_full.push(num);
            } else {
                self.reused.push(ReusedPr::probed(num, sign));
            }
        }
    }

    fn classify_merged(&mut self, cache: &RepoProbeCache, probe: &RepoProbe, merged: &[PrNumber]) {
        for &num in merged {
            if !self.seen.insert(num) {
                continue;
            }
            let same = cache.pictures.get(&num).is_some_and(|pic| {
                probe
                    .merged_tips
                    .get(&num)
                    .is_some_and(|tip| pic.branch_state.stands_at(tip.as_ref()))
                    && pic.hide_refused.is_empty()
            });
            if same {
                self.reused.push(ReusedPr::kept(num));
            } else {
                self.need_full.push(num);
            }
        }
    }
}

pub struct MergeAnswer {
    pub mergeable: String,
    pub merge_state: String,
}

pub struct ReusedPr {
    pub number: PrNumber,
    pub ran: Option<Vec<String>>,
    pub merge: Option<MergeAnswer>,
}

impl ReusedPr {
    pub fn probed(number: PrNumber, sign: &PrSign) -> ReusedPr {
        ReusedPr {
            number,
            ran: (sign.contexts_total <= PROBE_PAGE).then(|| sign.ran()),
            merge: Some(MergeAnswer {
                mergeable: sign.mergeable.clone(),
                merge_state: sign.merge_state_status.clone(),
            }),
        }
    }

    pub fn kept(number: PrNumber) -> ReusedPr {
        ReusedPr {
            number,
            ran: None,
            merge: None,
        }
    }
}

pub struct ProbePlan {
    pub reused: Vec<ReusedPr>,
    pub need_full: Vec<PrNumber>,
    pub need_main_runs: bool,
    pub need_branches: bool,
    pub kept_branches: Vec<String>,
}

impl ProbePlan {
    pub fn of(
        cache: &RepoProbeCache,
        probe: &RepoProbe,
        known: &[PrNumber],
        merged: &[PrNumber],
        ticket_keys: &[TicketKey],
        cur_teams: Option<&[String]>,
    ) -> ProbePlan {
        let default_stamp = RepoStamp::default();
        let stamp = cache.stamp.as_ref().unwrap_or(&default_stamp);
        let teams_changed = stamp.teams.is_none()
            || cur_teams.is_none()
            || stamp.teams != RepoStamp::sorted_teams(cur_teams);

        let mut state = ClassifyState::default();
        state.classify_known(cache, probe, known, teams_changed);
        for &num in &probe.open {
            if state.seen.insert(num) {
                state.need_full.push(num);
            }
        }
        state.classify_merged(cache, probe, merged);

        let main_runs_fp = probe.main_runs.fingerprint();
        let need_main_runs = !cache.main_ci_ok
            || stamp.main_runs.is_empty()
            || stamp.main_runs != main_runs_fp
            || probe.main_runs.contexts_total > PROBE_PAGE;
        let sorted_open = RepoStamp::sorted_open(&probe.open);
        let sorted_keys = RepoStamp::sorted_keys(ticket_keys);
        let need_branches = !ticket_keys.is_empty()
            && (stamp.pushed_at.as_deref() != Some(probe.pushed_at.as_str())
                || stamp.open != sorted_open
                || stamp.ticket_keys != sorted_keys);
        let kept_branches = if ticket_keys.is_empty() || need_branches {
            Vec::new()
        } else {
            stamp.branches.clone()
        };

        ProbePlan {
            reused: state.reused,
            need_full: state.need_full,
            need_main_runs,
            need_branches,
            kept_branches,
        }
    }
}
