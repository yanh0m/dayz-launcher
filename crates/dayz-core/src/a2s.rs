//! Valve A2S (Source server query) packet layer.
//!
//! Implemented from the public protocol description:
//! <https://developer.valvesoftware.com/wiki/Server_queries>
//!
//! DayZ servers answer `A2S_INFO`, `A2S_RULES` and `A2S_PLAYER` on their
//! Steam query port (by convention game port + 24714, e.g. 2302 -> 27016,
//! unless the server sets `steamQueryPort` explicitly).

use crate::error::{Error, Result};

pub const HEADER_SIMPLE: u8 = 0xFF;
pub const HEADER_SPLIT: [u8; 4] = [0xFE, 0xFF, 0xFF, 0xFF];

pub const A2S_INFO: u8 = 0x54;
pub const A2S_PLAYER: u8 = 0x55;
pub const A2S_RULES: u8 = 0x56;

pub const S2C_CHALLENGE: u8 = 0x41;
pub const S2A_INFO_SOURCE: u8 = 0x49;
pub const S2A_INFO_GOLDSRC: u8 = 0x6D;
pub const S2A_RULES: u8 = 0x45;
pub const S2A_PLAYER: u8 = 0x44;

/// `-1` challenge used for the first rules/player request.
pub const CHALLENGE_NONE: u32 = 0xFFFF_FFFF;

pub fn info_request(challenge: Option<u32>) -> Vec<u8> {
    let mut packet = Vec::with_capacity(32);
    packet.extend_from_slice(&[0xFF, 0xFF, 0xFF, 0xFF, A2S_INFO]);
    packet.extend_from_slice(b"Source Engine Query\0");
    if let Some(challenge) = challenge {
        packet.extend_from_slice(&challenge.to_le_bytes());
    }
    packet
}

pub fn rules_request(challenge: Option<u32>) -> Vec<u8> {
    let mut packet = Vec::with_capacity(9);
    packet.extend_from_slice(&[0xFF, 0xFF, 0xFF, 0xFF, A2S_RULES]);
    packet.extend_from_slice(&challenge.unwrap_or(CHALLENGE_NONE).to_le_bytes());
    packet
}

pub fn players_request(challenge: Option<u32>) -> Vec<u8> {
    let mut packet = Vec::with_capacity(9);
    packet.extend_from_slice(&[0xFF, 0xFF, 0xFF, 0xFF, A2S_PLAYER]);
    packet.extend_from_slice(&challenge.unwrap_or(CHALLENGE_NONE).to_le_bytes());
    packet
}

pub fn is_split(packet: &[u8]) -> bool {
    packet.len() >= 4 && packet[..4] == HEADER_SPLIT
}

/// Reassembles `0xFFFFFFFE` multi packet responses.
///
/// Layout: header(4) | id(i32) | total(u8) | number(u8) | size(u16) | payload.
/// Compressed split packets (id with the high bit set) are rejected: DayZ
/// server info/rules fit in a handful of plain fragments.
#[derive(Debug, Default)]
pub struct SplitAssembler {
    id: i32,
    total: usize,
    parts: Vec<Option<Vec<u8>>>,
    received: usize,
}

impl SplitAssembler {
    pub fn reset(&mut self) {
        self.id = 0;
        self.total = 0;
        self.parts.clear();
        self.received = 0;
    }

