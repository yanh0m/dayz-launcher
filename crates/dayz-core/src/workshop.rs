//! Steam Workshop metadata for DayZ items (no API key required).
//!
//! `ISteamRemoteStorage/GetPublishedFileDetails/v1/` accepts up to 100 ids per
//! POST and returns title, size, update time and preview image.

use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::error::{Error, Result};

pub const WORKSHOP_DETAILS_URL: &str =
    "https://community.steam-api.com/ISteamRemoteStorage/GetPublishedFileDetails/v1/";

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct WorkshopItem {
    pub id: u64,
    pub title: String,
    pub file_size: u64,
    pub time_updated: u64,
    pub preview_url: String,
    pub description: String,
    pub consumer_app_id: u32,
    pub creator: String,
    pub subscriptions: u64,
    pub favorited: u64,
    pub views: u64,
    pub tags: Vec<String>,
    pub banned: bool,
    /// 1 = ok, 9 = deleted/private, ...
    pub result: u32,
}

impl WorkshopItem {
    pub fn is_available(&self) -> bool {
        self.result == 1
    }

    pub fn url(&self) -> String {
        workshop_url(self.id)
    }
}

pub fn workshop_url(id: u64) -> String {
    format!("https://steamcommunity.com/sharedfiles/filedetails/?id={id}")
}

/// Opens the item page in the Steam client, where the player can subscribe.
pub fn subscribe_url(id: u64) -> String {
    format!("steam://url/CommunityFilePage/{id}")
}

#[derive(Clone, Debug)]
pub struct WorkshopClient {
    pub endpoint: String,
    pub timeout: Duration,
    pub batch_size: usize,
    /// The endpoint occasionally answers with an empty body; retry a few times.
    pub attempts: u32,
}

impl Default for WorkshopClient {
    fn default() -> Self {
        Self {
            endpoint: WORKSHOP_DETAILS_URL.to_string(),
            timeout: Duration::from_secs(20),
            batch_size: 100,
            attempts: 3,
        }
    }
}

impl WorkshopClient {
    pub fn new() -> Self {
        Self::default()
    }

    /// Fetch metadata for `ids` (deduplicated, chunked, retried).
    pub fn details(&self, ids: &[u64]) -> Result<Vec<WorkshopItem>> {
        let mut unique: Vec<u64> = ids.to_vec();
        unique.retain(|id| *id > 0);
        unique.sort_unstable();
        unique.dedup();
        if unique.is_empty() {
            return Ok(Vec::new());
        }
        let agent = ureq::AgentBuilder::new().timeout(self.timeout).build();
        let mut out = Vec::with_capacity(unique.len());
        for chunk in unique.chunks(self.batch_size.clamp(1, 100)) {
            let mut body = format!("itemcount={}", chunk.len());
            for (index, id) in chunk.iter().enumerate() {
                body.push_str(&format!("&publishedfileids[{index}]={id}"));
            }
            let text = self.post_form(&agent, &body)?;
            out.extend(parse_details(&text)?);
        }
        Ok(out)
    }

    fn post_form(&self, agent: &ureq::Agent, body: &str) -> Result<String> {
        let attempts = self.attempts.max(1);
        let mut last = String::from("no attempt made");
        for attempt in 0..attempts {
            let result = agent
                .post(&self.endpoint)
                .set("Content-Type", "application/x-www-form-urlencoded")
                .set("User-Agent", "dayz-launcher-rust/0.1")
                .send_string(body)
                .map_err(|e| Error::Http(format!("Workshop API: {e}")))
                .and_then(|response| {
                    response
                        .into_string()
                        .map_err(|e| Error::Http(format!("Workshop API body: {e}")))
                });
            match result {
                // An empty body means the endpoint hiccuped; retry instead of
                // failing the whole server's mod list.
                Ok(text) if text.trim().is_empty() => {
                    last = "empty response".to_string();
                }
                Ok(text) => return Ok(text),
                Err(err) => last = err.to_string(),
            }
            if attempt + 1 < attempts {
                std::thread::sleep(Duration::from_millis(300 * (attempt as u64 + 1)));
            }
        }
        Err(Error::Http(format!(
            "Workshop API failed after {attempts} attempt(s): {last}"
        )))
    }
}

/// In-memory metadata cache so switching between servers does not re-query
/// Steam for mods that were already resolved.
#[derive(Debug, Default, Clone)]
pub struct WorkshopCache {
    items: std::collections::HashMap<u64, WorkshopItem>,
    /// Ids the API answered for, including deleted/private ones (`result != 1`),
    /// so they are not asked for again.
    known: std::collections::HashSet<u64>,
}

impl WorkshopCache {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    pub fn get(&self, id: u64) -> Option<&WorkshopItem> {
        self.items.get(&id)
    }

    pub fn contains(&self, id: u64) -> bool {
        self.known.contains(&id)
    }

    pub fn insert(&mut self, item: WorkshopItem) {
        self.known.insert(item.id);
        self.items.insert(item.id, item);
    }

    /// Ids from `ids` that were never resolved.
    pub fn missing(&self, ids: &[u64]) -> Vec<u64> {
        let mut out: Vec<u64> = ids
            .iter()
            .copied()
            .filter(|id| *id > 0 && !self.known.contains(id))
            .collect();
        out.sort_unstable();
        out.dedup();
        out
    }

