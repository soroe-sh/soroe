use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Day(String);

impl Day {
    pub fn parse(text: &str) -> Option<Self> {
        let parts: Vec<&str> = text.split('-').collect();
        let [year, month, day] = parts.as_slice() else {
            return None;
        };
        let has_the_shape_of_a_day = matches!(
            (number(year, 4), number(month, 2), number(day, 2)),
            (Some(_), Some(1..=12), Some(1..=31))
        );
        has_the_shape_of_a_day.then(|| Self(text.to_string()))
    }
}

fn number(digits: &str, length: usize) -> Option<u32> {
    let is_made_of_digits = digits.len() == length && digits.chars().all(|c| c.is_ascii_digit());
    is_made_of_digits.then(|| digits.parse().ok()).flatten()
}

impl fmt::Display for Day {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_a_day_written_year_month_day() {
        assert_eq!(
            Day::parse("2026-12-20").map(|day| day.to_string()),
            Some("2026-12-20".to_string())
        );
    }

    #[test]
    fn refuses_what_is_not_a_day() {
        for text in [
            "2026-13-01",
            "2026-00-10",
            "2026-12-32",
            "26-12-20",
            "2026/12/20",
            "never",
            "",
        ] {
            assert_eq!(Day::parse(text), None, "{text}");
        }
    }
}
