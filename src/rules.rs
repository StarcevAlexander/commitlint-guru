use crate::case::Case;
use crate::config::{Condition, ConfigError, Outcome, RuleConfig, Value};
use crate::ensure;
use crate::parse::{Commit, is_breaking_header, to_lines};

/// Every supported built-in rule name.
pub const RULE_NAMES: &[&str] = &[
    "body-case",
    "body-empty",
    "body-full-stop",
    "body-leading-blank",
    "body-max-length",
    "body-max-line-length",
    "body-min-length",
    "breaking-change-exclamation-mark",
    "footer-empty",
    "footer-leading-blank",
    "footer-max-length",
    "footer-max-line-length",
    "footer-min-length",
    "header-case",
    "header-full-stop",
    "header-max-length",
    "header-min-length",
    "header-trim",
    "references-empty",
    "scope-case",
    "scope-delimiter-style",
    "scope-empty",
    "scope-enum",
    "scope-max-length",
    "scope-min-length",
    "signed-off-by",
    "subject-case",
    "subject-empty",
    "subject-exclamation-mark",
    "subject-full-stop",
    "subject-max-length",
    "subject-min-length",
    "trailer-exists",
    "type-case",
    "type-empty",
    "type-enum",
    "type-max-length",
    "type-min-length",
];

const DEFAULT_DELIMITERS: [&str; 3] = ["/", "\\", ","];
const CONVENTIONAL_TYPES: [&str; 11] = [
    "build", "chore", "ci", "docs", "feat", "fix", "perf", "refactor", "revert", "style", "test",
];

type Builtin = fn(&Commit, &RuleConfig) -> Result<Outcome, ConfigError>;

/// The built-in rule by name.
pub fn builtin(name: &str) -> Option<Builtin> {
    Some(match name {
        "body-case" => body_case,
        "body-empty" => body_empty,
        "body-full-stop" => body_full_stop,
        "body-leading-blank" => body_leading_blank,
        "body-max-length" => body_max_length,
        "body-max-line-length" => body_max_line_length,
        "body-min-length" => body_min_length,
        "breaking-change-exclamation-mark" => breaking_change_exclamation_mark,
        "footer-empty" => footer_empty,
        "footer-leading-blank" => footer_leading_blank,
        "footer-max-length" => footer_max_length,
        "footer-max-line-length" => footer_max_line_length,
        "footer-min-length" => footer_min_length,
        "header-case" => header_case,
        "header-full-stop" => header_full_stop,
        "header-max-length" => header_max_length,
        "header-min-length" => header_min_length,
        "header-trim" => header_trim,
        "references-empty" => references_empty,
        "scope-case" => scope_case,
        "scope-delimiter-style" => scope_delimiter_style,
        "scope-empty" => scope_empty,
        "scope-enum" => scope_enum,
        "scope-max-length" => scope_max_length,
        "scope-min-length" => scope_min_length,
        "signed-off-by" => signed_off_by,
        "subject-case" => subject_case,
        "subject-empty" => subject_empty,
        "subject-exclamation-mark" => subject_exclamation_mark,
        "subject-full-stop" => subject_full_stop,
        "subject-max-length" => subject_max_length,
        "subject-min-length" => subject_min_length,
        "trailer-exists" => trailer_exists,
        "type-case" => type_case,
        "type-empty" => type_empty,
        "type-enum" => type_enum,
        "type-max-length" => type_max_length,
        "type-min-length" => type_min_length,
        _ => return None,
    })
}

/// Executes a built-in rule.
pub fn run_rule(name: &str, commit: &Commit, config: &RuleConfig) -> Result<Outcome, ConfigError> {
    builtin(name).ok_or_else(|| ConfigError::UnknownRule {
        names: vec![name.to_string()],
    })?(commit, config)
}

