use crate::check::{Place, Round, Step};
use crate::prjob::{Enqueued, JobSpawning, PrWork};
use crate::store::Rx;
use prw_core::table::TableDef;
use std::collections::HashSet;
use std::sync::Arc;

#[derive(Clone, Copy, Debug)]
pub struct Rule {
    pub name: &'static str,
    pub check: fn(&Rx<'_>, &str) -> Option<String>,
}

#[derive(Clone, Default)]
pub struct Registry {
    tables: Vec<TableDef>,
    steps: Vec<(Place, Step)>,
    rules: Vec<(&'static str, &'static str, Rule)>,
    jobs: Option<Arc<dyn JobSpawning>>,
}

impl Registry {
    pub fn run_jobs_on(&mut self, jobs: Arc<dyn JobSpawning>) {
        self.jobs = Some(jobs);
    }

    pub fn hands_over(&self) -> bool {
        self.jobs.is_some()
    }

    pub fn hand_over(&self, key: &str, work: PrWork) -> Option<Enqueued> {
        self.jobs.as_ref().and_then(|jobs| jobs.spawn(key, work))
    }

    pub fn is_running(&self, key: &str) -> bool {
        self.jobs.as_ref().is_some_and(|jobs| jobs.is_running(key))
    }

    pub fn running(&self) -> HashSet<String> {
        self.jobs
            .as_ref()
            .map_or_else(HashSet::new, |jobs| jobs.running())
    }

    pub fn add(&mut self, table: TableDef) {
        self.tables.push(table);
    }

    pub fn add_step(&mut self, place: Place, step: impl Fn(&mut Round) + Send + Sync + 'static) {
        self.steps.push((place, Arc::new(step)));
    }

    pub fn add_rule(&mut self, table: &'static str, states: &[&'static str], rule: Rule) {
        self.rules
            .extend(states.iter().map(|&state| (table, state, rule)));
    }

    pub fn broken_rule(
        &self,
        rx: &Rx<'_>,
        table: &str,
        state: &str,
        key: &str,
    ) -> Option<(&'static str, String)> {
        self.rules
            .iter()
            .filter(|(tbl, id, _)| *tbl == table && *id == state)
            .find_map(|(_, _, rule)| (rule.check)(rx, key).map(|why| (rule.name, why)))
    }

    pub fn steps(&self, place: Place) -> impl Iterator<Item = Step> + '_ {
        self.steps
            .iter()
            .filter(move |(at, _)| *at == place)
            .map(|(_, step)| Arc::clone(step))
    }

    pub fn table(&self, name: &str) -> Option<&TableDef> {
        self.tables.iter().find(|table| table.name == name)
    }

    pub fn tables(&self) -> &[TableDef] {
        &self.tables
    }

    pub fn names(&self) -> Vec<&'static str> {
        self.tables.iter().map(|table| table.name).collect()
    }
}
