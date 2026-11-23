mod case;
mod ensure;
mod ignored;

pub mod config;
pub mod format;
pub mod linter;
pub mod parse;
pub mod rules;

pub use case::Case;
pub use config::{Condition, Config, ConfigError, Outcome, RuleConfig, Severity, Value};
pub use ensure::case as ensure_case;
pub use format::{FormatOptions, format};
pub use ignored::{is_default_ignored, is_ignored, is_semver, wildcard_match};
pub use linter::{LintProblem, LintReport, Linter, Rule, build_commit_message};
pub use parse::{
    Commit, Note, ParserOptions, Reference, Revert, is_breaking_header, parse, parse_with,
};
pub use rules::{RULE_NAMES, run_rule, trailers, validate};