/// Checks the configuration against a probe commit.
pub fn validate(name: &str, config: &RuleConfig) -> Result<(), ConfigError> {
    let probe = Commit {
        raw: "feat(scope): subject\n\nbody\n\nAcked-by: me".to_string(),
        header: Some("feat(scope): subject".to_string()),
        type_: Some("feat".to_string()),
        scope: Some("scope".to_string()),
        subject: Some("subject".to_string()),
        body: Some("body".to_string()),
        footer: Some("Acked-by: me".to_string()),
        notes: Vec::new(),
        mentions: Vec::new(),
        references: Vec::new(),
        revert: None,
    };
    run_rule(name, &probe, config).map(|_| ())
}

/// The conventional commit type list.
pub fn conventional_types() -> &'static [&'static str] {
    &CONVENTIONAL_TYPES
}

fn negated(config: &RuleConfig) -> bool {
    config.condition == Condition::Never
}

fn must_or_may(config: &RuleConfig) -> &'static str {
    if negated(config) { "may not" } else { "must" }
}

fn outcome(valid: bool, message: impl Into<String>) -> Outcome {
    if valid {
        Outcome::Pass
    } else {
        Outcome::Fail(message.into())
    }
}

fn join(parts: &[Option<&str>]) -> String {
    parts
        .iter()
        .flatten()
        .copied()
        .collect::<Vec<&str>>()
        .join(" ")
}

fn invalid(rule: &str, expected: &'static str) -> ConfigError {
    ConfigError::InvalidValue {
        rule: rule.to_string(),
        expected,
    }
}

fn int_value(config: &RuleConfig, rule: &str) -> Result<i64, ConfigError> {
    config
        .value
        .as_ref()
        .and_then(Value::as_int)
        .ok_or_else(|| invalid(rule, "an integer"))
}

fn str_value<'a>(config: &'a RuleConfig, rule: &str) -> Result<&'a str, ConfigError> {
    config
        .value
        .as_ref()
        .and_then(Value::as_str)
        .ok_or_else(|| invalid(rule, "a string"))
}

fn string_list<'a>(values: &'a [Value], rule: &str) -> Result<Vec<&'a str>, ConfigError> {
    values
        .iter()
        .map(|value| {
            value
                .as_str()
                .ok_or_else(|| invalid(rule, "an array of strings"))
        })
        .collect()
}

type CaseCheck = (Condition, Case, String);

fn case_checks(config: &RuleConfig, rule: &str) -> Result<Vec<CaseCheck>, ConfigError> {
    let source: Option<&Value> = match config.value.as_ref() {
        Some(Value::List(items)) if !items.is_empty() => {
            return items.iter().map(|item| case_check(item, rule)).collect();
        }
        Some(single) => Some(single),
        None => None,
    };
    let item = source.ok_or_else(|| ConfigError::MissingValue {
        rule: rule.to_string(),
    })?;
    Ok(vec![case_check(item, rule)?])
}

fn case_check(item: &Value, rule: &str) -> Result<CaseCheck, ConfigError> {
    let (when, name) = match item {
        Value::Str(name) => (Condition::Always, name.clone()),
        Value::Object(map) => {
            let when = map.get("when").and_then(Value::as_str).unwrap_or("always");
            let name = map
                .get("case")
                .and_then(Value::as_str)
                .ok_or_else(|| invalid(rule, "an object with a case field"))?;
            (
                Condition::parse(when).ok_or_else(|| invalid(rule, "always or never"))?,
                name.to_string(),
            )
        }
        _ => return Err(invalid(rule, "a case name or an object with when and case")),
    };
    let case = Case::parse(&name).ok_or_else(|| ConfigError::UnknownCase {
        rule: rule.to_string(),
        case: name.clone(),
    })?;
    Ok((when, case, name))
}

