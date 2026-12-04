use std::collections::BTreeSet;

const SCISSOR: &str = "------------------------ >8 ------------------------";

/// A footer note like BREAKING CHANGE.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Note {
    /// The note keyword.
    pub title: String,
    /// The note body.
    pub text: String,
}

/// An issue reference parsed from the footer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reference {
    /// The raw reference text.
    /// The original message.
    pub raw: String,
    /// The action verb, if present.
    pub action: Option<String>,
    /// The repository owner.
    pub owner: Option<String>,
    /// The repository name.
    pub repository: Option<String>,
    /// The issue prefix.
    pub prefix: String,
    /// The issue number.
    pub issue: String,
}

/// Revert information.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Revert {
    /// The reverted commit header.
    pub header: String,
    /// The reverted commit hash.
    pub hash: String,
}

/// The parsed commit message.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Commit {
    /// The original message.
    pub raw: String,
    /// The first line.
    pub header: Option<String>,
    /// The conventional type.
    pub type_: Option<String>,
    /// The conventional scope.
    pub scope: Option<String>,
    /// The subject after the colon.
    pub subject: Option<String>,
    /// The body paragraphs.
    pub body: Option<String>,
    /// The footer section.
    pub footer: Option<String>,
    /// The footer notes like BREAKING CHANGE.
    pub notes: Vec<Note>,
    /// The @mentioned users.
    pub mentions: Vec<String>,
    /// The parsed issue references.
    pub references: Vec<Reference>,
    /// Revert information, if the commit reverts another.
    pub revert: Option<Revert>,
}

impl Commit {
    /// Whether nothing was parsed.
    pub fn is_empty(&self) -> bool {
        self.header.is_none() && self.body.is_none() && self.footer.is_none()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
/// Parser customization.
pub struct ParserOptions {
    /// Keywords opening a note.
    pub note_keywords: Vec<String>,
    /// Prefixes starting an issue reference.
    pub issue_prefixes: Vec<String>,
    /// Verbs introducing a reference action.
    pub reference_actions: Vec<String>,
    /// The line comment character.
    pub comment_char: Option<char>,
}

impl Default for ParserOptions {
    fn default() -> Self {
        Self {
            note_keywords: vec!["BREAKING CHANGE".into(), "BREAKING-CHANGE".into()],
            issue_prefixes: vec!["#".into()],
            reference_actions: [
                "close", "closes", "closed", "fix", "fixes", "fixed", "resolve", "resolves",
                "resolved",
            ]
            .iter()
            .map(|action| action.to_string())
            .collect(),
            comment_char: None,
        }
    }
}

/// Parses with default options.
pub fn parse(message: &str) -> Commit {
    parse_with(message, &ParserOptions::default())
}

/// Parses with explicit options.
pub fn parse_with(message: &str, options: &ParserOptions) -> Commit {
    if message.trim().is_empty() {
        return Commit {
            raw: message.to_string(),
            ..Commit::default()
        };
    }
    Parser {
        raw: message,
        options,
        lines: source_lines(message, options),
        index: 0,
        commit: Commit {
            raw: message.to_string(),
            ..Commit::default()
        },
    }
    .run()
}

/// Splits the message into non-verbatim lines.
pub fn to_lines(input: &str) -> impl Iterator<Item = &str> {
    input
        .split('\n')
        .map(|line| line.strip_suffix('\r').unwrap_or(line))
}

fn source_lines<'a>(message: &'a str, options: &ParserOptions) -> Vec<&'a str> {
    let mut lines: Vec<&str> = to_lines(trim_new_lines(message)).collect();
    if let Some(comment) = options.comment_char {
        let scissor = format!("{comment} {SCISSOR}");
        if let Some(at) = lines.iter().position(|line| **line == scissor) {
            lines.truncate(at);
        }
        lines.retain(|line| !line.starts_with(comment));
    }
    lines.retain(|line| !line.trim_start().starts_with("gpg:"));
    lines
}

type Header = (Option<String>, Option<String>, Option<String>);

struct Parser<'a> {
    raw: &'a str,
    options: &'a ParserOptions,
    lines: Vec<&'a str>,
    index: usize,
    commit: Commit,
}

