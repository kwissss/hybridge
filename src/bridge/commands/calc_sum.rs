use super::run::without_signs;
use crate::bridge::answer_style::hundredths;

pub(super) struct Sum {
    // The sum as the bridge read it. It holds only digits, commas, points, endings, and signs.
    pub(super) text: String,
    pub(super) result: String,
}

pub(super) enum Refused {
    // Also a division by zero.
    NoSum,
    TooLarge,
}

pub(super) fn read(typed: &str) -> Result<Sum, Refused> {
    let mut reader = Reader {
        rest: typed,
        text: String::new(),
        numbers: Vec::new(),
        signs: Vec::new(),
        brackets: Vec::new(),
    };
    reader.number()?;
    while let Some(sign) = reader.sign() {
        reader.work_out(sign.rank())?;
        reader.signs.push(sign);
        reader.text.push_str(&format!(" {} ", sign.text()));
        reader.number()?;
    }
    if !reader.brackets.is_empty() || !is_padding(reader.rest) {
        return Err(Refused::NoSum);
    }
    reader.work_out(Sign::Plus.rank())?;
    let number = reader.numbers.pop().flatten();
    let result = number.and_then(Fraction::shown).ok_or(Refused::TooLarge)?;
    Ok(Sum {
        text: reader.text,
        result,
    })
}

#[derive(Clone, Copy)]
enum Sign {
    Plus,
    Minus,
    Times,
    Over,
    // In front of a number, where a zero takes the place of the number before the sign.
    Negative,
}

impl Sign {
    // A sign with a higher rank goes first, and signs of the same rank go from left to right.
    fn rank(self) -> u8 {
        match self {
            Sign::Plus | Sign::Minus => 1,
            Sign::Times | Sign::Over => 2,
            Sign::Negative => 3,
        }
    }

    fn text(self) -> &'static str {
        match self {
            Sign::Plus => "+",
            Sign::Minus | Sign::Negative => "-",
            Sign::Times => "*",
            Sign::Over => "/",
        }
    }
}

// It keeps the open brackets in a list of its own, because a message can hold thousands of them, and
// a function that calls itself for each one would overflow the stack.
struct Reader<'a> {
    rest: &'a str,
    text: String,
    // None for a number that is too large, so that a text that is no sum still gets the hint.
    numbers: Vec<Option<Fraction>>,
    signs: Vec<Sign>,
    // For each open bracket, how many signs stand before it.
    brackets: Vec<usize>,
}

impl Reader<'_> {
    fn take(&mut self, wanted: char) -> bool {
        let rest = self.rest.trim_start().strip_prefix(wanted);
        self.rest = rest.unwrap_or(self.rest);
        rest.is_some()
    }

    // A number with the minus and the brackets in front of it, and the brackets that close after it.
    fn number(&mut self) -> Result<(), Refused> {
        let mut after_minus = false;
        loop {
            if self.take('(') {
                self.brackets.push(self.signs.len());
                self.text.push('(');
                after_minus = false;
            } else if !after_minus && self.take('-') {
                self.numbers.push(Fraction::new(0, 1));
                self.signs.push(Sign::Negative);
                self.text.push_str(Sign::Negative.text());
                after_minus = true;
            } else {
                break;
            }
        }
        self.digits()?;
        while !self.brackets.is_empty() && self.take(')') {
            self.work_out(Sign::Plus.rank())?;
            self.brackets.pop();
            self.text.push(')');
        }
        Ok(())
    }

    fn digits(&mut self) -> Result<(), Refused> {
        let rest = self.rest.trim_start();
        let digits = |from: usize| {
            let digits = rest[from..].bytes().take_while(u8::is_ascii_digit);
            digits.count()
        };
        let mut end = digits(0);
        if (1..=3).contains(&end) {
            while rest[end..].starts_with(',') && digits(end + 1) == 3 {
                end += 4;
            }
        }
        let decimals = match rest[end..].starts_with('.') {
            true => digits(end + 1),
            false => 0,
        };
        if decimals > 0 {
            end += 1 + decimals;
        }
        if end == 0 {
            return Err(Refused::NoSum);
        }
        let (number, rest) = rest.split_at(end);
        self.text.push_str(number);
        let ending = rest.chars().next().map(|end| end.to_ascii_lowercase());
        let times = match ending {
            Some('k') => 1_000,
            Some('m') => 1_000_000,
            Some('b') => 1_000_000_000,
            _ => 1,
        };
        self.rest = rest;
        if let Some(ending) = ending.filter(|_| times > 1) {
            self.text.push(ending);
            self.rest = &rest[1..];
        }
        let whole: String = number.chars().filter(char::is_ascii_digit).collect();
        let value = whole.parse().ok().and_then(|whole| {
            let parts = 10_i128.checked_pow(decimals.try_into().ok()?)?;
            Fraction::new(whole, parts)?.times(Fraction::new(times, 1)?)
        });
        self.numbers.push(value);
        Ok(())
    }

    // The sign before the next number, or None at the end of the sum.
    fn sign(&mut self) -> Option<Sign> {
        let rest = self.rest.trim_start();
        if is_padding(rest) {
            return None;
        }
        let sign = match rest.chars().next()? {
            '+' => Sign::Plus,
            '-' => Sign::Minus,
            '*' | 'x' | 'X' => Sign::Times,
            '/' => Sign::Over,
            _ => return None,
        };
        self.rest = &rest[1..];
        Some(sign)
    }

    // Works out the signs of this rank or a higher one, back to the last open bracket.
    fn work_out(&mut self, rank: u8) -> Result<(), Refused> {
        let start = self.brackets.last().copied().unwrap_or(0);
        while self.signs.len() > start
            && let Some(sign) = self.signs.pop_if(|sign| sign.rank() >= rank)
        {
            let right = self.numbers.pop().flatten();
            let left = self.numbers.pop().flatten();
            if matches!(sign, Sign::Over) && right.is_some_and(|right| right.top == 0) {
                return Err(Refused::NoSum);
            }
            let number = left.zip(right).and_then(|(left, right)| match sign {
                Sign::Plus => left.plus(right),
                Sign::Minus | Sign::Negative => left.minus(right),
                Sign::Times => left.times(right),
                Sign::Over => left.over(right),
            });
            self.numbers.push(number);
        }
        Ok(())
    }
}

