//! End-to-end test of the SmartCouponDaemon exe: the stack of the binary starts on
//! free ports and a real TCP client does the manager hello.
//!
//! The test uses the code of `src/bin/smartcoupon.rs`: the config, the launcher,
//! the crypts and the stand-ins are those of the exe.
#![allow(clippy::unwrap_used, reason = "a test helper stops the test on an error")]

use std::io::{Read as _, Write as _};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::path::Path;
use std::time::Duration;

use contract::wire::{Command, Encode, Writer};
use contract::{ListenerId, PacketCrypt};
use core_smartcoupon::smart_coupon_daemon::{DAEMON_PORT_ID, MANAGE_PORT_ID};
use crypto::packet_buffer_handler::TrustedPacketCrypt;
use host_headless::config::smartcoupon::SmartCouponSection;
use host_headless::exe::SmartCoupon;
use host_headless::launch::{LaunchPlan, Launcher as _};
use host_headless::{Error, ExeConfig};
use proto::smart_coupon_manager::{SmartCouponManagerHelloOk, SmartCouponManagerHelloReq};

#[allow(dead_code, reason = "the test does not call `main`")]
#[path = "../src/bin/smartcoupon.rs"]
mod exe;

const BNS_COMMON: &str = "<config module='bns-common-config'>\
    <option name='p-type' value='live'/><option name='ranking-service-mode' value='8'/>\
    <option name='np-program-id' value='302'/><option name='np-game-code' value='bns'/>\
    <option name='np-app-id' value='D5099619-B2F2-26EB-8DDA-DD084E83DB1B'/>\
    <option name='np-client-app-id' value='B0D42105-0CB6-BC9F-3CB2-BE28A0662340'/></config>";
const GAME_EVENT: &str = "<game-event-list><gamed>\
    <event id='10001' name='LevelUp15' type='2' enable='true'/></gamed></game-event-list>";
const GAMED_LIST: &str = "<gamed-list>\
    <gamed wid='7' ip-address='127.0.0.1' internal-port='5000'/></gamed-list>";

/// Finds a free port. A small race with other tests is acceptable here.
fn free_port() -> u16 {
    TcpListener::bind((Ipv4Addr::LOCALHOST, 0))
        .unwrap()
        .local_addr()
        .unwrap()
        .port()
}

/// Makes the bytes of one packet on a trusted port.
fn trusted<P: Command + Encode>(packet: &P) -> Vec<u8> {
    let mut plain = P::CMD.to_le_bytes().to_vec();
    let mut body = Vec::new();
    packet.encode(&mut Writer::new(&mut body, 256)).unwrap();
    plain.extend_from_slice(&body);
    let mut wire = Vec::new();
    TrustedPacketCrypt.encrypt(&plain, &mut wire).unwrap();
    wire
}

fn file_config(dir: &Path, daemon_port: u16, manage_port: u16) -> ExeConfig<SmartCouponSection> {
    let toml = format!(
        "[host]\nshards = 1\nbind-address = '127.0.0.1'\ntick-ms = 10\n\
         [daemon]\nconfig-path = '{}'\nmax-world = 4\n\
         daemon-listen-port = {daemon_port}\nmanage-listen-port = {manage_port}\n",
        dir.display()
    );
    ExeConfig::from_toml(&toml, Path::new("smartcoupon.toml")).unwrap()
}

#[test]
fn coupon_exe_stack_answers_the_manager_hello() {
    let dir = std::env::temp_dir().join(format!("coupon_hello_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("gamed-list.config.xml"), GAMED_LIST).unwrap();
    std::fs::write(dir.join("game-event.config.xml"), GAME_EVENT).unwrap();
    std::fs::write(dir.join("bns.common.config.xml"), BNS_COMMON).unwrap();
    let (daemon_port, manage_port) = (free_port(), free_port());
    let file = file_config(&dir, daemon_port, manage_port);

    let config = exe::core_config(&file).unwrap();
    assert_eq!(config.daemon_listener, ListenerId(DAEMON_PORT_ID));
    assert_eq!(config.manage_listener, ListenerId(MANAGE_PORT_ID));
    let plan = LaunchPlan::<core_smartcoupon::SmartCouponDaemon>::new::<SmartCoupon>(&file, config).unwrap();
    let shutdown = plan.shutdown.clone();
    let launcher = exe::CouponLauncher { pin_threads: false };
    let server = std::thread::spawn(move || launcher.launch(plan));

    let mut client = None;
    for _ in 0..100 {
        if let Ok(c) = TcpStream::connect((Ipv4Addr::LOCALHOST, manage_port)) {
            client = Some(c);
            break;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    let mut client = client.expect("server did not listen");
    client.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
    client
        .write_all(&trusted(&SmartCouponManagerHelloReq {
            version: 2,
            manager_wid: 1,
        }))
        .unwrap();
    let want = trusted(&SmartCouponManagerHelloOk {});
    let mut reply = vec![0u8; want.len()];
    client.read_exact(&mut reply).unwrap();
    assert_eq!(reply, want);

    // The game daemon port is open too.
    TcpStream::connect((Ipv4Addr::LOCALHOST, daemon_port)).unwrap();

    shutdown.request();
    server.join().unwrap().unwrap();
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn coupon_exe_config_fails_without_the_list_files() {
    let dir = std::env::temp_dir().join(format!("coupon_hello_empty_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = file_config(&dir, 22_000, 32_000);
    assert!(matches!(exe::core_config(&file), Err(Error::Launch(_))));
    let _ = std::fs::remove_dir_all(&dir);
}
