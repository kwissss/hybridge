use std::cell::Cell;
use std::io::{self, BufReader, ErrorKind, Read};
use std::time::Instant;

use base64::Engine;
use base64::prelude::BASE64_STANDARD;
use flate2::bufread::GzDecoder;
use rquickjs::object::Property;
use rquickjs::{Array, Ctx, IntoJs, Object, Value};
use simdnbt::Mutf8Str;

// Each level takes a part of the stack of the thread. The deepest real item had 9 levels.
const DEPTH: usize = 64;

// What is left for a lookup.
pub struct Budget {
    pub ends: Cell<Instant>,
    // The bytes that its items may still unpack to.
    pub unpacked: Cell<usize>,
}

pub enum Failure {
    Broken,
    // The time or the unpacked bytes ran out.
    Limit,
    Script(rquickjs::Error),
}

impl From<io::Error> for Failure {
    fn from(err: io::Error) -> Self {
        match err.kind() {
            ErrorKind::TimedOut | ErrorKind::QuotaExceeded => Self::Limit,
            _ => Self::Broken,
        }
    }
}

impl From<rquickjs::Error> for Failure {
    fn from(err: rquickjs::Error) -> Self {
        Self::Script(err)
    }
}

pub fn bytes_of(base64: &str) -> Result<Vec<u8>, Failure> {
    BASE64_STANDARD.decode(base64).map_err(|_| Failure::Broken)
}

// The script's form of gzipped NBT data. It is made while the data unpacks, so all of it counts
// against the memory of the engine, and only a small buffer does not.
pub fn decoded<'js>(ctx: &Ctx<'js>, packed: &[u8], budget: &Budget) -> Result<Value<'js>, Failure> {
    let mut nbt = Nbt {
        ctx: ctx.clone(),
        data: BufReader::new(Unpacked {
            data: GzDecoder::new(packed),
            budget,
        }),
        text: Vec::new(),
    };
    if nbt.kind()? != COMPOUND {
        return Err(Failure::Broken);
    }
    nbt.text()?;
    let value = nbt.value(COMPOUND, DEPTH)?;
    // Only the end of the data shows whether its checksum is right.
    io::copy(&mut nbt.data, &mut io::sink())?;
    Ok(value)
}

struct Unpacked<'a> {
    data: GzDecoder<&'a [u8]>,
    budget: &'a Budget,
}

impl Read for Unpacked<'_> {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        let Budget { ends, unpacked } = self.budget;
        if Instant::now() >= ends.get() {
            return Err(ErrorKind::TimedOut.into());
        }
        let read = self.data.read(buffer)?;
        let left = unpacked.get().checked_sub(read);
        unpacked.set(left.ok_or(ErrorKind::QuotaExceeded)?);
        Ok(read)
    }
}

const COMPOUND: u8 = 10;

struct Nbt<'a, 'js> {
    ctx: Ctx<'js>,
    data: BufReader<Unpacked<'a>>,
    text: Vec<u8>,
}

impl<'js> Nbt<'_, 'js> {
    fn bytes<const N: usize>(&mut self) -> Result<[u8; N], Failure> {
        let mut bytes = [0; N];
        self.data.read_exact(&mut bytes)?;
        Ok(bytes)
    }

    fn kind(&mut self) -> Result<u8, Failure> {
        self.bytes().map(u8::from_be_bytes)
    }

    fn text(&mut self) -> Result<&Mutf8Str, Failure> {
        let length = u16::from_be_bytes(self.bytes()?);
        self.text.resize(length.into(), 0);
        self.data.read_exact(&mut self.text)?;
        Ok(Mutf8Str::from_slice(&self.text))
    }

    fn value(&mut self, kind: u8, depth: usize) -> Result<Value<'js>, Failure> {
        let ctx = self.ctx.clone();
        let depth = depth.checked_sub(1).ok_or(Failure::Broken)?;
        Ok(match kind {
            1 => i8::from_be_bytes(self.bytes()?).into_js(&ctx)?,
            2 => i16::from_be_bytes(self.bytes()?).into_js(&ctx)?,
            3 => i32::from_be_bytes(self.bytes()?).into_js(&ctx)?,
            4 => i64::from_be_bytes(self.bytes()?).into_js(&ctx)?,
            5 => f32::from_be_bytes(self.bytes()?).into_js(&ctx)?,
            6 => f64::from_be_bytes(self.bytes()?).into_js(&ctx)?,
            7 => self.list(|nbt| Ok(nbt.kind()?.into_js(&nbt.ctx)?))?,
            8 => self.text()?.to_str().into_js(&ctx)?,
            9 => match self.kind()? {
                // The length of a list without a kind means nothing.
                0 => {
                    self.bytes::<4>()?;
                    Array::new(ctx)?.into_value()
                }
                kind => self.list(|nbt| nbt.value(kind, depth))?,
            },
            COMPOUND => {
                let compound = Object::new(ctx.clone())?;
                loop {
                    let kind = self.kind()?;
                    if kind == 0 {
                        break compound.into_value();
                    }
                    let name = self.text()?.to_str().into_js(&ctx)?;
                    let value = Property::from(self.value(kind, depth)?);
                    // Not `set`, which gives the name `__proto__` a meaning.
                    compound.prop(name, value.writable().enumerable().configurable())?;
                }
            }
            11 => self.list(|nbt| nbt.value(3, depth))?,
            12 => self.list(|nbt| nbt.value(4, depth))?,
            _ => return Err(Failure::Broken),
        })
    }

    fn list(
        &mut self,
        mut one: impl FnMut(&mut Self) -> Result<Value<'js>, Failure>,
    ) -> Result<Value<'js>, Failure> {
        let list = Array::new(self.ctx.clone())?;
        for at in 0..u32::from_be_bytes(self.bytes()?) {
            list.set(at as usize, one(self)?)?;
        }
        Ok(list.into_value())
    }
}
