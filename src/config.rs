use std::collections::BTreeMap;
use std::fmt;

use crate::parse::ParserOptions;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
/// The rule severity.
pub enum Severity {
    /// The rule is off.
    Disabled,
    /// Problems are warnings.
    Warning,
    /// Problems are errors.
    Error,
}

impl Severity {
    /// Maps 0/1/2 to a severity.
    pub fn from_level(level: i64) -> Option<Self> {
        match level {
            0 => Some(Self::Disabled),
            1 => Some(Self::Warning),
            2 => Some(Self::Error),
            _ => None,
        }
    }

    /// The numeric level.
    pub fn level(self) -> i64 {
        match self {
            Self::Disabled => 0,
            Self::Warning => 1,
            Self::Error => 2,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
/// Whether the rule applies.
pub enum Condition {
    /// Applies unconditionally.
    Always,
    /// Applies inverted.
    Never,
}

impl Condition {
    /// Parses always/never.
    pub fn parse(when: &str) -> Option<Self> {
        match when {
            "always" => Some(Self::Always),
            "never" => Some(Self::Never),
            _ => None,
        }
    }
}

impl fmt::Display for Condition {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Always => "always",
            Self::Never => "never",
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
/// A configuration value.
pub enum Value {
    /// An integer.
    Int(i64),
    /// A string.
    Str(String),
    /// A list.
    List(Vec<Value>),
    /// An object.
    Object(BTreeMap<String, Value>),
}

impl Value {
    /// Builds an object value.
    pub fn object<'a>(entries: impl IntoIterator<Item = (&'a str, Value)>) -> Self {
        Self::Object(
            entries
                .into_iter()
                .map(|(key, value)| (key.to_string(), value))
                .collect(),
        )
    }

    /// The integer view.
    pub fn as_int(&self) -> Option<i64> {
        match self {
            Self::Int(value) => Some(*value),
            _ => None,
        }
    }

    /// The string view.
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Self::Str(value) => Some(value),
            _ => None,
        }
    }

    /// The list view.
    pub fn as_list(&self) -> Option<&[Value]> {
        match self {
            Self::List(values) => Some(values),
            _ => None,
        }
    }

    /// The object view.
    pub fn as_object(&self) -> Option<&BTreeMap<String, Value>> {
        match self {
            Self::Object(map) => Some(map),
            _ => None,
        }
    }
}

impl From<i32> for Value {
    fn from(value: i32) -> Self {
        Self::Int(i64::from(value))
    }
}

impl From<i64> for Value {
    fn from(value: i64) -> Self {
        Self::Int(value)
    }
}

impl From<usize> for Value {
    fn from(value: usize) -> Self {
        Self::Int(value as i64)
    }
}

impl From<&str> for Value {
    fn from(value: &str) -> Self {
        Self::Str(value.to_string())
    }
}

impl From<String> for Value {
    fn from(value: String) -> Self {
        Self::Str(value)
    }
}

impl From<Vec<&str>> for Value {
    fn from(value: Vec<&str>) -> Self {
        Self::List(value.iter().map(|item| item.to_string().into()).collect())
    }
}

impl From<Vec<String>> for Value {
    fn from(value: Vec<String>) -> Self {
        Self::List(value.iter().map(|item| item.to_string().into()).collect())
    }
}

impl<const N: usize> From<[&str; N]> for Value {
    fn from(value: [&str; N]) -> Self {
        Self::List(value.iter().map(|item| item.to_string().into()).collect())
    }
}

