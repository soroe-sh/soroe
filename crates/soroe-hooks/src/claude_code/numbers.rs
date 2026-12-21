use serde_json::Value;

pub fn first_that_would_change(text: &str) -> Option<(String, String)> {
    let mut scanner = Scanner {
        bytes: text.as_bytes(),
        text,
        at: 0,
    };
    scanner.value("")
}

struct Scanner<'a> {
    bytes: &'a [u8],
    text: &'a str,
    at: usize,
}

impl Scanner<'_> {
    fn value(&mut self, key: &str) -> Option<(String, String)> {
        self.skip_whitespace();
        match self.bytes.get(self.at)? {
            b'{' => self.object(key),
            b'[' => self.array(key),
            b'"' => {
                self.string();
                None
            }
            b't' | b'f' | b'n' => {
                while self.bytes.get(self.at).is_some_and(u8::is_ascii_alphabetic) {
                    self.at += 1;
                }
                None
            }
            _ => {
                let start = self.at;
                while self.bytes.get(self.at).is_some_and(|byte| {
                    matches!(byte, b'0'..=b'9' | b'-' | b'+' | b'.' | b'e' | b'E')
                }) {
                    self.at += 1;
                }
                let number = &self.text[start..self.at];
                (!survives(number)).then(|| (key.to_string(), number.to_string()))
            }
        }
    }

    fn object(&mut self, key: &str) -> Option<(String, String)> {
        self.at += 1;
        loop {
            self.skip_whitespace();
            match self.bytes.get(self.at)? {
                b'}' => {
                    self.at += 1;
                    return None;
                }
                b',' => self.at += 1,
                b'"' => {
                    let name = self.string();
                    self.skip_whitespace();
                    if self.bytes.get(self.at) != Some(&b':') {
                        return None;
                    }
                    self.at += 1;
                    let child = if key.is_empty() {
                        name
                    } else {
                        format!("{key}.{name}")
                    };
                    if let Some(found) = self.value(&child) {
                        return Some(found);
                    }
                }
                _ => return None,
            }
        }
    }

    fn array(&mut self, key: &str) -> Option<(String, String)> {
        self.at += 1;
        let mut index = 0;
        loop {
            self.skip_whitespace();
            match self.bytes.get(self.at)? {
                b']' => {
                    self.at += 1;
                    return None;
                }
                b',' => {
                    self.at += 1;
                    index += 1;
                }
                _ => {
                    if let Some(found) = self.value(&format!("{key}[{index}]")) {
                        return Some(found);
                    }
                }
            }
        }
    }

    fn string(&mut self) -> String {
        let start = self.at;
        self.at += 1;
        while let Some(byte) = self.bytes.get(self.at) {
            match byte {
                b'\\' => self.at += 2,
                b'"' => {
                    self.at += 1;
                    break;
                }
                _ => self.at += 1,
            }
        }
        let raw = self.text.get(start..self.at).unwrap_or_default();
        serde_json::from_str::<String>(raw).unwrap_or_else(|_| raw.to_string())
    }

    fn skip_whitespace(&mut self) {
        while self
            .bytes
            .get(self.at)
            .is_some_and(|byte| matches!(byte, b' ' | b'\t' | b'\n' | b'\r'))
        {
            self.at += 1;
        }
    }
}

fn survives(number: &str) -> bool {
    let Ok(Value::Number(parsed)) = serde_json::from_str::<Value>(number) else {
        return false;
    };
    match (decimal(number), decimal(&parsed.to_string())) {
        (Some(written), Some(rewritten)) => written == rewritten,
        _ => false,
    }
}

fn decimal(number: &str) -> Option<(bool, String, i64)> {
    let (negative, unsigned) = match number.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, number),
    };
    let (mantissa, exponent) = match unsigned.find(['e', 'E']) {
        Some(at) => (
            &unsigned[..at],
            unsigned[at + 1..]
                .trim_start_matches('+')
                .parse::<i64>()
                .ok()?,
        ),
        None => (unsigned, 0),
    };
    let (whole, fraction) = mantissa.split_once('.').unwrap_or((mantissa, ""));
    let digits = format!("{whole}{fraction}");
    let fraction_length = i64::try_from(fraction.len()).ok()?;
    let mut exponent = exponent.checked_sub(fraction_length)?;
    let significant = digits.trim_start_matches('0');
    let trimmed = significant.trim_end_matches('0');
    if trimmed.is_empty() {
        return Some((false, String::new(), 0));
    }
    exponent = exponent.checked_add(i64::try_from(significant.len() - trimmed.len()).ok()?)?;
    Some((negative, trimmed.to_string(), exponent))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_decimal_is_compared_by_its_value_and_not_its_spelling() {
        assert_eq!(decimal("100.0"), decimal("1e2"));
        assert_eq!(decimal("0.0015"), decimal("1.5E-3"));
        assert_eq!(decimal("-0"), decimal("0"));
        assert_ne!(decimal("0.1"), decimal("0.10000000000000000000001"));
        assert_eq!(
            decimal("1.2345678901234568e+29"),
            Some((false, "12345678901234568".to_string(), 13))
        );
    }

    #[test]
    fn a_text_that_is_not_json_is_left_to_the_parser_and_never_panics() {
        for text in [
            "{\"hooks\"\u{ff1a} {}}",
            "{\"a\"\u{e9}1e400}",
            "{\"a\" 1e400}",
            "{\"a\\\u{e9}",
            "[\u{e9}",
        ] {
            let _ = first_that_would_change(text);
        }
        assert_eq!(first_that_would_change("{\"hooks\"\u{ff1a} {}}"), None);
    }

    #[test]
    fn the_first_number_that_would_change_is_named_by_its_key() {
        assert_eq!(first_that_would_change(r#"{"a": [1, 2.5, "9e999"]}"#), None);
        assert_eq!(
            first_that_would_change(r#"{"a": {"b c": [0, 1e400]}}"#),
            Some(("a.b c[1]".to_string(), "1e400".to_string()))
        );
        assert_eq!(
            first_that_would_change(r#"{"x\"y": 99999999999999999999}"#),
            Some(("x\"y".to_string(), "99999999999999999999".to_string()))
        );
    }
}
