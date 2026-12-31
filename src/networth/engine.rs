use std::cell::Cell;
use std::fmt;
use std::rc::Rc;
use std::time::{Duration, Instant};

use rquickjs::context::EvalOptions;
use rquickjs::function::Func;
use rquickjs::{
    CatchResultExt, Context, Ctx, Exception, Function, Object, Promise, Runtime, Value,
};
use serde_json::json;

use super::nbt::{self, Budget};
use crate::bridge::{NetworthFailure, NetworthQuestion};
use crate::telemetry::StatusText;

include!(concat!(env!("OUT_DIR"), "/networth_files.rs"));

const HOST: &str = include_str!("host.js");
const STACK: usize = 1 << 20;

pub struct Limits {
    pub memory: usize,
    // It counts once for the start of the engine, and again for both numbers of the lookup.
    pub time: Duration,
    // The bytes that all items of a player may unpack to.
    pub unpacked: usize,
}

pub const LIMITS: Limits = Limits {
    memory: 64 << 20,
    time: Duration::from_secs(1),
    // A member with the heaviest real items in every slot of the storage has 5 MB.
    unpacked: 16 << 20,
};

pub struct Calculated {
    pub total: f64,
    pub without_cosmetics: Result<f64, Failure>,
}

// The networth of a player in a fresh engine, so a script that failed or filled its memory leaves
// nothing for the next lookup. The prices and the items are the answers that the API gave.
pub fn calculate(
    prices: &str,
    items: &str,
    question: &NetworthQuestion,
    limits: &Limits,
) -> Result<Calculated, Failure> {
    let undecodable = Rc::new(Cell::new(false));
    let result = run(prices, items, question, limits, undecodable.clone());
    result.map_err(|reason| Failure {
        reason,
        kind: if undecodable.get() {
            NetworthFailure::Undecodable
        } else {
            NetworthFailure::Other
        },
    })
}

#[derive(Debug)]
pub struct Failure {
    pub kind: NetworthFailure,
    pub reason: String,
}

impl fmt::Display for Failure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.reason)
    }
}

impl StatusText for Failure {
    fn status_text(&self) -> String {
        let text = match self.kind {
            NetworthFailure::Undecodable => "an item is no readable NBT data",
            NetworthFailure::Other => "the calculation failed or reached a limit",
        };
        text.into()
    }
}

fn run(
    prices: &str,
    items: &str,
    question: &NetworthQuestion,
    limits: &Limits,
    undecodable: Rc<Cell<bool>>,
) -> Result<Calculated, String> {
    let runtime = Runtime::new().map_err(|err| err.to_string())?;
    runtime.set_memory_limit(limits.memory);
    runtime.set_max_stack_size(STACK);
    let budget = Rc::new(Budget {
        ends: Cell::new(Instant::now() + limits.time),
        unpacked: Cell::new(limits.unpacked),
    });
    let left = budget.clone();
    runtime.set_interrupt_handler(Some(Box::new(move || Instant::now() >= left.ends.get())));
    let context = Context::full(&runtime).map_err(|err| err.to_string())?;
    context.with(|ctx| {
        let calculator = || {
            let calculate = started(&ctx, items, decoder(budget.clone(), undecodable))?;
            budget.ends.set(Instant::now() + limits.time);
            let member = ctx.json_parse(question.member.to_string())?;
            let museum = ctx.json_parse(json!(question.museum).to_string())?;
            let prices = ctx.json_parse(prices)?;
            calculate.call((member, museum, question.bank as f64, prices))
        };
        let calculator: Function = calculator().catch(&ctx).map_err(|err| err.to_string())?;
        let sum = |method: &str| {
            let sum = || calculator.call::<_, Promise>((method,))?.finish::<f64>();
            let sum = sum().catch(&ctx).map_err(|err| err.to_string())?;
            // JavaScript gives NaN for a sum with a missing number.
            (sum.is_finite().then_some(sum)).ok_or_else(|| format!("the sum is {sum}"))
        };
        Ok(Calculated {
            total: sum("getNetworth")?,
            without_cosmetics: sum("getNonCosmeticNetworth").map_err(|reason| Failure {
                kind: NetworthFailure::Other,
                reason,
            }),
        })
    })
}

// The function of `host.js` that calculates a total, with the files of the library loaded.
fn started<'js>(
    ctx: &Ctx<'js>,
    items: &str,
    decode: impl for<'a> Fn(Ctx<'a>, Value<'a>) -> rquickjs::Result<Value<'a>> + 'static,
) -> rquickjs::Result<Function<'js>> {
    let files = Object::new(ctx.clone())?;
    for (name, source) in FILES {
        let mut options = EvalOptions::default();
        // Node.js runs the files in this mode too.
        options.strict = false;
        options.filename = Some((*name).into());
        let module = format!("(function(module, exports, require, __dirname) {{{source}\n}})");
        let module: Function = ctx.eval_with_options(module, options)?;
        files.set(*name, module)?;
    }
    let host: Function = ctx.eval(HOST)?;
    host.call((files, Func::from(decode), ctx.json_parse(items)?))
}

// `decode` of `host.js`. An item that it cannot decode fails the whole lookup, because the total
// would miss it.
fn decoder(
    budget: Rc<Budget>,
    undecodable: Rc<Cell<bool>>,
) -> impl for<'js> Fn(Ctx<'js>, Value<'js>) -> rquickjs::Result<Value<'js>> {
    move |ctx, data| {
        let packed = match data.as_string() {
            Some(text) => nbt::bytes_of(&text.to_string()?),
            None => data.get().map_err(|_| nbt::Failure::Broken),
        };
        let items = packed.and_then(|packed| nbt::decoded(&ctx, &packed, &budget));
        items.map_err(|failure| match failure {
            nbt::Failure::Broken => {
                undecodable.set(true);
                Exception::throw_message(&ctx, "an item is not NBT data")
            }
            nbt::Failure::Limit => {
                Exception::throw_message(&ctx, "the items take too long or unpack to too much")
            }
            nbt::Failure::Script(err) => err,
        })
    }
}
