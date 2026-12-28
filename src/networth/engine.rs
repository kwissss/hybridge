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

use super::nbt;
use crate::bridge::{NetworthFailure, NetworthQuestion};
use crate::telemetry::StatusText;

include!(concat!(env!("OUT_DIR"), "/networth_files.rs"));

const HOST: &str = include_str!("host.js");
const STACK: usize = 1 << 20;

pub struct Limits {
    pub memory: usize,
    // It counts once for the start of the engine, and again for the lookup.
    pub time: Duration,
    // The bytes that the items of one inventory may unpack to. The memory limit does not cover them.
    pub unpacked: usize,
}

pub const LIMITS: Limits = Limits {
    memory: 64 << 20,
    time: Duration::from_secs(1),
    // Full inventories have about 250 KB.
    unpacked: 2 << 20,
};

// The total of a player in a fresh engine, so a script that failed or filled its memory leaves
// nothing for the next lookup. The prices and the items are the answers that the API gave.
pub fn total(
    prices: &str,
    items: &str,
    question: &NetworthQuestion,
    limits: &Limits,
) -> Result<f64, Failure> {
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
            NetworthFailure::Other => "the scripts of skyhelper-networth failed",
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
) -> Result<f64, String> {
    let runtime = Runtime::new().map_err(|err| err.to_string())?;
    runtime.set_memory_limit(limits.memory);
    runtime.set_max_stack_size(STACK);
    let deadline = Rc::new(Cell::new(Instant::now() + limits.time));
    let ends = deadline.clone();
    runtime.set_interrupt_handler(Some(Box::new(move || Instant::now() >= ends.get())));
    let context = Context::full(&runtime).map_err(|err| err.to_string())?;
    context.with(|ctx| {
        let total = || {
            let calculate = started(&ctx, items, decoder(limits.unpacked, undecodable))?;
            deadline.set(Instant::now() + limits.time);
            let member = ctx.json_parse(question.member.to_string())?;
            let museum = ctx.json_parse(json!(question.museum).to_string())?;
            let prices = ctx.json_parse(prices)?;
            let total: Promise = calculate.call((member, museum, question.bank as f64, prices))?;
            total.finish::<f64>()
        };
        let total = total().catch(&ctx).map_err(|err| err.to_string())?;
        // JavaScript gives NaN for a sum with a missing number.
        (total.is_finite().then_some(total)).ok_or_else(|| format!("the total is {total}"))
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
    limit: usize,
    undecodable: Rc<Cell<bool>>,
) -> impl for<'js> Fn(Ctx<'js>, Value<'js>) -> rquickjs::Result<Value<'js>> {
    move |ctx, data| {
        let packed = match data.as_string() {
            Some(text) => nbt::bytes_of(&text.to_string()?),
            None => data.get::<Vec<u8>>().map_err(|_| nbt::Broken),
        };
        match packed.and_then(|packed| nbt::json_of(&packed, limit)) {
            Ok(items) => ctx.json_parse(items.to_string()),
            Err(nbt::Broken) => {
                undecodable.set(true);
                Err(Exception::throw_message(&ctx, "an item is not NBT data"))
            }
        }
    }
}
