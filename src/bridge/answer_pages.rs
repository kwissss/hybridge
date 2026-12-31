// An answer with more entries than one line of the game or one card holds, cut into pages.
use std::ops::Range;

// The entries of each page, where a page holds as many as fit. A page always holds an entry, also
// one that is too long for it.
pub(super) fn cut(entries: usize, fits: impl Fn(Range<usize>) -> bool) -> Vec<Range<usize>> {
    let mut pages = Vec::new();
    let mut start = 0;
    while start < entries {
        let end = (start + 1..=entries)
            .rev()
            .find(|&end| fits(start..end))
            .unwrap_or(start + 1);
        pages.push(start..end);
        start = end;
    }
    pages
}

// The page that a word names, from 1 on. A number too large to count is still a page after the
// last one.
pub(super) fn page_number(word: &str) -> Option<usize> {
    let digits = !word.is_empty() && word.bytes().all(|byte| byte.is_ascii_digit());
    digits
        .then(|| word.parse().unwrap_or(usize::MAX))
        .filter(|page| *page > 0)
}
