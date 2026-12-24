use super::cargo::{Checks, SlotWait};
use super::cicheck::{CiCheck, CiOutcome, OWN_BRANCHES};
use super::cirun::CiRun;
use super::ciworld::RealCi;
use super::clock::Clock;
use super::git::{CloudChecks, Git};
use super::push::Push;
use super::release::ShipRelease;
use super::savedchecks::SavedChecks;
use super::train::{RedFail, StackedCar, TrainCar};
use super::trainworld::TrainReal;
use super::trylock::TryLock;
use super::world::Real;
use super::wrong::Failing;
use super::MAIN;
use crate::cmds::files;
use serde::{Deserialize, Serialize};
use std::cell::RefCell;
use std::fs;
use std::path::PathBuf;

#[derive(Clone, Debug, PartialEq)]
pub enum Own {
    Running,
    Green,
    Red(RedFail),
}

pub trait OwnChecks {
    fn own_start(&self, _car: &TrainCar) {}
    fn own_of(&self, _car: &TrainCar) -> Option<Own> {
        None
    }
    fn own_end(&self, _car: &TrainCar) {}
    fn take_out(&self, _car: &TrainCar) -> bool {
        false
    }
    fn a_car_is_red_alone(&self, stacked: &[StackedCar]) -> bool {
        stacked.len() >= 2
            && stacked
                .iter()
                .any(|item| matches!(self.own_of(&item.car), Some(Own::Red(_))))
    }
    fn proven_on(&self, main: &str, stacked: &[StackedCar]) -> Option<StackedCar>;
}

#[derive(Serialize, Deserialize)]
enum SavedOwn {
    Running,
    Green,
    Red {
        bad: Vec<String>,
        log: String,
        checks: Option<SavedChecks>,
    },
}

impl SavedOwn {
    fn from_own(own: &Own) -> Self {
        match own {
            Own::Running => Self::Running,
            Own::Green => Self::Green,
            Own::Red(fail) => Self::Red {
                bad: fail.bad.clone(),
                log: fail.log.clone(),
                checks: SavedChecks::of(&fail.failing),
            },
        }
    }

    fn into_own(self) -> Own {
        match self {
            Self::Running => Own::Running,
            Self::Green => Own::Green,
            Self::Red { bad, log, checks } => Own::Red(RedFail {
                bad,
                log,
                failing: SavedChecks::failing(checks),
            }),
        }
    }
}

struct Going {
    id: String,
    branch: &'static str,
    checks: Checks,
    run: CiRun,
}

enum Turn {
    New,
    Ready(Checks),
    Going(Box<Going>),
    Over,
}

pub struct OwnReal<'a> {
    real: &'a Real,
    turn: RefCell<Turn>,
}

impl<'a> OwnReal<'a> {
    pub(super) fn of(real: &'a Real) -> Self {
        Self {
            real,
            turn: RefCell::new(Turn::New),
        }
    }

    pub fn quick_for_own(
        clock: &dyn Clock,
        release: &dyn ShipRelease,
        sha: &str,
        checks: &Checks,
    ) -> Result<(), Option<Own>> {
        match Push::quick_checked(clock, release, sha, checks, SlotWait::Block) {
            Ok(_) => Ok(()),
            Err(Some(b)) => Err(Some(Own::Red(RedFail {
                bad: b.bad,
                log: b.log,
                failing: b.failing,
            }))),
            Err(None) => Err(None),
        }
    }

    pub(super) fn start(&self, car: &TrainCar) {
        let checks = match self.turn.replace(Turn::Over) {
            Turn::New => match self.needs(car) {
                Some(checks) => {
                    match Self::quick_for_own(self.real, self.real, &car.sha, &checks) {
                        Ok(()) => checks,
                        Err(Some(red)) => {
                            self.save(car, &red);
                            return;
                        }
                        Err(None) => return,
                    }
                }
                None => return,
            },
            Turn::Ready(checks) => checks,
            other => {
                self.turn.replace(other);
                return;
            }
        };
        let Some(branch) = OWN_BRANCHES
            .into_iter()
            .find(|branch| TryLock::take(&self.slot(branch)))
        else {
            self.turn.replace(Turn::Ready(checks));
            return;
        };
        let ci = RealCi::from(self.real, &car.sha);
        let Some(run) = CiCheck::own_start(&ci, &car.sha, branch) else {
            TryLock::free(&self.slot(branch));
            return;
        };
        self.save(car, &Own::Running);
        self.turn.replace(Turn::Going(Box::new(Going {
            id: car.id.clone(),
            branch,
            checks,
            run,
        })));
    }

