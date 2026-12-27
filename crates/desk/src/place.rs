//! Where and when somebody works, for the AI: “Friday 26 December 2026, 10:00 where the user is (India Standard Time, UTC+05:30), in the
//! country IN”. Shops, prices and phone numbers depend on the country, and “tomorrow” on the day.

use chrono::{DateTime, FixedOffset, Local};
use windows::Win32::{
    Globalization::GetUserDefaultGeoName,
    System::Time::{DYNAMIC_TIME_ZONE_INFORMATION, GetDynamicTimeZoneInformation},
};
use xenode_py::re;

/// Countries that have a time of their own. Windows in English is often left at “United States”, wherever it runs, and then the clock knows
/// better where somebody lives.
const ZONES: [(&str, &str); 19] = [
    ("India", "IN"),
    ("Sri Lanka", "LK"),
    ("Pakistan", "PK"),
    ("Bangladesh", "BD"),
    ("Nepal", "NP"),
    ("Myanmar", "MM"),
    ("China", "CN"),
    ("Tokyo", "JP"),
    ("Korea", "KR"),
    ("Singapore", "SG"),
    ("GMT", "GB"),
    ("Israel", "IL"),
    ("Turkey", "TR"),
    ("Egypt", "EG"),
    ("Iran", "IR"),
    ("South Africa", "ZA"),
    ("New Zealand", "NZ"),
    ("E. South America", "BR"),
    ("Argentina", "AR"),
];

/// What the clock of this PC shows, and where it stands.
struct Clock {
    now: DateTime<FixedOffset>,
    /// The usual name of its time, and the one that counts now.
    usual: String,
    name: String,
    /// The country that Windows is set to, as two letters.
    set: String,
}

fn told(clock: &Clock) -> String {
    let minutes = clock.now.offset().local_minus_utc() / 60;
    let sign = if minutes < 0 { '-' } else { '+' };
    let zone = format!(
        "{}, UTC{sign}{:02}:{:02}",
        clock.name,
        minutes.abs() / 60,
        minutes.abs() % 60
    );
    let lives = ZONES
        .iter()
        .find(|(name, _)| clock.usual.starts_with(&format!("{name} ")))
        .map_or(clock.set.as_str(), |one| one.1);
    let country = if re!(r"[A-Z]{2}").is(lives) {
        format!(", in the country {lives}")
    } else {
        String::new()
    };
    format!(
        "{} where the user is ({zone}){country}",
        clock.now.format("%A %d %B %Y, %H:%M")
    )
}

fn text(units: &[u16]) -> String {
    String::from_utf16_lossy(units.split(|one| *one == 0).next().unwrap_or_default())
}

pub fn whereabouts() -> String {
    let (mut zone, mut name) = (DYNAMIC_TIME_ZONE_INFORMATION::default(), [0u16; 16]);
    // SAFETY: Windows writes one structure, and at most as many letters as there is room for.
    let (summer, many) = unsafe {
        let which = GetDynamicTimeZoneInformation(&mut zone);
        (which == 2, GetUserDefaultGeoName(&mut name))
    };
    let usual = text(&zone.StandardName);
    told(&Clock {
        now: Local::now().fixed_offset(),
        name: if summer {
            text(&zone.DaylightName)
        } else {
            usual.clone()
        },
        usual,
        set: if many > 0 { text(&name) } else { String::new() },
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_time_and_the_country() {
        let clock = |now: &str, name: &str, usual: &str, set: &str| {
            told(&Clock {
                now: DateTime::parse_from_rfc3339(now).expect("a time"),
                name: name.into(),
                usual: usual.into(),
                set: set.into(),
            })
        };
        let india = "India Standard Time";
        assert_eq!(
            clock("2026-12-25T09:05:00+05:30", india, india, "US"),
            "Friday 25 December 2026, 09:05 where the user is (India Standard Time, UTC+05:30), in the country IN"
        );
        assert_eq!(
            clock(
                "2026-07-01T21:00:00-02:30",
                "Newfoundland Daylight Time",
                "Newfoundland Standard Time",
                "CA"
            ),
            "Wednesday 01 July 2026, 21:00 where the user is (Newfoundland Daylight Time, UTC-02:30), in the country CA"
        );
        assert!(!clock("2026-07-01T21:00:00+00:00", "UTC", "UTC", "001").contains("country"));
        assert!(whereabouts().contains(" where the user is ("));
    }
}
