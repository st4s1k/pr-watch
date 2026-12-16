use std::collections::{HashMap, HashSet};

use prw_cards::mergedlists::MergedLists;
use prw_cards::mineband::MineBand;
#[cfg(feature = "plus")]
use prw_cards::minegroups::MineGroups;
use prw_cards::recent::Recent;
use prw_cards::reviewband::ReviewBand;
use prw_cards::reviewqueue::ReviewQueue;
use prw_cards::{Part, Which};
use prw_core::config::Settings;
use prw_core::laststatus::LastStatus;
use prw_core::ticketboard::TicketBoard;
use prw_loop::Timing;
use prw_settings::fields;
use prw_settings::file::ConfigFile;
use prw_store::power::Power;
use prw_store::registry::Registry;
use prw_store::store::Db;
use prw_types::clock;
use prw_types::prkey::PrKey;
use prw_types::statedir::StateDir;
use serde_json::{json, Value};

use crate::error::Read;
use crate::errorslice::ErrorSlice;
use crate::parts::BackendParts;
use crate::routes::Backend;
use crate::runtime::AppRuntime;

pub struct CardRoutes;

impl CardRoutes {
    fn failed(why: impl std::fmt::Display) -> (u16, Value) {
        (500, json!({"error": "failed", "message": why.to_string()}))
    }

    fn answered<E: std::fmt::Display>(read: Result<Value, E>) -> (u16, Value) {
        read.map_or_else(Self::failed, |value| (200, value))
    }

    fn answered_map(read: Result<Option<Value>, Read>) -> (u16, Value) {
        match read {
            Ok(Some(found)) => (200, found),
            Ok(None) => (
                404,
                json!({"ok": false, "message": "Nothing is kept for this PR."}),
            ),
            Err(why) => Self::failed(why),
        }
    }

    pub fn status(runtime: &AppRuntime) -> (u16, Value) {
        Self::answered(Self::state_for(runtime))
    }

    pub fn my_prs_from(
        state_dir: &StateDir,
        conn: &Db,
        board: &dyn TicketBoard,
        answer: &Value,
        now: i64,
    ) -> Value {
        #[cfg(not(feature = "plus"))]
        {
            let _ = (state_dir, conn, board);
            return json!({
                "band": {"cards": [], "groups": []},
                "cover": prw_cards::cover::Cover::of(answer, now),
                "watched": prw_cards::watched::Watched::of(answer),
                "autoReview": answer["autoReview"]["enabled"].as_bool().unwrap_or(true),
                "jiraSignedIn": false,
            });
        }
        #[cfg(feature = "plus")]
        {
            let mut band = MineBand::window(answer, now);
            if let Some(cards) = band["cards"].as_array_mut() {
                for card in cards.iter_mut() {
                    if let Some(ticket) = card["ticket"].as_str().filter(|t| !t.is_empty()) {
                        card["plan"] = json!(prw_tickets::Card::plan_criteria(state_dir, ticket));
                    }
                }
            }
            let asked = Self::asked(state_dir, conn, &band, board);
            MineGroups::stops(&mut band, &asked);
            band["groups"] = Self::groups(&band, &asked);
            json!({
                "band": band,
                "cover": prw_cards::cover::Cover::of(answer, now),
                "watched": prw_cards::watched::Watched::of(answer),
                "autoReview": answer["autoReview"]["enabled"].as_bool().unwrap_or(true),
                "jiraSignedIn": board.signed_in(),
            })
        }
    }

    pub fn my_prs(
        state_dir: &StateDir,
        registry: &Registry,
        parts: &dyn BackendParts,
        runtime: Option<&AppRuntime>,
    ) -> (u16, Value) {
        let now = clock::now();
        let read = Self::read_state(state_dir, registry, parts, runtime)
            .map(|(conn, answer)| Self::my_prs_from(state_dir, &conn, parts.board(), &answer, now));
        Self::answered(read)
    }

    #[cfg(feature = "plus")]
    fn groups(band: &Value, asked: &Value) -> Value {
        let cards = band["cards"].as_array().map_or(&[][..], Vec::as_slice);
        MineGroups::of(cards, asked)
    }

