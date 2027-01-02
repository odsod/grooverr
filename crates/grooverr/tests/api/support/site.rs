//! Fake sites that send small bodies, and record what was asked.

use std::{
    fmt::Write as _,
    sync::{Arc, Mutex, PoisonError},
    time::Instant,
};

use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpListener, TcpStream},
    sync::watch,
};

/// Holds answers back for as long as a test needs them to be on their way. A fixed time would be over too early on a busy computer.
#[derive(Debug, Clone)]
pub struct Gate(watch::Sender<bool>);

impl Gate {
    pub fn closed() -> Self {
        Self(watch::Sender::new(false))
    }

    pub fn open(&self) {
        self.0.send_replace(true);
    }

    pub fn close(&self) {
        self.0.send_replace(false);
    }

    async fn pass(&self) {
        let opened = self
            .0
            .subscribe()
            .wait_for(|is_open| *is_open)
            .await
            .is_ok();
        assert!(opened, "the gate is there while it is used");
    }
}

pub async fn serve(body: Vec<u8>) -> String {
    let site = FakeSite::start(move |_| Reply::ok(body.clone())).await;
    format!("{}/archive.zip", site.url)
}

pub async fn serve_behind(body: Vec<u8>, gate: &Gate) -> String {
    let gate = gate.clone();
    let site = FakeSite::start(move |_| Reply::ok(body.clone()).behind(&gate)).await;
    format!("{}/archive.zip", site.url)
}

/// What a fake site answers.
#[derive(Debug, Clone)]
pub struct Reply {
    pub status: u16,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
    pub gate: Option<Gate>,
    pub ranges: bool,
}

impl Reply {
    pub fn ok(body: impl Into<Vec<u8>>) -> Self {
        Self {
            status: 200,
            headers: Vec::new(),
            body: body.into(),
            gate: None,
            ranges: true,
        }
    }

    pub fn status(status: u16) -> Self {
        Self {
            status,
            ..Self::ok(Vec::new())
        }
    }

    pub fn header(mut self, name: &str, value: &str) -> Self {
        self.headers.push((name.to_owned(), value.to_owned()));
        self
    }

    /// Sends half of the body, and the rest when the gate is open.
    pub fn behind(mut self, gate: &Gate) -> Self {
        self.gate = Some(gate.clone());
        self
    }

    pub fn ignore_range(mut self) -> Self {
        self.ranges = false;
        self
    }
}

/// A request that a fake site received.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Asked {
    pub method: String,
    pub path: String,
    /// The lines before the body.
    pub headers: String,
    pub body: String,
    pub range: Option<String>,
}

async fn read_asked(stream: &mut TcpStream) -> Option<Asked> {
    let mut raw = Vec::new();
    let mut buffer = [0_u8; 1024];
    while !raw.windows(4).any(|window| window == b"\r\n\r\n") {
        let read = stream.read(&mut buffer).await.ok()?;
        if read == 0 || raw.len() > 64 * 1024 {
            return None;
        }
        raw.extend_from_slice(&buffer[..read]);
    }
    let end = raw.windows(4).position(|window| window == b"\r\n\r\n")? + 4;
    let head = String::from_utf8_lossy(&raw[..end]).into_owned();
    let line = head.lines().next().unwrap_or_default();
    let mut parts = line.split_whitespace();
    let method = parts.next().unwrap_or_default().to_owned();
    let path = parts.next().unwrap_or("/").to_owned();
    let length = head.lines().find_map(|line| {
        let (name, value) = line.split_once(':')?;
        name.eq_ignore_ascii_case("content-length")
            .then(|| value.trim().parse::<usize>().ok())
            .flatten()
    });
    let length = length.unwrap_or(0);
    let range = head.lines().find_map(|line| {
        let (name, value) = line.split_once(':')?;
        name.eq_ignore_ascii_case("range")
            .then(|| value.trim().to_owned())
    });
    let mut body = raw[end..].to_vec();
    while body.len() < length {
        let read = stream.read(&mut buffer).await.ok()?;
        if read == 0 {
            break;
        }
        body.extend_from_slice(&buffer[..read]);
    }
    body.truncate(length.min(body.len()));
    Some(Asked {
        method,
        path,
        headers: head,
        body: String::from_utf8_lossy(&body).into_owned(),
        range,
    })
}

