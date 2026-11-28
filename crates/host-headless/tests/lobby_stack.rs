//! The LobbyGate and LobbyDaemon bins on real sockets: one hello each.
//!
//! Each test starts the real binary with a config file in the test directory of
//! cargo. The ports are free ports of the loopback interface.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::io::{Read, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::Duration;

use contract::{Command as _, Decode, Encode, Reader, Writer};
use host_headless::config::ExeConfig;
use host_headless::config::lobbydaemon::LobbyDaemonSection;
use host_headless::config::lobbygate::LobbyGateSection;
use host_headless::exe::{Exe, LobbyDaemon, LobbyGate};
use proto::lobby_lobby_gate::{LobbyLobbyGateHelloOk, LobbyLobbyGateHelloReq};
use proto::{FragmentAdd, FragmentPacketConcatenater};

/// PDB: the literal 58 in `LobbyD::hello`.
const PACKET_VERSION: i16 = 58;
const GATE_WID: i16 = 4001;

/// Stops the child process at the end of the test.
struct Bin(Child);

impl Drop for Bin {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn free_port() -> u16 {
    TcpListener::bind((Ipv4Addr::LOCALHOST, 0))
        .unwrap()
        .local_addr()
        .unwrap()
        .port()
}

/// Makes an empty directory for one test.
fn test_dir(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("lobby_stack_{name}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// Writes the config file and starts the binary `exe`.
fn start<D: serde::Serialize>(exe: &str, dir: &Path, mut file: ExeConfig<D>) -> Bin {
    file.host.shards = 2;
    file.host.bind_address = Ipv4Addr::LOCALHOST.into();
    file.host.tick_ms = 10;
    file.log.file = false;
    let path = dir.join("config.toml");
    std::fs::write(&path, toml::to_string(&file).unwrap()).unwrap();
    let child = Command::new(exe)
        .arg("--config")
        .arg(&path)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .spawn()
        .unwrap();
    Bin(child)
}

/// A throwaway handshake key blob `[i32 128][modulus][i32 128][private exponent]`.
///
/// The numbers are the test numbers `srv_n` and `srv_d` of the `crypto` vector file. They protect nothing.
fn test_key_blob() -> Vec<u8> {
    let kat = include_str!("../../crypto/tests/data/kat.txt");
    let mut blob = Vec::new();
    for name in ["srv_n = ", "srv_d = "] {
        let hex = kat.lines().find_map(|l| l.strip_prefix(name)).unwrap().trim();
        let number: Vec<u8> = (0..hex.len() / 2)
            .map(|i| u8::from_str_radix(&hex[2 * i..2 * i + 2], 16).unwrap())
            .collect();
        blob.extend_from_slice(&i32::try_from(number.len()).unwrap().to_le_bytes());
        blob.extend_from_slice(&number);
    }
    blob
}

/// Writes one trusted frame `[size: u16][cmd: u16][body]`.
fn write_frame<P: Encode>(stream: &mut TcpStream, cmd: u16, packet: &P) {
    let mut body = Vec::new();
    packet.encode(&mut Writer::new(&mut body, 4000)).unwrap();
    let mut frame = Vec::new();
    frame.extend_from_slice(&u16::try_from(body.len() + 4).unwrap().to_le_bytes());
    frame.extend_from_slice(&cmd.to_le_bytes());
    frame.extend_from_slice(&body);
    stream.write_all(&frame).unwrap();
}

/// Reads one trusted frame. Gives the command id and the body.
fn read_frame(stream: &mut TcpStream) -> (u16, Vec<u8>) {
    let mut head = [0u8; 4];
    stream.read_exact(&mut head).unwrap();
    let size = usize::from(u16::from_le_bytes([head[0], head[1]]));
    let cmd = u16::from_le_bytes([head[2], head[3]]);
    let mut body = vec![0u8; size - 4];
    stream.read_exact(&mut body).unwrap();
    (cmd, body)
}

/// The socket ids of the two plans are the constants of the cores.
#[test]
fn lobby_plan_ids_are_the_core_consts() {
    let ids = |v: Vec<host_headless::ListenerPlan>| v.into_iter().map(|l| (l.key, l.id)).collect::<Vec<_>>();
    assert_eq!(
        ids(LobbyGate::listeners(&LobbyGateSection::default()).unwrap()),
        [("client-port", core_lobbygate::CLIENT_LISTENER)]
    );
    let links = LobbyGate::links(&LobbyGateSection::default()).unwrap();
    assert_eq!(links.len(), 1);
    assert_eq!(links[0].id, core_lobbygate::LOBBY_D_LINK);

    let d = LobbyDaemonSection {
        use_info_gate: true,
        use_account_inventory: Some(true),
        ..LobbyDaemonSection::default()
    };
    assert_eq!(
        ids(LobbyDaemon::listeners(&d).unwrap()),
        [
            ("world-port", core_lobbydaemon::GAMED_LISTENER),
            ("lobby-gate-port", core_lobbydaemon::LOBBY_GATE_LISTENER),
            ("manage-port", core_lobbydaemon::MANAGE_LISTENER),
            ("info-gate-port", core_lobbydaemon::LOBBY_INFO_GATE_LISTENER),
        ]
    );
    let links: Vec<_> = LobbyDaemon::links(&d)
        .unwrap()
        .into_iter()
        .map(|l| (l.key, l.id))
        .collect();
    assert_eq!(
        links,
        [
            ("np-port", core_lobbydaemon::NP_GAME_SERVICE_LINK),
            ("post-office-port", core_lobbydaemon::POST_OFFICE_LINK),
            ("account-inventory-port", core_lobbydaemon::ACCOUNT_INVENTORY_LINK),
        ]
    );
}

/// The LobbyDaemon bin answers the hello of a LobbyGate with `HelloOk`.
#[test]
fn lobbydaemon_bin_answers_hello_req() {
    let dir = test_dir("lobbydaemon");
    let mut file = ExeConfig::<LobbyDaemonSection>::default();
    let port = free_port();
    file.daemon.lobby_gate_port = i32::from(port);
    file.daemon.world_port = i32::from(free_port());
    file.daemon.manage_port = i32::from(free_port());
    file.daemon.reserved_min_lobby_gate_wid_range = 4000;
    file.daemon.reserved_max_lobby_gate_wid_range = 4100;
    // PDB: `LobbyConfig::Check` (LobbyDaemon 0x98980) needs each reservation range.
    file.daemon.reserved_min_game_world_wid_range = 1000;
    file.daemon.reserved_max_game_world_wid_range = 1100;
    file.daemon.reserved_min_info_gate_wid_range = 5000;
    file.daemon.reserved_max_info_gate_wid_range = 5100;
    // The C++ refuses a file without the required keys that have no default.
    file.daemon.set_required_keys(false);
    // PDB: `LobbyDaemon::initialize` loads `bns.common.config.xml` first, from `config-path`.
    std::fs::write(
        dir.join(shared::bns_common_config_definition::BNS_COMMON_CONFIG_FILE),
        "<config module='bns-common-config'><option name='p-type' value='live'/></config>",
    )
    .unwrap();
    // PDB: `LobbyDaemon::initialize` loads `ContentsRule.lobbyd.config.xml` from `config-path`. Each row is
    // required.
    let rule = shared::contents_rule_config_definition::LOBBY_DAEMON;
    std::fs::write(dir.join(rule.file_name), rule.default_text()).unwrap();
    file.daemon.config_path = dir.clone();
    // PDB: `LobbyDaemon::initialize` loads `BnSFilterName.txt` from `data-path`. This file has no word.
    std::fs::write(dir.join("BnSFilterName.txt"), "0 1 0 N\n").unwrap();
    file.daemon.data_path = dir.clone();
    let _bin = start(env!("CARGO_BIN_EXE_lobbydaemon"), &dir, file);

    let mut gate = None;
    for _ in 0..250 {
        if let Ok(c) = TcpStream::connect((Ipv4Addr::LOCALHOST, port)) {
            gate = Some(c);
            break;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    let mut gate = gate.expect("the lobbydaemon bin did not listen");
    gate.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
    write_frame(
        &mut gate,
        LobbyLobbyGateHelloReq::CMD,
        &LobbyLobbyGateHelloReq {
            predefined_world_id: GATE_WID,
            packet_version: PACKET_VERSION,
            internal_port: 20_900,
        },
    );

    let mut joiner = FragmentPacketConcatenater::default();
    loop {
        let (cmd, body) = read_frame(&mut gate);
        assert_eq!(cmd, LobbyLobbyGateHelloOk::CMD);
        match joiner.add(cmd, &body).unwrap() {
            FragmentAdd::More => {}
            FragmentAdd::Completed(packet) => {
                // The daemon has no world: two empty lists and the mileage record.
                assert!(!packet.is_empty());
                break;
            }
        }
    }
}

/// The LobbyGate bin connects to LobbyD, sends its hello and listens on the client port.
#[test]
fn lobbygate_bin_sends_hello_req() {
    let dir = test_dir("lobbygate");
    let cert = dir.join("cert.bin");
    std::fs::write(&cert, test_key_blob()).unwrap();
    std::fs::write(
        dir.join(core_lobbygate::CONTENTS_RULE_CONFIG_FILENAME),
        shared::contents_rule_config_definition::LOBBY_GATE.default_text(),
    )
    .unwrap();
    // PDB: `LobbyGate::initialize` loads `bns.common.config.xml` from `config-path` first.
    std::fs::write(
        dir.join(shared::bns_common_config_definition::BNS_COMMON_CONFIG_FILE),
        "<config module='bns-common-config'><option name='p-type' value='live'/></config>",
    )
    .unwrap();

    let lobby_d = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    let mut file = ExeConfig::<LobbyGateSection>::default();
    let client_port = free_port();
    file.daemon.client_port = i32::from(client_port);
    file.daemon.internal_port = i32::from(free_port());
    file.daemon.lobby_port = i32::from(lobby_d.local_addr().unwrap().port());
    file.daemon.predefined_world_id = i32::from(GATE_WID);
    file.daemon.cert_file = cert.to_str().unwrap().to_owned();
    file.daemon.config_path = dir.clone();
    let internal_port = file.daemon.internal_port;
    let _bin = start(env!("CARGO_BIN_EXE_lobbygate"), &dir, file);

    let (mut link, _) = lobby_d.accept().unwrap();
    link.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
    let (cmd, body) = read_frame(&mut link);
    assert_eq!(cmd, LobbyLobbyGateHelloReq::CMD);
    let hello = LobbyLobbyGateHelloReq::decode(&mut Reader::new(&body)).unwrap();
    assert_eq!(hello.predefined_world_id, GATE_WID);
    assert_eq!(hello.packet_version, PACKET_VERSION);
    assert_eq!(i32::from(hello.internal_port.cast_unsigned()), internal_port);

    let mut client = None;
    for _ in 0..250 {
        if let Ok(c) = TcpStream::connect((Ipv4Addr::LOCALHOST, client_port)) {
            client = Some(c);
            break;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    assert!(
        client.is_some(),
        "the lobbygate bin did not listen on the client port"
    );
}
