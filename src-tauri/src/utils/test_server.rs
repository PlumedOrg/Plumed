//! Test helper: a local server answering raw bytes, to play a relay or a
//! download host that lies about sizes, truncates or stalls.

use std::net::SocketAddr;
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};

/// Serves `answer` to the first request on a local port, then keeps the
/// connection open for `linger` (a stalled body) before closing it.
pub(crate) async fn one_shot(answer: Vec<u8>, linger: Duration) -> SocketAddr {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        let (mut sock, _) = listener.accept().await.unwrap();
        let mut buf = [0u8; 2048];
        let _ = sock.read(&mut buf).await;
        let _ = sock.write_all(&answer).await;
        tokio::time::sleep(linger).await;
    });
    addr
}

/// A `200 OK` with `body` and an announced `Content-Length` of `announced`.
pub(crate) fn ok_answer(announced: usize, body: &[u8]) -> Vec<u8> {
    let mut answer = format!("HTTP/1.1 200 OK\r\nContent-Length: {announced}\r\n\r\n").into_bytes();
    answer.extend_from_slice(body);
    answer
}

/// A chunked `200 OK` (no `Content-Length`) carrying `body`.
pub(crate) fn chunked_answer(body: &[u8]) -> Vec<u8> {
    let mut answer = b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n".to_vec();
    for chunk in body.chunks(4096) {
        answer.extend_from_slice(format!("{:x}\r\n", chunk.len()).as_bytes());
        answer.extend_from_slice(chunk);
        answer.extend_from_slice(b"\r\n");
    }
    answer.extend_from_slice(b"0\r\n\r\n");
    answer
}

/// Serves each of `files` (path, body) with a `200 OK` and anything else with
/// a `404`, one request per connection, until the test ends.
pub(crate) async fn files(files: Vec<(String, Vec<u8>)>) -> SocketAddr {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        while let Ok((mut sock, _)) = listener.accept().await {
            let mut buf = [0u8; 2048];
            let read = sock.read(&mut buf).await.unwrap_or(0);
            let request = String::from_utf8_lossy(&buf[..read]);
            let path = request.split(' ').nth(1).unwrap_or_default();
            let answer = match files.iter().find(|(p, _)| p == path) {
                Some((_, body)) => {
                    let head = format!(
                        "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                        body.len()
                    );
                    [head.as_bytes(), body].concat()
                }
                None => b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
                    .to_vec(),
            };
            let _ = sock.write_all(&answer).await;
        }
    });
    addr
}
