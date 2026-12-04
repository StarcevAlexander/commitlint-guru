#![deny(missing_docs)]

//! commitlint-style commit message linting: conventional parsing
//! (header, body, footer, notes, references, revert), a rule
//! framework with the full built-in rule set, configurable
//! severities, custom rules, ignores and report formatting.

/// Identifier case checking and conversion.
mod case;
/// Length and enum helper predicates.
mod ensure;
/// Default and pattern-based message ignores.
mod ignored;

/// Rule configuration: severities, conditions, values.
pub mod config;
/// Report rendering.
pub mod format;
/// The linter core and the custom rule trait.
pub mod linter;
/// The conventional commit parser.
pub mod parse;
/// The built-in rule implementations.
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
