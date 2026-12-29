//! A fake site that sends a body in chunks.

use std::time::Duration;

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