    #[cfg(feature = "plus")]
    fn asked(state_dir: &StateDir, conn: &Db, band: &Value, board: &dyn TicketBoard) -> Value {
        let cards = band["cards"].as_array().map_or(&[][..], Vec::as_slice);
        let tickets: Vec<&str> = cards
            .iter()
            .filter_map(|card| card["ticket"].as_str())
            .filter(|ticket| !ticket.is_empty())
            .collect();
        prw_tickets::Tab::groups_of(state_dir, conn, board, &tickets)
    }

    pub fn reviews(
        state_dir: &StateDir,
        registry: &Registry,
        parts: &dyn BackendParts,
        runtime: Option<&AppRuntime>,
    ) -> (u16, Value) {
        let now = clock::now();
        let read = Self::read_state(state_dir, registry, parts, runtime).map(|(_, answer)| {
            json!({
                "band": ReviewBand::window(&answer, now),
                "cover": prw_cards::cover::Cover::of(&answer, now),
            })
        });
        Self::answered(read)
    }

    pub fn queue(
        state_dir: &StateDir,
        registry: &Registry,
        parts: &dyn BackendParts,
        runtime: Option<&AppRuntime>,
    ) -> (u16, Value) {
        let now = clock::now();
        let read = Self::read_state(state_dir, registry, parts, runtime)
            .map(|(_, answer)| ReviewQueue::window_for(&answer, now, cfg!(feature = "plus")));
        Self::answered(read)
    }

    pub fn panel(
        state_dir: &StateDir,
        registry: &Registry,
        parts: &dyn BackendParts,
        runtime: Option<&AppRuntime>,
    ) -> (u16, Value) {
        let now = clock::now();
        let read = Self::read_state(state_dir, registry, parts, runtime).map(|(_, answer)| {
            prw_cards::panel::Panel::of_for(&answer, now, cfg!(feature = "plus"))
        });
        Self::answered(read)
    }

    pub fn merged(
        state_dir: &StateDir,
        registry: &Registry,
        parts: &dyn BackendParts,
        runtime: Option<&AppRuntime>,
        ask: &HashMap<String, String>,
    ) -> (u16, Value) {
        let now = clock::now();
        let read = Self::read_state(state_dir, registry, parts, runtime).map(|(_, answer)| {
            let repo = ask
                .get("repo")
                .map(String::as_str)
                .filter(|repo| !repo.is_empty());
            MergedLists::window(&answer, repo, now)
        });
        Self::answered(read)
    }

    pub fn history(
        state_dir: &StateDir,
        registry: &Registry,
        parts: &dyn BackendParts,
        runtime: Option<&AppRuntime>,
        ask: &HashMap<String, String>,
    ) -> (u16, Value) {
        let open = ask
            .get("open")
            .is_some_and(|value| value == "1" || value == "true");
        let now = clock::now();
        let open_keys: HashSet<String> = Self::read_state(state_dir, registry, parts, runtime)
            .ok()
            .map(|(_, answer)| {
                MineBand::window(&answer, now)["cards"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|card| card["key"].as_str().map(String::from))
                    .collect()
            })
            .unwrap_or_default();
        let read = if open {
            if let Some(rt) = runtime {
                Self::read_history_live(state_dir, parts, rt, &open_keys, now)
            } else {
                Self::read_history(state_dir, parts, open, &open_keys, now)
            }
        } else {
            Self::read_history(state_dir, parts, open, &open_keys, now)
        };
        Self::answered(read)
    }

    fn read_history_live(
        state_dir: &StateDir,
        parts: &dyn BackendParts,
        rt: &AppRuntime,
        open_keys: &HashSet<String>,
        now: i64,
    ) -> Result<Value, Read> {
        let conn = prw_store::store::Store::open_read(&state_dir.db())?;
        let round = prw_loop::Steps::new(state_dir).shown()["startedAt"]
            .as_str()
            .and_then(clock::parse)
            .unwrap_or(0);
        let hosts = Settings::of(state_dir).hosts();
        let kept = prw_cards::historyfind::HistoryFind::kept(&conn);
        let (found, changed) = match parts.host_or() {
            Ok(account) => {
                prw_cards::historyfind::HistoryFind::fetch_delta(kept, account, &hosts, round, now)
            }
            Err(_) => (kept, false),
        };
        let to_save = found.clone();
        rt.write_blocking(move |w| {
            if changed {
                prw_cards::historyfind::HistoryFind::save(w, &to_save)?;
            }
            prw_cards::historylink::HistoryLink::sync_local(w, &to_save)
        })
        .unwrap_or_else(|why| Err(prw_types::failure::usage(why)))?;
        if parts.board().signed_in() {
            let missing = prw_cards::historylink::HistoryLink::missing_tickets(&conn)?;
            if !missing.is_empty() {
                let fills =
                    prw_cards::historylink::HistoryLink::fetch_tickets(parts.board(), &missing);
                if !fills.is_empty() {
                    rt.write_blocking(move |w| {
                        prw_cards::historylink::HistoryLink::apply_fills(w, &fills)
                    })
                    .unwrap_or_else(|why| Err(prw_types::failure::usage(why)))?;
                }
            }
        }
        let links = prw_cards::prlinks::PrLinks(&conn).all()?;
        let read = prw_store::claimed::Claims(&conn).read();
        Ok(prw_cards::historygroups::HistoryGroups::of(
            &found,
            &links,
            read.as_ref(),
            open_keys,
            now,
        ))
    }

