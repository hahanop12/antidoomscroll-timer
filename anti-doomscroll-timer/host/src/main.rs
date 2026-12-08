//! `adt-host`: the native-messaging host of the Anti-Doomscroll Timer.
//!
//! The browser starts this program when the extension calls
//! `runtime.connectNative("com.antidoomscroll.timer")`. Every message arrives on
//! stdin as a 4-byte length (native byte order) followed by that many bytes of
//! UTF-8 JSON. Each `{"url": ...}` message is forwarded to the desktop app as one
//! JSON line over TCP on 127.0.0.1:9005. When the app is not running the
//! message is dropped. The program ends at EOF on stdin.
//!
//! Nothing is ever written to stdout: the browser would read it as a
//! (malformed) native-messaging reply. Diagnostics go to stderr, which Chrome
//! and Firefox show in their logs.

use std::io::{self, Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpStream};
use std::time::Duration;

const APP_PORT: u16 = 9005;
const TIMEOUT: Duration = Duration::from_secs(2);
/// Browsers send at most a few hundred bytes; refuse anything absurd.
const MAX_MESSAGE: u32 = 64 * 1024;
const MAX_URL: usize = 2048;

fn main() {
    // The browser passes the caller's origin (and on Windows --parent-window=…)
    // as arguments; they are not needed.
    let mut stdin = io::stdin().lock();
    loop {
        match read_message(&mut stdin) {
            Ok(Some(message)) => {
                if let Some(line) = to_line(&message) {
                    if let Err(e) = forward(&line) {
                        eprintln!("adt-host: app not reachable, message dropped ({e})");
                    }
                }
            }
            Ok(None) => break, // EOF: the browser closed the port
            Err(e) => {
                eprintln!("adt-host: {e}");
                break;
            }
        }
    }
}

/// Reads one native-messaging frame. `Ok(None)` means clean EOF before a frame.
fn read_message(input: &mut impl Read) -> io::Result<Option<Vec<u8>>> {
    let mut len = [0u8; 4];
    let mut filled = 0;
    while filled < 4 {
        match input.read(&mut len[filled..]) {
            Ok(0) if filled == 0 => return Ok(None),
            Ok(0) => return Err(io::ErrorKind::UnexpectedEof.into()),
            Ok(n) => filled += n,
            Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
            Err(e) => return Err(e),
        }
    }
    let len = u32::from_ne_bytes(len);
    if len > MAX_MESSAGE {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("message of {len} bytes is too large"),
        ));
    }
    let mut message = vec![0u8; len as usize];
    input.read_exact(&mut message)?;
    Ok(Some(message))
}

/// Turns a message into the line the app expects, or `None` if it is not a
/// `{"url": "<string>"}` object.
fn to_line(message: &[u8]) -> Option<String> {
    let value: serde_json::Value = serde_json::from_slice(message).ok()?;
    let url = value.get("url")?.as_str()?;
    if url.is_empty() || url.len() > MAX_URL {
        return None;
    }
    let mut line = serde_json::json!({ "url": url }).to_string();
    line.push('\n');
    Some(line)
}

fn forward(line: &str) -> io::Result<()> {
    let addr = SocketAddr::from((Ipv4Addr::LOCALHOST, APP_PORT));
    let mut stream = TcpStream::connect_timeout(&addr, TIMEOUT)?;
    stream.set_write_timeout(Some(TIMEOUT))?;
    stream.write_all(line.as_bytes())?;
    stream.flush()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(json: &str) -> Vec<u8> {
        let mut out = (json.len() as u32).to_ne_bytes().to_vec();
        out.extend_from_slice(json.as_bytes());
        out
    }

    #[test]
    fn reads_consecutive_frames_then_eof() {
        let mut data = frame(r#"{"url":"https://www.youtube.com/shorts/a"}"#);
        data.extend(frame(r#"{"url":"https://www.youtube.com/shorts/b"}"#));
        let mut input = io::Cursor::new(data);
        let first = read_message(&mut input).unwrap().unwrap();
        assert_eq!(
            to_line(&first).unwrap(),
            "{\"url\":\"https://www.youtube.com/shorts/a\"}\n"
        );
        assert!(read_message(&mut input).unwrap().is_some());
        assert!(read_message(&mut input).unwrap().is_none());
    }

    #[test]
    fn truncated_frame_is_an_error() {
        let mut data = frame(r#"{"url":"x"}"#);
        data.truncate(8);
        assert!(read_message(&mut io::Cursor::new(data)).is_err());
        assert!(read_message(&mut io::Cursor::new(vec![1u8, 0])).is_err());
    }

    #[test]
    fn oversized_frame_is_refused() {
        let data = (MAX_MESSAGE + 1).to_ne_bytes().to_vec();
        assert!(read_message(&mut io::Cursor::new(data)).is_err());
    }

    #[test]
    fn only_url_messages_are_forwarded() {
        assert!(to_line(b"not json").is_none());
        assert!(to_line(br#"{"foo":1}"#).is_none());
        assert!(to_line(br#"{"url":42}"#).is_none());
        assert!(to_line(br#"{"url":""}"#).is_none());
        // Extra keys are dropped, only the url is passed on.
        assert_eq!(
            to_line(br#"{"url":"https://x/reel/1","extra":true}"#).unwrap(),
            "{\"url\":\"https://x/reel/1\"}\n"
        );
    }
}