    /// Feed one split packet. Returns the complete payload once every
    /// fragment has arrived.
    pub fn accept(&mut self, packet: &[u8]) -> Result<Option<Vec<u8>>> {
        if packet.len() < 12 || !is_split(packet) {
            return Err(Error::protocol("not a split packet"));
        }
        let id = i32::from_le_bytes([packet[4], packet[5], packet[6], packet[7]]);
        if id < 0 {
            return Err(Error::protocol(
                "compressed split packets are not supported",
            ));
        }
        let total = packet[8] as usize;
        let number = packet[9] as usize;
        if total == 0 || number >= total {
            return Err(Error::protocol("invalid split packet numbering"));
        }
        if self.id != id || self.total != total {
            self.reset();
            self.id = id;
            self.total = total;
            self.parts = vec![None; total];
        }
        if self.parts[number].is_none() {
            self.received += 1;
        }
        self.parts[number] = Some(packet[12..].to_vec());
        if self.received == self.total {
            let mut out = Vec::new();
            for part in self.parts.iter() {
                if let Some(data) = part {
                    out.extend_from_slice(data);
                }
            }
            self.reset();
            return Ok(Some(out));
        }
        Ok(None)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Info {
    pub protocol: u8,
    pub name: String,
    pub map: String,
    pub folder: String,
    pub game: String,
    pub app_id: u16,
    pub players: u8,
    pub max_players: u8,
    pub bots: u8,
    pub server_type: char,
    pub environment: char,
    pub password: bool,
    pub vac: bool,
    pub port: Option<u16>,
    pub steam_id: Option<u64>,
    pub keywords: Option<String>,
    pub game_id: Option<u64>,
    /// Some servers append a human readable game version at the end.
    pub version_hint: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InfoPacket {
    Challenge(u32),
    Info(Info),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RulesPacket {
    Challenge(u32),
    Rules(Vec<(Vec<u8>, Vec<u8>)>),
}

fn packet_type(packet: &[u8]) -> Result<(u8, &[u8])> {
    if packet.len() < 5 {
        return Err(Error::protocol("packet too short"));
    }
    if packet[..4] != [0xFF, 0xFF, 0xFF, 0xFF] {
        return Err(Error::protocol("missing 0xFFFFFFFF header"));
    }
    Ok((packet[4], &packet[5..]))
}

pub fn parse_info(packet: &[u8]) -> Result<InfoPacket> {
    let (kind, body) = packet_type(packet)?;
    match kind {
        S2C_CHALLENGE => {
            let mut reader = ByteReader::new(body);
            Ok(InfoPacket::Challenge(reader.u32()?))
        }
        S2A_INFO_SOURCE => Ok(InfoPacket::Info(parse_source_info(body)?)),
        S2A_INFO_GOLDSRC => Err(Error::protocol("GoldSrc servers are not supported")),
        other => Err(Error::protocol(format!(
            "unexpected A2S_INFO response type 0x{other:02X}"
        ))),
    }
}

fn parse_source_info(body: &[u8]) -> Result<Info> {
    let mut reader = ByteReader::new(body);
    let protocol = reader.u8()?;
    let name = reader.cstr()?;
    let map = reader.cstr()?;
    let folder = reader.cstr()?;
    let game = reader.cstr()?;
    let app_id = reader.u16()?;
    let players = reader.u8()?;
    let max_players = reader.u8()?;
    let bots = reader.u8()?;
    let server_type = reader.uchar()? as char;
    let environment = reader.uchar()? as char;
    let password = reader.u8()? != 0;
    let vac = reader.u8()? != 0;

    let mut info = Info {
        protocol,
        name,
        map,
        folder,
        game,
        app_id,
        players,
        max_players,
        bots,
        server_type,
        environment,
        password,
        vac,
        port: None,
        steam_id: None,
        keywords: None,
        game_id: None,
        version_hint: None,
    };

    if reader.remaining() == 0 {
        return Ok(info);
    }
    let extra = reader.u8()?;
    if extra & 0x80 != 0 {
        info.port = Some(reader.u16()?);
    }
    if extra & 0x10 != 0 {
        info.steam_id = Some(reader.u64()?);
    }
    if extra & 0x40 != 0 {
        let _spectator_port = reader.u16()?;
        let _spectator_name = reader.cstr()?;
    }
    if extra & 0x20 != 0 {
        info.keywords = Some(reader.cstr()?);
    }
    if extra & 0x01 != 0 {
        info.game_id = Some(reader.u64()?);
    }
    // Non standard trailing version string (used by several games).
    if reader.remaining() >= 2 {
        if let Ok(text) = reader.cstr() {
            if !text.is_empty()
                && text.len() < 64
                && text.chars().all(|c| c.is_ascii_graphic() || c == ' ')
            {
                info.version_hint = Some(text);
            }
        }
    }
    Ok(info)
}

pub fn parse_rules(packet: &[u8]) -> Result<RulesPacket> {
    let (kind, body) = packet_type(packet)?;
    match kind {
        S2C_CHALLENGE => {
            let mut reader = ByteReader::new(body);
            Ok(RulesPacket::Challenge(reader.u32()?))
        }
        S2A_RULES => {
            let mut reader = ByteReader::new(body);
            let count = reader.u16()? as usize;
            let mut rules = Vec::new();
            for _ in 0..count {
                let key = reader.cstr_bytes()?;
                let value = reader.cstr_bytes()?;
                rules.push((key, value));
            }
            Ok(RulesPacket::Rules(rules))
        }
        other => Err(Error::protocol(format!(
            "unexpected A2S_RULES response type 0x{other:02X}"
        ))),
    }
}

/// Parses `A2S_PLAYER` and returns the reported count without names.
/// DayZ sends blank names but a correct slot count.
pub fn parse_player_count(packet: &[u8]) -> Result<Option<u8>> {
    let (kind, body) = packet_type(packet)?;
    if kind == S2C_CHALLENGE {
        return Ok(None);
    }
    if kind != S2A_PLAYER {
        return Err(Error::protocol("unexpected A2S_PLAYER response"));
    }
    if body.is_empty() {
        return Err(Error::protocol("empty A2S_PLAYER response"));
    }
    Ok(Some(body[0]))
}

#[derive(Debug)]
pub struct ByteReader<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> ByteReader<'a> {
    pub fn new(data: &'a [u8]) -> Self {
        Self { data, pos: 0 }
    }

    pub fn remaining(&self) -> usize {
        self.data.len().saturating_sub(self.pos)
    }

    fn need(&self, n: usize) -> Result<()> {
        if self.remaining() < n {
            Err(Error::protocol(format!(
                "unexpected end of packet: need {n} bytes, have {}",
                self.remaining()
            )))
        } else {
            Ok(())
        }
    }

    pub fn u8(&mut self) -> Result<u8> {
        self.need(1)?;
        let value = self.data[self.pos];
        self.pos += 1;
        Ok(value)
    }

    pub fn uchar(&mut self) -> Result<u8> {
        self.u8()
    }

    pub fn u16(&mut self) -> Result<u16> {
        self.need(2)?;
        let value = u16::from_le_bytes([self.data[self.pos], self.data[self.pos + 1]]);
        self.pos += 2;
        Ok(value)
    }

    pub fn u32(&mut self) -> Result<u32> {
        self.need(4)?;
        let mut bytes = [0u8; 4];
        bytes.copy_from_slice(&self.data[self.pos..self.pos + 4]);
        self.pos += 4;
        Ok(u32::from_le_bytes(bytes))
    }

    pub fn u64(&mut self) -> Result<u64> {
        self.need(8)?;
        let mut bytes = [0u8; 8];
        bytes.copy_from_slice(&self.data[self.pos..self.pos + 8]);
        self.pos += 8;
        Ok(u64::from_le_bytes(bytes))
    }

    pub fn cstr_bytes(&mut self) -> Result<Vec<u8>> {
        let start = self.pos;
        while self.pos < self.data.len() && self.data[self.pos] != 0 {
            self.pos += 1;
        }
        if self.pos >= self.data.len() {
            return Err(Error::protocol("unterminated string in packet"));
        }
        let value = self.data[start..self.pos].to_vec();
        self.pos += 1;
        Ok(value)
    }

    pub fn cstr(&mut self) -> Result<String> {
        let bytes = self.cstr_bytes()?;
        Ok(String::from_utf8_lossy(&bytes).to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn push_str(out: &mut Vec<u8>, value: &str) {
        out.extend_from_slice(value.as_bytes());
        out.push(0);
    }

    fn sample_info() -> Vec<u8> {
        let mut p = vec![0xFF, 0xFF, 0xFF, 0xFF, S2A_INFO_SOURCE];
        p.push(17); // protocol
        push_str(&mut p, "DayZ US - NY 6053 (1st Person Only)");
        push_str(&mut p, "chernarusplus");
        push_str(&mut p, "dayz");
        push_str(&mut p, "DayZ");
        p.extend_from_slice(&24524u16.to_le_bytes());
        p.push(42);
        p.push(60);
        p.push(0);
        p.push(b'd');
        p.push(b'w');
        p.push(1); // password
        p.push(1); // vac
        p.push(0xA1); // port + keywords + gameid
        p.extend_from_slice(&27016u16.to_le_bytes());
        push_str(
            &mut p,
            "battleye,no3rd,external,privHive,shardABC123,lqs0,etm4.000000,entm5.000000,mod,isDLC4,09:32",
        );
        p.extend_from_slice(&221100u64.to_le_bytes());
        p
    }

    #[test]
    fn builds_info_request() {
        assert_eq!(
            info_request(None),
            b"\xFF\xFF\xFF\xFFTSource Engine Query\0"
        );
        let with_challenge = info_request(Some(0x11223344));
        assert_eq!(with_challenge.len(), 29);
        assert_eq!(&with_challenge[25..], &[0x44, 0x33, 0x22, 0x11]);
    }

    #[test]
    fn parses_info_response() {
        let InfoPacket::Info(info) = parse_info(&sample_info()).unwrap() else {
            panic!("expected info");
        };
        assert_eq!(info.name, "DayZ US - NY 6053 (1st Person Only)");
        assert_eq!(info.map, "chernarusplus");
        assert_eq!(info.app_id, 24524); // 221100 truncated to the A2S u16 game id
        assert_eq!(info.players, 42);
        assert_eq!(info.max_players, 60);
        assert!(info.password);
        assert_eq!(info.port, Some(27016));
        assert_eq!(info.game_id, Some(221100));
        assert!(info.keywords.as_deref().unwrap().contains("privHive"));
    }

    #[test]
    fn parses_challenge() {
        let packet = [0xFF, 0xFF, 0xFF, 0xFF, S2C_CHALLENGE, 0x6A, 0x81, 0x08, 0x6C];
        assert_eq!(
            parse_info(&packet).unwrap(),
            InfoPacket::Challenge(0x6C08_816A)
        );
    }

    #[test]
    fn parses_rules_and_binary_keys() {
        let mut p = vec![0xFF, 0xFF, 0xFF, 0xFF, S2A_RULES];
        p.extend_from_slice(&2u16.to_le_bytes());
        // Keys are NUL terminated C strings, so a two byte chunk key can never
        // contain 0x00; DayZ uses arbitrary non zero bytes ordered by their
        // little endian value.
        p.extend_from_slice(b"\x01\x02");
        p.push(0);
        p.extend_from_slice(b"\x03\x04");
        p.push(0);
        push_str(&mut p, "island");
        push_str(&mut p, "chernarusplus");
        let RulesPacket::Rules(rules) = parse_rules(&p).unwrap() else {
            panic!("expected rules");
        };
        assert_eq!(rules.len(), 2);
        assert_eq!(rules[0].0, b"\x01\x02".to_vec());
        assert_eq!(rules[0].1, b"\x03\x04".to_vec());
        assert_eq!(rules[1].1, b"chernarusplus");
    }

    #[test]
    fn reassembles_split_packets() {
        let payload = b"hello world";
        let mut first = vec![0xFE, 0xFF, 0xFF, 0xFF];
        first.extend_from_slice(&7i32.to_le_bytes());
        first.push(2);
        first.push(0);
        first.extend_from_slice(&1248u16.to_le_bytes());
        first.extend_from_slice(&payload[..5]);

        let mut second = vec![0xFE, 0xFF, 0xFF, 0xFF];
        second.extend_from_slice(&7i32.to_le_bytes());
        second.push(2);
        second.push(1);
        second.extend_from_slice(&1248u16.to_le_bytes());
        second.extend_from_slice(&payload[5..]);

        let mut assembler = SplitAssembler::default();
        assert_eq!(assembler.accept(&first).unwrap(), None);
        let complete = assembler.accept(&second).unwrap().unwrap();
        assert_eq!(complete, payload);
    }

    #[test]
    fn rejects_truncated_packets() {
        assert!(parse_info(&[0xFF, 0xFF]).is_err());
        assert!(parse_info(b"\x00\x00\x00\x00I").is_err());
    }
}
