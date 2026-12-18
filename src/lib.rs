//! Send Watchdog events from an async runtime with [Tracker] or a CLI with [BlockingTracker].
//!
//! ```no_run
//! use watchdog_tracker::{Tracker, Error};
//! async fn record() -> Result<u16, Error> {
//!     let tracker = Tracker::new("https://example.org/insights", "wd_demo")?;
//!     tracker.track("SortChanged", "/shop", &[("sort", "price")]).await
//! }
//! ```
use reqwest::{redirect::Policy, Url};
use serde_json::json;
use std::{collections::BTreeMap, time::Duration};

/// Configuration and validation failures or an unconfirmed HTTP delivery.
#[derive(Debug)]
pub enum Error {
    Invalid(&'static str),
    Transport(reqwest::Error),
    Json(serde_json::Error),
}
impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Invalid(reason) => f.write_str(reason),
            Self::Transport(err) => err.fmt(f),
            Self::Json(err) => err.fmt(f),
        }
    }
}
impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Transport(e) => Some(e),
            Self::Json(e) => Some(e),
            Self::Invalid(_) => None,
        }
    }
}
impl From<reqwest::Error> for Error {
    fn from(err: reqwest::Error) -> Self {
        Self::Transport(err)
    }
}
impl From<serde_json::Error> for Error {
    fn from(err: serde_json::Error) -> Self {
        Self::Json(err)
    }
}

fn endpoint(raw: &str, site: &str) -> Result<Url, Error> {
    let url = Url::parse(raw).map_err(|_| Error::Invalid("Invalid URL"))?;
    if url.scheme() != "https"
        || url.host().is_none()
        || !url.username().is_empty()
        || url.password().is_some()
        || url.query().is_some()
        || url.fragment().is_some()
        || raw.contains('\\')
        || raw.chars().any(|c| c.is_whitespace() || c.is_control())
        || site.trim().is_empty()
        || site.chars().any(char::is_control)
    {
        return Err(Error::Invalid("Invalid endpoint or site"));
    }
    Ok(url)
}

fn payload(site: &str, name: &str, path: &str, props: &[(&str, &str)]) -> Result<Vec<u8>, Error> {
    let props: BTreeMap<_, _> = props.iter().copied().collect();
    if name.trim().is_empty()
        || name.len() > 80
        || !path.starts_with('/')
        || path.len() > 1024
        || path.contains(['?', '#'])
        || name.chars().chain(path.chars()).any(char::is_control)
        || serde_json::to_vec(&props)?.len() > 2048
    {
        return Err(Error::Invalid("Invalid event"));
    }
    let body = serde_json::to_vec(
        &json!({"site": site,"events":[{"name":name,"path":path,"props":props}]}),
    )?;
    if body.len() > 32768 {
        return Err(Error::Invalid("Batch too large"));
    }
    Ok(body)
}

const CONTENT: &str = "text/plain;charset=UTF-8";

/// Cloneable async client. Clones share the same connection pool.
#[derive(Clone)]
pub struct Tracker {
    client: reqwest::Client,
    url: Url,
    site: String,
}
impl Tracker {
    /// Configure an HTTPS endpoint and public site ID.
    pub fn new(raw: &str, site: &str) -> Result<Self, Error> {
        let url = endpoint(raw, site)?;
        let client = reqwest::Client::builder()
            .redirect(Policy::none())
            .retry(reqwest::retry::never())
            .timeout(Duration::from_secs(10))
            .user_agent("WatchdogRust/1")
            .build()?;
        Ok(Self {
            client,
            url,
            site: site.to_owned(),
        })
    }
    /// Returns the HTTP status. Only 202 means accepted.
    pub async fn track(
        &self,
        name: &str,
        path: &str,
        props: &[(&str, &str)],
    ) -> Result<u16, Error> {
        let body = payload(&self.site, name, path, props)?;
        Ok(self
            .client
            .post(self.url.clone())
            .header("Content-Type", CONTENT)
            .body(body)
            .send()
            .await?
            .status()
            .as_u16())
    }
    /// Record a visible screen change.
    pub async fn pageview(&self, path: &str) -> Result<u16, Error> {
        self.track("pageview", path, &[]).await
    }
}

