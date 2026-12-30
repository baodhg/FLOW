use crate::{TerminalConfig, TerminalError, TerminalExitStatus};
use nix::errno::Errno;
use nix::sys::socket::{MsgFlags, recv};
use nix::unistd::{Uid, geteuid};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::ffi::OsString;
use std::io::{self, Read, Write};
use std::os::fd::AsRawFd;
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::os::unix::net::UnixStream;
use std::time::Duration;

pub(crate) const VERSION: u32 = 1;
const STOPPED_WITHIN: Duration = Duration::from_secs(60);
const MAX_HEADER: usize = 8 * 1024 * 1024;
const MAX_PAYLOAD: usize = 16 * 1024 * 1024;

#[derive(Debug, Deserialize, Serialize)]
#[serde(tag = "do", rename_all = "snake_case")]
pub(crate) enum Request {
    Claim { version: u32 },
    Open { config: TerminalConfig },
    Close { id: u64 },
    Stop { id: u64 },
    Ending { id: u64 },
    Write { id: u64 },
    Resize { id: u64, rows: u16, columns: u16 },
    NextOutput { id: u64, wait_ms: u64 },
    OutputCopy { id: u64 },
    OutputActivity { id: u64 },
    DiscardedBytes { id: u64 },
    Rewind { id: u64 },
    AskToRedraw { id: u64 },
    ExitStatus { id: u64 },
    AcknowledgeEnd { id: u64 },
    ProcessId { id: u64 },
    ForegroundGroup { id: u64 },
    ForegroundProcess { id: u64 },
    Service { request: Value },
    List,
    Note { id: u64, note: Value },
}

#[derive(Debug, Deserialize, Serialize)]
pub(crate) struct Asked<R> {
    #[serde(flatten)]
    pub(crate) request: R,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) claim: Option<u64>,
}

impl Request {
    pub(crate) fn ends_before_a_takeover(&self) -> bool {
        matches!(
            self,
            Self::Open { .. }
                | Self::Note { .. }
                | Self::Resize { .. }
                | Self::Rewind { .. }
                | Self::AskToRedraw { .. }
                | Self::AcknowledgeEnd { .. }
        )
    }

    pub(crate) fn can_repeat(&self) -> bool {
        !matches!(
            self,
            Self::Claim { .. } | Self::Open { .. } | Self::Write { .. } | Self::Service { .. }
        )
    }

    pub(crate) fn time_limit(&self) -> Option<Duration> {
        matches!(
            self,
            Self::Stop { .. } | Self::Ending { .. } | Self::Close { .. }
        )
        .then_some(STOPPED_WITHIN)
    }
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Reply<T> {
    Value(T),
    Error(String),
}

#[derive(Debug, Deserialize, Serialize)]
pub(crate) struct Claimed {
    pub(crate) version: u32,
    pub(crate) process: u32,
    pub(crate) is_held: bool,
    #[serde(default)]
    pub(crate) claim: Option<u64>,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub(crate) struct Listed {
    pub(crate) id: u64,
    pub(crate) note: Value,
    pub(crate) heading: String,
}

#[derive(Debug, Deserialize, Serialize)]
pub(crate) struct Activity {
    pub(crate) quiet_ms: u64,
    pub(crate) closed: bool,
}

#[derive(Debug, Deserialize, Serialize)]
pub(crate) struct Ending {
    pub(crate) status: Option<TerminalExitStatus>,
    pub(crate) left_out_of_copy: u64,
}

pub(crate) fn send(
    stream: &mut UnixStream,
    header: &impl Serialize,
    payload: &[u8],
) -> io::Result<()> {
    let header = serde_json::to_vec(header)?;
    check_size(header.len(), payload.len())?;
    let mut start = Vec::with_capacity(8 + header.len());
    start.extend((header.len() as u32).to_be_bytes());
    start.extend((payload.len() as u32).to_be_bytes());
    start.extend(header);
    stream.write_all(&start)?;
    stream.write_all(payload)
}

pub(crate) fn receive(stream: &mut UnixStream) -> io::Result<(Vec<u8>, Vec<u8>)> {
    let mut sizes = [0; 8];
    stream.read_exact(&mut sizes)?;
    let [a, b, c, d, e, f, g, h] = sizes;
    let header = u32::from_be_bytes([a, b, c, d]) as usize;
    let payload = u32::from_be_bytes([e, f, g, h]) as usize;
    check_size(header, payload)?;
    let mut parts = (vec![0; header], vec![0; payload]);
    stream.read_exact(&mut parts.0)?;
    stream.read_exact(&mut parts.1)?;
    Ok(parts)
}

pub(crate) fn read_reply<T: DeserializeOwned>(header: &[u8]) -> Result<T, TerminalError> {
    match serde_json::from_slice(header) {
        Ok(Reply::Value(value)) => Ok(value),
        Ok(Reply::Error(message)) => Err(TerminalError(message)),
        Err(error) => Err(TerminalError(format!(
            "cannot read the answer of the session host: {error}"
        ))),
    }
}

fn check_size(header: usize, payload: usize) -> io::Result<()> {
    if header > MAX_HEADER || payload > MAX_PAYLOAD {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("a session host message of {header} + {payload} bytes is too large"),
        ));
    }
    Ok(())
}

