//! The packet-replay harness: feed recorded events to a service and compare
//! its outputs with the recorded outputs, byte for byte.
//!
//! # File format
//!
//! A text file. Each line is one JSON object. An empty line and a line that
//! starts with `#` are comments. A line with `"ev"` is one input event. The lines
//! with `"out"` after it are the outputs that the service must give for this
//! event, in order.
//!
//! ```text
//! # A login on the built-in `login` service.
//! {"t":0,"ev":"start"}
//! {"t":10,"ev":"accepted","s":1,"listener":1,"peer":"10.0.0.1:5000"}
//! {"t":20,"ev":"packet","s":1,"cmd":257,"body":"4d000000000000000100000075"}
//! {"out":"send","s":1,"cmd":258,"body":"4d0000000000000001000000"}
//! {"t":30,"ev":"closed","s":1,"reason":"remote"}
//! ```
//!
//! | Key | Used by | Value |
//! | --- | --- | --- |
//! | `t` | events | The time of the event in milliseconds. Default: the time of the event before. |
//! | `ev` | events | `start`, `accepted`, `packet`, `closed`, `timer`, `connected`, `connect_failed`, `stop` |
//! | `out` | outputs | `send`, `close`, `set_timer`, `cancel_timer`, `connect`, `set_crypt`, `post`, `job`, `shutdown` |
//! | `s` | both | The session: the slot number. The id is shard 0, generation 1. |
//! | `cmd`, `body` | `packet`, `send` | The command id, and the body as hex text. |
//! | `listener`, `peer` | `accepted` | The listener id (default 1) and the peer address (default `127.0.0.1:1`). |
//! | `reason` | `closed` | `remote` (default), `local`, `idle`, `send_overflow`, `bad_frame`, `io_error`, `shutdown` |
//! | `link`, `first` | `connected`, `connect_failed`, `connect` | The link id; true on the first connect. |
//! | `token`, `at` | `timer`, `set_timer`, `cancel_timer` | The timer token and the time. |
//! | `mode` | `close` | `graceful` or `abort`. |
//! | `name` | `set_crypt` | The crypt name. |
//! | `to`, `text` | `post`, `job` | The address (`shard:N`, `owner:N`, `all`) and the `Debug` text of the value. |
//!
//! # Rules
//!
//! - The replay has one shard. A post goes back to the same service as
//!   `Event::Message` after the event that made it, and its outputs belong to that event.
//! - A timer does not fire by itself. The file has a `timer` event for each timer
//!   that fired in the recording. So the replay is a pure function of the file.
//! - [`Level::Sends`] compares only `send` and `close` lines. [`Level::All`] compares all.
//! - A file cannot give an `Event::Message` from outside: a message type has no text form.

use std::fmt::Debug;
use std::net::SocketAddr;

use contract::service::JobRunner;
use contract::testing::{Harness, Recorded};
use contract::{
    Address, CloseMode, CloseReason, Event, LinkId, ListenerId, Millis, Origin, Service, SessionId, ShardId,
    ShardInfo, TimerToken,
};
use serde::{Deserialize, Serialize};

use crate::error::Error;

/// One line of a recording: an event or an output. Each kind uses some keys.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Line {
    /// The time in milliseconds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub t: Option<u64>,
    /// The event kind.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ev: Option<String>,
    /// The output kind.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub out: Option<String>,
    /// The session slot.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub s: Option<u32>,
    /// The command id.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cmd: Option<u16>,
    /// The body as hex text.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub body: Option<String>,
    /// The listener id.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub listener: Option<u16>,
    /// The peer address.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub peer: Option<SocketAddr>,
    /// The close reason.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    /// The link id.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub link: Option<u16>,
    /// True on the first connect of a link.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub first: Option<bool>,
    /// The timer token.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub token: Option<u64>,
    /// The time of a timer.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at: Option<u64>,
    /// The close mode.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mode: Option<String>,
    /// The crypt name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// The address of a post.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to: Option<String>,
    /// The `Debug` text of a message or a job.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
}

impl Line {
    fn json(&self) -> String {
        serde_json::to_string(self).unwrap_or_default()
    }
}

