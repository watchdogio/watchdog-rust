use reqwest::{blocking::Client, redirect::Policy, Url};
use serde_json::json;
use std::{collections::BTreeMap, error::Error, time::Duration};

fn payload(
    site: &str,
    name: &str,
    path: &str,
    props: &[(&str, &str)],
) -> Result<Vec<u8>, Box<dyn Error>> {
    let props: BTreeMap<_, _> = props.iter().copied().collect();
    if site.trim().is_empty()
        || name.trim().is_empty()
        || name.len() > 80
        || !path.starts_with('/')
        || path.len() > 1024
        || path.contains(['?', '#'])
        || name.chars().chain(path.chars()).any(char::is_control)
        || serde_json::to_vec(&props)?.len() > 2048
    {
        return Err("invalid event".into());
    }
    let body = serde_json::to_vec(&json!({
        "site": site, "events": [{"name": name, "path": path, "props": props}]
    }))?;
    if body.len() > 32768 {
        return Err("batch too large".into());
    }
    Ok(body)
}

/// Returns the HTTP status. Only 202 means the event was accepted.
pub fn send(
    endpoint: &str,
    site: &str,
    name: &str,
    path: &str,
    props: &[(&str, &str)],
) -> Result<u16, Box<dyn Error>> {
    let url = Url::parse(endpoint)?;
    if url.scheme() != "https"
        || !url.username().is_empty()
        || url.password().is_some()
        || url.query().is_some()
        || url.fragment().is_some()
    {
        return Err("invalid endpoint".into());
    }
    let response = Client::builder()
        .redirect(Policy::none())
        .retry(reqwest::retry::never())
        .timeout(Duration::from_secs(10))
        .user_agent("WatchdogRust/1")
        .build()?
        .post(url)
        .header("Content-Type", "text/plain;charset=UTF-8")
        .body(payload(site, name, path, props)?)
        .send()?;
    Ok(response.status().as_u16())
}

#[test]
fn wire_format() {
    let body = payload("wd_demo", "Buy", "/shop", &[("size", "S")]).unwrap();
    let value: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(value["events"][0]["props"]["size"], "S");
    assert_eq!(value["site"], "wd_demo");
    assert!(payload("wd_demo", &"é".repeat(41), "/", &[]).is_err());
    assert!(payload("wd_demo", "Buy", "/?x", &[]).is_err());
}
