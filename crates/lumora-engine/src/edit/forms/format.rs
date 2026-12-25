//! Checking what is typed into a field, and writing values the way the field wants them.

use crate::edit::time::pdf_now;
use crate::form::{FieldFormat, Negative, Separators};

/// Longest pattern used.
const MAX_PATTERN: usize = 100;

const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];
const WEEKDAYS: [&str; 7] = [
    "Sunday",
    "Monday",
    "Tuesday",
    "Wednesday",
    "Thursday",
    "Friday",
    "Saturday",
];

/// How a value is shown.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Shown {
    pub text: String,
    /// True for negative numbers of fields that show them in red.
    pub red: bool,
}

/// The value to keep for something typed into a field; `None` when it doesn't fit. Emptying a
/// field is always fine.
pub(super) fn accept(
    format: &FieldFormat,
    range: Option<(f64, f64)>,
    typed: &str,
) -> Option<String> {
    if typed.trim().is_empty() {
        return Some(String::new());
    }
    let (kept, number) = match format {
        FieldFormat::Plain => (typed.to_string(), stored_number(typed)),
        FieldFormat::Number {
            separators,
            currency,
            ..
        } => {
            let plain = typed.replace(currency.trim(), "");
            let number = typed_number(&plain, *separators)?;
            (plain_number(number), Some(number))
        }
        FieldFormat::Percent { separators, .. } => {
            let number = typed_number(&typed.replace('%', ""), *separators)? / 100.0;
            (plain_number(number), Some(number))
        }
        FieldFormat::Date { pattern } => {
            let moment = Moment::read(typed, pattern)?;
            return Some(moment.written(pattern));
        }
        FieldFormat::Mask { pattern } => return masked(pattern, typed),
    };
    if let Some((low, high)) = range
        && !number.is_some_and(|n| (low..=high).contains(&n))
    {
        return None;
    }
    Some(kept)
}

/// How a kept value is shown on the page. Values that don't fit the format are shown as they are.
pub(super) fn show(format: &FieldFormat, kept: &str) -> Shown {
    let plain = || Shown {
        text: kept.to_string(),
        red: false,
    };
    if kept.trim().is_empty() {
        return plain();
    }
    match format {
        FieldFormat::Number {
            decimals,
            separators,
            negative,
            currency,
            currency_first,
        } => {
            let Some(number) = stored_number(kept) else {
                return plain();
            };
            let digits = grouped(number.abs(), *decimals, *separators);
            // What is rounded to zero isn't negative.
            let below = number < 0.0 && digits.contains(|c: char| ('1'..='9').contains(&c));
            let mut text = if *currency_first {
                format!("{currency}{digits}")
            } else {
                format!("{digits}{currency}")
            };
            let mut red = false;
            if below {
                match negative {
                    Negative::Minus => text.insert(0, '-'),
                    Negative::Red => red = true,
                    Negative::Parentheses => text = format!("({text})"),
                    Negative::RedParentheses => {
                        text = format!("({text})");
                        red = true;
                    }
                }
            }
            Shown { text, red }
        }
        FieldFormat::Percent {
            decimals,
            separators,
        } => {
            let Some(number) = stored_number(kept) else {
                return plain();
            };
            let sign = if number < 0.0 { "-" } else { "" };
            let digits = grouped((number * 100.0).abs(), *decimals, *separators);
            Shown {
                text: format!("{sign}{digits}%"),
                red: false,
            }
        }
        FieldFormat::Plain | FieldFormat::Date { .. } | FieldFormat::Mask { .. } => plain(),
    }
}

/// True for formats of numbers.
pub(super) fn is_numeric(format: &FieldFormat) -> bool {
    matches!(
        format,
        FieldFormat::Number { .. } | FieldFormat::Percent { .. }
    )
}

/// A number as short as it can be written, without the noise of binary fractions.
pub(super) fn plain_number(number: f64) -> String {
    let text = format!("{number:.10}");
    let text = text.trim_end_matches('0').trim_end_matches('.');
    if matches!(text, "-0" | "") {
        "0".into()
    } else {
        text.into()
    }
}

/// The number in a kept value. Other programs may have written it with a decimal comma.
pub(super) fn stored_number(kept: &str) -> Option<f64> {
    let kept = kept.trim();
    let plain = match (kept.rfind(','), kept.rfind('.')) {
        (Some(comma), Some(point)) if comma > point => kept.replace('.', "").replace(',', "."),
        (Some(_), Some(_)) => kept.replace(',', ""),
        _ => kept.replacen(',', ".", 1),
    };
    number(&plain)
}