fn case_outcome(input: &str, config: &RuleConfig, checks: &[CaseCheck], subject: &str) -> Outcome {
    let result = checks
        .iter()
        .any(|(when, case, _)| (*when == Condition::Never) != ensure::case(input, *case));
    let list = checks
        .iter()
        .map(|(_, _, name)| name.as_str())
        .collect::<Vec<&str>>()
        .join(", ");
    let message = join(&[
        Some(&format!("{subject} must")),
        negated(config).then_some("not"),
        Some(&format!("be {list}")),
    ]);
    outcome(negated(config) != result, message)
}

fn body_case(commit: &Commit, config: &RuleConfig) -> Result<Outcome, ConfigError> {
    match commit.body.as_deref() {
        Some(body) => Ok(case_outcome(
            body,
            config,
            &case_checks(config, "body-case")?,
            "body",
        )),
        None => Ok(Outcome::Pass),
    }
}

fn header_case(commit: &Commit, config: &RuleConfig) -> Result<Outcome, ConfigError> {
    let letter = commit.header.as_deref().is_some_and(|header| {
        header
            .chars()
            .next()
            .is_some_and(|c| c.is_ascii_alphabetic())
    });
    match (letter, commit.header.as_deref()) {
        (true, Some(header)) => Ok(case_outcome(
            header,
            config,
            &case_checks(config, "header-case")?,
            "header",
        )),
        _ => Ok(Outcome::Pass),
    }
}

fn subject_case(commit: &Commit, config: &RuleConfig) -> Result<Outcome, ConfigError> {
    let cased = commit.subject.as_deref().is_some_and(|subject| {
        subject
            .chars()
            .next()
            .is_some_and(|c| c.is_uppercase() || c.is_lowercase())
    });
    match (cased, commit.subject.as_deref()) {
        (true, Some(subject)) => Ok(case_outcome(
            subject,
            config,
            &case_checks(config, "subject-case")?,
            "subject",
        )),
        _ => Ok(Outcome::Pass),
    }
}

fn type_case(commit: &Commit, config: &RuleConfig) -> Result<Outcome, ConfigError> {
    match commit.type_.as_deref() {
        Some(type_) => Ok(case_outcome(
            type_,
            config,
            &case_checks(config, "type-case")?,
            "type",
        )),
        None => Ok(Outcome::Pass),
    }
}

fn empty_outcome(present: bool, config: &RuleConfig, subject: &str) -> Outcome {
    let message = join(&[Some(subject), Some(must_or_may(config)), Some("be empty")]);
    outcome(negated(config) == present, message)
}

fn body_empty(commit: &Commit, config: &RuleConfig) -> Result<Outcome, ConfigError> {
    Ok(empty_outcome(commit.body.is_some(), config, "body"))
}

fn footer_empty(commit: &Commit, config: &RuleConfig) -> Result<Outcome, ConfigError> {
    Ok(empty_outcome(commit.footer.is_some(), config, "footer"))
}

fn subject_empty(commit: &Commit, config: &RuleConfig) -> Result<Outcome, ConfigError> {
    Ok(empty_outcome(commit.subject.is_some(), config, "subject"))
}

fn type_empty(commit: &Commit, config: &RuleConfig) -> Result<Outcome, ConfigError> {
    Ok(empty_outcome(commit.type_.is_some(), config, "type"))
}

fn scope_empty(commit: &Commit, config: &RuleConfig) -> Result<Outcome, ConfigError> {
    let present = commit.scope.is_some();
    let always = config.condition == Condition::Always;
    let message = join(&[
        Some("scope"),
        Some(if always { "must" } else { "may not" }),
        Some("be empty"),
    ]);
    Ok(outcome(always != present, message))
}

fn stop_value(config: &RuleConfig, rule: &str) -> Result<char, ConfigError> {
    let value = str_value(config, rule)?;
    value
        .chars()
        .next()
        .ok_or_else(|| invalid(rule, "a single character"))
}

fn full_stop_outcome(
    input: Option<&str>,
    config: &RuleConfig,
    subject: &str,
    stop: char,
) -> Outcome {
    let has_stop = input.and_then(|input| input.chars().next_back()) == Some(stop);
    let message = join(&[
        Some(subject),
        Some(must_or_may(config)),
        Some("end with full stop"),
    ]);
    outcome(negated(config) != has_stop, message)
}

