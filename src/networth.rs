// The networth of a player, from the scripts of skyhelper-networth in a JavaScript engine. They get
// no files and no network.
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::mpsc;
use std::thread;

use serde_json::Value;
use tokio::sync::oneshot;

use crate::bridge::{CalculatedNetworth, NetworthFailure, NetworthQuestion, NetworthTable};
use crate::telemetry::{NOT_THE_JSON, warn_failed};

mod engine;
mod nbt;
#[cfg(test)]
mod tests;

use engine::{Calculated, Failure, LIMITS, Limits};

// A question holds the whole profile of a player, so only a few wait.
const QUEUE: usize = 8;
const FULL: &str = "the queue of the networth engine is full";

// The engine may use a stack of 1 MB, and the default of a thread is smaller with musl.
const STACK: usize = 4 << 20;

enum Job {
    Load(
        NetworthTable,
        String,
        oneshot::Sender<Result<(), &'static str>>,
    ),
    Calculate(
        Box<NetworthQuestion>,
        oneshot::Sender<Result<Calculated, Failure>>,
    ),
}

// The engine has a thread of its own, which also keeps the prices and the items.
#[derive(Clone)]
pub struct Networth {
    jobs: mpsc::SyncSender<Job>,
}

impl Networth {
    pub fn start() -> Self {
        Self::with_limits(LIMITS)
    }

    pub(super) fn with_limits(limits: Limits) -> Self {
        let (jobs, waiting) = mpsc::sync_channel(QUEUE);
        thread::Builder::new()
            .name("networth".into())
            .stack_size(STACK)
            .spawn(move || run(&waiting, &limits))
            .expect("the system starts a thread");
        Self { jobs }
    }

    // An answer that is no table fails, as does one that finds the queue full, and the old table
    // stays.
    pub async fn load(&self, table: NetworthTable, body: String) -> Result<(), &'static str> {
        let (answer, loaded) = oneshot::channel();
        (self.jobs.try_send(Job::Load(table, body, answer))).map_err(|_| FULL)?;
        loaded
            .await
            .unwrap_or(Err("the read of the table panicked"))
    }

    pub async fn calculate(
        &self,
        question: NetworthQuestion,
    ) -> Result<CalculatedNetworth, NetworthFailure> {
        let (answer, calculated) = oneshot::channel();
        let failure = |reason: &str| Failure {
            kind: NetworthFailure::Other,
            reason: reason.into(),
        };
        let job = Job::Calculate(Box::new(question), answer);
        let calculated = match self.jobs.try_send(job) {
            Ok(()) => (calculated.await).unwrap_or_else(|_| Err(failure("the lookup panicked"))),
            Err(_) => Err(failure(FULL)),
        };
        let calculated = calculated.map_err(|failure| {
            warn_failed!(failure, "cannot calculate a networth");
            failure.kind
        })?;
        let without_cosmetics = calculated.without_cosmetics.inspect_err(|failure| {
            warn_failed!(failure, "cannot calculate a networth without cosmetics");
        });
        Ok(CalculatedNetworth {
            total: calculated.total,
            without_cosmetics: without_cosmetics.ok(),
        })
    }
}

// A panic ends only its job, whose caller then learns that it failed.
fn run(waiting: &mpsc::Receiver<Job>, limits: &Limits) {
    let (mut prices, mut items) = (String::new(), String::new());
    for job in waiting {
        let _ = catch_unwind(AssertUnwindSafe(|| match job {
            Job::Load(table, body, answer) => {
                let kept = match table {
                    NetworthTable::Prices => prices_of(&body).map(|table| prices = table),
                    NetworthTable::Items => items_of(&body).map(|table| items = table),
                };
                let _ = answer.send(kept.ok_or(NOT_THE_JSON));
            }
            Job::Calculate(question, answer) => {
                let _ = answer.send(engine::calculate(&prices, &items, &question, limits));
            }
        }));
    }
}

fn prices_of(body: &str) -> Option<String> {
    let table: Value = serde_json::from_str(body).ok()?;
    let mut prices = table.as_object()?.values();
    prices.any(Value::is_number).then(|| table.to_string())
}

// The texture of each item makes up most of the answer, and no price depends on it.
fn items_of(body: &str) -> Option<String> {
    let mut table: Value = serde_json::from_str(body).ok()?;
    let items = table.get_mut("items")?.as_array_mut()?;
    for item in items.iter_mut() {
        item.as_object_mut()?.remove("skin");
    }
    (!items.is_empty()).then(|| table.to_string())
}