    fn read_history(
        state_dir: &StateDir,
        parts: &dyn BackendParts,
        open: bool,
        open_keys: &HashSet<String>,
        now: i64,
    ) -> Result<Value, Read> {
        let conn = prw_store::store::Store::open_read(&state_dir.db())?;
        Self::read_history_on(state_dir, &conn, parts, open, open_keys, now)
    }

    fn read_history_on(
        state_dir: &StateDir,
        conn: &Db,
        parts: &dyn BackendParts,
        open: bool,
        open_keys: &HashSet<String>,
        now: i64,
    ) -> Result<Value, Read> {
        let round = prw_loop::Steps::new(state_dir).shown()["startedAt"]
            .as_str()
            .and_then(clock::parse)
            .unwrap_or(0);
        let hosts = Settings::of(state_dir).hosts();
        let found = match parts.host_or() {
            Ok(account) if open => prw_cards::historyfind::HistoryFind {
                conn,
                account,
                hosts: &hosts,
                round,
                now,
            }
            .run(true)?,
            _ => prw_cards::historyfind::HistoryFind::kept(conn),
        };
        if open {
            let board = parts.board().signed_in().then(|| parts.board());
            prw_cards::historylink::HistoryLink { conn, board }.run(&found)?;
        }
        let links = prw_cards::prlinks::PrLinks(conn).all()?;
        let read = prw_store::claimed::Claims(conn).read();
        Ok(prw_cards::historygroups::HistoryGroups::of(
            &found,
            &links,
            read.as_ref(),
            open_keys,
            now,
        ))
    }

    pub fn recent(
        state_dir: &StateDir,
        registry: &Registry,
        parts: &dyn BackendParts,
        runtime: Option<&AppRuntime>,
        ask: &HashMap<String, String>,
    ) -> (u16, Value) {
        let repo = ask
            .get("repo")
            .map(String::as_str)
            .filter(|repo| !repo.is_empty());
        let page = ask
            .get("page")
            .and_then(|page| page.parse().ok())
            .unwrap_or(1);
        if let Some(timeline) = runtime.and_then(Self::cached_timeline) {
            return (200, Recent::page(&timeline, repo, page));
        }
        let read = Self::read_state(state_dir, registry, parts, runtime)
            .map(|(_, answer)| Recent::page(&answer["timeline"], repo, page));
        Self::answered(read)
    }

    fn cached_timeline(runtime: &AppRuntime) -> Option<Value> {
        let slices = runtime.slices.load();
        if slices.status["timeline"].is_array() {
            return Some(slices.status["timeline"].clone());
        }
        runtime
            .last
            .recent()
            .filter(|answer| answer["timeline"].is_array())
            .map(|answer| answer["timeline"].clone())
    }

    pub fn summary(
        state_dir: &StateDir,
        registry: &Registry,
        parts: &dyn BackendParts,
    ) -> (u16, Value) {
        let read = prw_store::store::Store::open_read(&state_dir.db())
            .map_err(Read::from)
            .and_then(|conn| {
                prw_cards::Status::of(state_dir, &conn, registry)
                    .summary()
                    .map_err(Read::from)
            })
            .map(|mut answer| {
                let offered = prw_updates::Updates::of(
                    state_dir,
                    parts.git(),
                    parts.feed(),
                    parts.programs(),
                    parts.notifier(),
                )
                .status();
                let new_ver = (offered["behind"].as_u64().unwrap_or(0) > 0)
                    .then(|| offered["newVersion"].clone());
                answer["update"] = new_ver.unwrap_or(Value::Null);
                answer
            });
        Self::answered(read)
    }