fn number(text: &str) -> Option<f64> {
    let digits = text.strip_prefix(['-', '+']).unwrap_or(text);
    let clean = digits.chars().all(|c| c.is_ascii_digit() || c == '.')
        && digits.contains(|c: char| c.is_ascii_digit());
    clean
        .then(|| text.parse().ok())?
        .filter(|n: &f64| n.is_finite())
}

/// Reads a number as people type it, with the separators of the field or without any.
fn typed_number(typed: &str, separators: Separators) -> Option<f64> {
    let mut text: String = typed
        .chars()
        .filter(|c| !c.is_whitespace() && !matches!(c, '\'' | '\u{2019}'))
        .map(|c| if c == '\u{2212}' { '-' } else { c })
        .collect();
    let mut below = false;
    if let Some(inner) = text.strip_prefix('(').and_then(|t| t.strip_suffix(')')) {
        below = true;
        text = inner.to_string();
    }
    let (group, decimal) = match separators {
        Separators::PointComma | Separators::Comma => ('.', ','),
        _ => (',', '.'),
    };
    let grouped = !text.contains(group) || text.contains(decimal) || {
        // Without a decimal separator, "1.234" is a thousand and "12.5" is twelve and a half.
        let mut parts = text.trim_start_matches(['-', '+']).split(group);
        let first = parts.next().unwrap_or_default();
        (1..=3).contains(&first.len()) && first != "0" && parts.all(|part| part.len() == 3)
    };
    let plain = if grouped {
        text.replace(group, "").replace(decimal, ".")
    } else {
        text.replace(group, ".")
    };
    number(&plain).map(|n| if below { -n } else { n })
}

/// Digits of a positive number with separators.
fn grouped(number: f64, decimals: u8, separators: Separators) -> String {
    let text = format!("{number:.*}", usize::from(decimals));
    let (whole, fraction) = text.split_once('.').unwrap_or((&text, ""));
    let (group, decimal) = match separators {
        Separators::CommaPoint => (",", "."),
        Separators::Point => ("", "."),
        Separators::PointComma => (".", ","),
        Separators::Comma => ("", ","),
        Separators::ApostrophePoint => ("'", "."),
    };
    let mut out = String::new();
    for (i, digit) in whole.chars().enumerate() {
        if i > 0 && (whole.len() - i).is_multiple_of(3) {
            out.push_str(group);
        }
        out.push(digit);
    }
    if !fraction.is_empty() {
        out.push_str(decimal);
        out.push_str(fraction);
    }
    out
}

/// Puts typed digits and letters into the places of a mask.
fn masked(pattern: &str, typed: &str) -> Option<String> {
    let place = |p: char| matches!(p, '9' | 'A' | 'O' | 'X');
    let fits = |p: char, c: char| match p {
        '9' => c.is_ascii_digit(),
        'A' => c.is_alphabetic(),
        'O' => c.is_alphanumeric(),
        _ => true,
    };
    let exact = typed.trim();
    let same = exact.chars().count() == pattern.chars().count()
        && pattern
            .chars()
            .zip(exact.chars())
            .all(|(p, c)| if place(p) { fits(p, c) } else { p == c });
    if same {
        return Some(exact.to_string());
    }
    let mut typed = typed.chars().filter(|c| c.is_alphanumeric());
    let mut out = String::new();
    for p in pattern.chars().take(MAX_PATTERN) {
        if place(p) {
            out.push(typed.next().filter(|c| fits(p, *c))?);
        } else {
            out.push(p);
        }
    }
    typed.next().is_none().then_some(out)
}

/// A point in time, as far as it was given.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Moment {
    year: u32,
    month: u32,
    day: u32,
    hour: u32,
    minute: u32,
    second: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Part {
    Year,
    Month,
    Day,
    Hour,
    Minute,
    Second,
}

/// The pieces of a date pattern: a letter and how often it is repeated, or literal text.
fn pieces(pattern: &str) -> Vec<(char, usize)> {
    let mut out: Vec<(char, usize)> = Vec::new();
    let mut chars = pattern.chars().take(MAX_PATTERN);
    while let Some(c) = chars.next() {
        match c {
            '\\' => out.extend(chars.next().map(|c| (c, 0))),
            'd' | 'm' | 'y' | 'H' | 'h' | 'M' | 's' | 't' => match out.last_mut() {
                Some((last, count)) if *last == c && *count > 0 => *count += 1,
                _ => out.push((c, 1)),
            },
            c => out.push((c, 0)),
        }
    }
    out
}

