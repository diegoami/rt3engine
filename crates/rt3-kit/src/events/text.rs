//! The values a scenario's texts hold in brackets
//! (`docs/evidence/scenario-effects-v1.md`).
//!
//! `[10014]` is the present value of the measure of kind 14, and `~~20001` before
//! the closing bracket asks for one of five forms (`0x00430560`). The cargo of a
//! kind that counts one is its place in the installation's list, by name.

use super::kind::Measure;

/// How a value is written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Form {
    /// As its kind is: dollars for money, else a number.
    Own,
    Money,
    YesNo,
    TrueFalse,
    Connected,
    Complete,
}

/// A piece of a text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Part<'a> {
    Words(&'a [u8]),
    Value { measure: Measure, form: Form },
}

/// The measure and form a bracket names, without its brackets.
fn value(inside: &[u8]) -> Option<(Measure, Form)> {
    let inside = std::str::from_utf8(inside).ok()?;
    let (number, form) = match inside.split_once("~~") {
        None => (inside, Form::Own),
        Some((number, form)) => {
            let form = match form.trim().parse::<i32>().ok()? {
                20_001 => Form::Money,
                20_002 => Form::YesNo,
                20_003 => Form::TrueFalse,
                20_004 => Form::Connected,
                20_005 => Form::Complete,
                _ => Form::Own,
            };
            (number, form)
        }
    };
    let kind = number.trim().parse::<i32>().ok()? - 10_000;
    if !(0..=900).contains(&kind) {
        return None;
    }
    match Measure::from_kind(kind) {
        Measure::Unknown(_) => None,
        measure => Some((measure, form)),
    }
}

/// Cuts a text into its words and values. A bracket that names nothing known is
/// left out, as the original leaves it out.
pub fn parts(text: &[u8]) -> Vec<Part<'_>> {
    let mut parts = Vec::new();
    let mut rest = text;
    while let Some(open) = rest.iter().position(|b| *b == b'[') {
        if open > 0 {
            parts.push(Part::Words(&rest[..open]));
        }
        let after = &rest[open + 1..];
        let Some(close) = after.iter().position(|b| *b == b']') else {
            // A bracket that never closes is only a character.
            parts.push(Part::Words(&rest[open..]));
            return parts;
        };
        if let Some((measure, form)) = value(&after[..close]) {
            parts.push(Part::Value { measure, form });
        }
        rest = &after[close + 1..];
    }
    if !rest.is_empty() {
        parts.push(Part::Words(rest));
    }
    parts
}

#[cfg(test)]
mod tests {
    use super::super::kind::{Haul, Period};
    use super::*;

    #[test]
    fn a_text_is_cut_into_words_and_values() {
        let text = b"[10124] has [10014], [10031~~20004] and [10355] [nothing].";
        let company = Measure::from_kind(124);
        let value = |measure, form| Part::Value { measure, form };
        assert_eq!(
            parts(text),
            [
                value(company, Form::Own),
                Part::Words(b" has "),
                value(Measure::CompanyCash, Form::Own),
                Part::Words(b", "),
                value(Measure::from_kind(31), Form::Connected),
                Part::Words(b" and "),
                value(
                    Measure::CargoLoads(Haul::Company, Period::LifeToDate, 41),
                    Form::Own
                ),
                Part::Words(b" "),
                Part::Words(b"."),
            ]
        );
        assert_eq!(parts(b""), []);
        assert_eq!(parts(b"a [10"), [Part::Words(b"a "), Part::Words(b"[10")]);
    }
}