    pub fn read_state(
        state_dir: &StateDir,
        registry: &Registry,
        parts: &dyn BackendParts,
        runtime: Option<&AppRuntime>,
    ) -> Result<(Db, Value), Read> {
        let conn = prw_store::store::Store::open_read(&state_dir.db())?;
        let answer = if let Some(rt) = runtime {
            Self::state_on(rt, &conn)?
        } else {
            let mut answer =
                Self::read_state_parts(state_dir, &conn, registry, parts, None, None, &|_| {})?;
            Self::attach_update(state_dir, parts, &mut answer);
            answer
        };
        Ok((conn, answer))
    }

    pub fn state_for(runtime: &AppRuntime) -> Result<Value, Read> {
        let (_, answer) = Self::read_state(
            &runtime.state_dir,
            &runtime.registry,
            &*runtime.parts,
            Some(runtime),
        )?;
        Ok(answer)
    }

    pub fn state_on(runtime: &AppRuntime, conn: &Db) -> Result<Value, Read> {
        let save_seen = |value: &str| {
            let owned = value.to_string();
            let _ = runtime.write_blocking(move |w| {
                prw_store::keep::Keep::on(w).serve_put("providers_seen", &owned)
            });
        };
        let mut answer = Self::read_state_parts(
            &runtime.state_dir,
            conn,
            &runtime.registry,
            &*runtime.parts,
            Some(&runtime.watcher),
            Some(&runtime.last),
            &save_seen,
        )?;
        Self::attach_update(&runtime.state_dir, &*runtime.parts, &mut answer);
        Ok(answer)
    }

    fn attach_update(state_dir: &StateDir, parts: &dyn BackendParts, answer: &mut Value) {
        let update = prw_updates::Updates::of(
            state_dir,
            parts.git(),
            parts.feed(),
            parts.programs(),
            parts.notifier(),
        )
        .status();
        answer["update"] = update;
    }

    pub fn read_state_parts(
        state_dir: &StateDir,
        conn: &Db,
        registry: &Registry,
        parts: &dyn BackendParts,
        watcher: Option<&prw_loop::Watcher>,
        last: Option<&LastStatus>,
        save_seen: &dyn Fn(&str),
    ) -> Result<Value, Read> {
        let started = LastStatus::start();
        let mut answer = prw_cards::Status::of(state_dir, conn, registry).json(
            clock::now(),
            parts.host(),
            &|key| prw_tickets::LocalWork::passed(state_dir, key),
        )?;
        Self::add_header(state_dir, conn, parts, watcher, save_seen, &mut answer);
        prw_sessions::page::Page::on_cards(conn, &mut answer)?;
        prw_reviews::Runs::on_cards(conn, &mut answer)?;
        prw_fix::thread::Lines::on_cards(
            conn,
            state_dir,
            parts.git(),
            parts.host(),
            clock::now(),
            &mut answer,
        )?;
        for pr in answer["myPrs"].as_array_mut().into_iter().flatten() {
            if let Some(ticket) = pr["ticket"].as_str().filter(|t| !t.is_empty()) {
                if let Some(claim) = prw_tickets::Claimer::card_of(conn, ticket) {
                    pr["ticketClaim"] = claim;
                }
            }
        }
        prw_cards::minestate::on_cards(&mut answer, clock::now());
        if let Some(last) = last {
            last.keep(started, &answer);
        }
        Ok(answer)
    }

    fn offline_watcher_status(state_dir: &StateDir) -> Value {
        let now = clock::now();
        let (timing, minutes) = (Timing::read(state_dir), clock::local_minutes(now));
        prw_loop::Facts {
            off: Power::of(state_dir).is_off(),
            asked: false,
            checking: false,
            paused: None,
            last: None,
            checks: 0,
        }
        .watcher(state_dir, &timing, minutes, now)
    }

