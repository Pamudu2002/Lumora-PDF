//! Recognizes the ready-made scripts that form programs attach to fields.
//!
//! Lumora doesn't run JavaScript. But most forms only use a few functions that every PDF program
//! knows (`AFNumber_Format` and the like), so those are read as settings. Anything else counts as
//! a script that the form needs and Lumora doesn't have.

use std::iter::Peekable;
use std::str::Chars;

use crate::form::{FieldFormat, Negative, Separators};

/// Longest script looked at.
const MAX_SCRIPT: usize = 100_000;
/// Deepest nesting of lists and formulas.
const MAX_DEPTH: usize = 32;

/// How a field's value is worked out.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Calculation {
    /// One of the functions below over the values of some fields.
    Function(Function, Vec<String>),
    /// A formula.
    Formula(Formula),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Function {
    Sum,
    Product,
    Average,
    Smallest,
    Largest,
}

#[derive(Debug, Clone, PartialEq)]
pub(super) enum Formula {
    Number(f64),
    Field(String),
    Negated(Box<Formula>),
    Pair(Box<Formula>, Operator, Box<Formula>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Operator {
    Plus,
    Minus,
    Times,
    Over,
}

impl Calculation {
    /// Works out the value; `values` gives the numbers of the fields with (or below) a name.
    pub(super) fn run(&self, values: &dyn Fn(&str) -> Vec<f64>) -> f64 {
        match self {
            Self::Formula(formula) => formula.run(values),
            Self::Function(function, fields) => {
                let numbers: Vec<f64> = fields.iter().flat_map(|name| values(name)).collect();
                if numbers.is_empty() {
                    return 0.0;
                }
                match function {
                    Function::Sum => numbers.iter().sum(),
                    Function::Product => numbers.iter().product(),
                    Function::Average => numbers.iter().sum::<f64>() / numbers.len() as f64,
                    Function::Smallest => numbers.iter().copied().fold(f64::INFINITY, f64::min),
                    Function::Largest => numbers.iter().copied().fold(f64::NEG_INFINITY, f64::max),
                }
            }
        }
    }
}

impl Formula {
    fn run(&self, values: &dyn Fn(&str) -> Vec<f64>) -> f64 {
        match self {
            Self::Number(n) => *n,
            Self::Field(name) => values(name).first().copied().unwrap_or(0.0),
            Self::Negated(inner) => -inner.run(values),
            Self::Pair(a, operator, b) => {
                let (a, b) = (a.run(values), b.run(values));
                match operator {
                    Operator::Plus => a + b,
                    Operator::Minus => a - b,
                    Operator::Times => a * b,
                    Operator::Over => a / b,
                }
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
enum Argument {
    Text(String),
    Number(f64),
    Flag(bool),
    List(Vec<Argument>),
}

impl Argument {
    fn text(&self) -> Option<&str> {
        match self {
            Self::Text(text) => Some(text),
            _ => None,
        }
    }

    fn number(&self) -> Option<f64> {
        match self {
            Self::Number(n) => Some(*n),
            Self::Text(text) => text.trim().parse().ok().filter(|n: &f64| n.is_finite()),
            _ => None,
        }
    }

    fn flag(&self) -> bool {
        match self {
            Self::Flag(flag) => *flag,
            Self::Number(n) => *n != 0.0,
            Self::Text(text) => !text.is_empty(),
            Self::List(_) => true,
        }
    }
}

/// A call of a function, the only statement understood.
struct Call {
    function: String,
    arguments: Vec<Argument>,
}

impl Call {
    fn text(&self, at: usize) -> Option<&str> {
        self.arguments.get(at)?.text()
    }

    fn number(&self, at: usize) -> Option<f64> {
        self.arguments.get(at)?.number()
    }

    fn index(&self, at: usize) -> usize {
        // Out of range casts saturate.
        self.number(at).unwrap_or(0.0) as usize
    }

    fn flag(&self, at: usize) -> bool {
        self.arguments.get(at).is_some_and(Argument::flag)
    }
}

struct Reader<'a> {
    rest: Peekable<Chars<'a>>,
}

impl Reader<'_> {
    /// Skips spaces and comments.
    fn skip(&mut self) {
        while let Some(c) = self.rest.peek() {
            if c.is_whitespace() || *c == '\u{feff}' {
                self.rest.next();
                continue;
            }
            let mut ahead = self.rest.clone();
            if ahead.next() != Some('/') {
                return;
            }
            match ahead.next() {
                Some('/') => while !matches!(ahead.next(), None | Some('\n' | '\r')) {},
                Some('*') => {
                    let mut before = ' ';
                    for c in ahead.by_ref() {
                        if before == '*' && c == '/' {
                            break;
                        }
                        before = c;
                    }
                }
                _ => return,
            }
            self.rest = ahead;
        }
    }

    fn take(&mut self, wanted: char) -> bool {
        self.skip();
        self.rest.next_if_eq(&wanted).is_some()
    }

    fn word(&mut self) -> String {
        self.skip();
        let mut word = String::new();
        while let Some(c) = self
            .rest
            .next_if(|c| c.is_alphanumeric() || matches!(c, '_' | '$' | '.'))
        {
            word.push(c);
        }
        word
    }

    fn string(&mut self, quote: char) -> Option<String> {
        let mut text = String::new();
        loop {
            match self.rest.next()? {
                '\\' => match self.rest.next()? {
                    'n' => text.push('\n'),
                    'r' => text.push('\r'),
                    't' => text.push('\t'),
                    kind @ ('u' | 'x') => {
                        let digits = if kind == 'u' { 4 } else { 2 };
                        let code: Option<String> = (0..digits).map(|_| self.rest.next()).collect();
                        let code = u32::from_str_radix(&code?, 16).ok()?;
                        text.push(char::from_u32(code).unwrap_or('\u{fffd}'));
                    }
                    c => text.push(c),
                },
                c if c == quote => return Some(text),
                c => text.push(c),
            }
        }
    }

    fn arguments(&mut self, close: char, depth: usize) -> Option<Vec<Argument>> {
        let mut out = Vec::new();
        if depth > MAX_DEPTH {
            return None;
        }
        if self.take(close) {
            return Some(out);
        }
        loop {
            out.push(self.argument(depth)?);
            if self.take(close) {
                return Some(out);
            }
            if !self.take(',') {
                return None;
            }
        }
    }

    fn argument(&mut self, depth: usize) -> Option<Argument> {
        self.skip();
        match *self.rest.peek()? {
            quote @ ('"' | '\'') => {
                self.rest.next();
                self.string(quote).map(Argument::Text)
            }
            '[' => {
                self.rest.next();
                self.arguments(']', depth + 1).map(Argument::List)
            }
            '-' => {
                self.rest.next();
                self.word().parse().ok().map(|n: f64| Argument::Number(-n))
            }
            _ => match self.word().as_str() {
                "true" => Some(Argument::Flag(true)),
                "false" => Some(Argument::Flag(false)),
                "new" => {
                    let is_list = self.word() == "Array" && self.take('(');
                    is_list
                        .then(|| self.arguments(')', depth + 1))?
                        .map(Argument::List)
                }
                number => number
                    .parse()
                    .ok()
                    .filter(|n: &f64| n.is_finite())
                    .map(Argument::Number),
            },
        }
    }
}

/// The calls a script consists of; `None` when there is anything else in it.
fn calls(script: &str) -> Option<Vec<Call>> {
    if script.len() > MAX_SCRIPT {
        return None;
    }
    let mut reader = Reader {
        rest: script.chars().peekable(),
    };
    let mut calls = Vec::new();
    loop {
        while reader.take(';') {}
        if reader.rest.peek().is_none() {
            return Some(calls);
        }
        let function = reader.word();
        if function.is_empty() || !reader.take('(') {
            return None;
        }
        let arguments = reader.arguments(')', 0)?;
        calls.push(Call {
            function,
            arguments,
        });
    }
}

/// The date patterns that scripts give by number.
const DATES: [&str; 14] = [
    "m/d",
    "m/d/yy",
    "mm/dd/yy",
    "mm/yy",
    "d-mmm",
    "d-mmm-yy",
    "dd-mmm-yy",
    "yy-mm-dd",
    "mmm-yy",
    "mmmm-yy",
    "mmm d, yyyy",
    "mmmm d, yyyy",
    "m/d/yy h:MM tt",
    "m/d/yy HH:MM",
];
const TIMES: [&str; 4] = ["HH:MM", "h:MM tt", "HH:MM:ss", "h:MM:ss tt"];
/// ZIP code, ZIP+4, phone number and social security number.
const SPECIAL: [&str; 4] = ["99999", "99999-9999", "(999) 999-9999", "999-99-9999"];

const SEPARATORS: [Separators; 5] = [
    Separators::CommaPoint,
    Separators::Point,
    Separators::PointComma,
    Separators::Comma,
    Separators::ApostrophePoint,
];
const NEGATIVES: [Negative; 4] = [
    Negative::Minus,
    Negative::Red,
    Negative::Parentheses,
    Negative::RedParentheses,
];

fn pick<T: Copy + Default>(list: &[T], at: usize) -> T {
    list.get(at).copied().unwrap_or_default()
}

/// What the scripts of a field amount to.
#[derive(Debug, Clone, Default, PartialEq)]
pub(super) struct Rules {
    pub format: FieldFormat,
    pub range: Option<(f64, f64)>,
    pub calculation: Option<Calculation>,
    /// True when there is a script that Lumora doesn't know.
    pub unknown: bool,
}

impl Rules {
    /// Reads the scripts that check typing and format the value.
    pub(super) fn read_format(&mut self, script: &str) {
        let Some(calls) = calls(script) else {
            self.unknown = true;
            return;
        };
        for call in calls {
            let date = |pattern: &str| FieldFormat::Date {
                pattern: pattern.to_string(),
            };
            let mask = |pattern: &str| FieldFormat::Mask {
                pattern: pattern.to_string(),
            };
            let decimals = call.number(0).unwrap_or(2.0).clamp(0.0, 10.0) as u8;
            let found = match call.function.as_str() {
                "AFNumber_Format" | "AFNumber_Keystroke" => Some(FieldFormat::Number {
                    decimals,
                    separators: pick(&SEPARATORS, call.index(1)),
                    negative: pick(&NEGATIVES, call.index(2)),
                    currency: call.text(4).unwrap_or_default().to_string(),
                    currency_first: call.flag(5),
                }),
                "AFPercent_Format" | "AFPercent_Keystroke" => Some(FieldFormat::Percent {
                    decimals,
                    separators: pick(&SEPARATORS, call.index(1)),
                }),
                "AFDate_FormatEx" | "AFDate_KeystrokeEx" | "AFTime_FormatEx" => {
                    call.text(0).map(date)
                }
                "AFDate_Format" | "AFDate_Keystroke" => DATES.get(call.index(0)).copied().map(date),
                "AFTime_Format" => TIMES.get(call.index(0)).copied().map(date),
                // Says nothing about how the time looks.
                "AFTime_Keystroke" => Some(self.format.clone()),
                "AFSpecial_Format" | "AFSpecial_Keystroke" => {
                    SPECIAL.get(call.index(0)).copied().map(mask)
                }
                "AFSpecial_KeystrokeEx" => call.text(0).map(mask),
                _ => None,
            };
            match found {
                Some(format) => self.format = format,
                None => self.unknown = true,
            }
        }
    }

    /// Reads the script that checks a finished value.
    pub(super) fn read_check(&mut self, script: &str) {
        let Some(calls) = calls(script) else {
            self.unknown = true;
            return;
        };
        for call in calls {
            if call.function != "AFRange_Validate" {
                self.unknown = true;
                continue;
            }
            let limit = |at: usize| call.number(at + 1).filter(|_| call.flag(at));
            let (low, high) = (limit(0), limit(2));
            if low.is_some() || high.is_some() {
                self.range = Some((low.unwrap_or(f64::MIN), high.unwrap_or(f64::MAX)));
            }
        }
    }

    /// Reads the script that works out the value.
    pub(super) fn read_calculation(&mut self, script: &str) {
        // Adobe's programs keep simple formulas in a comment in front of the script made from them.
        if let Some((_, rest)) = script.split_once("BVCALC")
            && let Some((formula, _)) = rest.split_once("EVCALC")
        {
            self.calculation = parse_formula(formula).map(Calculation::Formula);
            self.unknown |= self.calculation.is_none();
            return;
        }
        match calls(script).as_deref() {
            Some([]) => {}
            Some([call]) if call.function == "AFSimple_Calculate" => {
                let function = match call.text(0) {
                    Some("SUM") => Function::Sum,
                    Some("PRD") => Function::Product,
                    Some("AVG") => Function::Average,
                    Some("MIN") => Function::Smallest,
                    Some("MAX") => Function::Largest,
                    _ => {
                        self.unknown = true;
                        return;
                    }
                };
                let fields = match call.arguments.get(1) {
                    Some(Argument::List(fields)) => fields
                        .iter()
                        .filter_map(|f| f.text().map(str::to_string))
                        .collect(),
                    Some(Argument::Text(fields)) => {
                        fields.split(',').map(|f| f.trim().to_string()).collect()
                    }
                    _ => Vec::new(),
                };
                self.calculation = Some(Calculation::Function(function, fields));
            }
            _ => self.unknown = true,
        }
    }
}

/// Reads a formula such as `price * (1 + tax)`. Names escape special characters with a backslash.
fn parse_formula(text: &str) -> Option<Formula> {
    if text.len() > MAX_SCRIPT {
        return None;
    }
    let mut reader = Reader {
        rest: text.chars().peekable(),
    };
    let formula = sum(&mut reader, 0)?;
    reader.skip();
    reader.rest.peek().is_none().then_some(formula)
}

fn sum(reader: &mut Reader<'_>, depth: usize) -> Option<Formula> {
    let mut left = product(reader, depth)?;
    let mut length = 0;
    loop {
        let operator = if reader.take('+') {
            Operator::Plus
        } else if reader.take('-') {
            Operator::Minus
        } else {
            return Some(left);
        };
        // Each step nests the formula one deeper, which running and dropping it have to go down.
        length += 1;
        if length > MAX_DEPTH * 8 {
            return None;
        }
        left = Formula::Pair(Box::new(left), operator, Box::new(product(reader, depth)?));
    }
}

fn product(reader: &mut Reader<'_>, depth: usize) -> Option<Formula> {
    let mut left = operand(reader, depth)?;
    let mut length = 0;
    loop {
        let operator = if reader.take('*') {
            Operator::Times
        } else if reader.take('/') {
            Operator::Over
        } else {
            return Some(left);
        };
        length += 1;
        if length > MAX_DEPTH * 8 {
            return None;
        }
        left = Formula::Pair(Box::new(left), operator, Box::new(operand(reader, depth)?));
    }
}

fn operand(reader: &mut Reader<'_>, depth: usize) -> Option<Formula> {
    if depth > MAX_DEPTH {
        return None;
    }
    if reader.take('-') {
        return operand(reader, depth + 1).map(|f| Formula::Negated(Box::new(f)));
    }
    if reader.take('(') {
        let inner = sum(reader, depth + 1)?;
        return reader.take(')').then_some(inner);
    }
    reader.skip();
    let mut name = String::new();
    let mut escaped = false;
    while let Some(c) = reader
        .rest
        .next_if(|c| !c.is_whitespace() && !matches!(c, '+' | '-' | '*' | '/' | '(' | ')'))
    {
        if c == '\\' {
            name.push(reader.rest.next()?);
            escaped = true;
        } else {
            name.push(c);
        }
    }
    if name.is_empty() {
        return None;
    }
    match name.parse::<f64>() {
        Ok(n) if n.is_finite() && !escaped && name.starts_with(|c: char| c.is_ascii_digit()) => {
            Some(Formula::Number(n))
        }
        _ => Some(Formula::Field(name)),
    }
}

fn quoted(text: &str) -> String {
    let mut out = String::from("\"");
    for c in text.chars() {
        match c {
            '"' | '\\' => out.extend(['\\', c]),
            c if c.is_ascii() && !c.is_control() => out.push(c),
            c => {
                let mut units = [0; 2];
                for unit in c.encode_utf16(&mut units) {
                    out.push_str(&format!("\\u{unit:04X}"));
                }
            }
        }
    }
    out.push('"');
    out
}

/// The scripts that make other programs format and check a field the same way: for the finished
/// value, and for typing. `None` when the format needs none.
pub(super) fn written(format: &FieldFormat) -> Option<(String, String)> {
    let position = |found: Option<usize>| found.unwrap_or(0);
    Some(match format {
        FieldFormat::Plain => return None,
        FieldFormat::Number {
            decimals,
            separators,
            negative,
            currency,
            currency_first,
        } => {
            let arguments = format!(
                "({decimals}, {}, {}, 0, {}, {currency_first});",
                position(SEPARATORS.iter().position(|s| s == separators)),
                position(NEGATIVES.iter().position(|n| n == negative)),
                quoted(currency)
            );
            (
                format!("AFNumber_Format{arguments}"),
                format!("AFNumber_Keystroke{arguments}"),
            )
        }
        FieldFormat::Percent {
            decimals,
            separators,
        } => {
            let style = position(SEPARATORS.iter().position(|s| s == separators));
            (
                format!("AFPercent_Format({decimals}, {style});"),
                format!("AFPercent_Keystroke({decimals}, {style});"),
            )
        }
        FieldFormat::Date { pattern } => (
            format!("AFDate_FormatEx({});", quoted(pattern)),
            format!("AFDate_KeystrokeEx({});", quoted(pattern)),
        ),
        FieldFormat::Mask { pattern } => {
            let check = format!("AFSpecial_KeystrokeEx({});", quoted(pattern));
            match SPECIAL.iter().position(|p| p == pattern) {
                Some(kind) => (
                    format!("AFSpecial_Format({kind});"),
                    format!("AFSpecial_Keystroke({kind});"),
                ),
                None => (String::new(), check),
            }
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn format_of(script: &str) -> Rules {
        let mut rules = Rules::default();
        rules.read_format(script);
        rules
    }

    fn calculation_of(script: &str) -> Rules {
        let mut rules = Rules::default();
        rules.read_calculation(script);
        rules
    }

    #[test]
    fn reads_what_it_writes() {
        let formats = [
            FieldFormat::Number {
                decimals: 2,
                separators: Separators::PointComma,
                negative: Negative::Parentheses,
                currency: " \u{20ac} \"x\"".into(),
                currency_first: false,
            },
            FieldFormat::Percent {
                decimals: 1,
                separators: Separators::Point,
            },
            FieldFormat::Date {
                pattern: "dd/mm/yyyy".into(),
            },
            FieldFormat::Mask {
                pattern: "(999) 999-9999".into(),
            },
            FieldFormat::Mask {
                pattern: "AA-9999".into(),
            },
        ];
        for format in formats {
            let (shown, typed) = written(&format).unwrap();
            for script in [typed, shown] {
                if !script.is_empty() {
                    let rules = format_of(&script);
                    assert_eq!((rules.format, rules.unknown), (format.clone(), false));
                }
            }
        }
    }

    #[test]
    fn notices_scripts_it_does_not_know() {
        for script in [
            "event.value = 1;",
            "if (x) AFNumber_Format(2,0,0,0,\"\",true);",
            "AFNumber_Format(2, 0",
            "AFDate_FormatEx(pattern)",
            "app.alert('hi');",
            "\"",
            "((((",
        ] {
            assert!(format_of(script).unknown, "{script}");
        }
        assert_eq!(format_of(" // nothing\n/* here */ ;"), Rules::default());
        assert!(format_of(&"[".repeat(5_000)).unknown);
        assert!(format_of(&format!("f({}", "[".repeat(5_000))).unknown);
    }

    #[test]
    fn calculates_with_functions_and_formulas() {
        let values = |name: &str| match name {
            "a" => vec![2.0],
            "unit price" => vec![10.0],
            "row" => vec![1.0, 2.0, 6.0],
            _ => Vec::new(),
        };
        let run = |script: &str| calculation_of(script).calculation.unwrap().run(&values);
        assert_eq!(
            run("AFSimple_Calculate(\"SUM\", new Array (\"a\", \"row\"));"),
            11.0
        );
        assert_eq!(run("AFSimple_Calculate('AVG', [\"row\"])"), 3.0);
        assert_eq!(run("AFSimple_Calculate(\"PRD\", \"a, unit price\");"), 20.0);
        assert_eq!(run("AFSimple_Calculate(\"MAX\", \"row\");"), 6.0);
        assert_eq!(run("AFSimple_Calculate(\"MIN\", \"nothing\");"), 0.0);
        assert_eq!(
            run("/** BVCALC a * (unit\\ price - 4) / 3 + -1 EVCALC **/ event.value = 1;"),
            3.0
        );
        for broken in ["a *", "(a", "a b", "", "2 ** 3"] {
            let script = format!("/** BVCALC {broken} EVCALC **/");
            assert!(calculation_of(&script).unknown, "{broken}");
        }
        let deep = format!("BVCALC {}a EVCALC", "(".repeat(100_000));
        assert!(calculation_of(&deep[..90_000]).unknown);
    }

    #[test]
    fn reads_ranges() {
        let range = |script: &str| {
            let mut rules = Rules::default();
            rules.read_check(script);
            assert!(!rules.unknown);
            rules.range
        };
        assert_eq!(
            range("AFRange_Validate(true, 1, true, 10);"),
            Some((1.0, 10.0))
        );
        assert_eq!(
            range("AFRange_Validate(true, -5, false, 0);"),
            Some((-5.0, f64::MAX))
        );
        assert_eq!(range("AFRange_Validate(false, 0, false, 0);"), None);
    }
}
