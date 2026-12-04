/// Whether the message should skip linting.
pub fn is_ignored(message: &str, defaults: bool, patterns: &[String]) -> bool {
    if defaults && is_default_ignored(message) {
        return true;
    }
    patterns
        .iter()
        .any(|pattern| wildcard_match(pattern, message))
}

/// Case-insensitive wildcard match.
pub fn wildcard_match(pattern: &str, input: &str) -> bool {
    let pattern: Vec<char> = pattern.chars().collect();
    let input: Vec<char> = input.chars().collect();
    let mut p = 0;
    let mut i = 0;
    let mut star: Option<usize> = None;
    let mut star_input = 0;
    while i < input.len() {
        if p < pattern.len() && (pattern[p] == input[i] || pattern[p] == '?') {
            p += 1;
            i += 1;
        } else if p < pattern.len() && pattern[p] == '*' {
            star = Some(p);
            star_input = i;
            p += 1;
        } else if let Some(back) = star {
            p = back + 1;
            star_input += 1;
            i = star_input;
        } else {
            return false;
        }
    }
    while p < pattern.len() && pattern[p] == '*' {
        p += 1;
    }
    p == pattern.len()
}

/// The built-in ignore list (fixups, merges, releases).
pub fn is_default_ignored(message: &str) -> bool {
    for line in message.split('\n') {
        let line = line.strip_suffix('\r').unwrap_or(line);
        if line.starts_with("Merge pull request") || line.starts_with("Merge tag ") {
            return true;
        }
        if let Some(rest) = line.strip_prefix("Merge ")
            && (rest.starts_with("branch ") || rest.contains(" into "))
        {
            return true;
        }
    }
    let prefixes = [
        "Revert ",
        "revert ",
        "Reapply ",
        "reapply ",
        "amend!",
        "fixup!",
        "squash!",
        "Merge remote-tracking branch",
        "Automatic merge",
    ];
    if prefixes.iter().any(|prefix| message.starts_with(prefix)) {
        return true;
    }
    if let Some(rest) = message.strip_prefix("Merged ") {
        let keyword_hit = rest
            .char_indices()
            .any(|(k, _)| rest[k..].starts_with("in ") || rest[k..].starts_with("into "));
        let pull_request_hit = rest.starts_with("PR ") && rest[3..].contains(": ");
        if keyword_hit || pull_request_hit {
            return true;
        }
    }
    if let Some(rest) = message.strip_prefix("Auto-merged ")
        && rest.contains(" into ")
    {
        return true;
    }
    let first_line = message.split('\n').next().unwrap_or("");
    is_semver_commit(first_line)
}

fn is_semver_commit(line: &str) -> bool {
    let mut rest = line;
    if let Some(after) = rest.strip_prefix("chore") {
        if after.starts_with('(')
            && let Some(close) = after.find(')')
            && close > 1
            && after[close + 1..].starts_with(':')
        {
            rest = &after[close + 2..];
        } else if let Some(after) = after.strip_prefix(':') {
            rest = after;
        }
    }
    let rest = strip_skip_marker(rest, "[", "]");
    let rest = strip_skip_marker(&rest, "(", ")");
    is_semver(rest.trim())
}

fn strip_skip_marker(input: &str, open: &str, close: &str) -> String {
    for (start, _) in input.char_indices() {
        let Some(body) = input[start..].strip_prefix(open) else {
            continue;
        };
        let Some(after_first) = strip_keyword(body, "skip").or_else(|| strip_keyword(body, "ci"))
        else {
            continue;
        };
        let Some(separator) = after_first.chars().next() else {
            continue;
        };
        if separator != '-' && !separator.is_whitespace() {
            continue;
        }
        let after_separator = &after_first[separator.len_utf8()..];
        for second in ["ci", "skip"] {
            if let Some(tail) =
                strip_keyword(after_separator, second).and_then(|rest| rest.strip_prefix(close))
            {
                return format!("{}{tail}", &input[..start]);
            }
        }
    }
    input.to_string()
}

fn strip_keyword<'a>(input: &'a str, keyword: &str) -> Option<&'a str> {
    let head = input.get(..keyword.len())?;
    head.eq_ignore_ascii_case(keyword)
        .then(|| &input[keyword.len()..])
}

/// Whether the input is a version tag.
pub fn is_semver(input: &str) -> bool {
    let input = input.strip_prefix('v').unwrap_or(input);
    let Some((_, after_major)) = take_number(input) else {
        return false;
    };
    let Some(after_major) = after_major.strip_prefix('.') else {
        return false;
    };
    let Some((_, after_minor)) = take_number(after_major) else {
        return false;
    };
    let Some(after_minor) = after_minor.strip_prefix('.') else {
        return false;
    };
    let Some((_, mut rest)) = take_number(after_minor) else {
        return false;
    };
    if let Some(after_pre) = rest.strip_prefix('-') {
        let end = after_pre.find('+').unwrap_or(after_pre.len());
        let pre = &after_pre[..end];
        let valid = !pre.is_empty()
            && pre
                .split('.')
                .all(|part| is_identifier(part) && !has_leading_zero(part));
        if !valid {
            return false;
        }
        rest = &after_pre[end..];
    }
    if let Some(build) = rest.strip_prefix('+') {
        if !build.split('.').all(is_identifier) {
            return false;
        }
        rest = "";
    }
    rest.is_empty()
}

fn take_number(input: &str) -> Option<(u64, &str)> {
    let end = input
        .find(|c: char| !c.is_ascii_digit())
        .unwrap_or(input.len());
    if end == 0 || (end > 1 && input.starts_with('0')) {
        return None;
    }
    let value = input[..end].parse::<u64>().ok()?;
    (value <= 9_007_199_254_740_991).then_some((value, &input[end..]))
}

fn is_identifier(part: &str) -> bool {
    !part.is_empty() && part.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
}

fn has_leading_zero(part: &str) -> bool {
    part.len() > 1 && part.starts_with('0') && part.chars().all(|c| c.is_ascii_digit())
}