    fn add_header(
        state_dir: &StateDir,
        conn: &Db,
        parts: &dyn BackendParts,
        watcher: Option<&prw_loop::Watcher>,
        save_seen: &dyn Fn(&str),
        answer: &mut Value,
    ) {
        let now = clock::now();
        let (timing, minutes) = (Timing::read(state_dir), clock::local_minutes(now));
        let rules = fields::page();
        let mut watcher_json = watcher.map_or_else(
            || Self::offline_watcher_status(state_dir),
            prw_loop::Watcher::status,
        );
        watcher_json["intervalRules"] =
            json!({"check": rules["check_interval"], "after": rules["after_hours_interval"]});
        answer["health"] = prw_loop::Facts::health(&watcher_json);
        answer["watcher"] = watcher_json;
        let today = prw_reviews::Day::started(conn, now).unwrap_or(0);
        answer["autoReview"] =
            ConfigFile::of(state_dir).auto_review(today, minutes, timing.after_hours());
        answer["background"] = prw_reviews::View::background(conn, state_dir);
        let mut running: Vec<String> = prw_sessions::page::Page::solving(conn)
            .map(|solving| solving.into_keys().collect())
            .unwrap_or_default();
        running.sort();
        answer["autoRebase"] = json!({"on": Settings::of(state_dir).auto_rebase(), "running": running, "summary": null});
        if let Some(errors) = ErrorSlice::of(conn).read(now) {
            answer["errors"] = errors["errors"].clone();
            answer["notices"] = errors["notices"].clone();
        }
        if let Ok(badge) = prw_sessions::view::View::of(parts.sessions(), conn).badge() {
            answer["sessions"] = badge;
        }
        let ui = Backend::look_on(conn);
        answer["whatsNewSeen"] = ui["whatsNewSeen"].clone();
        answer["ui"] = ui;
        answer["bothProviders"] =
            json!(prw_core::cli::providers::Providers::new(state_dir).both_signed_in());
        answer["providerNote"] = Self::provider_note(state_dir, conn, save_seen);
        answer["cliSource"] = json!(prw_core::cli::sourcewords::SourceWords::for_state(
            state_dir,
            &Settings::of(state_dir),
            &|kind, pick| prw_sessions::handover::Handover::starts_on(
                conn, state_dir, pick, kind, now
            ),
        ));
        answer["plusMigration"] = json!(
            !cfg!(feature = "plus")
                && prw_updates::Migration::uses_plus_features(state_dir, Some(conn))
                && !prw_updates::Migration::is_dismissed(conn)
        );
    }

    pub(crate) fn provider_note(
        state_dir: &StateDir,
        conn: &Db,
        save_seen: &dyn Fn(&str),
    ) -> Value {
        let net = prw_core::cli::providers::Providers::new(state_dir);
        let signed: Vec<&str> = prw_core::cli::Cli::ALL
            .into_iter()
            .filter(|cli| net.login_state_for(*cli).is_none())
            .map(prw_core::cli::Cli::word)
            .collect();
        Self::provider_note_for(state_dir, conn, &signed, save_seen)
    }

    fn persist_first_cli(state_dir: &StateDir, word: &str) {
        let unset = Settings::of(state_dir)
            .setting("sessions")
            .get("cli")
            .and_then(Value::as_str)
            .and_then(prw_core::cli::Cli::parse)
            .is_none();
        if unset && prw_core::cli::Cli::parse(word).is_some() {
            let _ = prw_settings::apply::Apply::of(state_dir).set(
                "sessions.cli",
                &json!(word),
                "first signed-in provider",
            );
        }
    }

    pub(crate) fn provider_note_for(
        state_dir: &StateDir,
        conn: &Db,
        signed: &[&str],
        save_seen: &dyn Fn(&str),
    ) -> Value {
        let kept = prw_store::keep::Keep::on(conn)
            .serve_get("providers_seen")
            .ok()
            .flatten()
            .and_then(|raw| serde_json::from_str::<Value>(&raw).ok());
        match kept {
            None => {
                if !signed.is_empty() {
                    if let [first] = signed {
                        if prw_core::cli::Cli::parse(first).is_some_and(|cli| {
                            cli != prw_core::cli::Cli::picked(&Settings::of(state_dir))
                        }) {
                            Self::persist_first_cli(state_dir, first);
                        }
                    }
                    let note = json!({"seen": signed, "dismissed": signed.len() > 1});
                    save_seen(&note.to_string());
                }
                Value::Null
            }
            Some(note) => {
                if note["dismissed"] == true || signed.len() < 2 {
                    return Value::Null;
                }
                let seen: Vec<&str> = note["seen"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_str)
                    .collect();
                if let [first] = seen.as_slice() {
                    Self::persist_first_cli(state_dir, first);
                }
                let new_cli = prw_core::cli::Cli::ALL
                    .into_iter()
                    .find(|cli| !seen.contains(&cli.word()));
                let Some(other) = new_cli else {
                    return Value::Null;
                };
                let default_cli = prw_core::cli::Cli::picked(&Settings::of(state_dir));
                let default = if default_cli == other {
                    other.other()
                } else {
                    default_cli
                };
                json!({"other": other.name(), "default": default.name()})
            }
        }
    }