pub(crate) fn check_same_user(stream: &UnixStream) -> io::Result<()> {
    if peer_user(stream)? == geteuid() {
        return Ok(());
    }
    Err(io::Error::new(
        io::ErrorKind::PermissionDenied,
        "the other end belongs to another user",
    ))
}

#[cfg(target_os = "linux")]
fn peer_user(stream: &UnixStream) -> io::Result<Uid> {
    use nix::sys::socket::{getsockopt, sockopt};
    Ok(Uid::from_raw(
        getsockopt(stream, sockopt::PeerCredentials)?.uid(),
    ))
}

#[cfg(not(target_os = "linux"))]
fn peer_user(stream: &UnixStream) -> io::Result<Uid> {
    Ok(nix::unistd::getpeereid(stream)?.0)
}

pub(crate) fn is_closed_by_peer(stream: &UnixStream) -> bool {
    let seen = recv(
        stream.as_raw_fd(),
        &mut [0],
        MsgFlags::MSG_PEEK | MsgFlags::MSG_DONTWAIT,
    );
    !matches!(seen, Err(Errno::EAGAIN | Errno::EINTR) | Ok(1..))
}

pub(crate) fn write_environment(
    variables: impl IntoIterator<Item = (OsString, OsString)>,
) -> Vec<u8> {
    let mut bytes = Vec::new();
    for (name, value) in variables {
        bytes.extend(name.as_bytes());
        bytes.push(b'=');
        bytes.extend(value.as_bytes());
        bytes.push(0);
    }
    bytes
}