// What members add after a sum against Hypixel's repeat filter. A bracket that nothing opens and a
// percent sign would change the sum, so they are none.
fn is_padding(rest: &str) -> bool {
    let rest = rest.trim_start();
    !rest.starts_with([')', '%'])
        && (rest.split_whitespace()).all(|word| without_signs(word).is_empty())
}

// An exact number, in lowest terms and with a bottom above zero. Its functions give None when a step
// does not fit.
#[derive(Clone, Copy)]
struct Fraction {
    top: i128,
    bottom: i128,
}

impl Fraction {
    // The bottom is not zero.
    fn new(top: i128, bottom: i128) -> Option<Self> {
        let sign = bottom.signum();
        let (top, bottom) = (top.checked_mul(sign)?, bottom.checked_mul(sign)?);
        let (mut divisor, mut rest) = (bottom, top.checked_rem(bottom)?);
        while rest != 0 {
            (divisor, rest) = (rest, divisor % rest);
        }
        let divisor = divisor.checked_abs()?;
        Some(Self {
            top: top / divisor,
            bottom: bottom / divisor,
        })
    }

    fn plus(self, other: Self) -> Option<Self> {
        let left = self.top.checked_mul(other.bottom)?;
        let right = other.top.checked_mul(self.bottom)?;
        let bottom = self.bottom.checked_mul(other.bottom)?;
        Self::new(left.checked_add(right)?, bottom)
    }

    fn minus(self, other: Self) -> Option<Self> {
        let top = other.top.checked_neg()?;
        self.plus(Self { top, ..other })
    }

    fn times(self, other: Self) -> Option<Self> {
        let top = self.top.checked_mul(other.top)?;
        Self::new(top, self.bottom.checked_mul(other.bottom)?)
    }

    // The other one is not zero.
    fn over(self, other: Self) -> Option<Self> {
        let top = self.top.checked_mul(other.bottom)?;
        Self::new(top, self.bottom.checked_mul(other.top)?)
    }

    // The number with at most two decimals, below a quadrillion.
    fn shown(self) -> Option<String> {
        let (top, bottom) = (self.top.unsigned_abs(), self.bottom.unsigned_abs());
        let whole = (top / bottom).checked_mul(100)?;
        let rounded = (top % bottom).checked_mul(200)?.checked_add(bottom)? / (bottom * 2);
        let number = u64::try_from(whole.checked_add(rounded)?).ok()?;
        if number >= 100_000_000_000_000_000 {
            return None;
        }
        let minus = if self.top < 0 && number > 0 { "-" } else { "" };
        Some(format!("{minus}{}", hundredths(number)))
    }
}
