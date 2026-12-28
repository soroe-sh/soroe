use std::time::{SystemTime, UNIX_EPOCH};

use crate::application::{Clock, SourceUnavailable};
use crate::domain::Day;

const SECONDS_IN_A_DAY: u64 = 86_400;
const DAYS_IN_AN_ERA: u64 = 146_097;
const DAYS_FROM_YEAR_ZERO_TO_THE_EPOCH: u64 = 719_468;

pub struct SystemClock;

impl Clock for SystemClock {
    fn today(&self) -> Result<Day, SourceUnavailable> {
        let since_the_epoch = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(|_| SourceUnavailable("the system clock is before 1970".to_string()))?;
        utc_day_of(since_the_epoch.as_secs())
            .ok_or_else(|| SourceUnavailable("the system clock is past the year 9999".to_string()))
    }
}

fn utc_day_of(seconds_since_the_epoch: u64) -> Option<Day> {
    let days = seconds_since_the_epoch / SECONDS_IN_A_DAY + DAYS_FROM_YEAR_ZERO_TO_THE_EPOCH;
    let era = days / DAYS_IN_AN_ERA;
    let day_of_era = days % DAYS_IN_AN_ERA;
    let year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_from_march = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_from_march + 2) / 5 + 1;
    let month = if month_from_march < 10 {
        month_from_march + 3
    } else {
        month_from_march - 9
    };
    let year = year_of_era + era * 400 + u64::from(month <= 2);
    Day::parse(&format!("{year:04}-{month:02}-{day:02}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn day(seconds: u64) -> String {
        utc_day_of(seconds).unwrap().to_string()
    }

    #[test]
    fn counts_days_in_utc_from_the_epoch() {
        assert_eq!(day(0), "1970-01-01");
        assert_eq!(day(86_399), "1970-01-01");
        assert_eq!(day(86_400), "1970-01-02");
        assert_eq!(day(951_782_400), "2000-02-29");
        assert_eq!(day(1_797_811_200), "2026-12-21");
        assert_eq!(day(1_798_761_599), "2026-12-31");
        assert_eq!(day(1_798_761_600), "2027-01-01");
    }

    #[test]
    fn a_day_past_the_year_9999_cannot_be_written() {
        assert_eq!(utc_day_of(253_402_300_800), None);
    }

    #[test]
    fn today_is_a_day() {
        assert!(SystemClock.today().is_ok());
    }
}
