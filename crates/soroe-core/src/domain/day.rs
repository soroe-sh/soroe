use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Day(String);

impl Day {
    pub fn parse(text: &str) -> Option<Self> {
        let parts: Vec<&str> = text.split('-').collect();
        let [year, month, day] = parts.as_slice() else {
            return None;
        };
        let (Some(year), Some(month), Some(day)) =
            (number(year, 4), number(month, 2), number(day, 2))
        else {
            return None;
        };
        let is_a_day_of_the_calendar = (1..=days_in_month(year, month)).contains(&day);
        is_a_day_of_the_calendar.then(|| Self(text.to_string()))
    }
}

fn days_in_month(year: u32, month: u32) -> u32 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if is_a_leap_year(year) => 29,
        2 => 28,
        _ => 0,
    }
}

fn is_a_leap_year(year: u32) -> bool {
    year.is_multiple_of(4) && (!year.is_multiple_of(100) || year.is_multiple_of(400))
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
    fn reads_the_last_day_of_each_month_and_of_february_in_a_leap_year() {
        for text in [
            "2026-01-31",
            "2026-02-28",
            "2028-02-29",
            "2000-02-29",
            "2026-04-30",
            "2026-12-31",
        ] {
            assert_eq!(
                Day::parse(text).map(|day| day.to_string()),
                Some(text.to_string())
            );
        }
    }

    #[test]
    fn refuses_what_is_not_a_day() {
        for text in [
            "2026-13-01",
            "2026-00-10",
            "2026-12-32",
            "2026-02-29",
            "2026-02-30",
            "2026-02-31",
            "2026-04-31",
            "2100-02-29",
            "26-12-20",
            "2026/12/20",
            "never",
            "",
        ] {
            assert_eq!(Day::parse(text), None, "{text}");
        }
    }
}