impl<'a> Parser<'a> {
    fn current(&self) -> Option<&'a str> {
        self.lines.get(self.index).copied()
    }

    fn next_line(&mut self) -> Option<&'a str> {
        let line = self.current();
        if line.is_some() {
            self.index += 1;
        }
        line
    }

    fn run(mut self) -> Commit {
        if let Some(header) = self.next_line()
            && !header.is_empty()
        {
            self.commit.header = Some(header.to_string());
            let (type_, scope, subject) = split_header(header, false).unwrap_or((None, None, None));
            self.commit.type_ = type_;
            self.commit.scope = scope;
            self.commit.subject = subject;
            self.commit.references = self.parse_references(header);
        }
        let mut is_body = true;
        while self.index < self.lines.len() {
            if self.parse_notes() {
                is_body = false;
            }
            if !self.parse_body_and_footer(is_body) {
                is_body = false;
            }
        }
        self.add_breaking_note();
        self.commit.mentions = find_mentions(self.raw);
        self.commit.revert = find_revert(self.raw);
        self.finish();
        self.commit
    }

    fn add_breaking_note(&mut self) {
        if !self.commit.notes.is_empty() {
            return;
        }
        let breaking = self
            .commit
            .header
            .as_deref()
            .and_then(|header| split_header(header, true));
        if let Some((_, _, Some(subject))) = breaking {
            self.commit.notes.push(Note {
                title: "BREAKING CHANGE".to_string(),
                text: subject,
            });
        }
    }

    fn parse_notes(&mut self) -> bool {
        let Some(line) = self.current() else {
            return false;
        };
        let Some((title, text)) = match_note(line, &self.options.note_keywords) else {
            return false;
        };
        self.commit.notes.push(Note { title, text });
        self.push_footer(line);
        self.next_line();
        while self.index < self.lines.len() {
            if self.parse_notes() {
                return true;
            }
            let line = self.current().unwrap_or("");
            let footer_token = is_footer_token(line, &self.options.issue_prefixes);
            let references = self.parse_references(line);
            self.commit.references.extend(references);
            if !footer_token && let Some(note) = self.commit.notes.last_mut() {
                note.text = append_line(Some(note.text.as_str()), line);
            }
            self.push_footer(line);
            self.next_line();
            if footer_token {
                break;
            }
        }
        true
    }

    fn parse_body_and_footer(&mut self, is_body: bool) -> bool {
        let Some(line) = self.current() else {
            return is_body;
        };
        let footer_token = is_footer_token(line, &self.options.issue_prefixes);
        let is_still_body = !footer_token && is_body;
        let references = self.parse_references(line);
        self.commit.references.extend(references);
        if is_still_body {
            let body = append_line(self.commit.body.as_deref(), line);
            self.commit.body = Some(body);
        } else {
            self.push_footer(line);
        }
        self.next_line();
        is_still_body
    }

    fn push_footer(&mut self, line: &str) {
        let footer = append_line(self.commit.footer.as_deref(), line);
        self.commit.footer = Some(footer);
    }

    fn parse_references(&self, input: &str) -> Vec<Reference> {
        let mut references = Vec::new();
        let sentences: Vec<(Option<&str>, &str)> =
            match action_sentences(input, &self.options.reference_actions) {
                Some(found) => found
                    .into_iter()
                    .map(|(action, sentence)| (Some(action), sentence))
                    .collect(),
                None if input.is_empty() => Vec::new(),
                None => vec![(None, input)],
            };
        for (action, sentence) in sentences {
            if contains_url(sentence) {
                continue;
            }
            for found in find_references(sentence, &self.options.issue_prefixes) {
                let (owner, repository) = split_repository(found.repository);
                references.push(Reference {
                    raw: found.raw.to_string(),
                    action: action.map(str::to_string),
                    owner: owner.map(str::to_string),
                    repository: repository.map(str::to_string),
                    prefix: found.prefix.to_string(),
                    issue: found.issue.to_string(),
                });
            }
        }
        references
    }

    fn finish(&mut self) {
        self.commit.body = normalized(self.commit.body.take());
        self.commit.footer = normalized(self.commit.footer.take());
        for note in &mut self.commit.notes {
            note.text = trim_new_lines(&note.text).to_string();
        }
        let mut seen = BTreeSet::new();
        self.commit.references.retain(|reference| {
            let key = format!(
                "{} {}",
                reference.action.as_deref().unwrap_or("null"),
                reference.raw
            )
            .to_lowercase();
            seen.insert(key)
        });
    }
}