impl From<Vec<Value>> for Value {
    fn from(value: Vec<Value>) -> Self {
        Self::List(value)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
/// One rule: severity, condition and optional value.
pub struct RuleConfig {
    /// The severity level.
    pub severity: Severity,
    /// Always or never.
    pub condition: Condition,
    /// The rule parameter.
    pub value: Option<Value>,
}

impl RuleConfig {
    /// A disabled rule.
    pub const fn disabled() -> Self {
        Self {
            severity: Severity::Disabled,
            condition: Condition::Always,
            value: None,
        }
    }

    /// A rule without a value.
    pub const fn flag(severity: Severity, condition: Condition) -> Self {
        Self {
            severity,
            condition,
            value: None,
        }
    }

    /// A rule with a parameter.
    pub fn with_value(severity: Severity, condition: Condition, value: impl Into<Value>) -> Self {
        Self {
            severity,
            condition,
            value: Some(value.into()),
        }
    }
}

impl From<(Severity, Condition)> for RuleConfig {
    fn from((severity, condition): (Severity, Condition)) -> Self {
        Self::flag(severity, condition)
    }
}

impl<V: Into<Value>> From<(Severity, Condition, V)> for RuleConfig {
    fn from((severity, condition, value): (Severity, Condition, V)) -> Self {
        Self::with_value(severity, condition, value)
    }
}

impl From<Severity> for RuleConfig {
    fn from(severity: Severity) -> Self {
        Self::flag(severity, Condition::Always)
    }
}

/// Why configuration is invalid.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ConfigError {
    /// Rules without implementations.
    UnknownRule {
        /// The unknown rule names.
        names: Vec<String>,
    },
    /// An unrecognized target case.
    UnknownCase {
        /// The rule using the case.
        /// The rule name.
        /// The rule name.
        rule: String,
        /// The case name.
        case: String,
    },
    /// A rule requires a value.
    MissingValue {
        /// The rule name.
        rule: String,
    },
    /// A rule value has the wrong shape.
    InvalidValue {
        /// The rule name.
        rule: String,
        /// The expected shape description.
        expected: &'static str,
    },
}

impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownRule { names } => {
                write!(
                    f,
                    "Found rules without implementation: {}. Supported rules are: {}.",
                    names.join(", "),
                    crate::rules::RULE_NAMES.join(", ")
                )
            }
            Self::UnknownCase { rule, case } => {
                write!(f, "to-case: Unknown target case {case:?} (rule {rule})")
            }
            Self::MissingValue { rule } => write!(f, "rule {rule} requires a value"),
            Self::InvalidValue { rule, expected } => {
                write!(f, "rule {rule}: value must be {expected}")
            }
        }
    }
}

impl std::error::Error for ConfigError {}

/// The verdict of one rule.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// The rule passed.
    Pass,
    /// The rule failed with a message.
    Fail(String),
}

/// The linter configuration.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Config {
    /// Rules in declaration order.
    pub rules: Vec<(String, RuleConfig)>,
    /// Parser settings.
    pub parser: ParserOptions,
    /// Wildcard patterns of ignored messages.
    pub ignores: Vec<String>,
    /// Whether built-in ignores apply.
    pub default_ignores: bool,
}

impl Default for Config {
    fn default() -> Self {
        Self::conventional()
    }
}

impl Config {
    /// The full conventional-changelog rule set.
    pub fn conventional() -> Self {
        let rules = [
            (
                "body-leading-blank",
                RuleConfig::flag(Severity::Warning, Condition::Always),
            ),
            (
                "body-max-line-length",
                RuleConfig::with_value(Severity::Error, Condition::Always, 100),
            ),
            (
                "footer-leading-blank",
                RuleConfig::flag(Severity::Warning, Condition::Always),
            ),
            (
                "footer-max-line-length",
                RuleConfig::with_value(Severity::Error, Condition::Always, 100),
            ),
            (
                "header-max-length",
                RuleConfig::with_value(Severity::Error, Condition::Always, 100),
            ),
            (
                "header-trim",
                RuleConfig::flag(Severity::Error, Condition::Always),
            ),
            (
                "subject-case",
                RuleConfig::with_value(
                    Severity::Error,
                    Condition::Never,
                    ["sentence-case", "start-case", "pascal-case", "upper-case"],
                ),
            ),
            (
                "subject-empty",
                RuleConfig::flag(Severity::Error, Condition::Never),
            ),
            (
                "subject-full-stop",
                RuleConfig::with_value(Severity::Error, Condition::Never, "."),
            ),
            (
                "type-case",
                RuleConfig::with_value(Severity::Error, Condition::Always, "lower-case"),
            ),
            (
                "type-empty",
                RuleConfig::flag(Severity::Error, Condition::Never),
            ),
            (
                "type-enum",
                RuleConfig::with_value(
                    Severity::Error,
                    Condition::Always,
                    crate::rules::conventional_types()
                        .iter()
                        .map(|kind| kind.to_string())
                        .collect::<Vec<String>>(),
                ),
            ),
        ];
        Self {
            rules: rules
                .iter()
                .map(|(name, config)| (name.to_string(), config.clone()))
                .collect(),
            parser: ParserOptions::default(),
            ignores: Vec::new(),
            default_ignores: true,
        }
    }

