use std::fmt;

use axum::body::Bytes;
use reqwest::Response;

use crate::telemetry::StatusText;

const MIB: usize = 1 << 20;

#[derive(Debug)]
pub enum ReadError {
    Request(reqwest::Error),
    TooLarge { host: String, limit_mib: usize },
}

impl From<reqwest::Error> for ReadError {
    fn from(err: reqwest::Error) -> Self {
        Self::Request(err)
    }
}

impl fmt::Display for ReadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Request(err) => err.fmt(f),
            Self::TooLarge { host, limit_mib } => {
                write!(f, "the answer of {host} has more than {limit_mib} MiB")
            }
        }
    }
}

impl StatusText for ReadError {
    fn status_text(&self) -> String {
        match self {
            Self::Request(err) => err.status_text(),
            Self::TooLarge { .. } => self.to_string(),
        }
    }
}

// The chunks are unpacked, because a small gzip answer can unpack to a size that ends the process.
// The trait is there for the tests, and an async closure in its place gives futures that the
// compiler cannot prove to be Send.
pub trait Chunks {
    fn next(&mut self) -> impl Future<Output = reqwest::Result<Option<Bytes>>> + Send;
}

impl Chunks for Response {
    fn next(&mut self) -> impl Future<Output = reqwest::Result<Option<Bytes>>> + Send {
        self.chunk()
    }
}

pub async fn read_up_to(
    limit_mib: usize,
    host: &str,
    mut answer: impl Chunks,
) -> Result<Vec<u8>, ReadError> {
    let mut body = Vec::new();
    while let Some(chunk) = answer.next().await? {
        if chunk.len() > limit_mib * MIB - body.len() {
            return Err(ReadError::TooLarge {
                host: host.into(),
                limit_mib,
            });
        }
        body.extend_from_slice(&chunk);
    }
    Ok(body)
}

// Each unreadable part becomes "?", because the usual replacement character takes 3 bytes, so a
// broken answer would grow past the limit.
pub fn text(body: Vec<u8>) -> String {
    String::from_utf8(body).unwrap_or_else(|err| {
        let mut text = String::new();
        for part in err.as_bytes().utf8_chunks() {
            text.push_str(part.valid());
            if !part.invalid().is_empty() {
                text.push('?');
            }
        }
        text
    })
}

#[cfg(test)]
mod tests {
    use axum::body::Bytes;

    use super::{Chunks, MIB, ReadError, read_up_to, text};
    use crate::telemetry::StatusText;

    struct Sizes<'a, 'b>(&'a mut std::slice::Iter<'b, usize>);

    impl Chunks for Sizes<'_, '_> {
        async fn next(&mut self) -> reqwest::Result<Option<Bytes>> {
            Ok(self.0.next().map(|size| vec![b'a'; *size].into()))
        }
    }

    // The outcome with a limit of 1 MiB, and the number of chunks that nobody asked for.
    async fn read(sizes: &[usize]) -> (Result<Vec<u8>, ReadError>, usize) {
        let mut chunks = sizes.iter();
        let read = read_up_to(1, "heads.example", Sizes(&mut chunks)).await;
        (read, chunks.len())
    }

    #[tokio::test]
    async fn an_answer_is_read_up_to_exactly_the_limit() {
        let table: [(&[usize], bool); 7] = [
            (&[], true),
            (&[MIB], true),
            (&[MIB - 1, 1], true),
            (&[MIB + 1], false),
            (&[MIB, 1], false),
            (&[MIB - 1, 1, 1], false),
            (&[1, MIB], false),
        ];
        for (sizes, fits) in table {
            let (read, _) = read(sizes).await;
            let length = read.ok().map(|body| body.len());
            let expected = fits.then(|| sizes.iter().sum());
            assert_eq!(length, expected, "{sizes:?}");
        }
    }

    #[tokio::test]
    async fn an_answer_that_is_too_large_is_read_no_further_and_names_its_host_and_the_limit() {
        let (read, unread) = read(&[MIB, 1, MIB, MIB]).await;
        assert_eq!(unread, 2);
        let err = read.expect_err("the answer is too large");
        let expected = "the answer of heads.example has more than 1 MiB";
        assert_eq!([err.to_string(), err.status_text()], [expected, expected]);
    }

    #[test]
    fn a_broken_text_does_not_grow() {
        assert_eq!(text(b"Steve \xc3\xa9".into()), "Steve \u{e9}");
        assert_eq!(text(b"a\xff\xffb\xc3".into()), "a??b?");
    }
}