fn normalized(value: Option<String>) -> Option<String> {
    value
        .map(|value| trim_new_lines(&value).to_string())
        .filter(|value| !value.is_empty())
}

fn trim_new_lines(input: &str) -> &str {
    let start = input
        .find(|c| c != '\r' && c != '\n')
        .unwrap_or(input.len());
    input[start..].trim_end_matches(['\r', '\n'])
}

fn append_line(current: Option<&str>, line: &str) -> String {
    match current {
        Some(current) => format!("{current}\n{line}"),
        None => line.to_string(),
    }
}

fn is_word_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_'
}

fn is_word_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

fn is_repository_char(c: char) -> bool {
    is_word_char(c) || c == '-' || c == '.' || c == '/'
}

fn non_empty(value: &str) -> Option<&str> {
    (!value.is_empty()).then_some(value)
}

fn starts_with_ignore_case(input: &[u8], keyword: &[u8]) -> bool {
    input.len() >= keyword.len() && input[..keyword.len()].eq_ignore_ascii_case(keyword)
}

fn split_header(header: &str, breaking: bool) -> Option<Header> {
    let type_end = header
        .bytes()
        .position(|byte| !is_word_byte(byte))
        .unwrap_or(header.len());
    let kind = non_empty(&header[..type_end]).map(str::to_string);
    let rest = &header[type_end..];
    if rest.starts_with('(') {
        let bytes = header.as_bytes();
        let mut close = header.len();
        while close > type_end + 1 {
            close -= 1;
            if bytes[close] == b')'
                && let Some(subject) = subject_after(&header[close + 1..], breaking)
            {
                let scope = non_empty(&header[type_end + 1..close]).map(str::to_string);
                return Some((kind, scope, Some(subject.to_string())));
            }
        }
        return None;
    }
    let subject = subject_after(rest, breaking)?;
    Some((kind, None, non_empty(subject).map(str::to_string)))
}

fn subject_after(tail: &str, breaking: bool) -> Option<&str> {
    let tail = if breaking {
        tail.strip_prefix('!')?
    } else {
        tail.strip_prefix('!').unwrap_or(tail)
    };
    tail.strip_prefix(": ")
}

/// Whether the header declares a breaking change.
pub fn is_breaking_header(header: &str) -> bool {
    split_header(header, true).is_some()
}

fn match_note(line: &str, keywords: &[String]) -> Option<(String, String)> {
    let rest = line.trim_start_matches(|c: char| c.is_whitespace() || c == '|' || c == '*');
    let keyword = keywords
        .iter()
        .find(|keyword| starts_with_ignore_case(rest.as_bytes(), keyword.as_bytes()))?;
    let after = &rest[keyword.len()..];
    let separator_end = after
        .char_indices()
        .find(|(_, c)| *c != ':' && !c.is_whitespace())
        .map_or(after.len(), |(index, _)| index);
    (separator_end > 0).then(|| {
        (
            rest[..keyword.len()].to_string(),
            after[separator_end..].to_string(),
        )
    })
}

fn is_footer_token(line: &str, prefixes: &[String]) -> bool {
    let rest = line.trim_start();
    let after_token = if rest
        .get(..15)
        .is_some_and(|head| head.eq_ignore_ascii_case("BREAKING CHANGE"))
    {
        &rest[15..]
    } else {
        let end = rest
            .char_indices()
            .find(|(_, c)| !(c.is_ascii_alphanumeric() || *c == '_' || *c == '-'))
            .map_or(rest.len(), |(index, _)| index);
        if end == 0 {
            return false;
        }
        &rest[end..]
    };
    let tail = if let Some(after) = after_token.strip_prefix(':') {
        let trimmed = after.trim_start();
        if trimmed.len() == after.len() {
            return false;
        }
        trimmed
    } else {
        let trimmed = after_token.trim_start();
        if trimmed.len() == after_token.len() {
            return false;
        }
        let Some(prefix) = prefixes
            .iter()
            .find(|prefix| trimmed.starts_with(prefix.as_str()))
        else {
            return false;
        };
        &trimmed[prefix.len()..]
    };
    !tail.is_empty()
}

