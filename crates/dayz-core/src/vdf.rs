//! Minimal Valve KeyValues (VDF) reader.
//!
//! Steam stores its library list (`libraryfolders.vdf`) and installed app
//! metadata (`appmanifest_221100.acf`) in this format. The parser is
//! deliberately small, forgiving and dependency free.

use std::collections::BTreeMap;

use crate::error::{Error, Result};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Vdf {
    Str(String),
    Map(BTreeMap<String, Vdf>),
}

impl Vdf {
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Vdf::Str(s) => Some(s),
            Vdf::Map(_) => None,
        }
    }

    pub fn as_map(&self) -> Option<&BTreeMap<String, Vdf>> {
        match self {
            Vdf::Map(m) => Some(m),
            Vdf::Str(_) => None,
        }
    }

    pub fn get(&self, key: &str) -> Option<&Vdf> {
        let map = self.as_map()?;
        if let Some(value) = map.get(key) {
            return Some(value);
        }
        // KeyValues keys are case insensitive in Valve's own tools
        // (`LibraryFolders` vs `libraryfolders` both appear in the wild).
        map.iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(key))
            .map(|(_, value)| value)
    }

    pub fn get_str(&self, key: &str) -> Option<&str> {
        self.get(key)?.as_str()
    }

    pub fn get_map(&self, key: &str) -> Option<&BTreeMap<String, Vdf>> {
        self.get(key)?.as_map()
    }
}

enum Token {
    Open,
    Close,
    Text(String),
}

pub fn parse(text: &str) -> Result<Vdf> {
    let mut parser = Parser {
        bytes: text.as_bytes(),
        pos: 0,
    };
    // Skip a UTF-8 BOM if present.
    if parser.bytes.starts_with(&[0xEF, 0xBB, 0xBF]) {
        parser.pos = 3;
    }
    let map = parser.parse_map(false)?;
    Ok(Vdf::Map(map))
}

struct Parser<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> Parser<'a> {
    fn parse_map(&mut self, expect_close: bool) -> Result<BTreeMap<String, Vdf>> {
        let mut map = BTreeMap::new();
        loop {
            match self.next_token()? {
                None => {
                    if expect_close {
                        return Err(Error::protocol("VDF: unexpected end of file"));
                    }
                    return Ok(map);
                }
                Some(Token::Close) => {
                    if expect_close {
                        return Ok(map);
                    }
                    return Err(Error::protocol("VDF: unexpected '}'"));
                }
                Some(Token::Open) => return Err(Error::protocol("VDF: unexpected '{'")),
                Some(Token::Text(key)) => match self.next_token()? {
                    Some(Token::Text(value)) => {
                        map.insert(key, Vdf::Str(value));
                    }
                    Some(Token::Open) => {
                        let nested = self.parse_map(true)?;
                        map.insert(key, Vdf::Map(nested));
                    }
                    Some(Token::Close) => {
                        return Err(Error::protocol(format!(
                            "VDF: key '{key}' has no value"
                        )))
                    }
                    None => {
                        return Err(Error::protocol(format!(
                            "VDF: key '{key}' has no value"
                        )))
                    }
                },
            }
        }
    }

    fn next_token(&mut self) -> Result<Option<Token>> {
        self.skip_trivia();
        if self.pos >= self.bytes.len() {
            return Ok(None);
        }
        let b = self.bytes[self.pos];
        match b {
            b'{' => {
                self.pos += 1;
                Ok(Some(Token::Open))
            }
            b'}' => {
                self.pos += 1;
                Ok(Some(Token::Close))
            }
            b'"' => {
                self.pos += 1;
                Ok(Some(Token::Text(self.read_quoted()?)))
            }
            _ => Ok(Some(Token::Text(self.read_bare()))),
        }
    }

    fn skip_trivia(&mut self) {
        loop {
            while self.pos < self.bytes.len() && self.bytes[self.pos].is_ascii_whitespace() {
                self.pos += 1;
            }
            if self.pos + 1 < self.bytes.len()
                && self.bytes[self.pos] == b'/'
                && self.bytes[self.pos + 1] == b'/'
            {
                while self.pos < self.bytes.len() && self.bytes[self.pos] != b'\n' {
                    self.pos += 1;
                }
                continue;
            }
            break;
        }
    }

    fn read_quoted(&mut self) -> Result<String> {
        let mut out = String::new();
        while self.pos < self.bytes.len() {
            let b = self.bytes[self.pos];
            self.pos += 1;
            match b {
                b'"' => return Ok(out),
                b'\\' => {
                    if self.pos >= self.bytes.len() {
                        break;
                    }
                    let esc = self.bytes[self.pos];
                    self.pos += 1;
                    match esc {
                        b'\\' => out.push('\\'),
                        b'"' => out.push('"'),
                        b'n' => out.push('\n'),
                        b't' => out.push('\t'),
                        other => {
                            // Unknown escape: keep the character, drop the backslash.
                            out.push(other as char);
                        }
                    }
                }
                _ => {
                    // VDF files are UTF-8; decode multi-byte characters properly.
                    if b < 0x80 {
                        out.push(b as char);
                    } else {
                        let start = self.pos - 1;
                        let width = utf8_width(b);
                        let end = (start + width).min(self.bytes.len());
                        out.push_str(&String::from_utf8_lossy(&self.bytes[start..end]));
                        self.pos = end;
                    }
                }
            }
        }
        Err(Error::protocol("VDF: unterminated string"))
    }

    fn read_bare(&mut self) -> String {
        let start = self.pos;
        while self.pos < self.bytes.len() {
            let b = self.bytes[self.pos];
            if b.is_ascii_whitespace() || b == b'{' || b == b'}' || b == b'"' {
                break;
            }
            self.pos += 1;
        }
        String::from_utf8_lossy(&self.bytes[start..self.pos]).to_string()
    }
}