    /// No rules at all.
    pub fn empty() -> Self {
        Self {
            rules: Vec::new(),
            parser: ParserOptions::default(),
            ignores: Vec::new(),
            default_ignores: true,
        }
    }

    /// Adds or replaces a rule.
    pub fn rule(mut self, name: &str, config: impl Into<RuleConfig>) -> Self {
        let config = config.into();
        match self.rules.iter_mut().find(|(existing, _)| existing == name) {
            Some((_, slot)) => *slot = config,
            None => self.rules.push((name.to_string(), config)),
        }
        self
    }

    /// Adds several rules at once.
    pub fn rules<'a, C: Into<RuleConfig>>(
        self,
        rules: impl IntoIterator<Item = (&'a str, C)>,
    ) -> Self {
        rules
            .into_iter()
            .fold(self, |config, (name, rule)| config.rule(name, rule.into()))
    }

    /// Removes a rule.
    pub fn without_rule(mut self, name: &str) -> Self {
        self.rules.retain(|(existing, _)| existing != name);
        self
    }

    /// The rule config by name.
    pub fn get(&self, name: &str) -> Option<&RuleConfig> {
        self.rules
            .iter()
            .find(|(existing, _)| existing == name)
            .map(|(_, config)| config)
    }

    /// Adds ignore patterns.
    pub fn with_ignores(mut self, patterns: impl IntoIterator<Item = impl Into<String>>) -> Self {
        self.ignores.extend(patterns.into_iter().map(Into::into));
        self
    }

    /// Toggles built-in ignores.
    pub fn with_default_ignores(mut self, enabled: bool) -> Self {
        self.default_ignores = enabled;
        self
    }

    /// Sets parser options.
    pub fn with_parser(mut self, parser: ParserOptions) -> Self {
        self.parser = parser;
        self
    }

    /// Sets the comment character.
    pub fn with_comment_char(mut self, comment: char) -> Self {
        self.parser.comment_char = Some(comment);
        self
    }
}