fn part_of(letter: char) -> Option<Part> {
    Some(match letter {
        'y' => Part::Year,
        'm' => Part::Month,
        'd' => Part::Day,
        'H' | 'h' => Part::Hour,
        'M' => Part::Minute,
        's' => Part::Second,
        _ => return None,
    })
}

fn days_in(month: u32, year: u32) -> u32 {
    match month {
        4 | 6 | 9 | 11 => 30,
        2 if year.is_multiple_of(4) && (!year.is_multiple_of(100) || year.is_multiple_of(400)) => {
            29
        }
        2 => 28,
        _ => 31,
    }
}

impl Moment {
    /// Reads a date typed in the order of the pattern, with any separators, with the month as a
    /// number or a name, or as year-month-day.
    fn read(typed: &str, pattern: &str) -> Option<Self> {
        let mut order: Vec<Part> = Vec::new();
        for (letter, count) in pieces(pattern) {
            // Names of weekdays follow from the date.
            let weekday = letter == 'd' && count > 2;
            if count > 0
                && !weekday
                && let Some(part) = part_of(letter)
                && !order.contains(&part)
            {
                order.push(part);
            }
        }
        let has = |part: Part| order.contains(&part);
        let (mut numbers, words) = tokens(typed);

        let month_name = words.iter().find_map(|word| {
            let at = MONTHS
                .iter()
                .position(|m| word.len() >= 3 && m.to_lowercase().starts_with(word.as_str()))?;
            Some(at as u32 + 1)
        });
        let known = |word: &String| {
            matches!(word.as_str(), "am" | "pm" | "a" | "p" | "m" | "t" | "z")
                || word.len() >= 2
                    && MONTHS
                        .iter()
                        .chain(&WEEKDAYS)
                        .any(|name| name.to_lowercase().starts_with(word.as_str()))
        };
        if !words.iter().all(known) {
            return None;
        }

        let mut order_typed = order.clone();
        if month_name.is_some() {
            order_typed.retain(|part| *part != Part::Month);
        }
        let dates = [Part::Year, Part::Month, Part::Day];
        if let [first, ..] = numbers[..]
            && first.1 == 4
            && dates.iter().all(|part| has(*part))
            && order_typed.first() != Some(&Part::Year)
            && (numbers.len() >= 3 || month_name.is_some())
        {
            order_typed.retain(|part| !dates.contains(part));
            let mut iso: Vec<Part> = dates.to_vec();
            if month_name.is_some() {
                iso.remove(1);
            }
            order_typed.splice(0..0, iso);
        }
        // Digits without separators, e.g. 31122026.
        if let [(_, length @ (6 | 8))] = numbers[..]
            && order_typed.len() == 3
            && order_typed.iter().all(|part| dates.contains(part))
        {
            let year = length - 4;
            let mut rest: String = typed.chars().filter(char::is_ascii_digit).collect();
            numbers.clear();
            for part in &order_typed {
                let width = if *part == Part::Year { year } else { 2 };
                let tail = rest.split_off(width.min(rest.len()));
                numbers.push((rest.parse().ok()?, width));
                rest = tail;
            }
        }
        if numbers.len() > order_typed.len() || (numbers.is_empty() && month_name.is_none()) {
            return None;
        }

        let this_year = pdf_now().get(2..6)?.parse().ok()?;
        let mut out = Self {
            year: this_year,
            month: month_name.unwrap_or(1),
            day: 1,
            hour: 0,
            minute: 0,
            second: 0,
        };
        for (i, part) in order_typed.iter().enumerate() {
            let Some((value, digits)) = numbers.get(i).copied() else {
                // The year and the time of day can be left out.
                if matches!(part, Part::Month | Part::Day)
                    || (*part == Part::Hour && !dates.iter().any(|p| has(*p)))
                {
                    return None;
                }
                continue;
            };
            match part {
                Part::Year => {
                    out.year = match (value, digits) {
                        (0..50, 1..=2) => 2000 + value,
                        (50..100, 1..=2) => 1900 + value,
                        (_, 4) => value,
                        _ => return None,
                    }
                }
                Part::Month => out.month = value,
                Part::Day => out.day = value,
                Part::Hour => out.hour = value,
                Part::Minute => out.minute = value,
                Part::Second => out.second = value,
            }
        }
        let half = |names: [&str; 2]| words.iter().any(|w| names.contains(&w.as_str()));
        if half(["pm", "p"]) && out.hour < 12 {
            out.hour += 12;
        } else if half(["am", "a"]) && out.hour == 12 {
            out.hour = 0;
        }
        let real = (1..=12).contains(&out.month)
            && (1..=days_in(out.month, out.year)).contains(&out.day)
            && out.hour < 24
            && out.minute < 60
            && out.second < 60;
        real.then_some(out)
    }

