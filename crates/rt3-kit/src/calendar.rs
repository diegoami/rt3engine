//! Calendar fields in the tagged scenario record.

use std::fmt;

use crate::formats::{V9701, V9801, V9901};
use crate::map::{scenario_payload, GmpMap};

/// A date in the game's 28-day-month calendar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Date {
    pub year: u16,
    pub month: u8,
    pub day: u8,
    pub hour: u8,
    pub minute: u8,
}

impl Date {
    /// Advances by whole months, preserving the day and time.
    pub fn checked_add_months(self, elapsed_months: u32) -> Option<Self> {
        let month = u64::from(self.month.checked_sub(1)?);
        if month >= 12 {
            return None;
        }
        let index = u64::from(self.year) * 12 + month + u64::from(elapsed_months);
        Some(Self {
            year: u16::try_from(index / 12).ok()?,
            month: (index % 12) as u8 + 1,
            ..self
        })
    }

    /// The date at a minute of the original's clock.
    pub fn of_minutes(minutes: u32) -> Option<Self> {
        let (days, rest) = (minutes / 1440, minutes % 1440);
        let months = days / 28;
        Some(Self {
            year: u16::try_from(months / 12).ok()?,
            month: (months % 12) as u8 + 1,
            day: (days % 28) as u8 + 1,
            hour: (rest / 60) as u8,
            minute: (rest % 60) as u8,
        })
    }

    /// The original clock's minute counter for a valid date.
    pub fn absolute_minute(self) -> Option<u32> {
        if !(1..=12).contains(&self.month)
            || !(1..=28).contains(&self.day)
            || self.hour >= 24
            || self.minute >= 60
        {
            return None;
        }
        let months = u64::from(self.year) * 12 + u64::from(self.month - 1);
        let days = months * 28 + u64::from(self.day - 1);
        u32::try_from(days * 1440 + u64::from(self.hour) * 60 + u64::from(self.minute)).ok()
    }
}

impl fmt::Display for Date {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{:04}-{:02}-{:02} {:02}:{:02}",
            self.year, self.month, self.day, self.hour, self.minute
        )
    }
}

/// The two packed dates and stored current minute counter.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Calendar {
    pub start: Date,
    pub current: Date,
    pub minutes: u32,
}

fn decode_date(bytes: &[u8]) -> Option<Date> {
    let [low, high, month, day_group, day, hour, minute, hour_group] = *bytes else {
        return None;
    };
    if !(1..=12).contains(&month)
        || !(1..=28).contains(&day)
        || hour >= 24
        || minute >= 60
        || day_group != 1 + day / 7
        || hour_group != 1 + hour / 6
    {
        return None;
    }
    Some(Date {
        year: u16::from_le_bytes([low, high]),
        month,
        day,
        hour,
        minute,
    })
}

/// Reads the calendar from a supported tagged map or save image.
/// The frame, packed dates and stored counter must agree.
pub fn read(bytes: &[u8]) -> Option<Calendar> {
    if !matches!(
        GmpMap::peek_version(bytes),
        Some(9609 | 9610 | V9701 | V9801 | V9901)
    ) {
        return None;
    }
    let payload = scenario_payload(bytes)?;
    let start = decode_date(&payload[1..9])?;
    let current = decode_date(&payload[9..17])?;
    let minutes = u32::from_le_bytes(payload[17..21].try_into().ok()?);
    (minutes == current.absolute_minute()?).then_some(Calendar {
        start,
        current,
        minutes,
    })
}

/// Where a save has the bad weather it is in or that comes next, behind the scenario's own
/// clock (`docs/evidence/weather-v1.md`).
const SPELL_AT: usize = 974 + 0x51;

/// The spell of bad weather of a save: the minutes at which it begins, is at its full, fades
/// and ends, on the scenario's clock, and its strength of 255.
pub fn spell(bytes: &[u8]) -> Option<([i64; 4], i32)> {
    let mut words = bytes
        .get(SPELL_AT..SPELL_AT + 20)?
        .as_chunks::<4>()
        .0
        .iter();
    let mut word = || words.next().map(|word| i32::from_le_bytes(*word));
    let times = [word()?, word()?, word()?, word()?].map(i64::from);
    let strength = word()?;
    let read = times.is_sorted() && (1..=255).contains(&strength);
    read.then_some((times, strength))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::map::{SCENARIO_CLOSE_AT, SCENARIO_FRAME_AT, SCENARIO_PAYLOAD_AT};

    #[test]
    fn reads_calendar_and_rejects_invalid_frames() {
        let mut bytes = vec![0; SCENARIO_CLOSE_AT + 4];
        bytes[..4].copy_from_slice(&9701u32.to_le_bytes());
        bytes[SCENARIO_FRAME_AT..SCENARIO_PAYLOAD_AT].copy_from_slice(&0x32c8u32.to_le_bytes());
        bytes[SCENARIO_CLOSE_AT..].copy_from_slice(&0x32c9u32.to_le_bytes());
        let payload = &mut bytes[SCENARIO_PAYLOAD_AT..SCENARIO_CLOSE_AT];
        payload[1..9].copy_from_slice(&[0xd0, 7, 1, 1, 1, 0, 0, 1]);
        payload[9..17].copy_from_slice(&[0xd0, 7, 2, 2, 7, 6, 30, 2]);
        let minutes = (2000 * 336 + 34) * 1440 + 390u32;
        payload[17..21].copy_from_slice(&minutes.to_le_bytes());

        let calendar = read(&bytes).expect("valid calendar");
        assert_eq!(calendar.start.to_string(), "2000-01-01 00:00");
        assert_eq!(calendar.current.to_string(), "2000-02-07 06:30");
        assert_eq!(calendar.minutes, minutes);
        assert!(read(&bytes[..bytes.len() - 1]).is_none());

        for (offset, value) in [
            (0, 0),
            (SCENARIO_FRAME_AT, 0),
            (SCENARIO_CLOSE_AT, 0),
            (SCENARIO_PAYLOAD_AT + 3, 0),
            (SCENARIO_PAYLOAD_AT + 12, 1),
            (SCENARIO_PAYLOAD_AT + 16, 1),
            (SCENARIO_PAYLOAD_AT + 13, 29),
            (SCENARIO_PAYLOAD_AT + 14, 24),
            (SCENARIO_PAYLOAD_AT + 15, 60),
            (
                SCENARIO_PAYLOAD_AT + 17,
                bytes[SCENARIO_PAYLOAD_AT + 17] ^ 1,
            ),
        ] {
            let mut malformed = bytes.clone();
            malformed[offset] = value;
            assert!(read(&malformed).is_none(), "accepted bad byte at {offset}");
        }
    }
}