pub(crate) fn contains_url(input: &str) -> bool {
    for scheme in ["http://", "https://"] {
        let mut from = 0;
        while let Some(found) = input[from..].find(scheme) {
            let at = from + found;
            let boundary = input[..at]
                .chars()
                .next_back()
                .is_none_or(|c| !is_word_char(c));
            if boundary && has_url_tail(&input[at + scheme.len()..]) {
                return true;
            }
            from = at + 1;
        }
    }
    false
}

fn has_url_tail(input: &str) -> bool {
    let mut chars = input.chars().peekable();
    let mut seen_word = false;
    while let Some(&c) = chars.peek() {
        if !is_url_char(c) {
            break;
        }
        seen_word |= is_word_char(c);
        chars.next();
    }
    seen_word || chars.peek().is_some_and(|c| is_word_char(*c))
}

fn is_url_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || "-@:%_+.~#?&/=".contains(c)
}

fn find_mentions(raw: &str) -> Vec<String> {
    let mut mentions = Vec::new();
    let mut rest = raw;
    while let Some(at) = rest.find('@') {
        let candidate = &rest[at + 1..];
        let end = candidate
            .find(|c: char| !is_word_char(c) && c != '-')
            .unwrap_or(candidate.len());
        if end > 0 {
            mentions.push(candidate[..end].to_string());
            rest = &candidate[end..];
        } else {
            rest = candidate;
        }
    }
    mentions
}

fn find_revert(raw: &str) -> Option<Revert> {
    let body = strip_keyword(raw, "revert")
        .filter(|rest| rest.starts_with(char::is_whitespace))
        .or_else(|| {
            strip_keyword(raw, "revert:").filter(|rest| rest.starts_with(char::is_whitespace))
        })?;
    let mut group = body.trim_start();
    if let Some(after_quote) = group.strip_prefix('"') {
        group = after_quote;
    }
    if group.is_empty() {
        return None;
    }
    const KEYWORD: &str = "this reverts commit ";
    for (at, _) in group.char_indices().skip(1) {
        if !starts_with_ignore_case(&group.as_bytes()[at..], KEYWORD.as_bytes()) {
            continue;
        }
        let mut end = at;
        while let Some(c) = group[..end].chars().next_back()
            && c.is_whitespace()
        {
            end -= c.len_utf8();
        }
        if group[..end].ends_with('"') {
            end -= 1;
        }
        if end == 0 {
            continue;
        }
        let after_keyword = at + KEYWORD.len();
        let hash_end = group.as_bytes()[after_keyword..]
            .iter()
            .position(|byte| !is_word_byte(*byte))
            .map_or(group.len(), |position| after_keyword + position);
        if group[hash_end..].starts_with('.') {
            return Some(Revert {
                header: group[..end].to_string(),
                hash: group[after_keyword..hash_end].to_string(),
            });
        }
    }
    None
}

fn strip_keyword<'a>(input: &'a str, keyword: &str) -> Option<&'a str> {
    let head = input.get(..keyword.len())?;
    head.eq_ignore_ascii_case(keyword)
        .then(|| &input[keyword.len()..])
}

