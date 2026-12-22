//! Public regional news. This channel only carries short, plain text messages.
use crate::web_account::WebAccountApi;
use serde::Deserialize;
use shared::region::RegionId;
use std::collections::BTreeMap;

const MAX_BYTES: usize = 16 * 1024;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Feed {
    schema: u8,
    region: RegionId,
    items: Vec<Announcement>,
}

#[derive(Deserialize, Debug, Clone, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Announcement {
    pub id: u64,
    pub starts_at: u64,
    pub ends_at: u64,
    text: BTreeMap<String, String>,
}

impl Announcement {
    pub fn message(&self, locale: &str) -> &str {
        self.text
            .get(locale)
            .or_else(|| self.text.get("en"))
            .or_else(|| self.text.values().next())
            .map_or("", String::as_str)
    }

    pub fn active(&self, now: u64) -> bool {
        self.starts_at <= now && now < self.ends_at
    }
}

pub fn parse(bytes: &[u8], region: RegionId) -> Result<Vec<Announcement>, &'static str> {
    if bytes.len() > MAX_BYTES {
        return Err("Announcement file exceeds 16 KiB");
    }
    let feed: Feed = serde_json::from_slice(bytes).map_err(|_| "Invalid announcement format")?;
    if feed.region != region || feed.schema != 1 || feed.items.len() > 16 {
        return Err("Expected the local region, schema 1 and at most 16 items");
    }
    for (index, item) in feed.items.iter().enumerate() {
        if item.id == 0
            || feed.items[..index].iter().any(|prev| prev.id == item.id)
            || item.starts_at >= item.ends_at
            || item.text.is_empty()
        {
            return Err("Expected unique positive ids, a valid time window and text");
        }
        for (locale, text) in &item.text {
            if !matches!(locale.as_str(), "en" | "ru" | "zh-Hans")
                || text.trim().is_empty() || text.chars().count() > 180
                || text.chars().any(|c| c.is_control() || matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}' | '\u{2028}' | '\u{2029}')) {
                return Err("Use 1-180 plain text characters per supported language");
            }
        }
    }
    Ok(feed.items)
}

impl WebAccountApi {
    pub fn announcements(&self, region: RegionId) -> Result<Vec<Announcement>, String> {
        let bytes = self.get_bytes("v1/announcements.json", MAX_BYTES)?;
        parse(&bytes, region).map_err(str::to_owned)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn announcements_are_localized_bounded_and_time_limited() {
        let item = json!({"id":5,"starts_at":100,"ends_at":200,
            "text":{"ru":"Турнир","en":"Tournament"}});
        let read = |items| {
            parse(
                &serde_json::to_vec(&json!({"schema":1,"region":"ru","items":items})).unwrap(),
                RegionId::Ru,
            )
        };
        let feed = read(json!([item])).unwrap();
        assert_eq!(feed[0].message("ru"), "Турнир");
        assert_eq!(feed[0].message("zh-Hans"), "Tournament");
        assert!(!feed[0].active(99) && feed[0].active(100) && !feed[0].active(200));
        assert!(read(json!([])).unwrap().is_empty());
        assert!(read(json!([item, item])).is_err());
        assert!(read(json!(vec![item.clone(); 17])).is_err());
        for (field, value) in [
            ("starts_at", json!(200)),
            ("id", json!(0)),
            ("target", json!("external")),
            ("text", json!({})),
            ("text", json!({"en":"\u{202e}bad"})),
            ("text", json!({"en":"x".repeat(181)})),
            ("text", json!({"xx":"foo"})),
        ] {
            let mut invalid = item.clone();
            invalid[field] = value;
            assert!(read(json!([invalid])).is_err());
        }
        assert!(
            parse(
                br#"{"schema":1,"region":"global","items":[]}"#,
                RegionId::Ru
            )
            .is_err()
        );
        assert!(parse(&[0; MAX_BYTES + 1], RegionId::Ru).is_err());
    }
}
