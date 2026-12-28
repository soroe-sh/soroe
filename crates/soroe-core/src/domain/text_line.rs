use std::fmt;
use std::str::FromStr;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextLine(String);

impl TextLine {
    pub fn parse(text: &str) -> Option<Self> {
        let trimmed = text.trim();
        let is_one_line_of_text = !trimmed.is_empty() && !trimmed.contains(['\n', '\r']);
        is_one_line_of_text.then(|| Self(trimmed.to_string()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NotOneLine;

impl fmt::Display for NotOneLine {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("needs one line of text")
    }
}

impl FromStr for TextLine {
    type Err = NotOneLine;

    fn from_str(text: &str) -> Result<Self, NotOneLine> {
        Self::parse(text).ok_or(NotOneLine)
    }
}

impl fmt::Display for TextLine {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_one_line_without_the_spaces_around_it() {
        assert_eq!(
            TextLine::parse("  Let soroe write tickets ").map(|line| line.to_string()),
            Some("Let soroe write tickets".to_string())
        );
    }

    #[test]
    fn refuses_blank_text_and_text_over_several_lines() {
        for text in [
            "",
            "   ",
            "first\nsecond",
            "first\r\nsecond",
            "first\rsecond",
        ] {
            assert_eq!(TextLine::parse(text), None, "{text:?}");
            assert_eq!(TextLine::from_str(text), Err(NotOneLine), "{text:?}");
        }
        assert_eq!(NotOneLine.to_string(), "needs one line of text");
    }
}
