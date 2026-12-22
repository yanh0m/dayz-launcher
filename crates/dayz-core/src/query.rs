//! High level server queries: challenge handling, split packets, ping and
//! the DayZ rules blob.

use std::collections::VecDeque;
use std::io::ErrorKind;
use std::net::{SocketAddr, UdpSocket};
use std::sync::{mpsc, Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use crate::a2s::{self, InfoPacket, RulesPacket, SplitAssembler};
use crate::error::{Error, Result};
use crate::rules::{self, ServerRules};
use crate::server::{DayzTags, ServerAddr, ServerInfo};
use crate::util;

#[derive(Clone, Debug)]
pub struct QueryOptions {
    pub timeout: Duration,
    /// How often a query is retried when nothing arrives.
    pub attempts: u32,
    /// Explicit Steam query port. When `None`, the launcher probes the
    /// conventional DayZ ports (game, game+1, game+24714).
    pub query_port: Option<u16>,
    /// Fetch the DayZ mod list via `A2S_RULES` (one extra round trip).
    pub fetch_rules: bool,
}

impl Default for QueryOptions {
    fn default() -> Self {
        Self {
            timeout: Duration::from_millis(1200),
            attempts: 2,
            query_port: None,
            fetch_rules: true,
        }
    }
}

impl QueryOptions {
    /// Fast options for refreshing a long list.
    pub fn browser() -> Self {
        Self {
            timeout: Duration::from_millis(900),
            attempts: 1,
            query_port: None,
            fetch_rules: false,
        }
    }

    /// Full details for the server info panel.
    pub fn detailed() -> Self {
        Self {
            timeout: Duration::from_millis(1500),
            attempts: 2,
            query_port: None,
            fetch_rules: true,
        }
    }
}

/// Query a single server. Tries every resolved IP and the usual query ports
/// until one answers.
pub fn query_server(addr: &ServerAddr, opts: &QueryOptions) -> Result<ServerInfo> {
    let resolved = addr.socket_addrs()?;
    let ports = candidate_query_ports(addr.port, opts.query_port);
    let mut last_error: Option<Error> = None;

    for base in resolved {
        for port in &ports {
            let target = SocketAddr::new(base.ip(), *port);
            match query_at(addr, target, opts) {
                Ok(info) => return Ok(info),
                Err(err) => last_error = Some(err),
            }
        }
    }
    Err(last_error.unwrap_or_else(|| Error::not_found(format!("{addr} did not answer"))))
}

/// Conventional DayZ query ports, most likely first.
pub fn candidate_query_ports(game_port: u16, explicit: Option<u16>) -> Vec<u16> {
    if let Some(port) = explicit {
        return vec![port];
    }
    let mut ports = Vec::new();
    for port in [
        game_port,
        game_port.saturating_add(1),
        game_port.saturating_add(24714),
    ] {
        if port > 0 && !ports.contains(&port) {
            ports.push(port);
        }
    }
    ports
}

fn query_at(addr: &ServerAddr, target: SocketAddr, opts: &QueryOptions) -> Result<ServerInfo> {
    let socket = UdpSocket::bind("0.0.0.0:0")?;
    socket.connect(target)?;
    socket.set_read_timeout(Some(opts.timeout))?;

    let (info, ping_ms) = exchange_info(&socket, opts)?;
    let keywords = info.keywords.clone().unwrap_or_default();

    let mut server = ServerInfo {
        addr: addr.clone(),
        query_port: Some(target.port()),
        name: info.name,
        map: info.map,
        folder: info.folder,
        game: info.game,
        players: info.players as u16,
        max_players: info.max_players as u16,
        bots: info.bots as u16,
        password: info.password,
        vac: info.vac,
        ping_ms,
        tags: DayzTags::parse(&keywords),
        keywords,
        version: info.version_hint.unwrap_or_default(),
        rules: None,
        last_seen: util::now_unix(),
        reported_app_id: Some(info.app_id),
        reported_game_id: info.game_id,
    };

    if opts.fetch_rules {
        if let Ok(Some(rules)) = exchange_rules(&socket, opts) {
            server.apply_rules(rules);
        }
    }
    Ok(server)
}

fn exchange_info(socket: &UdpSocket, opts: &QueryOptions) -> Result<(a2s::Info, u32)> {
    let mut challenge: Option<u32> = None;
    let mut failures = 0u32;
    let mut challenges = 0u32;
    let mut last_error: Option<Error> = None;

    while failures < opts.attempts.max(1) && challenges < 3 {
        let packet = a2s::info_request(challenge);
        let started = Instant::now();
        match send_and_receive(socket, &packet, opts.timeout) {
            Ok(response) => match a2s::parse_info(&response)? {
                InfoPacket::Challenge(value) => {
                    challenge = Some(value);
                    challenges += 1;
                }
                InfoPacket::Info(info) => {
                    let ping = started.elapsed().as_millis().min(u32::MAX as u128) as u32;
                    return Ok((info, ping.max(1)));
                }
            },
            Err(err) => {
                failures += 1;
                last_error = Some(err);
            }
        }
    }
    Err(last_error.unwrap_or_else(|| Error::protocol("no A2S_INFO response")))
}

fn exchange_rules(socket: &UdpSocket, opts: &QueryOptions) -> Result<Option<ServerRules>> {
    let mut challenge: Option<u32> = None;
    for _ in 0..3 {
        let packet = a2s::rules_request(challenge);
        let response = send_and_receive(socket, &packet, opts.timeout)?;
        match a2s::parse_rules(&response)? {
            RulesPacket::Challenge(value) => challenge = Some(value),
            RulesPacket::Rules(pairs) => {
                let rules = rules::decode(&pairs)?;
                return Ok(Some(rules));
            }
        }
    }
    Ok(None)
}

fn send_and_receive(socket: &UdpSocket, packet: &[u8], timeout: Duration) -> Result<Vec<u8>> {
    socket.send(packet)?;
    let deadline = Instant::now() + timeout;
    let mut assembler = SplitAssembler::default();
    let mut buf = vec![0u8; 65_535];

    loop {
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            return Err(Error::protocol("query timed out"));
        }
        socket.set_read_timeout(Some(remaining))?;
        match socket.recv(&mut buf) {
            Ok(len) => {
                let data = &buf[..len];
                if a2s::is_split(data) {
                    if let Some(full) = assembler.accept(data)? {
                        return Ok(full);
                    }
                    continue;
                }
                return Ok(data.to_vec());
            }
            Err(err)
                if matches!(
                    err.kind(),
                    ErrorKind::WouldBlock | ErrorKind::TimedOut | ErrorKind::ConnectionRefused
                ) =>
            {
                return Err(Error::protocol("query timed out"));
            }
            Err(err) => return Err(err.into()),
        }
    }
}

