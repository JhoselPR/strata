//! Stored timestamps: RFC3339 with exactly 6 fractional digits and `Z`
//! (e.g. `2026-12-09T10:00:00.000000Z`), so text order is time order.
//! Row types use it via `#[serde(with = "crate::ts")]`.

use chrono::{DateTime, SecondsFormat, SubsecRound, Utc};
use serde::{Deserialize, Deserializer, Serializer};

/// The current time at stored precision, so a value round-trips unchanged.
pub(crate) fn now() -> DateTime<Utc> {
    Utc::now().trunc_subsecs(6)
}

pub(crate) fn format(t: &DateTime<Utc>) -> String {
    t.to_rfc3339_opts(SecondsFormat::Micros, true)
}

pub(crate) fn serialize<S: Serializer>(t: &DateTime<Utc>, s: S) -> Result<S::Ok, S::Error> {
    s.serialize_str(&format(t))
}

pub(crate) fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<DateTime<Utc>, D::Error> {
    DateTime::<Utc>::deserialize(d)
}

/// Same format for `Option<DateTime<Utc>>` (`None` ↔ null).
pub(crate) mod option {
    use super::*;
    use serde::Deserialize;

    pub(crate) fn serialize<S: Serializer>(
        t: &Option<DateTime<Utc>>,
        s: S,
    ) -> Result<S::Ok, S::Error> {
        match t {
            Some(t) => s.serialize_some(&format(t)),
            None => s.serialize_none(),
        }
    }

    pub(crate) fn deserialize<'de, D: Deserializer<'de>>(
        d: D,
    ) -> Result<Option<DateTime<Utc>>, D::Error> {
        Option::<DateTime<Utc>>::deserialize(d)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_order_is_time_order() {
        let whole: DateTime<Utc> = "2026-12-09T10:00:00Z".parse().unwrap();
        let later = whole + chrono::Duration::milliseconds(500);
        let latest = whole + chrono::Duration::microseconds(500_001);
        let texts = [format(&whole), format(&later), format(&latest)];
        assert_eq!(texts[0], "2026-12-09T10:00:00.000000Z");
        assert_eq!(texts[1], "2026-12-09T10:00:00.500000Z");
        assert!(texts
            .windows(2)
            .all(|w| w[0] < w[1] && w[0].len() == w[1].len()));
        // Default chrono serde (AutoSi) would get this wrong: "…00Z" > "…00.500Z".
        let auto = |t: &DateTime<Utc>| t.to_rfc3339_opts(SecondsFormat::AutoSi, true);
        assert!(auto(&whole) > auto(&later));
    }

    #[test]
    fn option_uses_stored_format() {
        #[derive(serde::Serialize, serde::Deserialize, PartialEq, Debug)]
        struct W(#[serde(with = "super::option")] Option<DateTime<Utc>>);
        let t = now();
        let json = serde_json::to_string(&W(Some(t))).unwrap();
        assert_eq!(json, format!("\"{}\"", format(&t)));
        assert_eq!(serde_json::from_str::<W>(&json).unwrap(), W(Some(t)));
        assert_eq!(serde_json::to_string(&W(None)).unwrap(), "null");
        assert_eq!(serde_json::from_str::<W>("null").unwrap(), W(None));
    }

    #[test]
    fn now_round_trips_through_text() {
        let t = now();
        let parsed: DateTime<Utc> = format(&t).parse().unwrap();
        assert_eq!(parsed, t);
    }
}
