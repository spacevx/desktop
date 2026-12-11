use std::time::{Duration, SystemTime};

const MINUTE: Duration = Duration::from_mins(1);
const HOUR: Duration = Duration::from_hours(1);
const DAY: Duration = Duration::from_hours(24);
const LONG_REFRESH: Duration = Duration::from_hours(6);
const JUST_NOW: &str = "just now";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TimeDirection {
    Past,
    Future,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RelativeTime {
    pub text: String,
    pub refresh_after: Duration,
}

#[derive(Clone, Copy)]
struct Unit {
    singular: &'static str,
    plural: &'static str,
    previous: Option<&'static str>,
    next: Option<&'static str>,
}

const SECOND_UNIT: Unit = Unit {
    singular: "second",
    plural: "seconds",
    previous: None,
    next: None,
};
const MINUTE_UNIT: Unit = Unit {
    singular: "minute",
    plural: "minutes",
    previous: None,
    next: None,
};
const HOUR_UNIT: Unit = Unit {
    singular: "hour",
    plural: "hours",
    previous: None,
    next: None,
};
const DAY_UNIT: Unit = Unit {
    singular: "day",
    plural: "days",
    previous: Some("yesterday"),
    next: Some("tomorrow"),
};
const MONTH_UNIT: Unit = Unit {
    singular: "month",
    plural: "months",
    previous: Some("last month"),
    next: Some("next month"),
};
const YEAR_UNIT: Unit = Unit {
    singular: "year",
    plural: "years",
    previous: Some("last year"),
    next: Some("next year"),
};

const fn rounded_division(value: u128, divisor: u128) -> u128 {
    (value + divisor / 2) / divisor
}

fn phrase(count: u128, unit: Unit, direction: TimeDirection) -> String {
    let named = match direction {
        TimeDirection::Past => unit.previous,
        TimeDirection::Future => unit.next,
    };
    if count == 0 {
        return "now".to_owned();
    }
    if let (1, Some(named)) = (count, named) {
        return named.to_owned();
    }
    let noun = if count == 1 {
        unit.singular
    } else {
        unit.plural
    };
    match direction {
        TimeDirection::Past => format!("{count} {noun} ago"),
        TimeDirection::Future => format!("in {count} {noun}"),
    }
}

pub fn format_relative(distance: Duration, direction: TimeDirection) -> String {
    let seconds = rounded_division(distance.as_millis(), 1000);
    let minutes = rounded_division(seconds, 60);
    let hours = rounded_division(minutes, 60);
    let days = rounded_division(hours, 24);
    let months = rounded_division(days, 30);
    let years = rounded_division(months, 12);
    if seconds < 45 {
        phrase(seconds, SECOND_UNIT, direction)
    } else if minutes < 45 {
        phrase(minutes, MINUTE_UNIT, direction)
    } else if hours < 24 {
        phrase(hours, HOUR_UNIT, direction)
    } else if days < 30 {
        phrase(days, DAY_UNIT, direction)
    } else if months < 18 {
        phrase(months, MONTH_UNIT, direction)
    } else {
        phrase(years, YEAR_UNIT, direction)
    }
}

pub fn relative_time(then: SystemTime, now: SystemTime) -> RelativeTime {
    let (distance, direction) = match now.duration_since(then) {
        Ok(elapsed) => (elapsed, TimeDirection::Past),
        Err(error) => (error.duration(), TimeDirection::Future),
    };
    if distance < MINUTE {
        return RelativeTime {
            text: JUST_NOW.to_owned(),
            refresh_after: MINUTE.saturating_sub(distance).max(Duration::from_secs(1)),
        };
    }
    let refresh_after = match direction {
        TimeDirection::Future => distance,
        TimeDirection::Past if distance < HOUR => MINUTE,
        TimeDirection::Past if distance < DAY => HOUR,
        TimeDirection::Past => LONG_REFRESH,
    };
    RelativeTime {
        text: format_relative(distance, direction),
        refresh_after,
    }
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, SystemTime};

    use super::{TimeDirection, format_relative, relative_time};

    fn past(seconds: u64) -> String {
        format_relative(Duration::from_secs(seconds), TimeDirection::Past)
    }

    #[test]
    fn formats_each_unit_like_the_english_relative_time_format() {
        assert_eq!(past(0), "now");
        assert_eq!(past(1), "1 second ago");
        assert_eq!(past(44), "44 seconds ago");
        assert_eq!(past(45), "1 minute ago");
        assert_eq!(past(5 * 60), "5 minutes ago");
        assert_eq!(past(44 * 60), "44 minutes ago");
        assert_eq!(past(45 * 60), "1 hour ago");
        assert_eq!(past(23 * 3600), "23 hours ago");
        assert_eq!(past(24 * 3600), "yesterday");
        assert_eq!(past(3 * 86_400), "3 days ago");
        assert_eq!(past(30 * 86_400), "last month");
        assert_eq!(past(90 * 86_400), "3 months ago");
        assert_eq!(past(17 * 30 * 86_400), "17 months ago");
        assert_eq!(past(18 * 30 * 86_400), "2 years ago");
        assert_eq!(past(365 * 86_400), "12 months ago");
    }

    #[test]
    fn formats_future_distances() {
        let future = |seconds| format_relative(Duration::from_secs(seconds), TimeDirection::Future);
        assert_eq!(future(120), "in 2 minutes");
        assert_eq!(future(24 * 3600), "tomorrow");
        assert_eq!(future(30 * 86_400), "next month");
        assert_eq!(future(20 * 30 * 86_400), "in 2 years");
    }

    #[test]
    fn rounds_half_up_like_math_round() {
        assert_eq!(
            format_relative(Duration::from_millis(1500), TimeDirection::Past),
            "2 seconds ago"
        );
        assert_eq!(past(89), "1 minute ago");
        assert_eq!(past(90), "2 minutes ago");
    }

    #[test]
    fn anything_under_a_minute_is_just_now() {
        let now = SystemTime::UNIX_EPOCH + Duration::from_secs(10_000);
        let recent = relative_time(now - Duration::from_secs(20), now);
        assert_eq!(recent.text, "just now");
        assert_eq!(recent.refresh_after, Duration::from_secs(40));
        let ahead = relative_time(now + Duration::from_secs(30), now);
        assert_eq!(ahead.text, "just now");
    }

    #[test]
    fn schedules_the_next_refresh_by_age() {
        let now = SystemTime::UNIX_EPOCH + Duration::from_secs(10_000_000);
        let age = |seconds| relative_time(now - Duration::from_secs(seconds), now);
        assert_eq!(age(120).text, "2 minutes ago");
        assert_eq!(age(120).refresh_after, Duration::from_secs(60));
        assert_eq!(age(2 * 3600).refresh_after, Duration::from_secs(3600));
        assert_eq!(age(2 * 86_400).text, "2 days ago");
        assert_eq!(age(2 * 86_400).refresh_after, Duration::from_secs(21_600));
        assert_eq!(age(40 * 86_400).text, "last month");
    }
}
