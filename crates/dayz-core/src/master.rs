//! Legacy Steam master server directory (`hl2master.steampowered.com:27011`).
//!
//! DayZ has no public unauthenticated HTTP server list, so the launcher uses
//! the same UDP directory the Steam browser uses:
//!
//! request:  `0x31 | region | start ip:port | "\appid\221100" | 0x00`
//! response: `0x66 | { ip:port } ... | 0.0.0.0:0`
//!
//! Entries are IPv4 + big endian port. Paging works by sending the last
//! received address as the next start point.

use std::collections::HashSet;
use std::net::{Ipv4Addr, SocketAddr, ToSocketAddrs, UdpSocket};
use std::time::Duration;

use crate::error::{Error, Result};
use crate::server::ServerAddr;

pub const DEFAULT_MASTER_HOST: &str = "hl2master.steampowered.com";
pub const DEFAULT_MASTER_PORT: u16 = 27011;

#[derive(Debug, Clone)]
pub struct MasterClient {
    pub host: String,
    pub port: u16,
    pub timeout: Duration,
    pub attempts: u32,
    pub max_servers: usize,
}

impl Default for MasterClient {
    fn default() -> Self {
        Self {
            host: DEFAULT_MASTER_HOST.to_string(),
            port: DEFAULT_MASTER_PORT,
            timeout: Duration::from_millis(3000),
            attempts: 2,
            max_servers: 20_000,
        }
    }
}

impl MasterClient {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn list(&self, app_id: u32) -> Result<Vec<ServerAddr>> {
        self.list_with_filter(&format!("\\appid\\{app_id}"))
    }

    pub fn list_with_filter(&self, filter: &str) -> Result<Vec<ServerAddr>> {
        let target = (self.host.as_str(), self.port)
            .to_socket_addrs()
            .map_err(|e| Error::Http(format!("cannot resolve {}: {e}", self.host)))?
            .next()
            .ok_or_else(|| Error::Http(format!("cannot resolve {}", self.host)))?;

        let socket = UdpSocket::bind("0.0.0.0:0")?;
        socket.set_read_timeout(Some(self.timeout))?;

        let mut start = (Ipv4Addr::UNSPECIFIED, 0u16);
        let mut out: Vec<ServerAddr> = Vec::new();
        let mut seen: HashSet<ServerAddr> = HashSet::new();
        let mut last_error: Option<Error> = None;

        for _page in 0..512 {
            let packet = encode_request(start, filter, 0xFF);
            let reply = match self.exchange(&socket, target, &packet) {
                Ok(reply) => reply,
                Err(err) => {
                    last_error = Some(err);
                    break;
                }
            };
            let entries = parse_reply(&reply)?;
            if entries.is_empty() {
                break;
            }
            let mut advanced = false;
            let mut finished = false;
            for (ip, port) in entries {
                if ip.is_unspecified() && port == 0 {
                    finished = true;
                    break;
                }
                start = (ip, port);
                advanced = true;
                let addr = ServerAddr::new(ip.to_string(), port);
                if seen.insert(addr.clone()) {
                    out.push(addr);
                    if out.len() >= self.max_servers {
                        return Ok(out);
                    }
                }
            }
            if finished || !advanced {
                break;
            }
        }

        if out.is_empty() {
            if let Some(err) = last_error {
                return Err(err);
            }
        }
        Ok(out)
    }

    fn exchange(&self, socket: &UdpSocket, target: SocketAddr, packet: &[u8]) -> Result<Vec<u8>> {
        let mut last = Error::protocol("master server did not answer");
        for _ in 0..self.attempts.max(1) {
            socket.send_to(packet, target)?;
            let mut buf = vec![0u8; 65_507];
            match socket.recv_from(&mut buf) {
                Ok((len, _from)) => {
                    buf.truncate(len);
                    return Ok(buf);
                }
                Err(err) => {
                    last = Error::Http(format!("master server timeout: {err}"));
                }
            }
        }
        Err(last)
    }
}

pub fn encode_request(start: (Ipv4Addr, u16), filter: &str, region: u8) -> Vec<u8> {
    let mut packet = Vec::with_capacity(filter.len() + 12);
    packet.push(0x31);
    packet.push(region);
    packet.extend_from_slice(&start.0.octets());
    packet.extend_from_slice(&start.1.to_be_bytes());
    packet.extend_from_slice(filter.as_bytes());
    packet.push(0);
    packet
}

/// Returns `(ip, port)` entries including the `0.0.0.0:0` terminator.
pub fn parse_reply(data: &[u8]) -> Result<Vec<(Ipv4Addr, u16)>> {
    if data.is_empty() {
        return Err(Error::protocol("empty master server reply"));
    }
    if data[0] != 0x66 {
        return Err(Error::protocol(format!(
            "unexpected master server reply type 0x{:02X}",
            data[0]
        )));
    }
    if (data.len() - 1) % 6 != 0 {
        return Err(Error::protocol("malformed master server reply length"));
    }
    let mut out = Vec::with_capacity((data.len() - 1) / 6);
    for chunk in data[1..].chunks_exact(6) {
        let ip = Ipv4Addr::new(chunk[0], chunk[1], chunk[2], chunk[3]);
        let port = u16::from_be_bytes([chunk[4], chunk[5]]);
        out.push((ip, port));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encodes_filter_packet() {
        let packet = encode_request((Ipv4Addr::UNSPECIFIED, 0), "\\appid\\221100", 0xFF);
        assert_eq!(packet[0], 0x31);
        assert_eq!(packet[1], 0xFF);
        assert_eq!(&packet[2..8], &[0, 0, 0, 0, 0, 0]);
        assert!(packet.ends_with(b"\\appid\\221100\0"));
    }

    #[test]
    fn parses_reply_with_terminator() {
        let mut data = vec![0x66];
        data.extend_from_slice(&[203, 0, 113, 10, 0x08, 0xFE]); // 203.0.113.10:2302
        data.extend_from_slice(&[198, 51, 100, 7, 0x09, 0x84]); // 198.51.100.7:2436
        data.extend_from_slice(&[0, 0, 0, 0, 0, 0]);
        let entries = parse_reply(&data).unwrap();
        assert_eq!(entries.len(), 3);
        assert_eq!(entries[0].0.to_string(), "203.0.113.10");
        assert_eq!(entries[0].1, 2302);
        assert!(entries[2].0.is_unspecified());
    }

    #[test]
    fn rejects_garbage() {
        assert!(parse_reply(&[0x31]).is_err());
        assert!(parse_reply(&[0x66, 1, 2, 3]).is_err());
    }
}
