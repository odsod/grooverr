//! Fake sites that send small bodies, and record what was asked.

use std::{
    fmt::Write as _,
    sync::{Arc, Mutex, PoisonError},
    time::{Duration, Instant},
};

use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpListener,
};

pub async fn serve_chunks(body: Vec<u8>, chunks: usize, delay: Duration) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    tokio::spawn(async move {
        while let Ok((mut stream, _)) = listener.accept().await {
            let body = body.clone();
            tokio::spawn(async move {
                let mut request = [0_u8; 1024];
                let _ = stream.read(&mut request).await;
                let head = format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n", body.len());
                stream.write_all(head.as_bytes()).await.unwrap();
                let size = body.len().max(1);
                let part = (size / chunks.max(1)).max(1);
                for (index, chunk) in body.chunks(part).enumerate() {
                    if index > 0 && !delay.is_zero() {
                        tokio::time::sleep(delay).await;
                    }
                    let _ = stream.write_all(chunk).await;
                }
            });
        }
    });
    format!("http://{address}/archive.zip")
}

pub async fn serve(body: Vec<u8>) -> String {
    serve_chunks(body, 1, Duration::ZERO).await
}

/// What a fake site answers.
#[derive(Debug, Clone)]
pub struct Reply {
    pub status: u16,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
    pub chunks: usize,
    pub delay: Duration,
}

impl Reply {
    pub fn ok(body: impl Into<Vec<u8>>) -> Self {
        Self {
            status: 200,
            headers: Vec::new(),
            body: body.into(),
            chunks: 1,
            delay: Duration::ZERO,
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

    pub fn slow(mut self, chunks: usize, delay: Duration) -> Self {
        self.chunks = chunks.max(1);
        self.delay = delay;
        self
    }
}

/// A site that answers from a handler and remembers each path that it was asked for.
#[derive(Debug, Clone)]
pub struct FakeSite {
    pub url: String,
    requests: Arc<Mutex<Vec<(String, Instant)>>>,
}

impl FakeSite {
    pub async fn start(handler: impl Fn(&str) -> Reply + Send + Sync + 'static) -> Self {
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
                    let mut head = Vec::new();
                    let mut buffer = [0_u8; 1024];
                    while !head.windows(4).any(|window| window == b"\r\n\r\n") {
                        let Ok(read) = stream.read(&mut buffer).await else {
                            return;
                        };
                        if read == 0 || head.len() > 16 * 1024 {
                            return;
                        }
                        head.extend_from_slice(&buffer[..read]);
                    }
                    let head = String::from_utf8_lossy(&head);
                    let line = head.lines().next().unwrap_or_default();
                    let path = line.split_whitespace().nth(1).unwrap_or("/").to_owned();
                    recorded
                        .lock()
                        .unwrap_or_else(PoisonError::into_inner)
                        .push((path.clone(), Instant::now()));
                    let reply = handler(&path);
                    let reason = match reply.status {
                        200 => "OK",
                        401 => "Unauthorized",
                        404 => "Not Found",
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
                    let size = reply.body.len();
                    let part = (size / reply.chunks).max(1);
                    for (index, chunk) in reply.body.chunks(part).enumerate() {
                        if index > 0 && !reply.delay.is_zero() {
                            tokio::time::sleep(reply.delay).await;
                        }
                        if stream.write_all(chunk).await.is_err() {
                            return;
                        }
                    }
                });
            }
        });
        Self {
            url: format!("http://{address}"),
            requests,
        }
    }

    pub fn paths(&self) -> Vec<String> {
        self.requests().into_iter().map(|(path, _)| path).collect()
    }

    pub fn times(&self) -> Vec<Instant> {
        self.requests().into_iter().map(|(_, time)| time).collect()
    }

    pub fn requests(&self) -> Vec<(String, Instant)> {
        self.requests
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}
