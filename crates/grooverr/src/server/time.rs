//! Times, as the database has them: UTC in RFC 3339, always with milliseconds, so that they sort as text.

use std::{fs::Metadata, time::Duration};

use jiff::{Timestamp, ZonedDateTime};

/// Now.
#[must_use]
pub fn now() -> String {
    text(Timestamp::now())
}

/// The time that was `duration` ago.
#[must_use]
pub fn before_now(duration: Duration) -> String {
    text(
        Timestamp::now()
            .saturating_sub(duration)
            .unwrap_or(Timestamp::MIN),
    )
}

/// The time after `duration` from now.
#[must_use]
pub fn from_now(duration: Duration) -> String {
    text(
        Timestamp::now()
            .saturating_add(duration)
            .unwrap_or(Timestamp::MAX),
    )
}

/// A time as the database has it.
#[must_use]
pub fn text(time: Timestamp) -> String {
    format!("{time:.3}")
}

/// When a file last changed. One with a time that cannot be is as old as can be.
#[must_use]
pub fn of_file(about: &Metadata) -> String {
    let time = about.modified().ok();
    let time = time.and_then(|time| Timestamp::try_from(time).ok());
    text(time.unwrap_or(Timestamp::UNIX_EPOCH))
}

/// How long it is until the night, when nobody plays: 4 o'clock.
#[must_use]
pub fn until_night() -> Duration {
    const NIGHT: i8 = 4;
    let now = ZonedDateTime::now();
    let tomorrow = now.date().tomorrow().unwrap_or(now.date());
    let nights = [now.date(), tomorrow].map(|day| {
        let night = day.at(NIGHT, 0, 0, 0);
        night.to_zoned_datetime(now.time_zone().clone())
    });
    let next = nights.into_iter().flatten().find(|night| *night > now);
    let wait = next.and_then(|night| Duration::try_from(night.duration_since(&now)).ok());
    wait.unwrap_or(Duration::from_hours(24))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_time_always_has_milliseconds() {
        assert_eq!(text(Timestamp::UNIX_EPOCH), "1970-01-01T00:00:00.000Z");
    }

    #[test]
    fn the_night_comes_within_a_day() {
        let wait = until_night();
        // The day on which the clock goes back has 25 hours.
        assert!(wait > Duration::ZERO && wait <= Duration::from_hours(25));
    }
}