    fn weekday(self) -> usize {
        // Zeller's congruence, shifted so that Sunday is 0.
        let (month, year) = if self.month < 3 {
            (self.month + 12, self.year.max(1) - 1)
        } else {
            (self.month, self.year)
        };
        let day = self.day + 13 * (month + 1) / 5 + year + year / 4 + year / 400 + 6 * (year / 100);
        ((day + 6) % 7) as usize
    }

    fn written(self, pattern: &str) -> String {
        let mut out = String::new();
        let half = if self.hour.is_multiple_of(12) {
            12
        } else {
            self.hour % 12
        };
        let month = MONTHS
            .get((self.month as usize).wrapping_sub(1))
            .copied()
            .unwrap_or_default();
        let weekday = WEEKDAYS.get(self.weekday()).copied().unwrap_or_default();
        for (letter, count) in pieces(pattern) {
            let text = match (letter, count) {
                (c, 0) => c.to_string(),
                ('d', 1) => self.day.to_string(),
                ('d', 2) => format!("{:02}", self.day),
                ('d', 3) => weekday.chars().take(3).collect(),
                ('d', _) => weekday.to_string(),
                ('m', 1) => self.month.to_string(),
                ('m', 2) => format!("{:02}", self.month),
                ('m', 3) => month.chars().take(3).collect(),
                ('m', _) => month.to_string(),
                ('y', 1 | 2) => format!("{:02}", self.year % 100),
                ('y', _) => format!("{:04}", self.year),
                ('H', 1) => self.hour.to_string(),
                ('H', _) => format!("{:02}", self.hour),
                ('h', 1) => half.to_string(),
                ('h', _) => format!("{half:02}"),
                ('M', 1) => self.minute.to_string(),
                ('M', _) => format!("{:02}", self.minute),
                ('s', 1) => self.second.to_string(),
                ('s', _) => format!("{:02}", self.second),
                (_, 1) => if self.hour < 12 { "a" } else { "p" }.to_string(),
                (_, _) => if self.hour < 12 { "am" } else { "pm" }.to_string(),
            };
            out.push_str(&text);
        }
        out
    }
}