fn parse_range(value: &str, total: usize) -> Option<(usize, usize)> {
    if total == 0 {
        return None;
    }
    let spec = value.trim().strip_prefix("bytes=")?;
    if spec.contains(',') {
        return None;
    }
    let (start, end) = spec.split_once('-')?;
    if start.is_empty() {
        let suffix = end.parse::<usize>().ok()?;
        if suffix == 0 {
            return None;
        }
        return Some((total.saturating_sub(suffix), total - 1));
    }
    let start = start.parse::<usize>().ok()?;
    if start >= total {
        return None;
    }
    let end = if end.is_empty() {
        total - 1
    } else {
        end.parse::<usize>().ok()?.min(total - 1)
    };
    (end >= start).then_some((start, end))
}

async fn write_reply(stream: &mut TcpStream, asked: &Asked, mut reply: Reply) {
    if reply.ranges
        && reply.status == 200
        && let Some(range) = asked.range.as_deref()
    {
        let total = reply.body.len();
        if let Some((start, end)) = parse_range(range, total) {
            reply.status = 206;
            reply.body = reply.body[start..=end].to_vec();
            reply.headers.push((
                "Content-Range".to_owned(),
                format!("bytes {start}-{end}/{total}"),
            ));
            reply
                .headers
                .push(("Accept-Ranges".to_owned(), "bytes".to_owned()));
        } else {
            reply.status = 416;
            reply.body.clear();
            reply
                .headers
                .push(("Content-Range".to_owned(), format!("bytes */{total}")));
        }
    }
    let reason = match reply.status {
        200 => "OK",
        206 => "Partial Content",
        302 => "Found",
        401 => "Unauthorized",
        404 => "Not Found",
        416 => "Range Not Satisfiable",
        429 => "Too Many Requests",
        500 => "Internal Server Error",
        503 => "Service Unavailable",
        _ => "Other",
    };
    let mut response = format!(
        "HTTP/1.1 {} {reason}\r\nContent-Length: {}\r\nConnection: close\r\n",
        reply.status,
        reply.body.len()
    );
    for (name, value) in &reply.headers {
        let _ = write!(response, "{name}: {value}\r\n");
    }
    response.push_str("\r\n");
    if stream.write_all(response.as_bytes()).await.is_err() {
        return;
    }
    if reply.body.is_empty() {
        return;
    }
    let (first, rest) = reply.body.split_at(reply.body.len() / 2);
    if stream.write_all(first).await.is_err() {
        return;
    }
    if let Some(gate) = reply.gate {
        gate.pass().await;
    }
    // Grooverr can have stopped the request.
    let _ = stream.write_all(rest).await;
}

/// A site that answers from a handler and remembers each request that it got.
#[derive(Debug, Clone)]
pub struct FakeSite {
    pub url: String,
    requests: Arc<Mutex<Vec<(Asked, Instant)>>>,
}

impl FakeSite {
    pub async fn start(handler: impl Fn(&str) -> Reply + Send + Sync + 'static) -> Self {
        Self::start_asked(move |asked| handler(&asked.path)).await
    }

    pub async fn start_asked(handler: impl Fn(&Asked) -> Reply + Send + Sync + 'static) -> Self {
        let handler = Arc::new(handler);
        let requests = Arc::new(Mutex::new(Vec::new()));
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let recorded = Arc::clone(&requests);
        tokio::spawn(async move {
            while let Ok((mut stream, _)) = listener.accept().await {
                let handler = Arc::clone(&handler);
                let recorded = Arc::clone(&recorded);
                tokio::spawn(async move {
                    let Some(asked) = read_asked(&mut stream).await else {
                        return;
                    };
                    recorded
                        .lock()
                        .unwrap_or_else(PoisonError::into_inner)
                        .push((asked.clone(), Instant::now()));
                    let reply = handler(&asked);
                    write_reply(&mut stream, &asked, reply).await;
                });
            }
        });
        Self {
            url: format!("http://{address}"),
            requests,
        }
    }

    pub fn paths(&self) -> Vec<String> {
        self.asked().into_iter().map(|asked| asked.path).collect()
    }

    pub fn asked(&self) -> Vec<Asked> {
        self.records().into_iter().map(|(asked, _)| asked).collect()
    }

    pub fn times(&self) -> Vec<Instant> {
        self.records().into_iter().map(|(_, time)| time).collect()
    }

    pub fn requests(&self) -> Vec<(String, Instant)> {
        self.records()
            .into_iter()
            .map(|(asked, time)| (asked.path, time))
            .collect()
    }

    fn records(&self) -> Vec<(Asked, Instant)> {
        self.requests
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}
