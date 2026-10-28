//! Real loopback HTTP simulator. Payload capture uses only synthetic test credentials.
use std::{
    collections::VecDeque,
    sync::{Arc, Mutex},
};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpListener,
};
#[derive(Clone, Debug)]
pub struct Captured {
    pub path: String,
    pub body: Vec<u8>,
    pub headers: String,
}
pub struct Server {
    pub origin: String,
    pub requests: Arc<Mutex<Vec<Captured>>>,
    task: tokio::task::JoinHandle<()>,
}
impl Drop for Server {
    fn drop(&mut self) {
        self.task.abort();
    }
}
impl Server {
    pub async fn start(responses: Vec<(u16, serde_json::Value)>) -> Self {
        Self::start_with(move |_| responses).await
    }
    pub async fn start_with(
        make_responses: impl FnOnce(&str) -> Vec<(u16, serde_json::Value)>,
    ) -> Self {
        Self::start_responses(move |origin| {
            make_responses(origin)
                .into_iter()
                .map(|(status, value)| (status, value.to_string().into_bytes()))
                .collect()
        })
        .await
    }
    pub async fn start_raw(responses: Vec<(u16, Vec<u8>)>) -> Self {
        Self::start_responses(move |_| responses).await
    }
    async fn start_responses(make_responses: impl FnOnce(&str) -> Vec<(u16, Vec<u8>)>) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let origin = format!("http://{}", listener.local_addr().unwrap());
        let responses = make_responses(&origin);
        let requests = Arc::new(Mutex::new(Vec::new()));
        let capture = requests.clone();
        let responses = Arc::new(Mutex::new(VecDeque::from(responses)));
        let task = tokio::spawn(async move {
            loop {
                let Ok((mut socket, _)) = listener.accept().await else {
                    break;
                };
                let capture = capture.clone();
                let responses = responses.clone();
                tokio::spawn(async move {
                    let mut buffer = Vec::new();
                    let mut bytes = [0u8; 4096];
                    let header_end;
                    loop {
                        let n = socket.read(&mut bytes).await.unwrap();
                        if n == 0 {
                            return;
                        }
                        buffer.extend_from_slice(&bytes[..n]);
                        if buffer.len() > 1024 * 1024 {
                            return;
                        }
                        if let Some(end) = buffer.windows(4).position(|w| w == b"\r\n\r\n") {
                            header_end = end + 4;
                            break;
                        }
                    }
                    let headers = String::from_utf8_lossy(&buffer[..header_end]).to_string();
                    let length = headers
                        .lines()
                        .find_map(|l| {
                            let (k, v) = l.split_once(':')?;
                            if k.eq_ignore_ascii_case("content-length") {
                                v.trim().parse::<usize>().ok()
                            } else {
                                None
                            }
                        })
                        .unwrap_or(0);
                    while buffer.len() < header_end + length {
                        let n = socket.read(&mut bytes).await.unwrap();
                        if n == 0 {
                            return;
                        }
                        buffer.extend_from_slice(&bytes[..n]);
                        if buffer.len() > 2 * 1024 * 1024 {
                            return;
                        }
                    }
                    let path = headers
                        .lines()
                        .next()
                        .unwrap()
                        .split_whitespace()
                        .nth(1)
                        .unwrap()
                        .into();
                    capture.lock().unwrap().push(Captured {
                        path,
                        body: buffer[header_end..header_end + length].to_vec(),
                        headers,
                    });
                    let (status, value) = responses
                        .lock()
                        .unwrap()
                        .pop_front()
                        .unwrap_or((500, br#"{"error":"unexpected request"}"#.to_vec()));
                    let body = value;
                    let mut response = format!(
                        "HTTP/1.1 {status} OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                        body.len()
                    ).into_bytes();
                    response.extend_from_slice(&body);
                    socket.write_all(&response).await.unwrap();
                });
            }
        });
        Self {
            origin,
            requests,
            task,
        }
    }
}

/// Synthetic token resolver used only by contract tests and offline examples.
pub struct TestToken(pub &'static str);
#[channelkit::async_trait]
impl channelkit::http::provider::TokenProvider for TestToken {
    async fn token(&self) -> channelkit::Result<String> {
        Ok(self.0.into())
    }
}
