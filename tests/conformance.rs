use std::collections::BTreeMap;

use commitlint_guru::{
    Case, Commit, Condition, Config, Linter, Note, Revert, RuleConfig, Severity, Value,
    ensure_case, is_default_ignored,
};
use serde_json::Value as Json;

#[test]
fn lint_results_match_commitlint() {
    let data: Json = serde_json::from_str(include_str!("conformance.json")).unwrap();
    let cases = data["cases"].as_array().unwrap();
    assert!(cases.len() >= 100, "conformance corpus shrank");
    for case in cases {
        let name = case["name"].as_str().unwrap();
        let message = case["message"].as_str().unwrap();
        let linter = Linter::new(config_from(case));
        let threw = case.get("threw").and_then(Json::as_str).unwrap_or("");
        if threw.starts_with("Found rules without implementation") {
            assert!(linter.is_err(), "{name}: expected an unknown rule error");
            continue;
        }
        let report = linter
            .unwrap_or_else(|error| panic!("{name}: {error}"))
            .lint(message);
        if !threw.is_empty() {
            assert!(
                report.valid() && report.warnings.is_empty(),
                "{name}: blank messages pass instead of throwing ({threw})"
            );
            continue;
        }
        assert_eq!(
            report.ignored,
            case["ignored"].as_bool().unwrap(),
            "{name}: ignored"
        );
        assert_eq!(
            problems(&report),
            expected(&case["errors"]),
            "{name}: errors"
        );
        assert_eq!(
            warnings(&report),
            expected(&case["warnings"]),
            "{name}: warnings"
        );
        if let Some(parsed) = case.get("parsed")
            && !case["ignored"].as_bool().unwrap()
        {
            assert_commit(&report.commit, parsed, name);
        }
    }
}

#[test]
fn ignored_messages_match_commitlint() {
    let data: Json = serde_json::from_str(include_str!("conformance.json")).unwrap();
    let table = data["ignored_table"].as_array().unwrap();
    assert!(table.len() >= 70, "ignored corpus shrank");
    for row in table {
        let message = row["message"].as_str().unwrap();
        let expected = row["ignored"].as_bool().unwrap();
        assert_eq!(
            is_default_ignored(message),
            expected,
            "is_default_ignored({message:?})"
        );
    }
}

#[test]
fn case_checks_match_commitlint() {
    let data: Json = serde_json::from_str(include_str!("conformance.json")).unwrap();
    let table = data["ensure_table"].as_array().unwrap();
    let cases = [
        "camel-case",
        "kebab-case",
        "snake-case",
        "pascal-case",
        "start-case",
        "upper-case",
        "sentence-case",
        "lower-case",
    ];
    assert!(table.len() >= 80, "case corpus shrank");
    for row in table {
        let input = row["input"].as_str().unwrap();
        for case in cases {
            assert_eq!(
                ensure_case(input, Case::parse(case).unwrap()),
                row[case].as_bool().unwrap(),
                "ensure_case({input:?}, {case})"
            );
        }
    }
}

fn config_from(case: &Json) -> Config {
    let default_ignores = case["default_ignores"].as_bool().unwrap_or(true);
    let Some(rules) = case["rules"].as_object() else {
        return Config::conventional().with_default_ignores(default_ignores);
    };
    rules.iter().fold(
        Config::empty().with_default_ignores(default_ignores),
        |config, (name, raw)| config.rule(name, rule_config_from(raw)),
    )
}

fn rule_config_from(raw: &Json) -> RuleConfig {
    let items = raw.as_array().unwrap();
    let severity = Severity::from_level(items[0].as_i64().unwrap()).unwrap();
    if items.len() == 1 {
        return RuleConfig::disabled();
    }
    RuleConfig {
        severity,
        condition: Condition::parse(items[1].as_str().unwrap()).unwrap(),
        value: items.get(2).map(value_from),
    }
}