fn body_full_stop(commit: &Commit, config: &RuleConfig) -> Result<Outcome, ConfigError> {
    if commit.body.is_none() {
        return Ok(Outcome::Pass);
    }
    let stop = stop_value(config, "body-full-stop")?;
    Ok(full_stop_outcome(
        commit.body.as_deref(),
        config,
        "body",
        stop,
    ))
}

fn header_full_stop(commit: &Commit, config: &RuleConfig) -> Result<Outcome, ConfigError> {
    let stop = stop_value(config, "header-full-stop")?;
    Ok(full_stop_outcome(
        commit.header.as_deref(),
        config,
        "header",
        stop,
    ))
}

fn subject_full_stop(commit: &Commit, config: &RuleConfig) -> Result<Outcome, ConfigError> {
    let stop = stop_value(config, "subject-full-stop")?;
    let Some(header) = commit.header.as_deref() else {
        return Ok(Outcome::Pass);
    };
    if header.ends_with(':') && !header.starts_with(':') {
        return Ok(Outcome::Pass);
    }
    let has_stop = header.ends_with(stop) && !header.ends_with("...");
    let message = join(&[
        Some("subject"),
        Some(must_or_may(config)),
        Some("end with full stop"),
    ]);
    Ok(outcome(negated(config) != has_stop, message))
}

fn leading_blank_outcome(succeeds: bool, config: &RuleConfig, subject: &str) -> Outcome {
    let message = join(&[
        Some(subject),
        Some(must_or_may(config)),
        Some("have leading blank line"),
    ]);
    outcome(negated(config) != succeeds, message)
}

fn body_leading_blank(commit: &Commit, config: &RuleConfig) -> Result<Outcome, ConfigError> {
    if commit.body.is_none() {
        return Ok(Outcome::Pass);
    }
    Ok(leading_blank_outcome(
        to_lines(&commit.raw).nth(1) == Some(""),
        config,
        "body",
    ))
}

fn footer_leading_blank(commit: &Commit, config: &RuleConfig) -> Result<Outcome, ConfigError> {
    let Some(footer) = commit.footer.as_deref() else {
        return Ok(Outcome::Pass);
    };
    let raw_lines: Vec<&str> = to_lines(&commit.raw).collect();
    let leading = match to_lines(footer).next() {
        Some(first) => match raw_lines.iter().position(|line| *line == first) {
            Some(0) | None => raw_lines.get(raw_lines.len().saturating_sub(2)).copied(),
            Some(offset) => raw_lines.get(offset - 1).copied(),
        },
        None => raw_lines.last().copied(),
    };
    Ok(leading_blank_outcome(leading == Some(""), config, "footer"))
}

fn length_message(limit: i64, subject: &str, direction: &str, current: Option<usize>) -> String {
    match current {
        Some(current) => format!(
            "{subject} must not be {direction} than {limit} characters, current length is {current}"
        ),
        None => format!("{subject} must not be {direction} than {limit} characters"),
    }
}

fn max_outcome(input: Option<&str>, limit: i64, subject: &str, current: Option<usize>) -> Outcome {
    let valid = ensure::max_length(input, limit);
    outcome(valid, length_message(limit, subject, "longer", current))
}

fn min_outcome(input: Option<&str>, limit: i64, subject: &str, current: Option<usize>) -> Outcome {
    let valid = ensure::min_length(input, limit);
    outcome(valid, length_message(limit, subject, "shorter", current))
}

fn body_max_length(commit: &Commit, config: &RuleConfig) -> Result<Outcome, ConfigError> {
    if commit.body.is_none() {
        return Ok(Outcome::Pass);
    }
    let limit = int_value(config, "body-max-length")?;
    Ok(max_outcome(commit.body.as_deref(), limit, "body", None))
}