/// One event of a recording with its expected outputs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Step {
    /// The line number of the event in the file, from 1.
    pub line: usize,
    /// The event.
    pub event: Line,
    /// The expected outputs, each with its line number.
    pub expected: Vec<(usize, Line)>,
}

/// A parsed recording.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Recording {
    /// The events in file order.
    pub steps: Vec<Step>,
}

/// Which outputs the replay compares.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level {
    /// Only `send` and `close`: what the peer can see.
    Sends,
    /// All actions.
    All,
}

impl Level {
    fn keeps(self, line: &Line) -> bool {
        self == Self::All || matches!(line.out.as_deref(), Some("send" | "close"))
    }
}

/// One difference between the recording and the replay.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Mismatch {
    /// The line of the expected output, or of the event when the output is not in the file.
    pub line: usize,
    /// The expected output as JSON. `None`: the service gave an output that the file does not have.
    pub expected: Option<String>,
    /// The output of the service as JSON. `None`: the service gave no output for the expected line.
    pub actual: Option<String>,
    /// For two `send` lines with different bodies: the offset of the first different byte.
    pub first_diff: Option<usize>,
}

impl std::fmt::Display for Mismatch {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let none = "(none)";
        writeln!(f, "line {}:", self.line)?;
        writeln!(f, "  expected {}", self.expected.as_deref().unwrap_or(none))?;
        write!(f, "  actual   {}", self.actual.as_deref().unwrap_or(none))?;
        if let Some(at) = self.first_diff {
            write!(f, "\n  the bodies differ from byte {at}")?;
        }
        Ok(())
    }
}

/// The result of a replay.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Outcome {
    /// Events given to the service.
    pub events: usize,
    /// Output lines compared.
    pub compared: usize,
    /// The differences. Empty: the service does what the recording says.
    pub mismatches: Vec<Mismatch>,
    /// The recording with the outputs of this replay in place of the expected
    /// outputs. Write it to a file to make or update a recording.
    pub blessed: String,
}

impl Recording {
    /// Parses the text of a recording.
    pub fn parse(text: &str) -> Result<Self, Error> {
        let mut steps: Vec<Step> = Vec::new();
        for (index, raw) in text.lines().enumerate() {
            let line = index + 1;
            let raw = raw.trim();
            if raw.is_empty() || raw.starts_with('#') {
                continue;
            }
            let bad = |text: String| Error::ReplayParse { line, text };
            let parsed: Line = serde_json::from_str(raw).map_err(|e| bad(e.to_string()))?;
            if let Some(body) = &parsed.body {
                unhex(body).ok_or_else(|| bad("`body` is not hex text".to_owned()))?;
            }
            match (&parsed.ev, &parsed.out) {
                (Some(_), None) => {
                    // Check the event now, so that a bad file fails before the replay starts.
                    with_event::<(), _>(&parsed, |_| ()).map_err(|e| bad(e.to_owned()))?;
                    steps.push(Step {
                        line,
                        event: parsed,
                        expected: Vec::new(),
                    });
                }
                (None, Some(_)) => match steps.last_mut() {
                    Some(step) => step.expected.push((line, parsed)),
                    None => return Err(bad("an `out` line must come after an `ev` line".to_owned())),
                },
                _ => return Err(bad("a line must have `ev` or `out`, and not the two".to_owned())),
            }
        }
        Ok(Self { steps })
    }

    /// Reads and parses a recording file.
    pub fn load(path: &std::path::Path) -> Result<Self, Error> {
        let text = std::fs::read_to_string(path).map_err(|source| Error::ReplayRead {
            path: path.to_path_buf(),
            source,
        })?;
        Self::parse(&text)
    }
}

fn hex(bytes: &[u8]) -> String {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    let mut s = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        s.push(char::from(DIGITS[usize::from(b >> 4)]));
        s.push(char::from(DIGITS[usize::from(b & 15)]));
    }
    s
}

fn unhex(text: &str) -> Option<Vec<u8>> {
    let digits = text.as_bytes();
    if !digits.len().is_multiple_of(2) {
        return None;
    }
    let nibble = |c: u8| char::from(c).to_digit(16).and_then(|d| u8::try_from(d).ok());
    digits
        .as_chunks::<2>()
        .0
        .iter()
        .map(|pair| Some(nibble(pair[0])? << 4 | nibble(pair[1])?))
        .collect()
}