/// Reusable synchronous client. Use [Tracker] inside an async runtime.
#[derive(Clone)]
pub struct BlockingTracker {
    client: reqwest::blocking::Client,
    url: Url,
    site: String,
}
impl BlockingTracker {
    /// Configure an HTTPS endpoint and public site ID.
    pub fn new(raw: &str, site: &str) -> Result<Self, Error> {
        let url = endpoint(raw, site)?;
        let client = reqwest::blocking::Client::builder()
            .redirect(Policy::none())
            .retry(reqwest::retry::never())
            .timeout(Duration::from_secs(10))
            .user_agent("WatchdogRust/1")
            .build()?;
        Ok(Self {
            client,
            url,
            site: site.to_owned(),
        })
    }
    /// Send one action and return the HTTP status.
    pub fn track(&self, name: &str, path: &str, props: &[(&str, &str)]) -> Result<u16, Error> {
        let body = payload(&self.site, name, path, props)?;
        Ok(self
            .client
            .post(self.url.clone())
            .header("Content-Type", CONTENT)
            .body(body)
            .send()?
            .status()
            .as_u16())
    }
    /// Record a visible screen change.
    pub fn pageview(&self, path: &str) -> Result<u16, Error> {
        self.track("pageview", path, &[])
    }
}

/// One-off synchronous send. Prefer [BlockingTracker] for repeated calls.
pub fn send(
    endpoint: &str,
    site: &str,
    name: &str,
    path: &str,
    props: &[(&str, &str)],
) -> Result<u16, Box<dyn std::error::Error>> {
    Ok(BlockingTracker::new(endpoint, site)?.track(name, path, props)?)
}

#[test]
fn wire_format() {
    let body = payload("wd_demo", "Buy", "/shop", &[("size", "S")]).unwrap();
    let value: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(value["events"][0]["props"]["size"], "S");
    assert_eq!(value["site"], "wd_demo");
    assert!(payload("wd_demo", &"é".repeat(41), "/", &[]).is_err());
    assert!(payload("wd_demo", "Buy", "/?x", &[]).is_err());
    assert!(payload("wd_demo", "Buy", "/", &[("x", &"a".repeat(2048))]).is_err());
    assert!(Tracker::new("https://name@host.test/", "site").is_err());
    assert!(BlockingTracker::new("http://example.org", "site").is_err());
    let tracker = BlockingTracker::new("https://example.org", "site").unwrap();
    assert!(matches!(
        tracker.pageview("/#fragment"),
        Err(Error::Invalid(_))
    ));
}

#[test]
fn blocking_client_reports_redirect_without_following() {
    use std::io::{BufRead, BufReader, Read, Write};
    use std::net::TcpListener;
    let server = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = Url::parse(&format!("http://{}/in", server.local_addr().unwrap())).unwrap();
    let receiver = std::thread::spawn(move || {
        let (mut socket, _) = server.accept().unwrap();
        socket
            .set_read_timeout(Some(Duration::from_secs(5)))
            .unwrap();
        let mut request = BufReader::new(&socket);
        let mut headers = String::new();
        loop {
            assert_ne!(request.read_line(&mut headers).unwrap(), 0);
            if headers.ends_with("\r\n\r\n") {
                break;
            }
        }
        let headers = headers.to_ascii_lowercase();
        assert!(headers.starts_with("post /in http/1.1"));
        assert!(headers.contains("content-type: text/plain;charset=utf-8"));
        assert!(!headers.contains("watchdog-proxy-key"));
        let len = headers
            .lines()
            .find_map(|h| h.strip_prefix("content-length: "))
            .unwrap();
        let mut body = vec![0; len.parse().unwrap()];
        request.read_exact(&mut body).unwrap();
        let parsed: serde_json::Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(parsed["events"][0]["name"], "pageview");
        socket.write_all(b"HTTP/1.1 307 Temporary Redirect\r\nLocation: /elsewhere\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").unwrap();
    });
    // Loopback transport only in this test. The public constructor enforces HTTPS.
    let mut client = BlockingTracker::new("https://example.org/in", "wd_demo").unwrap();
    client.url = url;
    assert_eq!(client.pageview("/shop").unwrap(), 307);
    receiver.join().unwrap();
}