fn body_min_length(commit: &Commit, config: &RuleConfig) -> Result<Outcome, ConfigError> {
    if commit.body.is_none() {
        return Ok(Outcome::Pass);
    }
    let limit = int_value(config, "body-min-length")?;
    Ok(min_outcome(commit.body.as_deref(), limit, "body", None))
}

fn body_max_line_length(commit: &Commit, config: &RuleConfig) -> Result<Outcome, ConfigError> {
    let Some(body) = commit.body.as_deref() else {
        return Ok(Outcome::Pass);
    };
    let limit = int_value(config, "body-max-line-length")?;
    let valid = ensure::max_line_length(body, limit);
    Ok(outcome(
        valid,
        format!("body's lines must not be longer than {limit} characters"),
    ))
}

fn footer_max_length(commit: &Commit, config: &RuleConfig) -> Result<Outcome, ConfigError> {
    if commit.footer.is_none() {
        return Ok(Outcome::Pass);
    }
    let limit = int_value(config, "footer-max-length")?;
    Ok(max_outcome(commit.footer.as_deref(), limit, "footer", None))
}

fn footer_min_length(commit: &Commit, config: &RuleConfig) -> Result<Outcome, ConfigError> {
    if commit.footer.is_none() {
        return Ok(Outcome::Pass);
    }
    let limit = int_value(config, "footer-min-length")?;
    Ok(min_outcome(commit.footer.as_deref(), limit, "footer", None))
}

fn footer_max_line_length(commit: &Commit, config: &RuleConfig) -> Result<Outcome, ConfigError> {
    let Some(footer) = commit.footer.as_deref() else {
        return Ok(Outcome::Pass);
    };
    let limit = int_value(config, "footer-max-line-length")?;
    let valid = ensure::max_line_length(footer, limit);
    Ok(outcome(
        valid,
        format!("footer's lines must not be longer than {limit} characters"),
    ))
}

fn header_max_length(commit: &Commit, config: &RuleConfig) -> Result<Outcome, ConfigError> {
    let limit = int_value(config, "header-max-length")?;
    let header = commit.header.as_deref();
    Ok(max_outcome(
        header,
        limit,
        "header",
        header.map(ensure::length),
    ))
}

fn header_min_length(commit: &Commit, config: &RuleConfig) -> Result<Outcome, ConfigError> {
    let limit = int_value(config, "header-min-length")?;
    let header = commit.header.as_deref();
    Ok(min_outcome(
        header,
        limit,
        "header",
        header.map(ensure::length),
    ))
}

fn field_length(
    input: Option<&str>,
    config: &RuleConfig,
    rule: &str,
    subject: &str,
    longer: bool,
) -> Result<Outcome, ConfigError> {
    if input.is_none() {
        return Ok(Outcome::Pass);
    }
    let limit = int_value(config, rule)?;
    Ok(if longer {
        max_outcome(input, limit, subject, None)
    } else {
        min_outcome(input, limit, subject, None)
    })
}

fn scope_max_length(commit: &Commit, config: &RuleConfig) -> Result<Outcome, ConfigError> {
    field_length(
        commit.scope.as_deref(),
        config,
        "scope-max-length",
        "scope",
        true,
    )
}

fn scope_min_length(commit: &Commit, config: &RuleConfig) -> Result<Outcome, ConfigError> {
    field_length(
        commit.scope.as_deref(),
        config,
        "scope-min-length",
        "scope",
        false,
    )
}

fn subject_max_length(commit: &Commit, config: &RuleConfig) -> Result<Outcome, ConfigError> {
    field_length(
        commit.subject.as_deref(),
        config,
        "subject-max-length",
        "subject",
        true,
    )
}

fn subject_min_length(commit: &Commit, config: &RuleConfig) -> Result<Outcome, ConfigError> {
    field_length(
        commit.subject.as_deref(),
        config,
        "subject-min-length",
        "subject",
        false,
    )
}