fn value_from(raw: &Json) -> Value {
    match raw {
        Json::Number(number) => Value::Int(number.as_i64().unwrap()),
        Json::String(text) => Value::Str(text.clone()),
        Json::Array(items) => Value::List(items.iter().map(value_from).collect()),
        Json::Object(map) => Value::Object(
            map.iter()
                .map(|(key, value)| (key.clone(), value_from(value)))
                .collect::<BTreeMap<_, _>>(),
        ),
        other => panic!("unsupported JSON value {other}"),
    }
}

fn problems(report: &commitlint_guru::LintReport) -> Vec<(String, String)> {
    let mut items: Vec<(String, String)> = report
        .errors
        .iter()
        .map(|problem| (problem.rule.clone(), problem.message.clone()))
        .collect();
    items.sort();
    items
}

fn warnings(report: &commitlint_guru::LintReport) -> Vec<(String, String)> {
    let mut items: Vec<(String, String)> = report
        .warnings
        .iter()
        .map(|problem| (problem.rule.clone(), problem.message.clone()))
        .collect();
    items.sort();
    items
}

fn expected(raw: &Json) -> Vec<(String, String)> {
    let mut items: Vec<(String, String)> = raw
        .as_array()
        .unwrap()
        .iter()
        .map(|pair| {
            (
                pair[0].as_str().unwrap().to_string(),
                pair[1].as_str().unwrap().to_string(),
            )
        })
        .collect();
    items.sort();
    items
}

fn text(value: &Json) -> Option<String> {
    value
        .as_str()
        .filter(|text| !text.is_empty())
        .map(str::to_string)
}

fn optional(value: &Json) -> Option<String> {
    value.as_str().map(str::to_string)
}

fn assert_commit(commit: &Commit, parsed: &Json, name: &str) {
    assert_eq!(commit.header, text(&parsed["header"]), "{name}: header");
    assert_eq!(commit.type_, text(&parsed["type"]), "{name}: type");
    assert_eq!(commit.scope, text(&parsed["scope"]), "{name}: scope");
    assert_eq!(commit.subject, text(&parsed["subject"]), "{name}: subject");
    assert_eq!(commit.body, text(&parsed["body"]), "{name}: body");
    assert_eq!(commit.footer, text(&parsed["footer"]), "{name}: footer");
    let notes: Vec<Note> = parsed["notes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|note| Note {
            title: note["title"].as_str().unwrap().to_string(),
            text: note["text"].as_str().unwrap().to_string(),
        })
        .collect();
    assert_eq!(commit.notes, notes, "{name}: notes");
    let mentions: Vec<String> = parsed["mentions"]
        .as_array()
        .unwrap()
        .iter()
        .map(|mention| mention.as_str().unwrap().to_string())
        .collect();
    assert_eq!(commit.mentions, mentions, "{name}: mentions");
    type ReferenceTuple = (
        Option<String>,
        Option<String>,
        Option<String>,
        String,
        String,
    );
    let references: Vec<ReferenceTuple> = parsed["references"]
        .as_array()
        .unwrap()
        .iter()
        .map(|reference| {
            (
                optional(&reference["action"]),
                optional(&reference["owner"]),
                optional(&reference["repository"]),
                reference["prefix"].as_str().unwrap().to_string(),
                reference["issue"].as_str().unwrap().to_string(),
            )
        })
        .collect();
    let actual: Vec<_> = commit
        .references
        .iter()
        .map(|reference| {
            (
                reference.action.clone(),
                reference.owner.clone(),
                reference.repository.clone(),
                reference.prefix.clone(),
                reference.issue.clone(),
            )
        })
        .collect();
    assert_eq!(actual, references, "{name}: references");
    let revert = parsed["revert"].as_object().map(|revert| Revert {
        header: revert["header"].as_str().unwrap().to_string(),
        hash: revert["hash"].as_str().unwrap().to_string(),
    });
    assert_eq!(commit.revert, revert, "{name}: revert");
}
