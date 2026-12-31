// Finds the item that a member means in a list of names.

// The nicknames that share no words with the name, or that another name matches better.
const NICKNAMES: &[(&str, &str)] = &[
    ("aotd", "Aspect of the Dragons"),
    ("aote", "Aspect of the End"),
    ("aotv", "Aspect of the Void"),
    ("cookie", "Booster Cookie"),
    ("edrag", "Legendary Ender Dragon Pet"),
    ("fpb", "Fuming Potato Book"),
    ("gdrag", "Legendary Golden Dragon Pet"),
    ("god pot", "God Potion"),
    ("hpb", "Hot Potato Book"),
    ("hype", "Hyperion"),
];

// The levels of the enchantments end at 10, and no name has a number above 20 in Roman numerals.
const ROMAN: [&str; 20] = [
    "i", "ii", "iii", "iv", "v", "vi", "vii", "viii", "ix", "x", "xi", "xii", "xiii", "xiv", "xv",
    "xvi", "xvii", "xviii", "xix", "xx",
];

#[derive(Debug, Clone)]
struct Word {
    text: String,
    number: Option<u32>,
    digits: bool,
}

impl Word {
    fn new(text: String) -> Self {
        let digits = text.bytes().all(|byte| byte.is_ascii_digit());
        let number = if digits {
            text.parse().ok()
        } else {
            (1..)
                .zip(ROMAN)
                .find(|(_, roman)| *roman == text)
                .map(|(number, _)| number)
        };
        Self {
            text,
            number,
            digits,
        }
    }

    fn same_number(&self, other: &Word) -> bool {
        self.number.is_some() && self.number == other.number
    }

    fn equals(&self, other: &Word) -> bool {
        self.text == other.text || self.same_number(other)
    }

    // A number is no start of a longer one, or Sharpness 1 would find Sharpness 10.
    fn starts(&self, other: &Word) -> bool {
        self.equals(other) || (!self.digits && other.text.starts_with(&self.text))
    }
}

// A text as its words, without its case, its apostrophes, and its other signs.
#[derive(Debug, Clone)]
pub(super) struct Words(Vec<Word>);

impl Words {
    pub fn of(text: &str) -> Self {
        let plain: String = text
            .chars()
            .filter(|character| !matches!(character, '\'' | '’' | '.'))
            .flat_map(char::to_lowercase)
            .collect();
        let words = plain
            .split(|character: char| !character.is_alphanumeric())
            .filter(|word| !word.is_empty())
            .map(|word| Word::new(word.into()));
        Self(words.collect())
    }

    // What a member typed, with a nickname as the name of its item.
    pub fn typed(text: &str) -> Self {
        let words = Self::of(text);
        let joined = words.joined(" ");
        (NICKNAMES.iter())
            .find(|(nickname, _)| *nickname == joined)
            .map_or(words, |(_, name)| Self::of(name))
    }

    // The first typed word starts the first word of the name.
    pub fn leads(&self, name: &Words) -> bool {
        matches!((self.0.first(), name.0.first()), (Some(word), Some(other)) if word.starts(other))
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    fn is_skin(&self) -> bool {
        self.0.last().is_some_and(|word| word.text == "skin")
    }

    fn joined(&self, between: &str) -> String {
        let words: Vec<&str> = self.0.iter().map(|word| word.text.as_str()).collect();
        words.join(between)
    }

    fn is(&self, name: &Words) -> bool {
        self.0.len() == name.0.len()
            && self
                .0
                .iter()
                .zip(&name.0)
                .all(|(word, other)| word.equals(other))
    }

    // Each word starts a word of the name, in the same order.
    pub fn start(&self, name: &Words) -> bool {
        let mut rest = name.0.iter();
        self.0
            .iter()
            .all(|word| rest.any(|other| word.starts(other)))
    }

    // How many typing mistakes apart the two are, or None for too many. The numbers are the same.
    fn mistakes(&self, name: &Words) -> Option<usize> {
        let numbers =
            |words: &Words| -> Vec<u32> { words.0.iter().filter_map(|word| word.number).collect() };
        if numbers(self) != numbers(name) {
            return None;
        }
        let letters = |words: &Words| words.joined("").chars().collect::<Vec<char>>();
        let (typed, name) = (letters(self), letters(name));
        let most = match typed.len() {
            0..4 => 0,
            4..8 => 1,
            _ => 2,
        };
        if typed.len().abs_diff(name.len()) > most {
            return None;
        }
        Some(distance(&typed, &name)).filter(|distance| *distance <= most)
    }
}

// The missing, extra, wrong, and swapped letters between two words.
fn distance(from: &[char], to: &[char]) -> usize {
    let mut before: Vec<usize> = Vec::new();
    let mut last: Vec<usize> = (0..=to.len()).collect();
    for (i, letter) in from.iter().enumerate() {
        let mut row = vec![i + 1];
        for (j, other) in to.iter().enumerate() {
            let changed = last[j] + usize::from(letter != other);
            let mut least = changed.min(last[j + 1] + 1).min(row[j] + 1);
            if i > 0 && j > 0 && *letter == to[j - 1] && from[i - 1] == *other {
                least = least.min(before[j - 1] + 1);
            }
            row.push(least);
        }
        before = std::mem::replace(&mut last, row);
    }
    last[to.len()]
}

// The ways to find a name, from the best one.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Match {
    Exact,
    Words,
    Typo,
}

// The place of the best name. Of two that match equally well, one that is no skin counts, and then
// the first one.
pub(super) fn best<'a>(
    typed: &Words,
    names: impl Iterator<Item = &'a Words>,
    how: Match,
) -> Option<usize> {
    if typed.is_empty() {
        return None;
    }
    let places = names.enumerate();
    match how {
        Match::Exact => places
            .filter(|(_, name)| typed.is(name))
            .map(|(at, _)| at)
            .next(),
        Match::Words => places
            .filter(|(_, name)| typed.start(name))
            .min_by_key(|(_, name)| (name.0.len(), name.is_skin()))
            .map(|(at, _)| at),
        Match::Typo => places
            .filter_map(|(at, name)| Some((typed.mistakes(name)?, at)))
            .min()
            .map(|(_, at)| at),
    }
}
