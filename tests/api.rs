use commitlint_guru::{
    Commit, Condition, Config, FormatOptions, Linter, Outcome, ParserOptions, RULE_NAMES, Rule,
    RuleConfig, Severity, Value, format, is_ignored, parse, parse_with,
};

struct RequireTicket;

impl Rule for RequireTicket {
    fn name(&self) -> &str {
        "require-ticket"
    }

    fn check(&self, commit: &Commit, config: &RuleConfig) -> Outcome {
        let has_ticket = commit
            .body
            .as_deref()
            .is_some_and(|body| body.contains("FEDSCHEME-"));
        if has_ticket == (config.condition == Condition::Always) {
            Outcome::Pass
        } else {
            Outcome::Fail("body must reference a ticket".to_string())
        }
    }
}

fn report(message: &str, config: Config) -> commitlint_guru::LintReport {
    Linter::new(config).unwrap().lint(message)
}

#[test]
fn conventional_preset_accepts_and_rejects() {
    assert!(report("feat(core): add login flow", Config::default()).valid());
    let broken = report("Feature: Add login flow", Config::default());
    assert!(!broken.valid());
    let rules: Vec<&str> = broken.errors.iter().map(|p| p.rule.as_str()).collect();
    assert_eq!(rules, ["subject-case", "type-case", "type-enum"]);
}

#[test]
fn rule_order_and_severity_come_from_config() {
    let config = Config::empty().rules([
        ("body-leading-blank", (Severity::Warning, Condition::Always)),
        ("subject-empty", (Severity::Error, Condition::Never)),
    ]);
    let result = report("feat:\nbody", config);
    assert_eq!(result.warnings[0].rule, "body-leading-blank");
    assert_eq!(result.warnings[0].severity, Severity::Warning);
    assert_eq!(result.errors[0].rule, "subject-empty");
    assert_eq!(result.errors[0].message, "subject may not be empty");
    assert!(!result.valid());
}

#[test]
fn builder_replaces_and_removes_rules() {
    let config = Config::conventional()
        .rule(
            "type-enum",
            (Severity::Error, Condition::Always, ["feat", "fix"]),
        )
        .rule("scope-empty", (Severity::Error, Condition::Never))
        .rule("subject-case", Severity::Disabled)
        .without_rule("header-max-length")
        .with_ignores(["Release *", "Bump version*"]);
    assert_eq!(
        config.get("type-enum").unwrap().value,
        Some(Value::from(vec!["feat", "fix"]))
    );
    assert_eq!(
        config.get("scope-empty").unwrap().condition,
        Condition::Never
    );
    assert_eq!(
        config.get("subject-case").unwrap().severity,
        Severity::Disabled
    );
    assert!(config.get("header-max-length").is_none());
    assert_eq!(config.ignores, ["Release *", "Bump version*"]);
    let linter = Linter::new(config).unwrap();
    assert!(linter.lint("fix(core): Add Caps").valid());
    assert!(
        linter
            .lint(&format!("feat(core): {}", "a".repeat(300)))
            .errors
            .is_empty()
    );
    assert!(!linter.lint("feat: no scope").valid());
    assert!(linter.lint("feat(core): scoped").valid());
    assert!(!linter.lint("chore: tidy").valid());
    assert!(linter.lint("Release 1.2.3").ignored);
}

#[test]
fn unknown_rules_and_values_are_reported_up_front() {
    let error =
        Linter::new(Config::empty().rule("no-such-rule", (Severity::Error, Condition::Always)))
            .unwrap_err();
    assert!(
        error
            .to_string()
            .starts_with("Found rules without implementation: no-such-rule.")
    );
    assert!(
        error
            .to_string()
            .contains(&format!("Supported rules are: {}", RULE_NAMES.join(", ")))
    );
    assert_eq!(RULE_NAMES.len(), 38);
    let error =
        Linter::new(Config::empty().rule("type-enum", (Severity::Error, Condition::Always, 5)))
            .unwrap_err();
    assert_eq!(
        error.to_string(),
        "rule type-enum: value must be an array of types"
    );
    let error = Linter::new(Config::empty().rule(
        "type-case",
        (Severity::Error, Condition::Always, "title-case"),
    ))
    .unwrap_err();
    assert_eq!(
        error.to_string(),
        "to-case: Unknown target case \"title-case\" (rule type-case)"
    );
    let error =
        Linter::new(Config::empty().rule("body-max-length", (Severity::Error, Condition::Always)))
            .unwrap_err();
    assert!(Linter::new(Config::empty().rule("body-max-length", RuleConfig::disabled())).is_ok());
    assert_eq!(
        error.to_string(),
        "rule body-max-length: value must be an integer"
    );
}

