//! DayZ's `A2S_RULES` payload.
//!
//! DayZ does not advertise its mod list in `A2S_INFO`; it ships a binary blob
//! split over the rules key/value pairs. Keys that are exactly two bytes long
//! are little endian fragments indexes; sorting them and concatenating the
//! values yields the blob. Two byte escape sequences protect `0x00`, `0xFF`
//! and `0x01` inside the payload.
//!
//! Layout (little endian):
//! ```text
//! u8  format_version (usually 0)
//! u8  unknown
//! u8  dlc_count
//! u8  unknown
//! u32 dlc_app_ids[dlc_count]
//! u8  mod_count
//! mod {
//!     u32 hash
//!     u8  workshop_id_len      // low nibble = number of following bytes
//!     u8  workshop_id[..]
//!     u8  name_len
//!     u8  name[..]             // UTF-8
//! }
//! u8  signature_count
//! signature { u8 len, u8 data[..] }
//! ```
//! The remaining (text) rules carry `island`, `requiredVersion`, `timeLeft`, ...

use std::collections::BTreeMap;

use crate::a2s::{self, RulesPacket};
use crate::error::{Error, Result};

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DayzMod {
    pub hash: u32,
    pub workshop_id: u64,
    pub name: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ServerRules {
    pub mods: Vec<DayzMod>,
    pub dlcs: Vec<u32>,
    pub signatures: Vec<String>,
    pub island: String,
    pub required_version: String,
    pub required_build: String,
    pub platform: String,
    pub language: i32,
    pub dedicated: bool,
    pub allowed_build: bool,
    /// Seconds until the next scheduled restart, as reported by the server.
    pub time_left: i64,
    pub extra: BTreeMap<String, String>,
}

impl ServerRules {
    pub fn mod_ids(&self) -> Vec<u64> {
        self.mods
            .iter()
            .map(|m| m.workshop_id)
            .filter(|id| *id > 0)
            .collect()
    }

    pub fn mod_names(&self) -> Vec<(u64, String)> {
        self.mods
            .iter()
            .map(|m| (m.workshop_id, m.name.clone()))
            .collect()
    }
}

/// A decoded `A2S_RULES` reply: either a challenge request or the rule set.
#[derive(Debug, Clone)]
pub enum RulesReply {
    Challenge(u32),
    Rules(Box<ServerRules>),
}

/// Decode a full rules response packet (handles the challenge reply).
pub fn decode_packet(packet: &[u8]) -> Result<RulesReply> {
    match a2s::parse_rules(packet)? {
        RulesPacket::Challenge(challenge) => Ok(RulesReply::Challenge(challenge)),
        RulesPacket::Rules(pairs) => Ok(RulesReply::Rules(Box::new(decode(&pairs)?))),
    }
}

pub fn decode(pairs: &[(Vec<u8>, Vec<u8>)]) -> Result<ServerRules> {
    let mut plain: BTreeMap<String, String> = BTreeMap::new();
    let mut chunks: Vec<(u16, &[u8])> = Vec::new();

    for (key, value) in pairs {
        if key.len() == 2 {
            chunks.push((u16::from_le_bytes([key[0], key[1]]), value.as_slice()));
        } else {
            let key = String::from_utf8_lossy(key).to_string();
            let value = String::from_utf8_lossy(value).to_string();
            plain.insert(key, value);
        }
    }
    chunks.sort_by_key(|(index, _)| *index);
    let mut blob = Vec::new();
    for (_, chunk) in chunks {
        blob.extend_from_slice(chunk);
    }
    unescape(&mut blob);

    let mut rules = ServerRules::default();
    if blob.is_empty() {
        // A rules response without the binary blob still carries useful text.
        rules.island = plain.get("island").cloned().unwrap_or_default();
        rules.required_version = plain.get("requiredVersion").cloned().unwrap_or_default();
        rules.required_build = plain.get("requiredBuild").cloned().unwrap_or_default();
        rules.platform = plain.get("platform").cloned().unwrap_or_default();
        rules.language = plain
            .get("language")
            .and_then(|v| v.parse().ok())
            .unwrap_or(0);
        rules.time_left = plain
            .get("timeLeft")
            .and_then(|v| v.parse().ok())
            .unwrap_or(0);
        rules.dedicated = plain.get("dedicated").map(|v| v == "1").unwrap_or(false);
        rules.extra = plain;
        return Ok(rules);
    }

    let mut reader = Cursor::new(&blob);
    let _format = reader.u8()?;
    let _unknown = reader.u8()?;
    let dlc_count = reader.u8()? as usize;
    let _unknown3 = reader.u8()?;
    let mut dlcs = Vec::new();
    for _ in 0..dlc_count.min(64) {
        dlcs.push(reader.u32()?);
    }

    let mod_count = reader.u8()? as usize;
    let mut mods = Vec::new();
    for _ in 0..mod_count {
        let hash = reader.u32()?;
        let id_len = reader.u8()?;
        let id_bytes = (id_len & 0x0F) as usize;
        if id_bytes > 8 {
            return Err(Error::protocol("mod workshop id is too long"));
        }
        let mut workshop_id = 0u64;
        for i in 0..id_bytes {
            workshop_id |= (reader.u8()? as u64) << (8 * i);
        }
        let name_len = reader.u8()? as usize;
        let name_bytes = reader.take(name_len)?;
        let name = String::from_utf8_lossy(name_bytes).trim().to_string();
        mods.push(DayzMod {
            hash,
            workshop_id,
            name,
        });
    }

    let signature_count = reader.u8()? as usize;
    let mut signatures = Vec::new();
    for _ in 0..signature_count {
        let len = reader.u8()? as usize;
        let bytes = reader.take(len)?;
        signatures.push(String::from_utf8_lossy(bytes).trim().to_string());
    }

    rules.mods = mods;
    rules.dlcs = dlcs;
    rules.signatures = signatures;
    rules.island = plain.get("island").cloned().unwrap_or_default();
    rules.required_version = plain.get("requiredVersion").cloned().unwrap_or_default();
    rules.required_build = plain.get("requiredBuild").cloned().unwrap_or_default();
    rules.platform = plain.get("platform").cloned().unwrap_or_default();
    rules.language = plain
        .get("language")
        .and_then(|v| v.parse().ok())
        .unwrap_or(0);
    rules.dedicated = plain.get("dedicated").map(|v| v == "1").unwrap_or(false);
    rules.allowed_build = plain.get("allowedBuild").map(|v| v == "1").unwrap_or(true);
    rules.time_left = plain
        .get("timeLeft")
        .and_then(|v| v.parse().ok())
        .unwrap_or(0);
    rules.extra = plain;
    Ok(rules)
}

fn unescape(blob: &mut Vec<u8>) {
    let mut out = Vec::with_capacity(blob.len());
    let mut i = 0;
    while i < blob.len() {
        if blob[i] == 0x01 && i + 1 < blob.len() {
            match blob[i + 1] {
                0x02 => {
                    out.push(0x00);
                    i += 2;
                    continue;
                }
                0x03 => {
                    out.push(0xFF);
                    i += 2;
                    continue;
                }
                0x01 => {
                    out.push(0x01);
                    i += 2;
                    continue;
                }
                _ => {}
            }
        }
        out.push(blob[i]);
        i += 1;
    }
    *blob = out;
}

struct Cursor<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> Cursor<'a> {
    fn new(data: &'a [u8]) -> Self {
        Self { data, pos: 0 }
    }

    fn u8(&mut self) -> Result<u8> {
        if self.pos >= self.data.len() {
            return Err(Error::protocol("DayZ rules blob ended unexpectedly"));
        }
        let value = self.data[self.pos];
        self.pos += 1;
        Ok(value)
    }

    fn u32(&mut self) -> Result<u32> {
        let bytes = self.take(4)?;
        Ok(u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
    }

    fn take(&mut self, n: usize) -> Result<&'a [u8]> {
        if self.pos + n > self.data.len() {
            return Err(Error::protocol("DayZ rules blob ended unexpectedly"));
        }
        let slice = &self.data[self.pos..self.pos + n];
        self.pos += n;
        Ok(slice)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn build_blob() -> Vec<u8> {
        let mut blob = Vec::new();
        blob.push(0); // format
        blob.push(0); // unknown
        blob.push(1); // dlc count
        blob.push(0); // unknown
        blob.extend_from_slice(&4u32.to_le_bytes()); // Livonia
        blob.push(2); // mod count
        for (hash, id, name) in [
            (0xDEAD_BEEFu32, 1559212036u64, "CF"),
            (0x0BAD_F00Du32, 1564026768u64, "DayZ-Expansion-Core"),
        ] {
            blob.extend_from_slice(&hash.to_le_bytes());
            blob.push(4); // 4 bytes id
            blob.extend_from_slice(&id.to_le_bytes()[..4]);
            blob.push(name.len() as u8);
            blob.extend_from_slice(name.as_bytes());
        }
        blob.push(1); // signature count
        blob.push(8);
        blob.extend_from_slice(b"CF.bikey");
        blob
    }

    #[test]
    fn decodes_mods_and_dlcs() {
        let blob = build_blob();
        // Split the blob into two 2-byte keyed chunks to exercise reassembly.
        let split = blob.len() / 2;
        let pairs = vec![
            (vec![2, 2], blob[split..].to_vec()),
            (vec![1, 1], blob[..split].to_vec()),
            (b"island".to_vec(), b"chernarusplus".to_vec()),
            (b"requiredVersion".to_vec(), b"1.30.164289".to_vec()),
            (b"timeLeft".to_vec(), b"3600".to_vec()),
            (b"dedicated".to_vec(), b"1".to_vec()),
        ];
        let rules = decode(&pairs).unwrap();
        assert_eq!(rules.mods.len(), 2);
        assert_eq!(rules.mods[0].workshop_id, 1559212036);
        assert_eq!(rules.mods[0].name, "CF");
        assert_eq!(rules.mods[1].name, "DayZ-Expansion-Core");
        assert_eq!(rules.dlcs, vec![4]);
        assert_eq!(rules.signatures, vec!["CF.bikey"]);
        assert_eq!(rules.island, "chernarusplus");
        assert_eq!(rules.required_version, "1.30.164289");
        assert_eq!(rules.time_left, 3600);
        assert_eq!(rules.mod_ids(), vec![1559212036, 1564026768]);
    }

    #[test]
    fn handles_binary_escapes() {
        let mut blob = vec![0u8, 0, 0, 0];
        blob.extend_from_slice(&[0x01, 0x02, 0x01, 0x03, 0x01, 0x01]);
        let mut escaped = Vec::new();
        escaped.push(0);
        escaped.push(0);
        escaped.push(0);
        escaped.push(0);
        escaped.extend_from_slice(&[0x01, 0x03]);
        let pairs = vec![(vec![0, 0], escaped)];
        let _ = decode(&pairs);
        // Direct unescape check.
        let mut raw = vec![0x01, 0x02, 0x01, 0x03, 0x01, 0x01];
        unescape(&mut raw);
        assert_eq!(raw, vec![0x00, 0xFF, 0x01]);
    }

    #[test]
    fn text_only_rules_are_accepted() {
        let pairs = vec![
            (b"island".to_vec(), b"enoch".to_vec()),
            (b"requiredVersion".to_vec(), b"1.29".to_vec()),
        ];
        let rules = decode(&pairs).unwrap();
        assert_eq!(rules.island, "enoch");
        assert!(rules.mods.is_empty());
    }
}
