//! TCP server on 127.0.0.1:9005. `adt-host` and the Safari handler send one
//! JSON line per video: `{"url": "<normalized url>"}\n`.

use std::io::{self, BufRead, BufReader, Read};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::sync::Arc;
use std::thread;
use std::time::Duration;

pub const PORT: u16 = 9005;
const READ_TIMEOUT: Duration = Duration::from_secs(2);
/// Bytes read from one connection at most.
const MAX_CONNECTION_BYTES: u64 = 64 * 1024;
const MAX_URL: usize = 2048;

/// Binds the port on the loopback interface only. Fails if it is taken.
pub fn bind() -> io::Result<TcpListener> {
    TcpListener::bind((Ipv4Addr::LOCALHOST, PORT))
}

/// Accepts connections forever and calls `on_url` for each valid line.
pub fn serve(listener: TcpListener, on_url: impl Fn(String) + Send + Sync + 'static) {
    let on_url = Arc::new(on_url);
    thread::Builder::new()
        .name("url-server".into())
        .spawn(move || {
            for stream in listener.incoming() {
                match stream {
                    Ok(stream) => {
                        let on_url = Arc::clone(&on_url);
                        let _ = thread::Builder::new()
                            .name("url-conn".into())
                            .spawn(move || handle(stream, &*on_url));
                    }
                    Err(e) => eprintln!("[server] accept failed: {e}"),
                }
            }
        })
        .expect("cannot start the URL server thread");
}

fn handle(stream: TcpStream, on_url: &dyn Fn(String)) {
    if stream.set_read_timeout(Some(READ_TIMEOUT)).is_err() {
        return;
    }
    let reader = BufReader::new(stream.take(MAX_CONNECTION_BYTES));
    for line in reader.lines() {
        match line {
            Ok(line) => {
                if let Some(url) = parse_line(&line) {
                    on_url(url);
                }
            }
            Err(_) => break, // timeout, invalid UTF-8 or closed
        }
    }
}

/// Extracts the URL from one `{"url": "..."}` line.
pub fn parse_line(line: &str) -> Option<String> {
    let value: serde_json::Value = serde_json::from_str(line.trim()).ok()?;
    let url = value.get("url")?.as_str()?;
    (!url.is_empty() && url.len() <= MAX_URL).then(|| url.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use std::sync::mpsc;

    #[test]
    fn parses_url_lines_only() {
        assert_eq!(
            parse_line("{\"url\": \"https://www.youtube.com/shorts/abc\"}\r"),
            Some("https://www.youtube.com/shorts/abc".into())
        );
        assert_eq!(parse_line(""), None);
        assert_eq!(parse_line("hello"), None);
        assert_eq!(parse_line("{\"url\": 3}"), None);
        assert_eq!(parse_line("[\"url\"]"), None);
        assert_eq!(parse_line(&format!("{{\"url\":\"{}\"}}", "a".repeat(3000))), None);
    }

    #[test]
    fn serves_several_lines_per_connection() {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let addr = listener.local_addr().unwrap();
        let (tx, rx) = mpsc::channel();
        let tx = std::sync::Mutex::new(tx);
        serve(listener, move |url| tx.lock().unwrap().send(url).unwrap());

        let mut client = TcpStream::connect(addr).unwrap();
        client
            .write_all(b"{\"url\":\"a\"}\nnot json\n{\"url\":\"b\"}\n")
            .unwrap();
        drop(client);
        let timeout = Duration::from_secs(2);
        assert_eq!(rx.recv_timeout(timeout).unwrap(), "a");
        assert_eq!(rx.recv_timeout(timeout).unwrap(), "b");
    }
}