    /// Fetch whatever is missing and merge it into the cache.
    pub fn fill(&mut self, client: &WorkshopClient, ids: &[u64]) -> Result<usize> {
        let missing = self.missing(ids);
        if missing.is_empty() {
            return Ok(0);
        }
        let items = client.details(&missing)?;
        let fetched = items.len();
        for item in items {
            self.insert(item);
        }
        // Items Steam silently omitted are marked known with `result = 0` so a
        // broken server list cannot cause an endless retry loop.
        for id in missing {
            if !self.known.contains(&id) {
                self.insert(WorkshopItem {
                    id,
                    title: format!("Workshop item {id}"),
                    ..Default::default()
                });
            }
        }
        Ok(fetched)
    }
}

pub fn parse_details(json: &str) -> Result<Vec<WorkshopItem>> {
    let root: Value = serde_json::from_str(json)?;
    let details = root
        .get("response")
        .and_then(|r| r.get("publishedfiledetails"))
        .and_then(Value::as_array)
        .ok_or_else(|| Error::protocol("Workshop response has no publishedfiledetails"))?;

    let mut out = Vec::with_capacity(details.len());
    for value in details {
        let id = value
            .get("publishedfileid")
            .and_then(value_as_u64)
            .unwrap_or_default();
        let result = value.get("result").and_then(value_as_u64).unwrap_or(0) as u32;
        let title = value
            .get("title")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        out.push(WorkshopItem {
            id,
            title: if title.is_empty() {
                format!("Workshop item {id}")
            } else {
                title
            },
            file_size: value.get("file_size").and_then(value_as_u64).unwrap_or(0),
            time_updated: value
                .get("time_updated")
                .and_then(value_as_u64)
                .unwrap_or(0),
            preview_url: value
                .get("preview_url")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string(),
            description: value
                .get("description")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string(),
            consumer_app_id: value
                .get("consumer_app_id")
                .and_then(value_as_u64)
                .unwrap_or(0) as u32,
            creator: value
                .get("creator")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string(),
            subscriptions: value
                .get("subscriptions")
                .and_then(value_as_u64)
                .unwrap_or(0),
            favorited: value.get("favorited").and_then(value_as_u64).unwrap_or(0),
            views: value.get("views").and_then(value_as_u64).unwrap_or(0),
            tags: value
                .get("tags")
                .and_then(Value::as_array)
                .map(|tags| {
                    tags.iter()
                        .filter_map(|t| t.get("tag").and_then(Value::as_str))
                        .map(|s| s.to_string())
                        .collect()
                })
                .unwrap_or_default(),
            banned: value.get("banned").and_then(Value::as_bool).unwrap_or(false),
            result,
        });
    }
    Ok(out)
}

fn value_as_u64(value: &Value) -> Option<u64> {
    if let Some(n) = value.as_u64() {
        return Some(n);
    }
    value.as_str().and_then(|s| s.parse().ok())
}

#[cfg(test)]
mod tests {
    use super::*;

    const RESPONSE: &str = r#"{
      "response": {
        "result": 1,
        "resultcount": 2,
        "publishedfiledetails": [
          {
            "publishedfileid": "1559212036",
            "result": 1,
            "creator": "76561198000000000",
            "creator_app_id": 221100,
            "consumer_app_id": 221100,
            "filename": "",
            "file_size": "539437",
            "file_url": "",
            "preview_url": "https://example.invalid/cf.jpg",
            "title": "Community Framework",
            "description": "[b]CF[/b]",
            "time_created": 1500000000,
            "time_updated": 1700000000,
            "subscriptions": 123456,
            "favorited": 10,
            "views": 999,
            "banned": false,
            "tags": [{"tag": "Framework"}, {"tag": "Mod"}]
          },
          {
            "publishedfileid": 999,
            "result": 9
          }
        ]
      }
    }"#;

    #[test]
    fn parses_details() {
        let items = parse_details(RESPONSE).unwrap();
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].id, 1559212036);
        assert_eq!(items[0].title, "Community Framework");
        assert_eq!(items[0].file_size, 539437);
        assert_eq!(items[0].tags, vec!["Framework", "Mod"]);
        assert!(items[0].is_available());
        assert!(!items[1].is_available());
        assert_eq!(items[1].title, "Workshop item 999");
    }

    #[test]
    fn builds_urls() {
        assert_eq!(subscribe_url(42), "steam://url/CommunityFilePage/42");
        assert!(workshop_url(42).contains("id=42"));
    }

    #[test]
    fn cache_tracks_known_and_missing() {
        let mut cache = WorkshopCache::new();
        assert_eq!(cache.missing(&[1, 2, 2, 0]), vec![1, 2]);
        cache.insert(WorkshopItem {
            id: 1,
            title: "A".into(),
            result: 1,
            ..Default::default()
        });
        assert_eq!(cache.missing(&[1, 2]), vec![2]);
        assert_eq!(cache.len(), 1);
        assert!(cache.get(1).unwrap().is_available());
        assert!(cache.get(2).is_none());
    }

    #[test]
    fn empty_requests_never_touch_the_network() {
        // Unreachable endpoint: an empty request must short-circuit before I/O.
        let client = WorkshopClient {
            endpoint: "http://127.0.0.1:9/unused".into(),
            timeout: Duration::from_millis(50),
            ..WorkshopClient::new()
        };
        assert!(client.details(&[]).unwrap().is_empty());
        assert!(client.details(&[0, 0]).unwrap().is_empty());
    }
}