    pub fn put_state(runtime: &AppRuntime, answer: &mut Value) {
        match Self::state_for(runtime) {
            Ok(state) => answer["status"] = state,
            Err(_) => {
                answer.as_object_mut().map(|map| map.remove("status"));
            }
        }
    }

    pub fn reviewed(
        state_dir: &StateDir,
        registry: &Registry,
        ask: &HashMap<String, String>,
    ) -> (u16, Value) {
        Self::answered_map(Self::review_read(state_dir, registry, ask))
    }

    fn review_read(
        state_dir: &StateDir,
        registry: &Registry,
        ask: &HashMap<String, String>,
    ) -> Result<Option<Value>, Read> {
        let number = ask
            .get("number")
            .and_then(|n| n.parse().ok())
            .unwrap_or_default();
        let key = ask
            .get("repo")
            .and_then(|repo| repo.parse().ok())
            .map_or_else(|| PrKey::empty(number), |repo| PrKey::new(repo, number))
            .to_string();
        let conn = prw_store::store::Store::open_read(&state_dir.db())?;
        prw_cards::Card::all_in(&conn, registry, state_dir)
            .and_then(|cards| {
                let card = cards.iter().find(|card| card.key == key);
                card.map(|card| prw_cards::ReviewMap::new(card).json(&conn, &cards))
                    .transpose()
            })
            .map_err(Read::from)
    }

    pub fn map(
        state_dir: &StateDir,
        registry: &Registry,
        ask: &HashMap<String, String>,
        which: Which,
    ) -> (u16, Value) {
        Self::answered_map(Self::map_read(state_dir, registry, ask, which))
    }

    pub fn stages(
        state_dir: &StateDir,
        registry: &Registry,
        ask: &HashMap<String, String>,
    ) -> (u16, Value) {
        let map = if ask.contains_key("review") {
            Self::review_read(state_dir, registry, ask)
        } else {
            Self::map_read(state_dir, registry, ask, Which::Pr)
        };
        let read =
            map.map(|map| map.and_then(|map| prw_cards::Stages::of(&map, registry, clock::now())));
        Self::answered_map(read)
    }

    fn map_read(
        state_dir: &StateDir,
        registry: &Registry,
        ask: &HashMap<String, String>,
        which: Which,
    ) -> Result<Option<Value>, Read> {
        let (key, which) = if let Some(ticket) = ask.get("ticket") {
            (ticket.clone(), Which::Ticket)
        } else {
            let number = ask
                .get("number")
                .and_then(|n| n.parse().ok())
                .unwrap_or_default();
            let key = ask
                .get("repo")
                .and_then(|repo| repo.parse().ok())
                .map_or_else(|| PrKey::empty(number), |repo| PrKey::new(repo, number))
                .to_string();
            (key, which)
        };
        let conn = prw_store::store::Store::open_read(&state_dir.db())?;
        if let Some(story) = ask
            .get("ticket")
            .and_then(|ticket| (prw_tickets::StoryMap { story: ticket }).of(&conn))
        {
            return Ok(Some(story));
        }
        let stopped = matches!(which, Which::Ticket)
            && prw_tickets::Button {
                conn: &conn,
                key: &key,
            }
            .stopped(state_dir);
        which
            .map(&conn, registry, &key, stopped)
            .map_err(Read::from)
    }

    pub fn parted(registry: &Registry, ask: &HashMap<String, String>) -> (u16, Value) {
        Self::picture(
            registry,
            Part::named(ask.get("part").map_or("pr", String::as_str)),
        )
    }

    pub fn picture(registry: &Registry, part: Option<Part>) -> (u16, Value) {
        match part.and_then(|part| part.diagram(registry)) {
            Some((svg, css)) => (200, json!({"ok": true, "svg": svg, "css": css})),
            None => (400, json!({"ok": false, "message": "No such part."})),
        }
    }
}

#[cfg(test)]
#[path = "tests/cards.rs"]
mod tests;