/// The session id of a slot number in a recording.
fn session_of(slot: u32) -> Option<SessionId> {
    SessionId::new(ShardId(0), slot, 1)
}

/// The slot number of a session id, and its full text when the id is not (shard 0, generation 1).
fn alias(session: SessionId) -> (Option<u32>, Option<String>) {
    let plain = session.shard() == ShardId(0) && session.generation() == 1;
    (Some(session.slot()), (!plain).then(|| session.to_string()))
}

/// Builds the event of a line and gives it to `f`. The event borrows a local
/// body buffer, so it cannot be returned.
fn with_event<M, R>(line: &Line, f: impl FnOnce(Event<'_, M>) -> R) -> Result<R, &'static str> {
    let session = || line.s.and_then(session_of).ok_or("the event needs `s`");
    let link = || line.link.map(LinkId).ok_or("the event needs `link`");
    let body = line
        .body
        .as_deref()
        .map_or(Some(Vec::new()), unhex)
        .ok_or("`body` is not hex text")?;
    let event = match line.ev.as_deref().unwrap_or_default() {
        "start" => Event::Start,
        "stop" => Event::Stop,
        "accepted" => Event::Accepted {
            session: session()?,
            listener: ListenerId(line.listener.unwrap_or(1)),
            peer: line.peer.unwrap_or_else(|| SocketAddr::from(([127, 0, 0, 1], 1))),
        },
        "connected" => Event::Connected {
            session: session()?,
            link: link()?,
            first: line.first.unwrap_or(true),
        },
        "connect_failed" => Event::ConnectFailed { link: link()? },
        "packet" => Event::Packet {
            session: session()?,
            frame: contract::Frame {
                cmd: line.cmd.ok_or("a packet needs `cmd`")?,
                body: &body,
            },
        },
        "closed" => Event::Closed {
            session: session()?,
            reason: match line.reason.as_deref().unwrap_or("remote") {
                "remote" => CloseReason::Remote,
                "local" => CloseReason::Local,
                "idle" => CloseReason::Idle,
                "send_overflow" => CloseReason::SendOverflow,
                "bad_frame" => CloseReason::BadFrame,
                "io_error" => CloseReason::IoError,
                "shutdown" => CloseReason::Shutdown,
                _ => return Err("`reason` is not known"),
            },
        },
        "timer" => Event::Timer {
            token: TimerToken(line.token.ok_or("a timer needs `token`")?),
        },
        _ => return Err("`ev` is not known"),
    };
    Ok(f(event))
}

/// Changes one action of the service to its line form.
fn line_of<M: Debug, J: Debug>(rec: &Recorded<M, J>) -> Line {
    let mut line = Line::default();
    let kind = match rec {
        Recorded::Send { session, cmd, body } => {
            (line.s, line.text) = alias(*session);
            line.cmd = Some(*cmd);
            line.body = Some(hex(body));
            "send"
        }
        Recorded::Close { session, mode } => {
            (line.s, line.text) = alias(*session);
            line.mode = Some(
                match mode {
                    CloseMode::Graceful => "graceful",
                    CloseMode::Abort => "abort",
                }
                .to_owned(),
            );
            "close"
        }
        Recorded::SetCrypt { session, name } => {
            (line.s, line.text) = alias(*session);
            line.name = Some((*name).to_owned());
            "set_crypt"
        }
        Recorded::Connect { link } => {
            line.link = Some(link.0);
            "connect"
        }
        Recorded::SetTimer { token, at } => {
            line.token = Some(token.0);
            line.at = Some(at.0);
            "set_timer"
        }
        Recorded::CancelTimer { token } => {
            line.token = Some(token.0);
            "cancel_timer"
        }
        Recorded::Post { to, msg } => {
            line.to = Some(match to {
                Address::Shard(id) => format!("shard:{}", id.0),
                Address::SessionOwner(session) => format!("owner:{}", session.slot()),
                Address::AllShards => "all".to_owned(),
            });
            line.text = Some(format!("{msg:?}"));
            "post"
        }
        Recorded::Job { job } => {
            line.text = Some(format!("{job:?}"));
            "job"
        }
        Recorded::SendRaw { session, wire } => {
            (line.s, line.text) = alias(*session);
            line.body = Some(hex(wire));
            "send_raw"
        }
        Recorded::CloseListener { listener } => {
            line.listener = Some(listener.0);
            "close_listener"
        }
        Recorded::StopReconnect { link } => {
            line.link = Some(link.0);
            "stop_reconnect"
        }
        Recorded::Shutdown => "shutdown",
    };
    line.out = Some(kind.to_owned());
    line
}

/// The offset of the first different byte of two hex bodies.
fn first_diff(expected: &Line, actual: &Line) -> Option<usize> {
    let (a, b) = (unhex(expected.body.as_deref()?)?, unhex(actual.body.as_deref()?)?);
    if a == b {
        return None;
    }
    Some(
        a.iter()
            .zip(&b)
            .position(|(x, y)| x != y)
            .unwrap_or_else(|| a.len().min(b.len())),
    )
}

/// Replays `recording` against a new `S` and compares the outputs.
///
/// `jobs` runs each `Action::Job`. With `None`, a job gives no result message.
pub fn replay<S: Service>(
    config: &S::Config,
    recording: &Recording,
    level: Level,
    mut jobs: Option<Box<dyn JobRunner<S>>>,
) -> Outcome
where
    S::Msg: Debug,
    S::Job: Debug,
{
    let mut harness = Harness::<S>::with_shard(
        config,
        ShardInfo {
            id: ShardId(0),
            count: 1,
        },
    );
    let mut outcome = Outcome::default();
    for step in &recording.steps {
        if let Some(t) = step.event.t {
            harness.now = Millis(t);
        }
        // `parse` checked the event, so an error here cannot occur for a parsed recording.
        let Ok(first) = with_event::<S::Msg, _>(&step.event, |event| harness.feed(event)) else {
            continue;
        };
        outcome.events += 1;

        // The actions of the event, then the actions of each message that they cause, in FIFO order.
        let mut actual = Vec::new();
        let mut queue = std::collections::VecDeque::from([first]);
        while let Some(batch) = queue.pop_front() {
            for rec in batch {
                actual.push(line_of(&rec));
                let (from, msg) = match rec {
                    Recorded::Post { msg, .. } => (Origin::Shard(ShardId(0)), Some(msg)),
                    Recorded::Job { job } => (Origin::Job, jobs.as_mut().and_then(|runner| runner.run(job))),
                    _ => continue,
                };
                if let Some(msg) = msg {
                    outcome.events += 1;
                    queue.push_back(harness.feed(Event::Message { from, msg }));
                }
            }
        }

        outcome.blessed.push_str(&step.event.json());
        outcome.blessed.push('\n');
        let actual: Vec<Line> = actual.into_iter().filter(|l| level.keeps(l)).collect();
        for line in &actual {
            outcome.blessed.push_str(&line.json());
            outcome.blessed.push('\n');
        }
        let expected: Vec<&(usize, Line)> = step.expected.iter().filter(|(_, l)| level.keeps(l)).collect();
        for i in 0..expected.len().max(actual.len()) {
            outcome.compared += 1;
            let (want, got) = (expected.get(i), actual.get(i));
            if want.map(|(_, l)| l) == got {
                continue;
            }
            outcome.mismatches.push(Mismatch {
                line: want.map_or(step.line, |(n, _)| *n),
                expected: want.map(|(_, l)| l.json()),
                actual: got.map(Line::json),
                first_diff: want.zip(got).and_then(|((_, w), g)| first_diff(w, g)),
            });
        }
    }
    outcome
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::services::echo::Echo;
    use crate::services::login::{Login, LoginConfig};

    const LOGIN: &str = include_str!("../replays/login.replay");

    #[test]
    fn replay_of_the_sample_file_has_no_mismatch() {
        let rec = Recording::parse(LOGIN).unwrap();
        for level in [Level::Sends, Level::All] {
            let out = replay::<Login>(&LoginConfig::default(), &rec, level, None);
            assert!(out.mismatches.is_empty(), "{:#?}", out.mismatches);
            assert!(out.compared > 0 && out.events > rec.steps.len());
        }
    }

    #[test]
    fn blessed_text_is_a_recording_that_replays_clean() {
        let rec = Recording::parse(LOGIN).unwrap();
        let first = replay::<Login>(&LoginConfig::default(), &rec, Level::All, None);
        let again = Recording::parse(&first.blessed).unwrap();
        let second = replay::<Login>(&LoginConfig::default(), &again, Level::All, None);
        assert!(second.mismatches.is_empty());
        assert_eq!(first.blessed, second.blessed);
    }

    #[test]
    fn replay_reports_a_different_byte() {
        let text = "{\"ev\":\"packet\",\"s\":1,\"cmd\":9,\"body\":\"0a0b0c\"}\n\n# The echo gives 0a0b0c.\n\
                    {\"out\":\"send\",\"s\":1,\"cmd\":9,\"body\":\"0a0bff\"}\n";
        let out = replay::<Echo>(&(), &Recording::parse(text).unwrap(), Level::Sends, None);
        assert_eq!(out.mismatches.len(), 1);
        let m = &out.mismatches[0];
        assert_eq!((m.line, m.first_diff), (4, Some(2)));
        assert!(m.to_string().contains("the bodies differ from byte 2"), "{m}");
    }

    #[test]
    fn replay_reports_missing_and_extra_outputs() {
        let text = "{\"ev\":\"start\"}\n{\"out\":\"send\",\"s\":1,\"cmd\":9,\"body\":\"\"}\n\
                    {\"ev\":\"packet\",\"s\":1,\"cmd\":9}\n";
        let out = replay::<Echo>(&(), &Recording::parse(text).unwrap(), Level::Sends, None);
        assert_eq!(out.mismatches.len(), 2);
        assert_eq!(
            (out.mismatches[0].line, out.mismatches[0].actual.as_deref()),
            (2, None)
        );
        assert_eq!(
            (out.mismatches[1].line, out.mismatches[1].expected.as_deref()),
            (3, None)
        );
    }

    #[test]
    fn sends_level_ignores_other_outputs() {
        let text = "{\"ev\":\"accepted\",\"s\":1}\n";
        let rec = Recording::parse(text).unwrap();
        let sends = replay::<Login>(&LoginConfig::default(), &rec, Level::Sends, None);
        assert!(sends.mismatches.is_empty());
        let all = replay::<Login>(&LoginConfig::default(), &rec, Level::All, None);
        assert_eq!(all.mismatches.len(), 1); // The `set_timer` is not in the file.
        assert!(all.blessed.contains("\"out\":\"set_timer\""));
    }

    #[test]
    fn parse_bad_lines_are_errors_with_the_line_number() {
        for (text, line) in [
            ("{\"out\":\"send\"}", 1),
            ("{\"ev\":\"start\"}\nnot json", 2),
            ("{\"ev\":\"start\",\"out\":\"send\"}", 1),
            ("{}", 1),
            ("# c\n{\"ev\":\"packet\",\"s\":1}", 2),
            ("{\"ev\":\"packet\",\"s\":1,\"cmd\":1,\"body\":\"abc\"}", 1),
            ("{\"ev\":\"packet\",\"s\":1,\"cmd\":1,\"body\":\"zz\"}", 1),
            ("{\"ev\":\"closed\",\"s\":1,\"reason\":\"tired\"}", 1),
            ("{\"ev\":\"dance\"}", 1),
            ("{\"ev\":\"start\",\"colour\":1}", 1),
            ("{\"ev\":\"timer\"}", 1),
        ] {
            match Recording::parse(text) {
                Err(Error::ReplayParse { line: got, .. }) => assert_eq!(got, line, "{text}"),
                other => panic!("{text}: {other:?}"),
            }
        }
    }

    #[test]
    fn hex_round_trip() {
        let bytes: Vec<u8> = (0..=255).collect();
        assert_eq!(unhex(&hex(&bytes)), Some(bytes));
        assert_eq!(unhex("0A"), Some(vec![10]));
        assert_eq!(unhex("é0"), None);
    }
}