pub(crate) fn read_environment(bytes: &[u8]) -> Vec<(OsString, OsString)> {
    bytes
        .split(|byte| *byte == 0)
        .filter_map(|entry| {
            let split = entry.iter().position(|byte| *byte == b'=')?;
            Some((
                OsString::from_vec(entry[..split].to_vec()),
                OsString::from_vec(entry[split + 1..].to_vec()),
            ))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn môi_trường_giữ_nguyên_byte_không_phải_utf8_và_dấu_bằng_trong_giá_trị() {
        let variables = vec![
            (OsString::from("A"), OsString::from("b=c=d")),
            (
                OsString::from("RAW"),
                OsString::from_vec(vec![0xff, b'\n', 0xfe]),
            ),
            (OsString::from("EMPTY"), OsString::new()),
        ];
        assert_eq!(
            read_environment(&write_environment(variables.clone())),
            variables
        );
    }

    #[test]
    fn tin_khai_quá_lớn_bị_từ_chối_trước_khi_cấp_bộ_nhớ() {
        let (mut sender, mut receiver) = UnixStream::pair().unwrap();
        sender.write_all(&[0xff; 8]).unwrap();
        let error = receive(&mut receiver).unwrap_err();
        assert!(error.to_string().contains("too large"), "{error}");
    }

    #[test]
    fn chỉ_yêu_cầu_dừng_có_hạn_chờ_để_trả_lời_chậm_không_bị_coi_là_đã_kết_thúc() {
        let wait_ms = 30_000;
        for request in [
            Request::NextOutput { id: 1, wait_ms },
            Request::ExitStatus { id: 1 },
            Request::OutputActivity { id: 1 },
            Request::Write { id: 1 },
        ] {
            assert_eq!(request.time_limit(), None, "{request:?}");
        }
        for request in [
            Request::Stop { id: 1 },
            Request::Ending { id: 1 },
            Request::Close { id: 1 },
        ] {
            assert!(request.time_limit().is_some(), "{request:?}");
        }
    }

    #[test]
    fn mọi_tin_của_phiên_bản_1_phải_đọc_được_mãi() {
        for request in [
            r#"{"do":"claim","version":1}"#,
            r#"{"do":"open","config":{"directory":"/","shell":"/bin/sh","arguments":["-l"],"environment":[["A","b"]],"rows":24,"columns":80,"id":7,"copy_limit":0,"heading":""}}"#,
            r#"{"do":"open","config":{"directory":"/","shell":null,"arguments":[],"environment":[],"rows":24,"columns":80,"id":null,"copy_limit":0,"heading":"","note":{"shell":{"pane":"a"}},"outlives_its_end":true}}"#,
            r#"{"do":"close","id":7}"#,
            r#"{"do":"stop","id":7}"#,
            r#"{"do":"ending","id":7}"#,
            r#"{"do":"write","id":7}"#,
            r#"{"do":"resize","id":7,"rows":24,"columns":80}"#,
            r#"{"do":"next_output","id":7,"wait_ms":300}"#,
            r#"{"do":"output_copy","id":7}"#,
            r#"{"do":"output_activity","id":7}"#,
            r#"{"do":"discarded_bytes","id":7}"#,
            r#"{"do":"rewind","id":7}"#,
            r#"{"do":"ask_to_redraw","id":7}"#,
            r#"{"do":"exit_status","id":7}"#,
            r#"{"do":"acknowledge_end","id":7}"#,
            r#"{"do":"process_id","id":7}"#,
            r#"{"do":"foreground_group","id":7}"#,
            r#"{"do":"foreground_process","id":7}"#,
            r#"{"do":"service","request":{"any":1}}"#,
            r#"{"do":"list"}"#,
            r#"{"do":"note","id":7,"note":{"agent":{}}}"#,
        ] {
            let asked = serde_json::from_str::<Asked<Request>>(request).unwrap();
            assert_eq!(asked.claim, None);
        }
        let claimed: Claimed =
            read_reply(br#"{"value":{"version":1,"process":9,"is_held":true}}"#).unwrap();
        assert!(claimed.is_held && claimed.claim.is_none());
        let listed: Vec<Listed> =
            read_reply(br#"{"value":[{"id":7,"note":{"command":{}},"heading":"$ x"}]}"#).unwrap();
        assert_eq!(listed[0].id, 7);
        read_reply::<Activity>(br#"{"value":{"quiet_ms":5,"closed":false}}"#).unwrap();
        read_reply::<Ending>(
            br#"{"value":{"status":{"exit_code":3,"signal":null},"left_out_of_copy":0}}"#,
        )
        .unwrap();
        let error = read_reply::<u64>(br#"{"error":"gone"}"#).unwrap_err();
        assert_eq!(error.to_string(), "gone");
    }

    #[test]
    fn yêu_cầu_có_trường_lạ_vẫn_đọc_được() {
        let request = serde_json::from_str::<Request>(
            r#"{"do":"close","id":7,"claim":2,"added_later":true}"#,
        )
        .unwrap();
        assert!(matches!(request, Request::Close { id: 7 }));
    }
}