#[test]
fn custom_rules_join_the_registry() {
    let config = Config::empty().rule("require-ticket", (Severity::Error, Condition::Always));
    assert!(Linter::new(config.clone()).is_err());
    let linter = Linter::with_rules(config, vec![Box::new(RequireTicket)]).unwrap();
    let missing = linter.lint("feat: x");
    assert_eq!(missing.errors[0].rule, "require-ticket");
    assert_eq!(missing.errors[0].message, "body must reference a ticket");
    assert!(linter.lint("feat: x\n\nFEDSCHEME-2021#12").valid());
}

#[test]
fn ignores_are_wildcard_patterns() {
    let config = Config::default().with_ignores(vec![
        "Release *".to_string(),
        "chore(release): ?".to_string(),
    ]);
    assert!(report("Release 1.2.3", config.clone()).ignored);
    assert!(report("chore(release): 9", config.clone()).ignored);
    assert!(!report("chore(release): 10", config.clone()).ignored);
    assert!(!report("feat: release notes", config).ignored);
    let config = Config::default().with_default_ignores(false);
    assert!(!report("Merge branch 'dev'", config).ignored);
    assert!(is_ignored("Hotfix*", false, &["Hotfix*".to_string()]));
}

#[test]
fn git_comments_are_stripped_when_configured() {
    let long_comment = format!("# {}", "note ".repeat(25));
    let raw = format!(
        "feat: add login\n\nbody\n{long_comment}\n# ------------------------ >8 ------------------------\ntrailing junk"
    );
    let plain = parse(&raw);
    assert_eq!(
        plain.body.as_deref(),
        Some(
            format!("body\n{long_comment}\n# ------------------------ >8 ------------------------\ntrailing junk").as_str()
        )
    );
    let options = ParserOptions {
        comment_char: Some('#'),
        ..ParserOptions::default()
    };
    let cleaned = parse_with(&raw, &options);
    assert_eq!(cleaned.header.as_deref(), Some("feat: add login"));
    assert_eq!(cleaned.body.as_deref(), Some("body"));
    assert_eq!(cleaned.raw, raw);
    let config = Config::default().with_comment_char('#');
    assert!(report(&raw, config.clone()).valid());
    assert_eq!(
        report(&raw, Config::default()).errors[0].rule,
        "body-max-line-length"
    );
    assert_eq!(
        report("feat: x\n# comment\nbody", config)
            .warnings
            .iter()
            .map(|problem| problem.rule.as_str())
            .collect::<Vec<_>>(),
        ["body-leading-blank"]
    );
}

#[test]
fn parser_exposes_notes_references_and_revert() {
    let commit = parse(
        "feat(api)!: rename endpoint\n\nBody line.\n\nBREAKING CHANGE: url changed\nCloses #12, fixes GH-34\nRevert \"old: thing\" This reverts commit 0badcafe.",
    );
    assert_eq!(commit.type_.as_deref(), Some("feat"));
    assert_eq!(commit.scope.as_deref(), Some("api"));
    assert_eq!(commit.subject.as_deref(), Some("rename endpoint"));
    assert_eq!(commit.notes.len(), 1);
    assert_eq!(commit.notes[0].title, "BREAKING CHANGE");
    assert_eq!(commit.notes[0].text, "url changed");
    let references: Vec<(&str, Option<&str>)> = commit
        .references
        .iter()
        .map(|r| (r.issue.as_str(), r.action.as_deref()))
        .collect();
    assert_eq!(references, [("12", Some("Closes"))]);
    assert_eq!(commit.revert, None);
    let reverted = parse("Revert \"feat: x\" This reverts commit 0badcafe.");
    assert_eq!(
        reverted.revert,
        Some(commitlint_guru::Revert {
            header: "feat: x".to_string(),
            hash: "0badcafe".to_string(),
        })
    );
    assert!(commit_is_breaking("feat!: x"));
    assert!(!commit_is_breaking("feat: x"));
    let custom = parse_with(
        "fix: crash\n\nCloses GH-12, fixes #34 and GH-56",
        &ParserOptions {
            issue_prefixes: vec!["#".to_string(), "GH-".to_string()],
            ..ParserOptions::default()
        },
    );
    let references: Vec<(&str, &str)> = custom
        .references
        .iter()
        .map(|r| (r.issue.as_str(), r.action.as_deref().unwrap_or("")))
        .collect();
    assert_eq!(
        references,
        [("12", "Closes"), ("34", "fixes"), ("56", "fixes")]
    );
}

