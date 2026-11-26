//! End-to-end tests of the Economy binaries: each test starts the real exe on free ports and
//! does one real hello on a TCP socket.
//!
//! | Test | Exe | Hello |
//! | --- | --- | --- |
//! | `handle_cache_gate_hello_*` | `cachegate` | CacheD link hello, then a client hello on `public-port` |
//! | `handle_market_manager_hello_req_*` | `marketdealer` | manager hello on `manager-listen-port` |
//! | `handle_post_office_management_hello_*` | `postoffice` | CacheGate link hello, then a text hello on `manage-port` |
#![allow(missing_docs, clippy::unwrap_used, clippy::expect_used)]

use std::io::{Read as _, Write as _};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Command as Process, Stdio};
use std::time::{Duration, Instant};

use contract::{Command, Encode, Writer};
use proto::cache_gate::{CacheGateHello, CacheGateHelloOk};
use proto::market_manager::{MarketManagerHelloOk, MarketManagerHelloReq};

const WAIT: Duration = Duration::from_secs(20);

/// One running exe. The drop stops it and removes its directory.
struct Daemon {
    child: Child,
    dir: PathBuf,
}

impl Drop for Daemon {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

/// A free port. A small race with other tests is acceptable here.
fn free_port() -> u16 {
    TcpListener::bind((Ipv4Addr::LOCALHOST, 0))
        .unwrap()
        .local_addr()
        .unwrap()
        .port()
}

fn test_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("bns-economy-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// Starts `exe` with a config that has one shard, the loopback address and the `daemon` keys.
/// `{dir}` in `daemon` is the directory of the test.
fn start(exe: &str, dir: &Path, daemon: &str) -> Daemon {
    let config = dir.join("exe.toml");
    let daemon = daemon.replace("{dir}", dir.to_str().unwrap());
    let text = format!(
        "[host]\nshards = 1\njob-threads = 1\nbind-address = \"127.0.0.1\"\ntick-ms = 10\n\
         link-reconnect-ms = 100\n[log]\nstdout = false\nfile = false\n\
         [daemon]\n{daemon}"
    );
    std::fs::write(&config, text).unwrap();
    let child = Process::new(exe)
        .arg("--config")
        .arg(&config)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::inherit())
        .spawn()
        .unwrap();
    Daemon {
        child,
        dir: dir.to_path_buf(),
    }
}

/// Connects to a port of the exe. Fails when the exe stops or does not listen in time.
fn connect(daemon: &mut Daemon, port: u16) -> TcpStream {
    let end = Instant::now() + WAIT;
    loop {
        if let Ok(stream) = TcpStream::connect((Ipv4Addr::LOCALHOST, port)) {
            stream.set_read_timeout(Some(WAIT)).unwrap();
            return stream;
        }
        let stopped = daemon.child.try_wait().unwrap();
        assert!(stopped.is_none(), "the exe stopped: {stopped:?}");
        assert!(Instant::now() < end, "the exe does not listen on port {port}");
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// Accepts the link of the exe. Fails when the exe does not connect in time.
fn accept(listener: &TcpListener) -> TcpStream {
    listener.set_nonblocking(true).unwrap();
    let end = Instant::now() + WAIT;
    loop {
        if let Ok((stream, _)) = listener.accept() {
            stream.set_nonblocking(false).unwrap();
            stream.set_read_timeout(Some(WAIT)).unwrap();
            return stream;
        }
        assert!(Instant::now() < end, "the exe does not connect its link");
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// The trusted wire frame of a packet: `[size: u16][cmd: u16][body]`.
fn trusted<P: Command + Encode>(packet: &P) -> Vec<u8> {
    let mut body = Vec::new();
    packet.encode(&mut Writer::new(&mut body, 3996)).unwrap();
    let mut frame = u16::try_from(body.len() + 4).unwrap().to_le_bytes().to_vec();
    frame.extend_from_slice(&P::CMD.to_le_bytes());
    frame.extend_from_slice(&body);
    frame
}

/// Reads one trusted wire frame.
fn read_trusted(stream: &mut TcpStream) -> Vec<u8> {
    let mut frame = vec![0u8; 2];
    stream.read_exact(&mut frame).unwrap();
    let size = usize::from(u16::from_le_bytes([frame[0], frame[1]]));
    frame.resize(size, 0);
    stream.read_exact(&mut frame[2..]).unwrap();
    frame
}

fn cache_gate_hello(wid: i16) -> CacheGateHello {
    CacheGateHello {
        packet_version: 4,
        economy_packet_version: 10,
        wid,
    }
}

#[test]
fn handle_cache_gate_hello_over_tcp_with_a_cached_link() {
    let dir = test_dir("cachegate");
    let cached = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    let cached_port = cached.local_addr().unwrap().port();
    std::fs::write(
        dir.join("cached-list.config.xml"),
        format!(
            "<?xml version='1.0' encoding='UTF-8'?>\r\n<cached-list>\r\n\
             <cached wid='1020' ip-address='127.0.0.1' economy-port='{cached_port}'/>\r\n</cached-list>\r\n"
        ),
    )
    .unwrap();
    let port = free_port();
    let mut daemon = start(
        env!("CARGO_BIN_EXE_cachegate"),
        &dir,
        &format!("config-path = \"{{dir}}\"\npublic-port = {port}\nwid = 1000\n"),
    );

    // PDB: `CacheDChannel::onConnect` sends the hello (4, 10, `cached->_id`).
    let mut link = accept(&cached);
    assert_eq!(read_trusted(&mut link), trusted(&cache_gate_hello(1020)));

    // PDB: `HandleCacheGateHello` (CacheGate 0x4c00).
    let mut client = connect(&mut daemon, port);
    client.write_all(&trusted(&cache_gate_hello(1010))).unwrap();
    assert_eq!(read_trusted(&mut client), trusted(&CacheGateHelloOk {}));
}

#[test]
fn handle_market_manager_hello_req_over_tcp() {
    let dir = test_dir("marketdealer");
    let (agent, manager) = (free_port(), free_port());
    let mut daemon = start(
        env!("CARGO_BIN_EXE_marketdealer"),
        &dir,
        &format!(
            "agent-listen-port = {agent}\nmanager-listen-port = {manager}\n\
             timeout-check-interval = 1\ndelivery-check-interval = 5\n"
        ),
    );

    // PDB: `HandleMarketManagerHelloReq`.
    let mut client = connect(&mut daemon, manager);
    let hello = MarketManagerHelloReq {
        marketmanager_packet_version: 4,
        economy_common_packet_version: 10,
        manager_wid: 1,
    };
    client.write_all(&trusted(&hello)).unwrap();
    assert_eq!(read_trusted(&mut client), trusted(&MarketManagerHelloOk {}));
    // The agent port is open too.
    connect(&mut daemon, agent);
}

#[test]
fn handle_post_office_management_hello_over_tcp_with_a_cachegate_link() {
    let dir = test_dir("postoffice");
    let cachegate = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    let cachegate_port = cachegate.local_addr().unwrap().port();
    std::fs::write(
        dir.join("gamed-list.config.xml"),
        "<?xml version='1.0' encoding='UTF-8'?>\r\n<gamed-list>\r\n\
         <gamed wid='1020' ip-address='127.0.0.1' internal-port='20100'/>\r\n</gamed-list>\r\n",
    )
    .unwrap();
    let (agent, world, manage) = (free_port(), free_port(), free_port());
    let mut daemon = start(
        env!("CARGO_BIN_EXE_postoffice"),
        &dir,
        &format!(
            "config-path = \"{{dir}}\"\nagent-listen-port = {agent}\nworld-listen-port = {world}\nmanage-port = {manage}\n\
             cachegate-ip-address = \"127.0.0.1\"\ncachegate_listen-port = {cachegate_port}\n"
        ),
    );

    // PDB: `CacheGateSessionHandler::OnConnect` sends the hello (4, 10, `serviceWid`).
    let mut link = accept(&cachegate);
    assert_eq!(read_trusted(&mut link), trusted(&cache_gate_hello(1010)));

    // PDB: `ManagementSessionHandler::PacketHandler` (0x10d00) on the text port.
    let mut client = connect(&mut daemon, manage);
    client.write_all(b"hello\r\n").unwrap();
    let want = b"Hello, How are you?\r\n";
    let mut reply = [0u8; 21];
    client.read_exact(&mut reply).unwrap();
    assert_eq!(&reply, want);
    // The agent port and the world port are open too.
    connect(&mut daemon, agent);
    connect(&mut daemon, world);
}
