use crate::config::Severity;
use crate::linter::{LintProblem, LintReport};

/// Report rendering switches.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FormatOptions {
    /// ANSI colors in output.
    pub color: bool,
    /// Include passed rules.
    pub verbose: bool,
    /// The old commitlint layout.
    pub legacy_output: bool,
    /// Link printed for failing rules.
    pub help_url: Option<String>,
}

/// Renders the report.
pub fn format(report: &LintReport, options: &FormatOptions) -> String {
    let has_problems = report.errors.len() + report.warnings.len() > 0;
    let mut lines: Vec<String> = Vec::new();
    lines.push(input_line(report, options, has_problems));
    for problem in report.problems() {
        lines.push(problem_line(problem, options));
    }
    if has_problems {
        lines.push(String::new());
    }
    if options.verbose || has_problems {
        lines.push(bold(
            &format!(
                "{}   found {} problems, {} warnings",
                summary_sign(report, options),
                report.errors.len(),
                report.warnings.len()
            ),
            options.color,
        ));
    }
    if has_problems && let Some(help_url) = &options.help_url {
        lines.push(format!("ⓘ   Get help: {help_url}"));
    }
    if has_problems {
        lines.push(String::new());
    }
    lines.join("\n")
}

fn input_line(report: &LintReport, options: &FormatOptions, has_problems: bool) -> String {
    if report.input.is_empty() {
        return String::new();
    }
    if !(options.verbose || has_problems) {
        return String::new();
    }
    let sign = paint("⧗", "90", options.color);
    let input = bold(&report.input, options.color);
    if options.legacy_output {
        format!("{sign}   input: {input}")
    } else {
        format!("{sign}   --- input ---\n{input}")
    }
}

fn problem_line(problem: &LintProblem, options: &FormatOptions) -> String {
    let (sign, code) = match problem.severity {
        Severity::Warning => ("⚠", "33"),
        Severity::Error => ("✖", "31"),
        Severity::Disabled => (" ", "37"),
    };
    let name = paint(&format!("[{}]", problem.rule), "90", options.color);
    format!(
        "{}   {} {name}",
        paint(sign, code, options.color),
        problem.message
    )
}

fn summary_sign(report: &LintReport, options: &FormatOptions) -> String {
    let (sign, code) = if !report.errors.is_empty() {
        ("✖", "31")
    } else if !report.warnings.is_empty() {
        ("⚠", "33")
    } else {
        ("✔", "32")
    };
    paint(sign, code, options.color)
}

fn paint(text: &str, code: &str, enabled: bool) -> String {
    if !enabled {
        return text.to_string();
    }
    let reset = if code == "1" { "22" } else { "39" };
    format!("\x1b[{code}m{text}\x1b[{reset}m")
}

fn bold(text: &str, enabled: bool) -> String {
    paint(text, "1", enabled)
}
