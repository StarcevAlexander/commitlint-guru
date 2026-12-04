use crate::case::{Case, to_case};
use crate::parse::contains_url;

/// Whether the text is already in the target case.
pub fn case(raw: &str, target: Case) -> bool {
    let unquoted = strip_quoted(raw);
    let input = unquoted.trim();
    let transformed = to_case(input, target);
    if transformed.is_empty() || transformed.starts_with(|c: char| c.is_ascii_digit()) {
        return true;
    }
    transformed == input
}

/// Length at most `max` (absent passes).
pub fn max_length(value: Option<&str>, max: i64) -> bool {
    value.is_some_and(|value| length(value) as i64 <= max)
}

/// Length at least `min` (absent passes).
pub fn min_length(value: Option<&str>, min: i64) -> bool {
    value.is_some_and(|value| length(value) as i64 >= min)
}

/// Every line within the limit.
pub fn max_line_length(value: &str, max: i64) -> bool {
    crate::parse::to_lines(value).all(|line| contains_url(line) || length(line) as i64 <= max)
}

/// The value is among the options.
pub fn matches_enum(value: Option<&str>, options: &[String]) -> bool {
    value.is_some_and(|value| options.iter().any(|option| option == value))
}

/// The character count.
pub fn length(value: &str) -> usize {
    value.encode_utf16().count()
}

fn strip_quoted(raw: &str) -> String {
    let chars: Vec<char> = raw.chars().collect();
    let mut out = String::with_capacity(raw.len());
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c == '`' || c == '"' || c == '\'' {
            let closing = chars[i + 1..]
                .iter()
                .position(|&n| n == c || n == '\n' || n == '\r');
            if let Some(distance) = closing
                && chars[i + 1 + distance] == c
            {
                i += distance + 2;
                continue;
            }
        }
        out.push(c);
        i += 1;
    }
    out
}