/// Spawn `workers` threads and stream results as they arrive.
/// The channel closes when every worker is done.
pub fn query_batch(
    addrs: Vec<ServerAddr>,
    opts: QueryOptions,
    workers: usize,
) -> mpsc::Receiver<ServerInfo> {
    let (tx, rx) = mpsc::channel();
    let queue = Arc::new(Mutex::new(addrs.into_iter().collect::<VecDeque<_>>()));
    let workers = workers.clamp(1, 64);

    for _ in 0..workers {
        let queue = Arc::clone(&queue);
        let tx = tx.clone();
        let opts = opts.clone();
        thread::spawn(move || loop {
            let next = {
                let mut guard = match queue.lock() {
                    Ok(guard) => guard,
                    Err(poisoned) => poisoned.into_inner(),
                };
                guard.pop_front()
            };
            let Some(addr) = next else { break };
            if let Ok(info) = query_server(&addr, &opts) {
                if tx.send(info).is_err() {
                    break;
                }
            }
        });
    }
    drop(tx);
    rx
}

/// Blocking convenience wrapper used by the CLI.
pub fn query_batch_blocking(
    addrs: Vec<ServerAddr>,
    opts: QueryOptions,
    workers: usize,
) -> Vec<ServerInfo> {
    let rx = query_batch(addrs, opts, workers);
    rx.iter().collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::Ipv4Addr;

    fn write_str(out: &mut Vec<u8>, value: &str) {
        out.extend_from_slice(value.as_bytes());
        out.push(0);
    }

    fn info_packet() -> Vec<u8> {
        let mut p = vec![0xFF, 0xFF, 0xFF, 0xFF, 0x49, 17];
        write_str(&mut p, "Local DayZ Test");
        write_str(&mut p, "chernarusplus");
        write_str(&mut p, "dayz");
        write_str(&mut p, "DayZ");
        p.extend_from_slice(&24524u16.to_le_bytes());
        p.extend_from_slice(&[6, 60, 0, b'd', b'w', 0, 1]);
        p.push(0xA0); // port + keywords
        p.extend_from_slice(&2302u16.to_le_bytes());
        write_str(&mut p, "battleye,no3rd,mod,isDLC4,12:00");
        p
    }

    /// Inverse of `rules::unescape`: DayZ cannot send raw NUL/0xFF/0x01 bytes
    /// inside a NUL terminated A2S string, so they are escaped first.
    fn escape_blob(raw: &[u8]) -> Vec<u8> {
        let mut out = Vec::with_capacity(raw.len() * 2);
        for byte in raw {
            match byte {
                0x00 => out.extend_from_slice(&[0x01, 0x02]),
                0xFF => out.extend_from_slice(&[0x01, 0x03]),
                0x01 => out.extend_from_slice(&[0x01, 0x01]),
                other => out.push(*other),
            }
        }
        out
    }

    fn rules_packet() -> Vec<u8> {
        let mut blob = vec![0u8, 0, 0, 0];
        blob.push(1); // one mod
        blob.extend_from_slice(&0xABCDu32.to_le_bytes());
        blob.push(4);
        blob.extend_from_slice(&1559212036u32.to_le_bytes());
        blob.push(2);
        blob.extend_from_slice(b"CF");
        blob.push(0); // no signatures

        let mut p = vec![0xFF, 0xFF, 0xFF, 0xFF, 0x45];
        p.extend_from_slice(&2u16.to_le_bytes());
        p.extend_from_slice(b"\x01\x02\x00");
        p.extend_from_slice(&escape_blob(&blob));
        p.push(0);
        p.extend_from_slice(b"island\0chernarusplus\0");
        p
    }

    fn spawn_fake_server() -> (u16, thread::JoinHandle<()>) {
        let socket = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let port = socket.local_addr().unwrap().port();
        socket
            .set_read_timeout(Some(Duration::from_secs(5)))
            .unwrap();
        let handle = thread::spawn(move || {
            let mut buf = [0u8; 2048];
            let mut info_done = false;
            let mut rules_done = false;
            while !(info_done && rules_done) {
                let Ok((len, peer)) = socket.recv_from(&mut buf) else {
                    break;
                };
                let request = &buf[..len];
                if request.len() < 5 {
                    continue;
                }
                match request[4] {
                    0x54 => {
                        // First info request has no challenge (25 bytes).
                        if request.len() < 29 {
                            let mut challenge = vec![0xFF, 0xFF, 0xFF, 0xFF, 0x41];
                            challenge.extend_from_slice(&0x1234_5678u32.to_le_bytes());
                            socket.send_to(&challenge, peer).unwrap();
                        } else {
                            socket.send_to(&info_packet(), peer).unwrap();
                            info_done = true;
                        }
                    }
                    0x56 => {
                        if request.len() >= 9 && request[5..9] == [0xFF; 4] {
                            let mut challenge = vec![0xFF, 0xFF, 0xFF, 0xFF, 0x41];
                            challenge.extend_from_slice(&0x0BAD_C0DEu32.to_le_bytes());
                            socket.send_to(&challenge, peer).unwrap();
                        } else {
                            socket.send_to(&rules_packet(), peer).unwrap();
                            rules_done = true;
                        }
                    }
                    _ => {}
                }
            }
        });
        (port, handle)
    }

    #[test]
    fn end_to_end_query_with_challenge_and_rules() {
        let (port, handle) = spawn_fake_server();
        let addr = ServerAddr::new("127.0.0.1", port);
        let opts = QueryOptions {
            timeout: Duration::from_millis(800),
            attempts: 2,
            query_port: Some(port),
            fetch_rules: true,
        };
        let server = query_server(&addr, &opts).expect("query should succeed");
        assert_eq!(server.name, "Local DayZ Test");
        assert_eq!(server.players, 6);
        assert_eq!(server.max_players, 60);
        assert!(server.tags.battleye);
        assert_eq!(server.perspective(), crate::server::Perspective::First);
        assert_eq!(server.mod_count(), 1);
        assert_eq!(server.mod_ids(), vec![1559212036]);
        assert_eq!(
            server.rules.as_ref().unwrap().mods[0].name,
            "CF".to_string()
        );
        handle.join().ok();
    }

    #[test]
    fn reports_timeout_for_silent_port() {
        let socket = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let port = socket.local_addr().unwrap().port();
        drop(socket);
        let addr = ServerAddr::new("127.0.0.1", port);
        let opts = QueryOptions {
            timeout: Duration::from_millis(150),
            attempts: 1,
            query_port: Some(port),
            fetch_rules: false,
        };
        assert!(query_server(&addr, &opts).is_err());
    }

    #[test]
    fn query_port_candidates_follow_dayz_convention() {
        assert_eq!(candidate_query_ports(2302, None), vec![2302, 2303, 27016]);
        assert_eq!(candidate_query_ports(2402, None), vec![2402, 2403, 27116]);
        assert_eq!(candidate_query_ports(2302, Some(2303)), vec![2303]);
    }
}