fn type_max_length(commit: &Commit, config: &RuleConfig) -> Result<Outcome, ConfigError> {
    field_length(
        commit.type_.as_deref(),
        config,
        "type-max-length",
        "type",
        true,
    )
}

fn type_min_length(commit: &Commit, config: &RuleConfig) -> Result<Outcome, ConfigError> {
    field_length(
        commit.type_.as_deref(),
        config,
        "type-min-length",
        "type",
        false,
    )
}

fn header_trim(commit: &Commit, _config: &RuleConfig) -> Result<Outcome, ConfigError> {
    let Some(header) = commit.header.as_deref() else {
        return Ok(Outcome::Pass);
    };
    let starts = header.len() > header.trim_start().len();
    let ends = header.len() > header.trim_end().len();
    let message = match (starts, ends) {
        (true, true) => "header must not be surrounded by whitespace",
        (true, false) => "header must not start with whitespace",
        (false, true) => "header must not end with whitespace",
        (false, false) => return Ok(Outcome::Pass),
    };
    Ok(outcome(false, message))
}

fn breaking_change_exclamation_mark(
    commit: &Commit,
    config: &RuleConfig,
) -> Result<Outcome, ConfigError> {
    let header = commit.header.as_deref();
    let footer = commit.footer.as_deref();
    if header.is_none() && footer.is_none() {
        return Ok(Outcome::Pass);
    }
    let has_mark = header.is_some_and(is_breaking_header);
    let has_breaking = footer.is_some_and(|footer| {
        to_lines(footer).any(|line| {
            line.starts_with("BREAKING CHANGE:") || line.starts_with("BREAKING-CHANGE:")
        })
    });
    let message = join(&[
        Some("breaking changes"),
        Some(if negated(config) { "must not" } else { "must" }),
        Some("have both an exclamation mark in the header"),
        Some("and BREAKING CHANGE in the footer"),
        Some("to identify a breaking change"),
    ]);
    Ok(outcome(
        negated(config) != (has_mark == has_breaking),
        message,
    ))
}

fn subject_exclamation_mark(commit: &Commit, config: &RuleConfig) -> Result<Outcome, ConfigError> {
    let Some(header) = commit.header.as_deref() else {
        return Ok(Outcome::Pass);
    };
    let message = join(&[
        Some("subject"),
        Some(if negated(config) { "must not" } else { "must" }),
        Some("have an exclamation mark in the subject to identify a breaking change"),
    ]);
    Ok(outcome(
        negated(config) != is_breaking_header(header),
        message,
    ))
}

fn references_empty(commit: &Commit, config: &RuleConfig) -> Result<Outcome, ConfigError> {
    let always = config.condition == Condition::Always;
    let present = !commit.references.is_empty();
    Ok(outcome(
        always != present,
        join(&[
            Some("references"),
            Some(if always { "must" } else { "may not" }),
            Some("be empty"),
        ]),
    ))
}

fn signed_off_by(commit: &Commit, config: &RuleConfig) -> Result<Outcome, ConfigError> {
    let value = str_value(config, "signed-off-by")?;
    let last = to_lines(&commit.raw)
        .filter(|line| !line.starts_with('#') && !line.is_empty() && !is_cherry_pick(line.trim()))
        .last();
    let message = join(&[
        Some("message"),
        Some(if negated(config) { "must not" } else { "must" }),
        Some("be signed off"),
    ]);
    Ok(outcome(
        negated(config) != last.is_some_and(|last| last.starts_with(value)),
        message,
    ))
}

fn is_cherry_pick(line: &str) -> bool {
    line.strip_prefix("(cherry picked from commit ")
        .and_then(|rest| rest.strip_suffix(')'))
        .is_some_and(|hash| {
            (7..=64).contains(&hash.len()) && hash.bytes().all(|byte| byte.is_ascii_hexdigit())
        })
}

