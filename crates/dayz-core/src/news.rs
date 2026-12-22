//! DayZ news feed.
//!
//! Uses `ISteamNews/GetNewsForApp` (public, no key) for app 221100, which
//! mirrors the official DayZ announcements.

use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::error::{Error, Result};

pub const DAYZ_NEWS_URL: &str =
    "https://community.steam-api.com/ISteamNews/GetNewsForApp/v2/?appid=221100&count=12&maxlength=900&format=json";

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct NewsItem {
    pub id: String,
    pub title: String,
    pub url: String,
    pub author: String,
    pub date: u64,
    pub contents: String,
    pub feed_label: String,
}

#[derive(Clone, Debug)]
pub struct NewsClient {
    pub url: String,
    pub timeout: Duration,
}

impl Default for NewsClient {
    fn default() -> Self {
        Self {
            url: DAYZ_NEWS_URL.to_string(),
            timeout: Duration::from_secs(15),
        }
    }
}

impl NewsClient {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn fetch(&self) -> Result<Vec<NewsItem>> {
        let agent = ureq::AgentBuilder::new().timeout(self.timeout).build();
        let text = agent
            .get(&self.url)
            .set("User-Agent", "dayz-launcher-rust/0.1")
            .call()
            .map_err(|e| Error::Http(format!("Steam news: {e}")))?
            .into_string()
            .map_err(|e| Error::Http(format!("Steam news body: {e}")))?;
        parse_news(&text)
    }
}

pub fn parse_news(json: &str) -> Result<Vec<NewsItem>> {
    let root: Value = serde_json::from_str(json)?;
    let items = root
        .get("appnews")
        .and_then(|a| a.get("newsitems"))
        .and_then(Value::as_array)
        .ok_or_else(|| Error::protocol("news response has no newsitems"))?;
    let mut out = Vec::with_capacity(items.len());
    for item in items {
        let contents = item
            .get("contents")
            .and_then(Value::as_str)
            .map(strip_bbcode)
            .unwrap_or_default();
        out.push(NewsItem {
            id: item
                .get("gid")
                .and_then(value_as_string)
                .unwrap_or_default(),
            title: item
                .get("title")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string(),
            url: item
                .get("url")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string(),
            author: item
                .get("author")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string(),
            date: item
                .get("date")
                .and_then(|d| d.as_u64().or_else(|| d.as_str()?.parse().ok()))
                .unwrap_or(0),
            contents,
            feed_label: item
                .get("feedlabel")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string(),
        });
    }
    out.sort_by_key(|a| std::cmp::Reverse(a.date));
    Ok(out)
}

fn value_as_string(value: &Value) -> Option<String> {
    if let Some(text) = value.as_str() {
        return Some(text.to_string());
    }
    value.as_u64().map(|n| n.to_string())
}

/// Removes Steam BBCode and decodes the handful of HTML entities the feed uses.
pub fn strip_bbcode(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let chars: Vec<char> = input.chars().collect();
    let mut i = 0;
    let mut skipping_image = false;

    while i < chars.len() {
        if chars[i] == '[' {
            let mut end = i + 1;
            while end < chars.len() && chars[end] != ']' {
                end += 1;
            }
            if end < chars.len() {
                let tag: String = chars[i + 1..end].iter().collect();
                let lower = tag.to_ascii_lowercase();
                if lower.starts_with("img") {
                    skipping_image = true;
                } else if lower == "/img" {
                    skipping_image = false;
                } else if lower.starts_with("url") {
                    if let Some(url) = tag.split_once('=').map(|(_, url)| url.trim()) {
                        if !skipping_image && !url.is_empty() {
                            // `[url=...]text[/url]` keeps the text; if the tag
                            // carries the URL we simply drop the tag.
                        }
                    }
                }
                i = end + 1;
                continue;
            }
        }
        if !skipping_image {
            out.push(chars[i]);
        }
        i += 1;
    }

    decode_entities(&out)
        .replace("\r\n", "\n")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn decode_entities(input: &str) -> String {
    input
        .replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&apos;", "'")
        .replace("&nbsp;", " ")
}

#[cfg(test)]
mod tests {
    use super::*;

    const NEWS: &str = r#"{
      "appnews": {
        "appid": 221100,
        "newsitems": [
          {
            "gid": "123456789",
            "title": "DayZ Update 1.30",
            "url": "https://store.steampowered.com/news/app/221100/view/123",
            "is_external_url": true,
            "author": "Bohemia Interactive",
            "contents": "[img]https://example.invalid/x.jpg[/img][b]Survivors![/b] Winter is here &amp; the frostline is moving.[url=https://dayz.com]Read more[/url]",
            "feedlabel": "Community Announcements",
            "date": 1765000000,
            "feedname": "steam_community_announcements",
            "feed_type": 1,
            "appid": 221100
          },
          {
            "gid": 42,
            "title": "Older post",
            "contents": "Plain",
            "date": 1764000000,
            "url": "https://example.invalid/old"
          }
        ]
      }
    }"#;

    #[test]
    fn parses_and_sorts_news() {
        let items = parse_news(NEWS).unwrap();
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].title, "DayZ Update 1.30");
        assert_eq!(items[0].author, "Bohemia Interactive");
        assert!(items[0].contents.contains("Survivors!"));
        assert!(items[0].contents.contains("& the frostline"));
        assert!(!items[0].contents.contains("[img]"));
        assert!(!items[0].contents.contains("https://example.invalid"));
        assert!(items[0].contents.contains("Read more"));
        assert_eq!(items[1].id, "42");
    }

    #[test]
    fn strips_tags_and_whitespace() {
        assert_eq!(
            strip_bbcode("[h1]Hello[/h1]\n\n  world  "),
            "Hello world"
        );
    }
}
