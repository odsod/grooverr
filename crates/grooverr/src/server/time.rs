//! Times, as the database has them: UTC in RFC 3339, always with milliseconds, so that they sort as text.

use std::time::Duration;

use jiff::Timestamp;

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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_time_always_has_milliseconds() {
        assert_eq!(text(Timestamp::UNIX_EPOCH), "1970-01-01T00:00:00.000Z");
    }
}