#[cfg(feature = "json")]
impl Config {
    /// Builds config from commitlint JSON.
    pub fn from_json(json: &str) -> Result<Self, ConfigError> {
        let root: serde_json::Value =
            serde_json::from_str(json).map_err(|_| ConfigError::InvalidValue {
                rule: "config".into(),
                expected: "a valid JSON object",
            })?;
        let mut config = Config::empty();
        let object = root.as_object().ok_or(ConfigError::InvalidValue {
            rule: "config".into(),
            expected: "a JSON object",
        })?;
        let mut names = Vec::new();
        for (name, value) in object {
            match name.as_str() {
                "rules" => {
                    let rules = value.as_object().ok_or(ConfigError::InvalidValue {
                        rule: "rules".into(),
                        expected: "an object of rule configurations",
                    })?;
                    for (rule, raw) in rules {
                        config = config.rule(rule, rule_config_from_json(rule, raw)?);
                    }
                }
                "ignores" => {
                    let patterns = value.as_array().ok_or(ConfigError::InvalidValue {
                        rule: "ignores".into(),
                        expected: "an array of patterns",
                    })?;
                    for pattern in patterns {
                        let pattern = pattern.as_str().ok_or(ConfigError::InvalidValue {
                            rule: "ignores".into(),
                            expected: "an array of patterns",
                        })?;
                        config.ignores.push(pattern.to_string());
                    }
                }
                "defaultIgnores" => {
                    config.default_ignores = value.as_bool().ok_or(ConfigError::InvalidValue {
                        rule: "defaultIgnores".into(),
                        expected: "a boolean",
                    })?;
                }
                "parser" => {
                    let parser = value.as_object().ok_or(ConfigError::InvalidValue {
                        rule: "parser".into(),
                        expected: "an object",
                    })?;
                    if let Some(keywords) = parser.get("noteKeywords") {
                        config.parser.note_keywords = string_list(keywords, "parser.noteKeywords")?;
                    }
                    if let Some(prefixes) = parser.get("issuePrefixes") {
                        config.parser.issue_prefixes =
                            string_list(prefixes, "parser.issuePrefixes")?;
                    }
                    if let Some(actions) = parser.get("referenceActions") {
                        config.parser.reference_actions =
                            string_list(actions, "parser.referenceActions")?;
                    }
                    if let Some(comment) = parser.get("commentChar") {
                        config.parser.comment_char = match comment.as_str() {
                            Some(text) => text.chars().next(),
                            None => None,
                        };
                    }
                }
                other => names.push(other.to_string()),
            }
        }
        if names.is_empty() {
            Ok(config)
        } else {
            Err(ConfigError::InvalidValue {
                rule: names.join(", "),
                expected: "one of rules, ignores, defaultIgnores, parser",
            })
        }
    }
}

#[cfg(feature = "json")]
fn string_list(value: &serde_json::Value, rule: &str) -> Result<Vec<String>, ConfigError> {
    let items = value.as_array().ok_or(ConfigError::InvalidValue {
        rule: rule.into(),
        expected: "an array of strings",
    })?;
    items
        .iter()
        .map(|item| {
            item.as_str()
                .map(str::to_string)
                .ok_or(ConfigError::InvalidValue {
                    rule: rule.into(),
                    expected: "an array of strings",
                })
        })
        .collect()
}

#[cfg(feature = "json")]
fn rule_config_from_json(rule: &str, raw: &serde_json::Value) -> Result<RuleConfig, ConfigError> {
    let invalid = || ConfigError::InvalidValue {
        rule: rule.into(),
        expected: "an array like [level, \"always\" | \"never\", value?]",
    };
    let items = raw.as_array().ok_or_else(invalid)?;
    let level = items
        .first()
        .and_then(|level| level.as_i64())
        .ok_or_else(invalid)?;
    let severity = Severity::from_level(level).ok_or_else(invalid)?;
    if items.len() == 1 && severity == Severity::Disabled {
        return Ok(RuleConfig::disabled());
    }
    if !(2..=3).contains(&items.len()) {
        return Err(invalid());
    }
    let condition = items
        .get(1)
        .and_then(|when| when.as_str())
        .and_then(Condition::parse)
        .ok_or_else(invalid)?;
    let value = match items.get(2) {
        Some(value) => Some(value_from_json(value).ok_or_else(invalid)?),
        None => None,
    };
    Ok(RuleConfig {
        severity,
        condition,
        value,
    })
}

#[cfg(feature = "json")]
fn value_from_json(value: &serde_json::Value) -> Option<Value> {
    match value {
        serde_json::Value::Null => None,
        serde_json::Value::Bool(_) => None,
        serde_json::Value::Number(number) => number.as_i64().map(Value::Int),
        serde_json::Value::String(text) => Some(Value::Str(text.clone())),
        serde_json::Value::Array(items) => Some(Value::List(
            items
                .iter()
                .map(value_from_json)
                .collect::<Option<Vec<_>>>()?,
        )),
        serde_json::Value::Object(map) => Some(Value::Object(
            map.iter()
                .map(|(key, value)| Some((key.clone(), value_from_json(value)?)))
                .collect::<Option<BTreeMap<_, _>>>()?,
        )),
    }
}
