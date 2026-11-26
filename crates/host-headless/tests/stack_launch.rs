//! End-to-end test of [`StackLauncher`]: a real TCP client talks to an echo core
//! through `runtime` and `net`.

use std::io::{Read as _, Write as _};
use std::net::{Ipv4Addr, TcpStream};
use std::sync::Arc;
use std::time::Duration;

use contract::service::{Cx, Event, JobRunner, ShardInfo};
use contract::{CryptError, ListenerId, PacketCrypt, Service};
use host_headless::config::{HostSection, LimitsSection};
use host_headless::exe::ListenerPlan;
use host_headless::launch::{ExeNames, LaunchPlan, Launcher as _};
use host_headless::{MetricsBoard, Shutdown, StackLauncher};

/// Test crypt: `[size u16 LE, header included][plain frame]`.
struct Plain;

impl PacketCrypt for Plain {
    fn name(&self) -> &'static str {
        "TEST_PLAIN"
    }
    fn frame_len(&self, head: &[u8]) -> Result<Option<usize>, CryptError> {
        let [lo, hi, ..] = *head else { return Ok(None) };
        let size = usize::from(u16::from_le_bytes([lo, hi]));
        if size < 4 {
            return Err(CryptError::TOO_LARGE_PACKET);
        }
        Ok(Some(size))
    }
    fn decrypt<'b>(&mut self, wire: &'b mut [u8], _: &'b mut Vec<u8>) -> Result<&'b [u8], CryptError> {
        wire.get(2..).ok_or(CryptError::DECRYPT)
    }
    fn encrypt(&mut self, plain: &[u8], out: &mut Vec<u8>) -> Result<(), CryptError> {
        let size = u16::try_from(plain.len() + 2).map_err(|_| CryptError::TOO_LARGE_PACKET)?;
        out.extend_from_slice(&size.to_le_bytes());
        out.extend_from_slice(plain);
        Ok(())
    }
}

/// Echo core: sends each packet back with the command + 1.
struct Echo;

impl Service for Echo {
    type Config = ();
    type Msg = ();
    type Job = ();
    fn new((): &(), _: ShardInfo) -> Self {
        Self
    }
    fn handle(&mut self, cx: &mut Cx<'_, (), ()>, event: Event<'_, ()>) {
        if let Event::Packet { session, frame } = event {
            let body = frame.body;
            let _ = cx
                .out
                .send_with(session, frame.cmd + 1, |w| w.put(body).map(|_| ()));
        }
    }
}

struct NoJobs;
impl JobRunner<Echo> for NoJobs {
    fn run(&mut self, (): ()) -> Option<()> {
        None
    }
}

#[test]
fn stack_launcher_echoes_over_tcp() {
    // Find a free port. A small race with other tests is acceptable here.
    let port = std::net::TcpListener::bind((Ipv4Addr::LOCALHOST, 0))
        .unwrap()
        .local_addr()
        .unwrap()
        .port();
    let shutdown = Shutdown::new();
    let plan = LaunchPlan::<Echo> {
        names: ExeNames {
            bin: "echo",
            short_name: "echo",
            name: "Echo",
            descriptions: "test",
        },
        shards: 2,
        host: HostSection {
            bind_address: Ipv4Addr::LOCALHOST.into(),
            tick_ms: 10,
            ..HostSection::default()
        },
        limits: LimitsSection::default(),
        listeners: vec![ListenerPlan {
            id: ListenerId(1),
            key: "port",
            port,
            max_sessions: 0,
        }],
        links: Vec::new(),
        config: Arc::new(()),
        shutdown: shutdown.clone(),
        metrics: MetricsBoard::new("echo", 2),
    };
    let metrics = plan.metrics.clone();
    let launcher = StackLauncher::<Echo, _>::new(|_| NoJobs)
        .listener_crypt(
            ListenerId(1),
            Arc::new(|| Box::new(Plain) as Box<dyn PacketCrypt>),
        )
        .tune(|rt, _| rt.pin_threads = false);
    let server = std::thread::spawn(move || launcher.launch(plan));

    let mut client = None;
    for _ in 0..100 {
        if let Ok(c) = TcpStream::connect((Ipv4Addr::LOCALHOST, port)) {
            client = Some(c);
            break;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    let mut client = client.expect("server did not listen");
    client.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
    // size 7 = 2 size + 2 cmd + 3 body; cmd 0x0010.
    client.write_all(&[7, 0, 0x10, 0x00, b'a', b'b', b'c']).unwrap();
    let mut reply = [0u8; 7];
    client.read_exact(&mut reply).unwrap();
    assert_eq!(reply, [7, 0, 0x11, 0x00, b'a', b'b', b'c']);

    std::thread::sleep(Duration::from_millis(250));
    let total = metrics.snapshot().total();
    assert_eq!(total.sessions_accepted_total, 1);
    assert!(total.bytes_in_total >= 7);

    shutdown.request();
    server.join().unwrap().unwrap();
}