fn utf8_width(first: u8) -> usize {
    match first {
        0x00..=0x7F => 1,
        0xC0..=0xDF => 2,
        0xE0..=0xEF => 3,
        _ => 4,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LIBRARY_FOLDERS: &str = r#"
"libraryfolders"
{
	"0"
	{
		"path"		"C:\\Program Files (x86)\\Steam"
		"label"		""
		"contentid"		"1234567890"
		"totalsize"		"0"
		"update_clean_bytes_tally"		"123456"
		"time_last_update_corruption"		"0"
		"apps"
		{
			"228980"		"123456"
			"221100"		"52345678901"
		}
	}
	"1"
	{
		"path"		"D:\\SteamLibrary"
		"apps"
		{
			"221100"		"0"
		}
	}
}
"#;

    const APP_MANIFEST: &str = r#"
"AppState"
{
	"appid"		"221100"
	"Universe"		"1"
	"name"		"DayZ"
	"StateFlags"		"4"
	"installdir"		"DayZ"
	"LastUpdated"		"1700000000"
	"SizeOnDisk"		"52345678901"
	"buildid"		"16442330"
	"LastPlayed"		"1700000100"
}
"#;

    #[test]
    fn parses_library_folders() {
        let root = parse(LIBRARY_FOLDERS).unwrap();
        let folders = root.get_map("libraryfolders").unwrap();
        assert_eq!(folders.len(), 2);
        let first = root.get("libraryfolders").unwrap().get("0").unwrap();
        assert_eq!(
            first.get_str("path").unwrap(),
            r"C:\Program Files (x86)\Steam"
        );
        assert_eq!(
            first
                .get("apps")
                .unwrap()
                .get_str("221100")
                .unwrap(),
            "52345678901"
        );
    }

    #[test]
    fn parses_app_manifest() {
        let root = parse(APP_MANIFEST).unwrap();
        let state = root.get("AppState").unwrap();
        assert_eq!(state.get_str("appid").unwrap(), "221100");
        assert_eq!(state.get_str("installdir").unwrap(), "DayZ");
        assert_eq!(state.get_str("buildid").unwrap(), "16442330");
    }

    #[test]
    fn tolerates_comments_and_unquoted_values() {
        let doc = r#"
        // comment
        "AppState"
        {
            appid 221100
            "name" "DayZ" // trailing comment
        }
        "#;
        let root = parse(doc).unwrap();
        assert_eq!(root.get("AppState").unwrap().get_str("appid"), Some("221100"));
    }

    #[test]
    fn rejects_unbalanced_documents() {
        assert!(parse("\"a\" { \"b\" \"c\"").is_err());
        assert!(parse("\"a\" { } }").is_err());
    }
}
