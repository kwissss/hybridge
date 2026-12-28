use std::io::{Cursor, Read};

use base64::Engine;
use base64::prelude::BASE64_STANDARD;
use flate2::read::GzDecoder;
use serde_json::{Value, json};
use simdnbt::owned::{NbtCompound, NbtList, NbtTag, read};

#[derive(Debug)]
pub struct Broken;

pub fn bytes_of(base64: &str) -> Result<Vec<u8>, Broken> {
    BASE64_STANDARD.decode(base64).map_err(|_| Broken)
}

// The JSON form of gzipped NBT data. Data that unpacks to more bytes than the limit counts as broken.
pub fn json_of(packed: &[u8], limit: usize) -> Result<Value, Broken> {
    let mut data = Vec::new();
    GzDecoder::new(packed)
        .take(limit as u64 + 1)
        .read_to_end(&mut data)
        .map_err(|_| Broken)?;
    if data.len() > limit {
        return Err(Broken);
    }
    let nbt = read(&mut Cursor::new(&data)).map_err(|_| Broken)?;
    Ok(compound(&nbt))
}

fn compound(compound: &NbtCompound) -> Value {
    let tags = compound.iter();
    Value::Object(
        tags.map(|(name, tag)| (name.to_string(), value(tag)))
            .collect(),
    )
}

fn value(tag: &NbtTag) -> Value {
    match tag {
        NbtTag::Byte(number) => json!(number),
        NbtTag::Short(number) => json!(number),
        NbtTag::Int(number) => json!(number),
        NbtTag::Long(number) => json!(number),
        NbtTag::Float(number) => json!(number),
        NbtTag::Double(number) => json!(number),
        NbtTag::ByteArray(bytes) => json!(bytes),
        NbtTag::String(text) => json!(text.to_string()),
        NbtTag::List(tags) => list(tags),
        NbtTag::Compound(tags) => compound(tags),
        NbtTag::IntArray(numbers) => json!(numbers),
        NbtTag::LongArray(numbers) => json!(numbers),
    }
}

fn list(tags: &NbtList) -> Value {
    Value::Array(match tags {
        NbtList::Compound(compounds) => compounds.iter().map(compound).collect(),
        NbtList::List(lists) => lists.iter().map(list).collect(),
        others => others.as_nbt_tags().iter().map(value).collect(),
    })
}