fn action_sentences<'a>(input: &'a str, actions: &[String]) -> Option<Vec<(&'a str, &'a str)>> {
    let bytes = input.as_bytes();
    let chars: Vec<(usize, char)> = input.char_indices().collect();
    let mut out = Vec::new();
    let mut position = 0;
    loop {
        let mut hit = None;
        for i in position..chars.len() {
            let offset = chars[i].0;
            let found = actions.iter().find(|action| {
                starts_with_ignore_case(&bytes[offset..], action.as_bytes())
                    && chars
                        .get(i + action.chars().count())
                        .is_some_and(|(_, c)| c.is_whitespace())
            });
            if let Some(action) = found {
                let mut sentence_start = i + action.chars().count();
                while chars
                    .get(sentence_start)
                    .is_some_and(|(_, c)| c.is_whitespace())
                {
                    sentence_start += 1;
                }
                hit = Some((i, offset + action.len(), sentence_start));
                break;
            }
        }
        let Some((start, action_end, sentence_start)) = hit else {
            break;
        };
        let mut next = chars.len();
        for (k, &(offset, _)) in chars.iter().enumerate().skip(sentence_start) {
            if actions
                .iter()
                .any(|action| starts_with_ignore_case(&bytes[offset..], action.as_bytes()))
            {
                next = k;
                break;
            }
        }
        let sentence = match chars.get(sentence_start) {
            Some((offset, _)) => &input[*offset..offset_of(&chars, next, input)],
            None => "",
        };
        out.push((&input[chars[start].0..action_end], sentence));
        if next == chars.len() {
            break;
        }
        position = next;
    }
    (!out.is_empty()).then_some(out)
}

fn offset_of(chars: &[(usize, char)], index: usize, input: &str) -> usize {
    chars.get(index).map_or(input.len(), |(offset, _)| *offset)
}

struct Found<'a> {
    raw: &'a str,
    repository: Option<&'a str>,
    prefix: &'a str,
    issue: &'a str,
}

fn find_references<'a>(sentence: &'a str, prefixes: &'a [String]) -> Vec<Found<'a>> {
    let chars: Vec<(usize, char)> = sentence.char_indices().collect();
    let offset = |index: usize| offset_of(&chars, index, sentence);
    let mut out = Vec::new();
    let mut position = 0;
    loop {
        let mut found = None;
        for s in position..chars.len() {
            let mut text = s;
            while chars.get(text).is_some_and(|(_, c)| c.is_whitespace()) {
                text += 1;
            }
            let mut repository_end = text;
            while chars
                .get(repository_end)
                .is_some_and(|(_, c)| is_repository_char(*c))
            {
                repository_end += 1;
            }
            let hit = (text..=repository_end).find_map(|at| reference_at(&chars, at, prefixes));
            if let Some(hit) = hit {
                found = Some((text, repository_end, hit));
                break;
            }
        }
        let Some((text, repository_end, (index, issue_start, issue_end))) = found else {
            break;
        };
        out.push(Found {
            raw: &sentence[offset(position)..offset(issue_end)],
            repository: (repository_end > text)
                .then(|| &sentence[offset(text)..offset(repository_end)]),
            prefix: prefixes[index].as_str(),
            issue: &sentence[offset(issue_start)..offset(issue_end)],
        });
        position = issue_end;
    }
    out
}

fn reference_at(
    chars: &[(usize, char)],
    at: usize,
    prefixes: &[String],
) -> Option<(usize, usize, usize)> {
    prefixes.iter().enumerate().find_map(|(index, prefix)| {
        if !matches_at(chars, at, prefix) {
            return None;
        }
        let issue_start = at + prefix.chars().count();
        let mut issue_end = issue_start;
        while chars.get(issue_end).is_some_and(|(_, c)| is_word_char(*c)) {
            issue_end += 1;
        }
        let boundary = chars
            .get(issue_end)
            .is_none_or(|(_, c)| c.is_whitespace() || [',', ';', '.', ')', ']'].contains(c));
        (issue_end > issue_start && boundary).then_some((index, issue_start, issue_end))
    })
}

fn matches_at(chars: &[(usize, char)], at: usize, prefix: &str) -> bool {
    prefix
        .chars()
        .enumerate()
        .all(|(k, c)| chars.get(at + k).is_some_and(|(_, n)| *n == c))
}

fn split_repository(repository: Option<&str>) -> (Option<&str>, Option<&str>) {
    let Some(repository) = repository else {
        return (None, None);
    };
    match repository.find('/') {
        Some(slash) => (Some(&repository[..slash]), Some(&repository[slash + 1..])),
        None => (None, Some(repository)),
    }
}
