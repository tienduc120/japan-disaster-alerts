//! A fake of JMA's server for the poller's tests: it serves feeds with `ETag` headers and telegrams, fails on request,
//! and counts what was asked for.

use std::collections::HashMap;
use std::fmt::Write as _;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::Mutex;

use jiff::Timestamp;
use tokio::io::AsyncWriteExt;
use tokio::net::TcpListener;

use crate::test_server::read_request;

/// One entry of a fake feed.
#[derive(Debug, Clone)]
pub(super) struct Item {
    pub(super) file: String,
    /// Overrides the usual address, to model an entry that points elsewhere.
    pub(super) id: Option<String>,
    pub(super) content: String,
    pub(super) updated: Timestamp,
}

#[derive(Debug, Default)]
struct State {
    feeds: HashMap<String, Vec<Item>>,
    files: HashMap<String, Vec<u8>>,
    fail_first: HashMap<String, u32>,
    feed_fails: u32,
    hits: HashMap<String, u32>,
}

#[derive(Debug)]
pub(super) struct FakeJma {
    listener: TcpListener,
    base: String,
    state: Mutex<State>,
}

impl FakeJma {
    pub(super) async fn start() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        Self {
            listener,
            base,
            state: Mutex::default(),
        }
    }

    pub(super) fn feed_base(&self) -> String {
        format!("{}/feed/", self.base)
    }

    pub(super) fn data_base(&self) -> String {
        format!("{}/data/", self.base)
    }

    pub(super) fn put(&self, file: &str, data: &str) {
        self.state
            .lock()
            .unwrap()
            .files
            .insert(file.to_owned(), data.as_bytes().to_vec());
    }

    pub(super) fn add(&self, feed: &str, item: Item) {
        self.state
            .lock()
            .unwrap()
            .feeds
            .entry(feed.to_owned())
            .or_default()
            .push(item);
    }

    pub(super) fn fail_feeds(&self, count: u32) {
        self.state.lock().unwrap().feed_fails = count;
    }

    pub(super) fn fail_first(&self, file: &str, count: u32) {
        self.state.lock().unwrap().fail_first.insert(file.to_owned(), count);
    }

    /// How often a key was asked for: `feed:<name>`, `conditional:<name>` (answered "not modified"), `data:<file>`.
    pub(super) fn hits(&self, key: &str) -> u32 {
        self.state.lock().unwrap().hits.get(key).copied().unwrap_or(0)
    }

    /// Answers requests one at a time until the future is dropped.
    pub(super) async fn serve(&self) {
        while let Ok((mut stream, _)) = self.listener.accept().await {
            let request = read_request(&mut stream).await;
            let path = request.line.split(' ').nth(1).unwrap_or_default().to_owned();
            let if_none_match = request.headers.lines().find_map(|line| {
                let (name, value) = line.split_once(':')?;
                name.eq_ignore_ascii_case("if-none-match")
                    .then(|| value.trim().to_owned())
            });
            let (status, etag, body) = self.answer(&path, if_none_match.as_deref());
            let mut head = format!(
                "HTTP/1.1 {status} X\r\nConnection: close\r\nContent-Length: {}\r\n",
                body.len()
            );
            if let Some(etag) = etag {
                write!(head, "ETag: {etag}\r\n").unwrap();
            }
            head.push_str("\r\n");
            stream.write_all(head.as_bytes()).await.unwrap();
            stream.write_all(&body).await.unwrap();
            stream.shutdown().await.unwrap();
        }
    }

    fn answer(&self, path: &str, if_none_match: Option<&str>) -> (u16, Option<String>, Vec<u8>) {
        let mut state = self.state.lock().unwrap();
        if let Some(name) = path.strip_prefix("/feed/") {
            *state.hits.entry(format!("feed:{name}")).or_default() += 1;
            if state.feed_fails > 0 {
                state.feed_fails -= 1;
                return (500, None, Vec::new());
            }
            let body = self.atom(state.feeds.get(name).map(Vec::as_slice).unwrap_or_default());
            let etag = format!("\"{:x}\"", hash_of(&body));
            if if_none_match == Some(etag.as_str()) {
                *state.hits.entry(format!("conditional:{name}")).or_default() += 1;
                return (304, Some(etag), Vec::new());
            }
            return (200, Some(etag), body.into_bytes());
        }
        if let Some(file) = path.strip_prefix("/data/") {
            *state.hits.entry(format!("data:{file}")).or_default() += 1;
            if let Some(left) = state.fail_first.get_mut(file).filter(|left| **left > 0) {
                *left -= 1;
                return (500, None, Vec::new());
            }
            return state
                .files
                .get(file)
                .map_or((404, None, Vec::new()), |body| (200, None, body.clone()));
        }
        (404, None, Vec::new())
    }

    fn atom(&self, items: &[Item]) -> String {
        let mut body =
            String::from(r#"<?xml version="1.0" encoding="utf-8"?><feed xmlns="http://www.w3.org/2005/Atom">"#);
        for item in items {
            let id = item
                .id
                .clone()
                .unwrap_or_else(|| format!("{}{}", self.data_base(), item.file));
            write!(
                body,
                "<entry><title>震源・震度に関する情報</title><id>{}</id><updated>{}</updated><content type=\"text\">{}</content></entry>",
                escape(&id),
                item.updated,
                escape(&item.content)
            )
            .unwrap();
        }
        body.push_str("</feed>");
        body
    }
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

fn hash_of(text: &str) -> u64 {
    let mut hasher = DefaultHasher::new();
    text.hash(&mut hasher);
    hasher.finish()
}
