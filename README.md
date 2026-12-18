# Watchdog for Rust

[![GitHub v0.1.1](https://img.shields.io/badge/GitHub-v0.1.1-24292f)](https://github.com/watchdogio/watchdog-rust/releases/tag/v0.1.1)

An asynchronous client for Tokio applications and a blocking client for synchronous tools.

## Install

[Download the v0.1.1 source](https://github.com/watchdogio/watchdog-rust/archive/refs/tags/v0.1.1.zip) or see [Development](#development) for local setup. For current registry availability, check the [release notes](https://github.com/watchdogio/watchdog-rust/releases/tag/v0.1.1).

Add the crate to your application. The Rust import uses an underscore.

```sh
cargo add watchdog-tracker
```

## Record a view and an action

Use your public site ID and your own [first-party HTTPS endpoint](https://watchdog.io/docs/first-party#wire-contract-for-any-server). Keep the proxy key on the server. Run these calls only after consent.

```rust
use watchdog_tracker::{Error, Tracker};

async fn record() -> Result<(), Error> {
    let client = Tracker::new("https://example.org/insights", "wd_YOUR_SITE_ID")?;
    let view_status = client.pageview("/catalog").await?;
    let action_status = client.track("SortChanged", "/catalog", &[("sort", "price")]).await?;
    if view_status != 202 || action_status != 202 {
        eprintln!("Watchdog statuses {view_status} and {action_status}");
    }
    Ok(())
}
```

Run async calls inside a Tokio runtime. In Axum or a desktop app, construct one `Tracker` and clone it into your application state. Clones share the underlying HTTP connection pool. Supply properties as string pairs. If a key repeats, the last value wins.

### Synchronous CLI

```rust
use watchdog_tracker::{BlockingTracker, Error};

fn record() -> Result<u16, Error> {
    let client = BlockingTracker::new("https://example.org/insights", "wd_YOUR_SITE_ID")?;
    client.track("ExportComplete", "/export", &[("format", "csv")])
}
```

Use `BlockingTracker` or the one-off `send` function only outside an async runtime. Match `Error::Invalid` for input problems and `Error::Transport` for delivery failures. Both clients use rustls, enforce a ten-second timeout and return HTTP error statuses as ordinary integers.

## What gets counted

Send one `pageview` per visible screen change. A custom action such as `SortChanged` counts separately and does not extend the five-minute online window. Use stable paths like `/catalog` without queries, fragments or customer IDs. Properties are stored in your archive. Leave personal information out.

Names must be nonblank and fit in 80 UTF-8 bytes. Paths start with `/` and fit in 1,024 bytes. Serialized properties have a 2,048-byte limit. The entire request must fit in 32,768 bytes.

| Result | How to handle it |
| --- | --- |
| 202 | Accepted. Check the screen or action in Real-time. |
| 204 | Dropped. Do not retry. |
| 400 or 413 | Check field names, types and UTF-8 sizes. |
| 403 or 404 | Check your site ID, proxy route, key and origin policy. |
| Other status or transport failure | Delivery is uncertain. Replaying the event can double count it. |

Requests describe the device making the call. Native apps usually omit `Origin`. For strict websites, use a separate app site with relaxed origins. Never fabricate an origin. For server-side forwarding, follow the [proxy rules](https://watchdog.io/docs/first-party) to preserve visitor attribution. See the [collection guide](https://watchdog.io/docs/native-apps) for the wire format.

## Development

Run `cargo test`, `cargo clippy --all-targets -- -D warnings` and `cargo package`.

## License

[MIT](https://github.com/watchdogio/watchdog-rust/blob/v0.1.1/LICENSE) · Copyright 2026 Watchdog.io
