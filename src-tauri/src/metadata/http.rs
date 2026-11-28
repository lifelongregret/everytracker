//! The only place that performs HTTP.
//!
//! Providers take a `&dyn Http` so their parsing can be tested against recorded
//! payloads without touching the network.

use std::time::Duration;

use serde_json::Value;

use crate::error::{Error, Result};

pub trait Http {
    fn get_json(&self, url: &str) -> Result<Value>;
    fn get_json_with_headers(&self, url: &str, headers: &[(&str, &str)]) -> Result<Value>;
    fn post_json(&self, url: &str, body: &Value) -> Result<Value>;
    fn get_bytes(&self, url: &str) -> Result<Vec<u8>>;
}

/// Builds a blocking client on a plain thread.
///
/// `reqwest::blocking` starts its own runtime, and creating — or dropping — that
/// runtime inside an async context aborts the process with "Cannot drop a runtime
/// in a context where blocking is not allowed". A fresh `std::thread` is outside
/// any runtime, so this is safe from every caller.
pub fn blocking_client() -> Result<reqwest::blocking::Client> {
    blocking_client_with(true)
}

/// `follow_redirects: false` is for callers that must see a 302 themselves —
/// Steam answers an unauthenticated request with a redirect to its login page.
pub fn blocking_client_with(follow_redirects: bool) -> Result<reqwest::blocking::Client> {
    std::thread::spawn(move || {
        let policy = if follow_redirects {
            reqwest::redirect::Policy::limited(10)
        } else {
            reqwest::redirect::Policy::none()
        };

        let mut builder = reqwest::blocking::Client::builder()
            .timeout(Duration::from_secs(20))
            .connect_timeout(Duration::from_secs(10))
            .redirect(policy)
            .user_agent("EveryTracker/1.7 (+https://github.com/lifelongregret/everytracker)");

        // Honour the usual proxy variables: on a machine behind a proxy the
        // webview follows the desktop settings while these requests would not,
        // and a session is refused when the two addresses disagree.
        let proxy = ["HTTPS_PROXY", "https_proxy", "ALL_PROXY", "all_proxy"]
            .iter()
            .find_map(|name| std::env::var(name).ok())
            .filter(|value| !value.trim().is_empty());

        if let Some(proxy) = proxy
            && let Ok(proxy) = reqwest::Proxy::all(proxy.trim())
        {
            builder = builder.proxy(proxy);
        }

        builder
            .build()
            .map_err(|error| Error::Internal(format!("could not start the HTTP client: {error}")))
    })
    .join()
    .map_err(|_| Error::Internal("the HTTP client could not be created".into()))?
}

pub struct ReqwestHttp {
    client: reqwest::blocking::Client,
}

impl ReqwestHttp {
    pub fn new() -> Result<Self> {
        Ok(Self {
            client: blocking_client()?,
        })
    }

    fn explain(&self, url: &str, status: reqwest::StatusCode, body: &str) -> Error {
        // Say something a person can act on, not just a number.
        let hint = match status.as_u16() {
            401 | 403 => " (check the API key)",
            404 => " (nothing was found at that address)",
            429 => " (the provider is rate limiting; try again in a minute)",
            _ => "",
        };
        let detail = body.chars().take(200).collect::<String>();
        Error::Internal(format!(
            "{url} answered {} {hint} {detail}",
            status.as_u16()
        ))
    }
}

impl Http for ReqwestHttp {
    fn get_json(&self, url: &str) -> Result<Value> {
        self.get_json_with_headers(url, &[])
    }

    fn get_json_with_headers(&self, url: &str, headers: &[(&str, &str)]) -> Result<Value> {
        let mut request = self.client.get(url);
        for (name, value) in headers {
            request = request.header(*name, *value);
        }

        let response = request
            .send()
            .map_err(|error| Error::Internal(format!("could not reach {url}: {error}")))?;
        let status = response.status();
        let body = response
            .text()
            .map_err(|error| Error::Internal(format!("could not read {url}: {error}")))?;

        if !status.is_success() {
            return Err(self.explain(url, status, &body));
        }

        serde_json::from_str(&body)
            .map_err(|error| Error::Internal(format!("{url} did not return JSON: {error}")))
    }

    fn post_json(&self, url: &str, body: &Value) -> Result<Value> {
        let response = self
            .client
            .post(url)
            .json(body)
            .send()
            .map_err(|error| Error::Internal(format!("could not reach {url}: {error}")))?;
        let status = response.status();
        let text = response
            .text()
            .map_err(|error| Error::Internal(format!("could not read {url}: {error}")))?;

        if !status.is_success() {
            return Err(self.explain(url, status, &text));
        }

        serde_json::from_str(&text)
            .map_err(|error| Error::Internal(format!("{url} did not return JSON: {error}")))
    }

    fn get_bytes(&self, url: &str) -> Result<Vec<u8>> {
        let response = self
            .client
            .get(url)
            .send()
            .map_err(|error| Error::Internal(format!("could not reach {url}: {error}")))?;
        let status = response.status();
        if !status.is_success() {
            return Err(self.explain(url, status, ""));
        }
        response
            .bytes()
            .map(|bytes| bytes.to_vec())
            .map_err(|error| Error::Internal(format!("could not read {url}: {error}")))
    }
}

/// Test double: fixtures keyed by a fragment of the URL.
#[cfg(test)]
pub struct FixtureHttp {
    pub routes: Vec<(String, Value)>,
}

#[cfg(test)]
impl Http for FixtureHttp {
    fn get_json(&self, url: &str) -> Result<Value> {
        self.route(url)
    }

    fn get_json_with_headers(&self, url: &str, _headers: &[(&str, &str)]) -> Result<Value> {
        self.route(url)
    }

    fn post_json(&self, url: &str, _body: &Value) -> Result<Value> {
        self.route(url)
    }

    fn get_bytes(&self, url: &str) -> Result<Vec<u8>> {
        Err(Error::Internal(format!("no bytes fixture for {url}")))
    }
}

#[cfg(test)]
impl FixtureHttp {
    /// Longest matching fragment wins, so `/tv/1/season/2` is not shadowed by
    /// the fixture for `/tv/1`.
    fn route(&self, url: &str) -> Result<Value> {
        let best = self
            .routes
            .iter()
            .filter(|(fragment, _)| url.contains(fragment.as_str()))
            .max_by_key(|(fragment, _)| fragment.len());

        best.map(|(_, payload)| payload.clone())
            .ok_or_else(|| Error::Internal(format!("no fixture for {url}")))
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    /// `reqwest::blocking` must never be built on an async worker: it starts its
    /// own runtime, and dropping that inside a runtime aborts the process. This
    /// pins the safe construction path.
    #[test]
    fn a_blocking_client_can_be_built_from_a_blocking_thread() {
        tauri::async_runtime::block_on(async {
            let built = tauri::async_runtime::spawn_blocking(|| blocking_client().is_ok()).await;
            assert!(built.unwrap());
        });
    }
}