fn trailer_exists(commit: &Commit, config: &RuleConfig) -> Result<Outcome, ConfigError> {
    let value = str_value(config, "trailer-exists")?;
    let has_trailer = trailers(&commit.raw)
        .iter()
        .any(|trailer| trailer.starts_with(value));
    let message = join(&[
        Some("message"),
        Some(if negated(config) { "must not" } else { "must" }),
        Some(&format!("have `{value}` trailer")),
    ]);
    Ok(outcome(negated(config) != has_trailer, message))
}

/// The trailer lines of a message.
pub fn trailers(raw: &str) -> Vec<String> {
    let lines: Vec<&str> = to_lines(raw).collect();
    let Some(last) = lines.iter().rposition(|line| !line.trim().is_empty()) else {
        return Vec::new();
    };
    let mut start = last;
    while start > 0 && !lines[start - 1].trim().is_empty() {
        start -= 1;
    }
    if start == 0 {
        return Vec::new();
    }
    let mut found = Vec::new();
    for (index, line) in lines[start..=last].iter().enumerate() {
        let indented = line.starts_with([' ', '\t']);
        match (trailer_token(line), indented) {
            (Some(token), false) => found.push(token),
            (_, true) if index > 0 => {}
            _ => return Vec::new(),
        }
    }
    found
}

fn trailer_token(line: &str) -> Option<String> {
    let (token, value) = line.split_once(':')?;
    let token = token.trim_end();
    if token.is_empty() || !token.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
        return None;
    }
    (value.is_empty() || value.starts_with(' ')).then(|| format!("{token}:"))
}

fn default_delimiters() -> Vec<String> {
    DEFAULT_DELIMITERS.iter().map(|d| d.to_string()).collect()
}

fn delimiters_from(value: Option<&Value>, rule: &str) -> Result<Vec<String>, ConfigError> {
    match value {
        None => Ok(default_delimiters()),
        Some(Value::List(items)) if !items.is_empty() => Ok(string_list(items, rule)?
            .into_iter()
            .map(str::to_string)
            .collect()),
        Some(_) => Ok(default_delimiters()),
    }
}

fn split_delimited<'a>(scope: &'a str, delimiters: &[String]) -> Vec<&'a str> {
    let mut parts = Vec::new();
    let mut start = 0;
    let mut offset = 0;
    while offset < scope.len() {
        let matched = delimiters
            .iter()
            .filter(|delimiter| !delimiter.is_empty())
            .find_map(|delimiter| {
                if delimiter == "," {
                    scope[offset..]
                        .starts_with(',')
                        .then(|| usize::from(scope[offset + 1..].starts_with(' ')) + 1)
                } else {
                    scope[offset..]
                        .starts_with(delimiter.as_str())
                        .then_some(delimiter.len())
                }
            });
        match matched {
            Some(length) => {
                parts.push(&scope[start..offset]);
                offset += length;
                start = offset;
            }
            None => {
                offset += scope[offset..].chars().next().map_or(1, char::len_utf8);
            }
        }
    }
    parts.push(&scope[start..]);
    parts
}

fn contains_delimiter(segment: &str, delimiters: &[String]) -> bool {
    delimiters
        .iter()
        .any(|delimiter| !delimiter.is_empty() && segment.contains(delimiter.as_str()))
}

