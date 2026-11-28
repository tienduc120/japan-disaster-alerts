//! A tiny HTTP server for tests: it answers each connection with the next programmed reply and records what it got.

use std::fmt::Write as _;

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

#[derive(Debug, Clone)]
pub(crate) struct Reply {
    status: u16,
    headers: Vec<(&'static str, String)>,
    body: String,
}

impl Reply {
    pub(crate) fn status(status: u16) -> Self {
        Self {
            status,
            headers: Vec::new(),
            body: String::new(),
        }
    }

    pub(crate) fn header(mut self, name: &'static str, value: &str) -> Self {
        self.headers.push((name, value.to_owned()));
        self
    }

    pub(crate) fn body(mut self, body: &str) -> Self {
        body.clone_into(&mut self.body);
        self
    }
}

/// One request as received: its first line, headers, and body.
#[derive(Debug, Clone)]
pub(crate) struct Received {
    pub(crate) line: String,
    pub(crate) headers: String,
    pub(crate) body: String,
}

/// Answers one connection per reply, in order, then returns what each connection sent.
pub(crate) async fn serve(listener: TcpListener, replies: Vec<Reply>) -> Vec<Received> {
    let mut received = Vec::new();
    for reply in replies {
        let (mut stream, _) = listener.accept().await.unwrap();
        received.push(read_request(&mut stream).await);
        let mut response = format!(
            "HTTP/1.1 {} X\r\nConnection: close\r\nContent-Length: {}\r\n",
            reply.status,
            reply.body.len()
        );
        for (name, value) in &reply.headers {
            write!(response, "{name}: {value}\r\n").unwrap();
        }
        response.push_str("\r\n");
        response.push_str(&reply.body);
        stream.write_all(response.as_bytes()).await.unwrap();
        stream.shutdown().await.unwrap();
    }
    received
}

pub(crate) async fn read_request(stream: &mut tokio::net::TcpStream) -> Received {
    let mut data = Vec::new();
    let mut chunk = [0_u8; 4096];
    let header_end = loop {
        let read = stream.read(&mut chunk).await.unwrap();
        data.extend_from_slice(&chunk[..read]);
        if let Some(end) = data.windows(4).position(|w| w == b"\r\n\r\n") {
            break end + 4;
        }
        debug_assert!(read > 0, "the connection closed before the headers ended");
    };
    let head = String::from_utf8_lossy(&data[..header_end]).into_owned();
    let length: usize = head
        .lines()
        .find_map(|line| {
            line.to_ascii_lowercase()
                .strip_prefix("content-length:")
                .map(|v| v.trim().parse().unwrap())
        })
        .unwrap_or(0);
    while data.len() < header_end + length {
        let read = stream.read(&mut chunk).await.unwrap();
        data.extend_from_slice(&chunk[..read]);
    }
    let (line, headers) = head.split_once("\r\n").unwrap();
    Received {
        line: line.to_owned(),
        headers: headers.to_owned(),
        body: String::from_utf8_lossy(&data[header_end..header_end + length]).into_owned(),
    }
}