fn commit_is_breaking(header: &str) -> bool {
    commitlint_guru::is_breaking_header(header)
}

#[test]
fn trailers_rule_reads_the_last_paragraph() {
    let config = Config::empty().rule(
        "trailer-exists",
        (Severity::Error, Condition::Always, "Signed-off-by:"),
    );
    assert!(
        report(
            "feat: x\n\nbody\n\nSigned-off-by: Me <me@example.com>",
            config.clone()
        )
        .valid()
    );
    let missing = report("feat: x\n\nbody\n\nReviewed-by: Other", config);
    assert_eq!(
        missing.errors[0].message,
        "message must have `Signed-off-by:` trailer"
    );
    let signed = Config::empty().rule(
        "signed-off-by",
        (Severity::Error, Condition::Always, "Signed-off-by:"),
    );
    assert!(
        report(
            "feat: x\n\nbody\n\nSigned-off-by: Me\n# comment\n\n(cherry picked from commit 0BADCAFE)",
            signed.clone()
        )
        .valid()
    );
    assert_eq!(
        report("feat: x\n\nbody", signed.clone()).errors[0].message,
        "message must be signed off"
    );
    assert!(
        report(
            "feat: x\n\nSigned-off-by: Me\n\n(cherry picked from commit 0badc0de)",
            signed
        )
        .valid()
    );
}

#[test]
fn report_format_mirrors_commitlint() {
    let broken = report("feat: Add thing", Config::default());
    let options = FormatOptions {
        help_url: Some("https://example.test".to_string()),
        ..FormatOptions::default()
    };
    assert_eq!(
        format(&broken, &options),
        "⧗   --- input ---\nfeat: Add thing\n✖   subject must not be sentence-case, start-case, pascal-case, upper-case [subject-case]\n\n✖   found 1 problems, 0 warnings\nⓘ   Get help: https://example.test\n"
    );
    let clean = report("feat: add thing", Config::default());
    assert_eq!(format(&clean, &FormatOptions::default()), "");
    assert_eq!(
        format(
            &clean,
            &FormatOptions {
                verbose: true,
                ..FormatOptions::default()
            }
        ),
        "⧗   --- input ---\nfeat: add thing\n✔   found 0 problems, 0 warnings"
    );
    assert_eq!(
        format(
            &clean,
            &FormatOptions {
                legacy_output: true,
                verbose: true,
                ..FormatOptions::default()
            }
        ),
        "⧗   input: feat: add thing\n✔   found 0 problems, 0 warnings"
    );
    let warning = report("feat: x\nbody", Config::default());
    assert_eq!(
        format(
            &warning,
            &FormatOptions {
                color: true,
                ..FormatOptions::default()
            }
        ),
        "\x1b[90m⧗\x1b[39m   --- input ---\n\x1b[1mfeat: x\n\nbody\x1b[22m\n\x1b[33m⚠\x1b[39m   body must have leading blank line \x1b[90m[body-leading-blank]\x1b[39m\n\n\x1b[1m\x1b[33m⚠\x1b[39m   found 0 problems, 1 warnings\x1b[22m\n"
    );
}

#[cfg(feature = "json")]
#[test]
fn json_config_maps_rule_arrays() {
    let config = Config::from_json(
        r##"{
            "rules": {
                "type-enum": [2, "always", ["feat", "fix"]],
                "subject-case": [0],
                "scope-enum": [2, "always", {"scopes": ["core", "ui"], "delimiters": ["/"]}],
                "body-max-line-length": [1, "always", 40]
            },
            "ignores": ["Release *"],
            "defaultIgnores": false,
            "parser": {"issuePrefixes": ["#", "GH-"]}
        }"##,
    )
    .unwrap();
    assert!(!config.default_ignores);
    assert_eq!(config.ignores, ["Release *"]);
    assert_eq!(config.parser.issue_prefixes, ["#", "GH-"]);
    assert!(Linter::new(config.clone()).is_ok());
    assert!(report("fix: valid message", config.clone()).valid());
    assert!(!report("chore: other type", config.clone()).valid());
    assert!(
        report("fix: x\n\nCloses GH-12", config.clone())
            .commit
            .references
            .len()
            == 1
    );
    assert!(report("feat(core/ui): x", config.clone()).valid());
    assert!(!report("feat(core/other): x", config).valid());
    assert!(Config::from_json("nope").is_err());
    assert!(Config::from_json(r#"{"rules": {"type-enum": [3, "always"]}}"#).is_err());
    assert!(Config::from_json(r#"{"rules": {"type-enum": [2, "sometimes"]}}"#).is_err());
    assert!(Config::from_json(r#"{"unknown": true}"#).is_err());
}
