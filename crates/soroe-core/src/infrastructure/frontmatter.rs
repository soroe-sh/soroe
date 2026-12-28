use std::collections::BTreeMap;
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Value {
    Scalar(String),
    List(Vec<String>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Field {
    pub value: Value,
    pub line: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Document {
    pub fields: BTreeMap<String, Field>,
    pub body: String,
    pub body_line: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseError {
    pub line: usize,
    pub message: String,
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "line {}: {}", self.line, self.message)
    }
}

impl std::error::Error for ParseError {}

const FENCE: &str = "---";

pub fn parse(text: &str) -> Result<Document, ParseError> {
    let mut lines = text.lines().enumerate();
    if lines.next().map(|(_, line)| line) != Some(FENCE) {
        return Err(error(
            1,
            "the file must start with a `---` line that opens the front matter",
        ));
    }
    let mut fields = BTreeMap::new();
    for (index, line) in lines {
        let number = index + 1;
        if line == FENCE {
            let body = text.lines().skip(number).collect::<Vec<_>>().join("\n");
            return Ok(Document {
                fields,
                body,
                body_line: number + 1,
            });
        }
        let (key, value) = parse_line(line).map_err(|message| error(number, message))?;
        let field = Field {
            value,
            line: number,
        };
        if fields.insert(key.clone(), field).is_some() {
            return Err(error(number, format!("the key `{key}` appears twice")));
        }
    }
    Err(error(
        1,
        "the front matter is never closed by a second `---` line",
    ))
}

pub fn written_value(text: &str) -> Option<String> {
    if parse_scalar(text).as_deref() == Ok(text) {
        return Some(text.to_string());
    }
    let quoted = format!("\"{text}\"");
    (parse_scalar(&quoted).as_deref() == Ok(text)).then_some(quoted)
}

pub fn written_list(items: &[&str]) -> Option<String> {
    let written = items
        .iter()
        .map(|item| written_value(item))
        .collect::<Option<Vec<String>>>()?;
    Some(format!("[{}]", written.join(", ")))
}

fn error(line: usize, message: impl Into<String>) -> ParseError {
    ParseError {
        line,
        message: message.into(),
    }
}

fn parse_line(line: &str) -> Result<(String, Value), String> {
    if line.trim().is_empty() {
        return Err("blank lines are not allowed inside the front matter".into());
    }
    if line.starts_with([' ', '\t']) {
        return Err(
            "indentation is not allowed: the front matter is flat `key: value` lines".into(),
        );
    }
    if line.starts_with('#') {
        return Err("comments are not allowed inside the front matter".into());
    }
    let Some((key, raw)) = line.split_once(": ") else {
        return Err(match line.strip_suffix(':') {
            Some(key) => format!("the key `{key}` has no value"),
            None => "expected `key: value`, with one space after the colon".into(),
        });
    };
    if !is_key(key) {
        return Err(format!(
            "`{key}` is not a valid key: use lowercase letters, digits and hyphens"
        ));
    }
    if raw.is_empty() {
        return Err(format!("the key `{key}` has no value"));
    }
    if raw != raw.trim() {
        return Err(format!(
            "remove the extra spaces around the value of `{key}`"
        ));
    }
    let value = match raw.strip_prefix('[') {
        Some(rest) => match rest.strip_suffix(']') {
            Some(inner) => Value::List(parse_list(inner)?),
            None => return Err(format!("the list of `{key}` is not closed by `]`")),
        },
        None => Value::Scalar(parse_scalar(raw)?),
    };
    Ok((key.to_string(), value))
}

fn is_key(key: &str) -> bool {
    let mut chars = key.chars();
    chars.next().is_some_and(|c| c.is_ascii_lowercase())
        && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

const YAML_RESERVED_LEADING_CHARACTERS: [char; 15] = [
    '[', ']', '{', '}', '"', '\'', '&', '*', '!', '|', '>', '%', '@', '`', '#',
];

fn parse_scalar(raw: &str) -> Result<String, String> {
    if let Some(rest) = raw.strip_prefix('"') {
        let Some(inner) = rest.strip_suffix('"') else {
            return Err(format!("the quoted value {raw} is not closed by `\"`"));
        };
        if inner.is_empty() {
            return Err("an empty quoted value is not allowed".into());
        }
        if inner.contains(['"', '\\']) {
            return Err(format!(
                "the quoted value {raw} cannot contain `\"` or `\\`"
            ));
        }
        return Ok(inner.to_string());
    }
    let ambiguous = raw.contains(": ")
        || raw.contains(" #")
        || raw.ends_with(':')
        || raw.contains(',')
        || raw.starts_with(YAML_RESERVED_LEADING_CHARACTERS)
        || raw.starts_with("- ")
        || raw.starts_with("? ");
    if ambiguous {
        return Err(format!(
            "put `{raw}` in double quotes: a plain value cannot hold `: `, ` #`, a comma, \
             a trailing colon or a leading special character"
        ));
    }
    Ok(raw.to_string())
}

fn parse_list(inner: &str) -> Result<Vec<String>, String> {
    if inner.trim().is_empty() {
        return Ok(Vec::new());
    }
    let mut items = Vec::new();
    let mut current = String::new();
    let mut quoted = false;
    for c in inner.chars() {
        match c {
            '"' => {
                quoted = !quoted;
                current.push(c);
            }
            ',' if !quoted => {
                items.push(parse_item(&current)?);
                current.clear();
            }
            _ => current.push(c),
        }
    }
    items.push(parse_item(&current)?);
    Ok(items)
}

fn parse_item(raw: &str) -> Result<String, String> {
    let item = raw.trim();
    if item.is_empty() {
        return Err("a list has an empty item: remove the extra comma".into());
    }
    parse_scalar(item)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scalar(document: &Document, key: &str) -> String {
        match &document.fields[key].value {
            Value::Scalar(value) => value.clone(),
            Value::List(_) => panic!("`{key}` is a list"),
        }
    }

    fn list(document: &Document, key: &str) -> Vec<String> {
        match &document.fields[key].value {
            Value::List(items) => items.clone(),
            Value::Scalar(_) => panic!("`{key}` is a scalar"),
        }
    }

    fn refusal(text: &str) -> ParseError {
        parse(text).expect_err("the front matter should be refused")
    }

    #[test]
    fn reads_scalars_lists_and_body() {
        let document = parse(
            "---\nid: D-0001\ntitle: \"Git: the source of truth\"\nowners: [ana, \"team: core\"]\nreplaces: []\n---\n\n## Decision\n\nText.\n",
        )
        .unwrap();
        assert_eq!(scalar(&document, "id"), "D-0001");
        assert_eq!(scalar(&document, "title"), "Git: the source of truth");
        assert_eq!(list(&document, "owners"), ["ana", "team: core"]);
        assert!(list(&document, "replaces").is_empty());
        assert_eq!(document.fields["title"].line, 3);
        assert_eq!(document.body_line, 7);
        assert!(document.body.contains("## Decision"));
    }

    #[test]
    fn keeps_a_comma_inside_a_quoted_list_item() {
        let document = parse("---\npaths: [\"a,b\", c]\n---\n").unwrap();
        assert_eq!(list(&document, "paths"), ["a,b", "c"]);
    }

    #[test]
    fn refuses_a_file_without_front_matter() {
        assert_eq!(refusal("# Title\n").line, 1);
        assert_eq!(refusal("").line, 1);
    }

    #[test]
    fn refuses_front_matter_that_never_closes() {
        let error = refusal("---\nid: D-0001\n");
        assert!(error.message.contains("never closed"), "{error}");
    }

    #[test]
    fn refuses_a_plain_value_that_holds_a_colon_and_a_space() {
        let error = refusal("---\ndescription: Use when: the build fails\n---\n");
        assert_eq!(error.line, 2);
        assert!(error.message.contains("double quotes"), "{error}");
    }

    #[test]
    fn refuses_a_duplicate_key() {
        let error = refusal("---\nid: a\nid: b\n---\n");
        assert_eq!(error.line, 3);
        assert!(error.message.contains("appears twice"), "{error}");
    }

    #[test]
    fn writes_a_value_plain_when_it_can_and_quoted_when_it_must() {
        assert_eq!(
            written_value("Let soroe write tickets").as_deref(),
            Some("Let soroe write tickets")
        );
        assert_eq!(
            written_value("Storage: one repository").as_deref(),
            Some("\"Storage: one repository\"")
        );
        assert_eq!(written_value("a, b").as_deref(), Some("\"a, b\""));
        assert_eq!(written_value("Say \"hi\"").as_deref(), Some("Say \"hi\""));
        assert_eq!(written_value("\"quoted\" first"), None);
        assert_eq!(written_value("Storage: \"one\""), None);
        assert_eq!(
            written_list(&["D-0009", "D-0029"]).as_deref(),
            Some("[D-0009, D-0029]")
        );
    }

    #[test]
    fn what_is_written_reads_back_as_it_was() {
        for text in [
            "Plain",
            "Git: the source",
            "ends with a colon:",
            "*star",
            "- dash",
            "a #tag",
        ] {
            let written = written_value(text).unwrap();
            let document = parse(&format!("---\ntitle: {written}\n---\n")).unwrap();
            assert_eq!(scalar(&document, "title"), text);
        }
    }

    #[test]
    fn refuses_everything_that_is_not_a_flat_line() {
        for (text, expected) in [
            ("---\nid: a\n\ntitle: b\n---\n", "blank lines"),
            ("---\nowners:\n  - ana\n---\n", "has no value"),
            ("---\n  id: a\n---\n", "indentation"),
            ("---\n\tid: a\n---\n", "indentation"),
            ("---\n# a note\n---\n", "comments"),
            ("---\nid:a\n---\n", "expected `key: value`"),
            ("---\nId: a\n---\n", "not a valid key"),
            ("---\nid:  a\n---\n", "extra spaces"),
            ("---\nowners: [ana\n---\n", "not closed"),
            ("---\nowners: [ana,, bo]\n---\n", "empty item"),
            ("---\ntitle: \"unclosed\n---\n", "not closed"),
            ("---\ntitle: \"\"\n---\n", "empty quoted value"),
            ("---\ntitle: *anchor\n---\n", "double quotes"),
            ("---\ntitle: a, b\n---\n", "double quotes"),
            ("---\ntitle: ends with a colon:\n---\n", "double quotes"),
        ] {
            let error = refusal(text);
            assert!(
                error.message.contains(expected),
                "{text:?} gave `{error}`, expected `{expected}`"
            );
        }
    }
}
