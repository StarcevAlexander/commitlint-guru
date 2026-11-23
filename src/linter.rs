use crate::config::{Config, ConfigError, Outcome, RuleConfig, Severity};
use crate::ignored;
use crate::parse::{Commit, parse_with};
use crate::rules;

pub trait Rule: Send + Sync {
    fn name(&self) -> &str;
    fn check(&self, commit: &Commit, config: &RuleConfig) -> Outcome;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LintProblem {
    pub rule: String,
    pub severity: Severity,
    pub message: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LintReport {
    pub input: String,
    pub ignored: bool,
    pub commit: Commit,
    pub errors: Vec<LintProblem>,
    pub warnings: Vec<LintProblem>,
}

impl LintReport {
    pub fn valid(&self) -> bool {
        self.errors.is_empty()
    }

    pub fn problems(&self) -> impl Iterator<Item = &LintProblem> {
        self.errors.iter().chain(&self.warnings)
    }
}

pub struct Linter {
    config: Config,
    custom: Vec<Box<dyn Rule>>,
}

impl std::fmt::Debug for Linter {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Linter")
            .field("config", &self.config)
            .field(
                "custom",
                &self
                    .custom
                    .iter()
                    .map(|rule| rule.name())
                    .collect::<Vec<_>>(),
            )
            .finish()
    }
}

impl Linter {
    pub fn new(config: Config) -> Result<Self, ConfigError> {
        Self::with_rules(config, Vec::new())
    }

    pub fn with_rules(config: Config, custom: Vec<Box<dyn Rule>>) -> Result<Self, ConfigError> {
        let names: Vec<String> = config
            .rules
            .iter()
            .filter(|(name, _)| {
                rules::builtin(name).is_none() && !custom.iter().any(|rule| rule.name() == *name)
            })
            .map(|(name, _)| name.clone())
            .collect();
        if !names.is_empty() {
            return Err(ConfigError::UnknownRule { names });
        }
        for (name, rule_config) in &config.rules {
            if rule_config.severity == Severity::Disabled {
                continue;
            }
            if rules::builtin(name).is_some() {
                rules::validate(name, rule_config)?;
            }
        }
        Ok(Self { config, custom })
    }

    pub fn config(&self) -> &Config {
        &self.config
    }

    pub fn lint(&self, message: &str) -> LintReport {
        if ignored::is_ignored(message, self.config.default_ignores, &self.config.ignores) {
            return LintReport {
                input: message.to_string(),
                ignored: true,
                commit: Commit {
                    raw: message.to_string(),
                    ..Commit::default()
                },
                errors: Vec::new(),
                warnings: Vec::new(),
            };
        }
        let commit = parse_with(message, &self.config.parser);
        let input = if commit.is_empty() {
            message.to_string()
        } else {
            build_commit_message(&commit)
        };
        let mut errors = Vec::new();
        let mut warnings = Vec::new();
        if !commit.is_empty() {
            for (name, rule_config) in &self.config.rules {
                if rule_config.severity == Severity::Disabled {
                    continue;
                }
                if let Outcome::Fail(text) = self.check(name, &commit, rule_config) {
                    let problem = LintProblem {
                        rule: name.clone(),
                        severity: rule_config.severity,
                        message: text,
                    };
                    match rule_config.severity {
                        Severity::Error => errors.push(problem),
                        Severity::Warning => warnings.push(problem),
                        Severity::Disabled => {}
                    }
                }
            }
        }
        LintReport {
            input,
            ignored: false,
            commit,
            errors,
            warnings,
        }
    }

    fn check(&self, name: &str, commit: &Commit, config: &RuleConfig) -> Outcome {
        if let Some(rule) = self.custom.iter().find(|rule| rule.name() == name) {
            return rule.check(commit, config);
        }
        rules::run_rule(name, commit, config)
            .unwrap_or_else(|error| Outcome::Fail(error.to_string()))
    }
}

pub fn build_commit_message(commit: &Commit) -> String {
    let mut message = commit.header.clone().unwrap_or_default();
    if let Some(body) = &commit.body {
        message.push_str("\n\n");
        message.push_str(body);
    }
    if let Some(footer) = &commit.footer {
        message.push_str("\n\n");
        message.push_str(footer);
    }
    message
}
