//! Preserve catalog timestamp representation while using the maintained clock.
use jiff::{Timestamp, civil::Date, tz::TimeZone};

pub(super) fn unix_seconds(value: Timestamp) -> i64 {
    // Stored timestamps use Unix floor seconds, including before the epoch.
    // Jiff's as_second() truncates toward zero for fractional negative values.
    value.as_second() - i64::from(value.subsec_nanosecond() < 0)
}

pub(super) fn rfc3339(value: Timestamp) -> String {
    let utc = value.to_zoned_datetime(TimeZone::UTC);
    let mut result = utc.strftime("%Y-%m-%dT%H:%M:%S").to_string();
    let nanos = utc.subsec_nanosecond();
    if nanos != 0 {
        // Match the catalog's existing AutoSi precision and explicit UTC offset.
        if nanos % 1_000_000 == 0 {
            result.push_str(&format!(".{:03}", nanos / 1_000_000));
        } else if nanos % 1_000 == 0 {
            result.push_str(&format!(".{:06}", nanos / 1_000));
        } else {
            result.push_str(&format!(".{nanos:09}"));
        }
    }
    result.push_str("+00:00");
    result
}

pub(super) fn date_seconds(value: &str) -> Option<i64> {
    Date::strptime("%Y-%m-%d", value)
        .ok()?
        .to_zoned_datetime(TimeZone::UTC)
        .ok()
        .map(|d| unix_seconds(d.timestamp()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalog_timestamps_retain_offset_precision_and_epoch_semantics() {
        for (input, expected, seconds) in [
            ("1970-01-01T00:00:00Z", "1970-01-01T00:00:00+00:00", 0),
            (
                "1970-01-01T00:00:00.120Z",
                "1970-01-01T00:00:00.120+00:00",
                0,
            ),
            (
                "1970-01-01T00:00:00.123400Z",
                "1970-01-01T00:00:00.123400+00:00",
                0,
            ),
            (
                "1970-01-01T00:00:00.123456789Z",
                "1970-01-01T00:00:00.123456789+00:00",
                0,
            ),
            (
                "1969-12-31T23:59:59.999999999Z",
                "1969-12-31T23:59:59.999999999+00:00",
                -1,
            ),
            (
                "2000-02-29T08:00:00+08:00",
                "2000-02-29T00:00:00+00:00",
                951782400,
            ),
        ] {
            let timestamp: Timestamp = input.parse().unwrap();
            assert_eq!(rfc3339(timestamp), expected, "{input}");
            assert_eq!(unix_seconds(timestamp), seconds, "{input}");
        }
    }

    #[test]
    fn source_dates_keep_midnight_utc_and_real_calendar_validation() {
        assert_eq!(date_seconds("1970-01-01"), Some(0));
        assert_eq!(date_seconds("1969-12-31"), Some(-86400));
        assert_eq!(date_seconds("2000-02-29"), Some(951782400));
        assert!(date_seconds("1900-02-29").is_none());
        assert!(date_seconds("2026-02-30").is_none());
        assert!(Timestamp::from_second(i64::MAX).is_err());
    }
}
