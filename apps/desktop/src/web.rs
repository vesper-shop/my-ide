use std::io;
use std::sync::LazyLock;

use anyhow::{Result, anyhow};
use futures::TryStreamExt as _;
use futures::future::BoxFuture;
use gpui_kit::http_client::http::HeaderValue;
use gpui_kit::http_client::{AsyncBody, HttpClient, Request, RequestTimeout, Response, Url};
use reqwest::Client;
use tokio::runtime::{Builder, Runtime};
use tokio::task::JoinHandle;

/// Loads the pictures of Markdown. The first one connects, since that reads all certificates of the
/// system.
pub struct Web(LazyLock<Result<(Client, Runtime)>>);

impl Web {
    pub fn new() -> Self {
        Self(LazyLock::new(connect))
    }

    fn request(
        &self,
        request: Request<AsyncBody>,
    ) -> Result<JoinHandle<reqwest::Result<reqwest::Response>>> {
        let (client, runtime) = self.0.as_ref().map_err(|error| anyhow!("{error:#}"))?;
        let timeout = request.extensions().get::<RequestTimeout>().copied();
        let mut request = reqwest::Request::try_from(request.map(|_| ""))?;
        *request.timeout_mut() = timeout.map(|RequestTimeout(timeout)| timeout);
        let client = client.clone();
        Ok(runtime.spawn(async move { client.execute(request).await }))
    }
}

fn connect() -> Result<(Client, Runtime)> {
    let client = Client::builder().user_agent("IDE").build()?;
    let mut runtime = Builder::new_multi_thread();
    Ok((client, runtime.worker_threads(1).enable_all().build()?))
}

impl HttpClient for Web {
    fn user_agent(&self) -> Option<&HeaderValue> {
        None
    }

    fn proxy(&self) -> Option<&Url> {
        None
    }

    fn send(&self, request: Request<AsyncBody>) -> BoxFuture<'static, Result<Response<AsyncBody>>> {
        let request = self.request(request);
        Box::pin(async move {
            let received = request?.await??;
            let mut response = Response::new(());
            *response.status_mut() = received.status();
            *response.headers_mut() = received.headers().clone();
            let body = received.bytes_stream().map_err(io::Error::other);
            Ok(response.map(|()| AsyncBody::from_reader(body.into_async_read())))
        })
    }
}

#[cfg(test)]
mod tests {
    use std::io::{BufRead as _, BufReader, Write as _};
    use std::net::TcpListener;
    use std::time::Duration;

    use futures::AsyncReadExt as _;
    use futures::executor::block_on;
    use gpui_kit::http_client::{AsyncBody, HttpClient as _, HttpRequestExt as _, Request};

    use super::Web;

    #[test]
    fn redirected_picture() {
        let server = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = format!("http://{}", server.local_addr().unwrap());
        let answers = [
            "HTTP/1.1 302 Found\r\nLocation: /b\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
            "HTTP/1.1 200 OK\r\nContent-Length: 6\r\nConnection: close\r\n\r\n<svg/>",
        ];
        let server = std::thread::spawn(move || {
            for answer in answers {
                let (mut stream, _) = server.accept().unwrap();
                let request = BufReader::new(&stream).lines().map_while(Result::ok);
                request.take_while(|line| !line.is_empty()).for_each(drop);
                stream.write_all(answer.as_bytes()).unwrap();
            }
        });
        let picture = block_on(async {
            let web = Web::new();
            let request = Request::get(address).timeout(Duration::from_secs(9));
            let response = web.send(request.body(AsyncBody::empty()).unwrap()).await;
            let mut picture = String::new();
            let mut body = response.unwrap().into_body();
            body.read_to_string(&mut picture).await.unwrap();
            picture
        });
        assert_eq!(picture, "<svg/>");
        server.join().unwrap();
    }
}