/// The numbers of a text with how many digits they have, and its words in small letters.
fn tokens(text: &str) -> (Vec<(u32, usize)>, Vec<String>) {
    let mut numbers = Vec::new();
    let mut words = Vec::new();
    let mut rest = text.trim();
    while let Some(c) = rest.chars().next() {
        let same = |other: char| {
            if c.is_ascii_digit() {
                other.is_ascii_digit()
            } else {
                other.is_alphabetic()
            }
        };
        let end = rest.find(|other| !same(other)).unwrap_or(rest.len());
        let (token, after) = rest.split_at(end.max(c.len_utf8()));
        if c.is_ascii_digit() {
            // Too long for a date: a number nothing accepts.
            numbers.push((token.parse().unwrap_or(u32::MAX), token.len()));
        } else if c.is_alphabetic() {
            let word = token.to_lowercase();
            // As in "3rd".
            if !(matches!(word.as_str(), "st" | "nd" | "rd" | "th") && !numbers.is_empty()) {
                words.push(word);
            }
        }
        rest = after;
    }
    (numbers, words)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn money(separators: Separators, negative: Negative) -> FieldFormat {
        FieldFormat::Number {
            decimals: 2,
            separators,
            negative,
            currency: "$".into(),
            currency_first: true,
        }
    }

    #[test]
    fn reads_and_shows_numbers() {
        let usual = money(Separators::CommaPoint, Negative::Minus);
        let keep = |typed: &str| accept(&usual, None, typed);
        assert_eq!(keep("$1,234.5").as_deref(), Some("1234.5"));
        assert_eq!(keep("(12)").as_deref(), Some("-12"));
        assert_eq!(keep(" ").as_deref(), Some(""));
        assert_eq!(keep("-0").as_deref(), Some("0"));
        for bad in ["twelve", "1.2.3", "1e5", "--1", "NaN", "inf", "."] {
            assert_eq!(keep(bad), None, "{bad}");
        }
        assert_eq!(show(&usual, "1234567.891").text, "$1,234,567.89");
        assert_eq!(show(&usual, "-1234.5").text, "-$1,234.50");
        assert_eq!(show(&usual, "-0.001").text, "$0.00");
        assert_eq!(show(&usual, "n/a").text, "n/a");

        let red = show(&money(Separators::Point, Negative::RedParentheses), "-5");
        assert_eq!((red.text.as_str(), red.red), ("($5.00)", true));
    }

    #[test]
    fn understands_decimal_commas() {
        let german = money(Separators::PointComma, Negative::Minus);
        for (typed, kept) in [
            ("1.234,56", "1234.56"),
            ("1.234", "1234"),
            ("12.5", "12.5"),
            ("0.125", "0.125"),
            ("1,5", "1.5"),
        ] {
            assert_eq!(accept(&german, None, typed).as_deref(), Some(kept));
        }
        assert_eq!(show(&german, "1234.5").text, "$1.234,50");
        assert_eq!(show(&german, "1234,5").text, "$1.234,50");
    }

    #[test]
    fn percentages_are_typed_as_shown() {
        let percent = FieldFormat::Percent {
            decimals: 1,
            separators: Separators::CommaPoint,
        };
        assert_eq!(accept(&percent, None, "12.5%").as_deref(), Some("0.125"));
        assert_eq!(accept(&percent, None, "7").as_deref(), Some("0.07"));
        assert_eq!(show(&percent, "0.125").text, "12.5%");
    }

    #[test]
    fn checks_ranges() {
        let plain = FieldFormat::Plain;
        assert!(accept(&plain, Some((1.0, 10.0)), "10").is_some());
        assert!(accept(&plain, Some((1.0, 10.0)), "11").is_none());
        assert!(accept(&plain, Some((1.0, 10.0)), "ten").is_none());
        assert!(accept(&plain, Some((1.0, 10.0)), "").is_some());
        let percent = FieldFormat::Percent {
            decimals: 0,
            separators: Separators::Point,
        };
        assert!(accept(&percent, Some((0.0, 1.0)), "100").is_some());
        assert!(accept(&percent, Some((0.0, 1.0)), "101").is_none());
    }

    fn date(pattern: &str, typed: &str) -> Option<String> {
        let pattern = pattern.to_string();
        accept(&FieldFormat::Date { pattern }, None, typed)
    }

    #[test]
    fn reads_dates_in_the_order_of_the_field() {
        for (pattern, typed, kept) in [
            ("dd/mm/yyyy", "1.2.26", "01/02/2026"),
            ("mm/dd/yyyy", "1/2/2026", "01/02/2026"),
            ("dd/mm/yyyy", "2026-12-31", "31/12/2026"),
            ("dd/mm/yyyy", "31122026", "31/12/2026"),
            ("mm/dd/yy", "123126", "12/31/26"),
            ("d mmmm yyyy", "25/12/2026", "25 December 2026"),
            ("mmm d, yyyy", "3rd march 1999", "Mar 3, 1999"),
            ("dddd, d-mmm-yy", "25 Dec 2026", "Friday, 25-Dec-26"),
            ("ddd", "Fri 25/12/2026", ""),
            ("yyyy-mm-dd HH:MM", "2026-02-28 9:05 pm", "2026-02-28 21:05"),
            ("h:MM tt", "0:30", "12:30 am"),
            ("HH:MM:ss", "23:59", "23:59:00"),
            ("dd/mm/yyyy", "29/02/2028", "29/02/2028"),
        ] {
            assert_eq!(
                date(pattern, typed).unwrap_or_default(),
                kept,
                "{typed} as {pattern}"
            );
        }
        for bad in [
            "31/02/2026",
            "13/13/2026",
            "soon",
            "1",
            "1/2/3/4",
            "0/1/2026",
            "1/1/12345",
        ] {
            assert_eq!(date("dd/mm/yyyy", bad), None, "{bad}");
        }
        assert!(date("dd/mm/yyyy", "24/12").unwrap().starts_with("24/12/20"));
        assert_eq!(date("\\d\\a\\y d", "7").as_deref(), Some("day 7"));
    }

    #[test]
    fn puts_digits_into_masks() {
        let mask = |pattern: &str, typed: &str| masked(pattern, typed);
        let phone = "(999) 999-9999";
        assert_eq!(
            mask(phone, "555 123 4567").as_deref(),
            Some("(555) 123-4567")
        );
        assert_eq!(
            mask(phone, "(555) 123-4567").as_deref(),
            Some("(555) 123-4567")
        );
        assert_eq!(mask(phone, "555123456"), None);
        assert_eq!(mask(phone, "55512345678"), None);
        assert_eq!(mask("AA-99", "x1-22"), None);
        assert_eq!(mask("AA-99", "xy22").as_deref(), Some("xy-22"));
    }
}