fn scope_case(commit: &Commit, config: &RuleConfig) -> Result<Outcome, ConfigError> {
    let Some(scope) = commit.scope.as_deref() else {
        return Ok(Outcome::Pass);
    };
    let object = config.value.as_ref().and_then(Value::as_object);
    let checks = match object {
        Some(map) => {
            let scoped = RuleConfig {
                value: map.get("cases").cloned(),
                ..config.clone()
            };
            case_checks(&scoped, "scope-case")?
        }
        None => case_checks(config, "scope-case")?,
    };
    let delimiters = delimiters_from(object.and_then(|map| map.get("delimiters")), "scope-case")?;
    let segments = split_delimited(scope, &delimiters);
    let result = checks.iter().any(|(when, case, _)| {
        let matched = segments.iter().all(|segment| {
            contains_delimiter(segment, &delimiters) || ensure::case(segment, *case)
        });
        (*when == Condition::Never) != matched
    });
    let list = checks
        .iter()
        .map(|(_, _, name)| name.as_str())
        .collect::<Vec<&str>>()
        .join(", ");
    let message = join(&[
        Some("scope must"),
        negated(config).then_some("not"),
        Some(&format!("be {list}")),
    ]);
    Ok(outcome(negated(config) != result, message))
}

fn scope_enum(commit: &Commit, config: &RuleConfig) -> Result<Outcome, ConfigError> {
    let Some(scope) = commit.scope.as_deref() else {
        return Ok(Outcome::Pass);
    };
    let (scopes_value, custom_delimiters) = match config.value.as_ref() {
        Some(Value::List(items)) => (Some(items.as_slice()), None),
        Some(Value::Object(map)) => (
            map.get("scopes").and_then(Value::as_list),
            map.get("delimiters"),
        ),
        _ => (None, None),
    };
    let scopes: Vec<String> = string_list(
        scopes_value.ok_or_else(|| invalid("scope-enum", "an array of scopes"))?,
        "scope-enum",
    )?
    .into_iter()
    .map(str::to_string)
    .collect();
    if scopes.is_empty() {
        return Ok(Outcome::Pass);
    }
    let delimiters = delimiters_from(custom_delimiters, "scope-enum")?;
    let in_enum = |value: &str| scopes.iter().any(|option| option == value);
    let segments = split_delimited(scope, &delimiters);
    let list = scopes.join(", ");
    let (valid, message) = if config.condition == Condition::Never {
        (
            !segments.iter().any(|part| in_enum(part)) && !in_enum(scope),
            format!("scope must not be one of [{list}]"),
        )
    } else {
        (
            segments.iter().all(|part| in_enum(part)) || in_enum(scope),
            format!("scope must be one of [{list}]"),
        )
    };
    Ok(outcome(valid, message))
}

fn scope_delimiter_style(commit: &Commit, config: &RuleConfig) -> Result<Outcome, ConfigError> {
    let Some(scope) = commit.scope.as_deref() else {
        return Ok(Outcome::Pass);
    };
    let delimiters = delimiters_from(config.value.as_ref(), "scope-delimiter-style")?;
    let mut found: Vec<String> = Vec::new();
    for run in scope.split(|c: char| c.is_ascii_alphanumeric() || c == '-' || c == '_') {
        if run.is_empty() {
            continue;
        }
        let run = if run.trim() == "," {
            ",".to_string()
        } else {
            run.to_string()
        };
        if !found.contains(&run) {
            found.push(run);
        }
    }
    let allowed = found.iter().all(|run| delimiters.contains(run));
    let never = config.condition == Condition::Never;
    let message = format!(
        "scope delimiters must {}be one of [{}]",
        if never { "not " } else { "" },
        delimiters.join(", ")
    );
    Ok(outcome(never != allowed, message))
}

fn type_enum(commit: &Commit, config: &RuleConfig) -> Result<Outcome, ConfigError> {
    let Some(type_) = commit.type_.as_deref() else {
        return Ok(Outcome::Pass);
    };
    let items = config
        .value
        .as_ref()
        .and_then(Value::as_list)
        .ok_or_else(|| invalid("type-enum", "an array of types"))?;
    let options: Vec<String> = string_list(items, "type-enum")?
        .into_iter()
        .map(str::to_string)
        .collect();
    let message = join(&[
        Some("type must"),
        negated(config).then_some("not"),
        Some(&format!("be one of [{}]", options.join(", "))),
    ]);
    let result = ensure::matches_enum(Some(type_), &options);
    Ok(outcome(negated(config) != result, message))
}