    pub(super) fn look(&self, car: &TrainCar) -> Option<Own> {
        if car.pid == std::process::id() && self.mark(&car.id).exists() {
            self.stop(car, Turn::Over);
            self.forget(car);
            return None;
        }
        let turn = self.turn.replace(Turn::Over);
        let next = match turn {
            Turn::Going(going) if going.id == car.id => self.step(car, going),
            other => other,
        };
        self.turn.replace(next);
        self.saved(car)
    }

    pub(super) fn end(&self, car: &TrainCar) {
        if car.pid == std::process::id() {
            self.stop(car, Turn::New);
            self.forget(car);
        } else {
            let mark = self.mark(&car.id);
            let _ = mark.parent().map(fs::create_dir_all);
            let _ = files::put_unique(&mark, "");
        }
    }

    pub(super) fn saved(&self, car: &TrainCar) -> Option<Own> {
        let text = fs::read_to_string(self.file(car)).ok()?;
        let own = serde_json::from_str::<SavedOwn>(&text).ok()?.into_own();
        (own != Own::Running || Self::alive(car)).then_some(own)
    }

    pub(super) fn forget(&self, car: &TrainCar) {
        let _ = fs::remove_file(self.file(car));
        self.unmark(&car.id);
    }

    pub(super) fn unmark(&self, id: &str) {
        let _ = fs::remove_file(self.mark(id));
    }

    pub(super) fn alive(car: &TrainCar) -> bool {
        i32::try_from(car.pid).is_ok_and(|pid| pid > 0 && files::alive(pid))
    }

    fn needs(&self, car: &TrainCar) -> Option<Checks> {
        if self.real.cloud_checked(&car.sha) {
            self.save(car, &Own::Green);
            return None;
        }
        let files = self.real.changed_in(&format!("{MAIN}...{}", car.sha));
        let checks = Checks::of_changed(files.as_deref());
        let wanted = !checks.is_empty() && RealCi::has_github_origin(self.real);
        wanted.then_some(checks)
    }

    fn stop(&self, car: &TrainCar, after: Turn) {
        if let Turn::Going(mut going) = self.turn.replace(after) {
            going.run.cancel(&RealCi::from(self.real, &car.sha));
            TryLock::free(&self.slot(going.branch));
        }
    }

    fn step(&self, car: &TrainCar, mut going: Box<Going>) -> Turn {
        let ci = RealCi::from(self.real, &car.sha);
        let Some(outcome) = CiCheck::own_look(&ci, &mut going.run) else {
            return Turn::Going(going);
        };
        match outcome {
            CiOutcome::Green { .. } => self.save(car, &Own::Green),
            CiOutcome::Red { bad, log } => self.save(
                car,
                &Own::Red(RedFail {
                    bad,
                    log,
                    failing: Failing::Cargo(going.checks),
                }),
            ),
            CiOutcome::Unavailable(_) => self.forget(car),
        }
        TryLock::free(&self.slot(going.branch));
        Turn::Over
    }

    fn save(&self, car: &TrainCar, own: &Own) {
        let path = self.file(car);
        let _ = path.parent().map(fs::create_dir_all);
        if let Ok(json) = serde_json::to_string(&SavedOwn::from_own(own)) {
            let _ = files::put_unique(&path, &format!("{json}\n"));
        }
    }

    fn file(&self, car: &TrainCar) -> PathBuf {
        self.path(&car.id, "json")
    }

    fn mark(&self, id: &str) -> PathBuf {
        self.path(id, "stop")
    }

    fn path(&self, id: &str, kind: &str) -> PathBuf {
        self.real
            .state("train-own")
            .join(format!("{}.{kind}", TrainReal::safe_id(id)))
    }

    fn slot(&self, branch: &str) -> PathBuf {
        let name = branch.rsplit('/').next().unwrap_or(branch);
        self.real.state(&format!(".{name}.lock"))
    }
}
