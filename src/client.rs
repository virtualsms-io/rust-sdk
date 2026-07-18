use crate::error::Error;
use reqwest::{Client, Method, StatusCode};
use serde::de::DeserializeOwned;
use serde_json::Value;
use std::time::Duration;
use uuid::Uuid;

pub(crate) const DEFAULT_BASE_URL: &str = "https://virtualsms.io/api/v1";
const DEFAULT_TIMEOUT_SECS: u64 = 30;

// GET-only bounded retry policy (mirrors the reference MCP client's
// shouldRetryGet/getRetryDelayMs). Mutating calls are NEVER retried here: a
// 5xx (or a dropped connection) on a mutating request does not mean the
// operation failed server-side — it may have gone through right before the
// error was returned. Only idempotent reads get this safety net.
pub(crate) const GET_RETRY_MAX_ATTEMPTS: u32 = 3; // 1 initial try + up to 2 retries
const GET_RETRY_BASE_DELAY_MS: u64 = 300;

pub(crate) fn get_retry_delay(attempt_just_failed: u32) -> Duration {
    Duration::from_millis(GET_RETRY_BASE_DELAY_MS * 2u64.pow(attempt_just_failed.saturating_sub(1)))
}

/// Optional constructor overrides for [`VirtualSms::with_options`].
#[derive(Debug, Clone, Default)]
pub struct ClientOptions {
    /// Overrides the default `https://virtualsms.io/api/v1` base URL.
    /// Falls back to the `VIRTUALSMS_BASE_URL` env var if unset here.
    pub base_url: Option<String>,
    /// Per-request timeout. Defaults to 30 seconds.
    pub timeout: Option<Duration>,
}

/// Async client for the VirtualSMS REST API v1.
///
/// Construct with [`VirtualSms::new`] for authenticated use (API key
/// required for anything under `/customer/*`, `/proxies` writes,
/// `/rentals` writes, and browser sessions), [`VirtualSms::anonymous`] for
/// public-only endpoints (catalog/pricing/availability/number-check), or
/// [`VirtualSms::with_options`] to override the base URL / timeout.
///
/// Cheaply `Clone`-able (wraps a shared `reqwest::Client`).
#[derive(Debug, Clone)]
pub struct VirtualSms {
    pub(crate) http: Client,
    pub(crate) api_key: Option<String>,
    pub(crate) base_url: String,
}

impl VirtualSms {
    /// Build a client with the default base URL and a 30s timeout.
    pub fn new(api_key: impl Into<String>) -> Self {
        Self::with_options(Some(api_key.into()), ClientOptions::default())
    }

    /// Build a client for public-only endpoints (no API key set). Any call
    /// requiring auth returns [`Error::MissingApiKey`] before a request is
    /// sent.
    pub fn anonymous() -> Self {
        Self::with_options(None, ClientOptions::default())
    }

    /// Build a client with explicit overrides.
    pub fn with_options(api_key: Option<String>, options: ClientOptions) -> Self {
        let base_url = options
            .base_url
            .or_else(|| std::env::var("VIRTUALSMS_BASE_URL").ok())
            .unwrap_or_else(|| DEFAULT_BASE_URL.to_string());
        let timeout = options
            .timeout
            .unwrap_or_else(|| Duration::from_secs(DEFAULT_TIMEOUT_SECS));

        let http = Client::builder()
            .timeout(timeout)
            .build()
            .expect("failed to build the underlying reqwest client");

        Self {
            http,
            api_key,
            base_url,
        }
    }

    /// The API key this client was constructed with, if any.
    pub fn api_key(&self) -> Option<&str> {
        self.api_key.as_deref()
    }

    /// The base URL this client sends requests to.
    pub fn base_url(&self) -> &str {
        &self.base_url
    }

    pub(crate) fn require_api_key(&self) -> Result<&str, Error> {
        self.api_key.as_deref().ok_or(Error::MissingApiKey)
    }

    fn url(&self, path: &str) -> String {
        format!("{}{}", self.base_url.trim_end_matches('/'), path)
    }

    /// GET returning raw JSON, with the bounded retry policy applied.
    pub(crate) async fn get_raw(&self, path: &str, query: &[(&str, String)]) -> Result<Value, Error> {
        let mut attempt: u32 = 0;
        loop {
            attempt += 1;
            let mut req = self.http.get(self.url(path));
            if !query.is_empty() {
                req = req.query(query);
            }
            if let Some(key) = &self.api_key {
                req = req.header("X-API-Key", key);
            }

            match req.send().await {
                Ok(resp) => {
                    let status = resp.status();
                    if status.is_success() {
                        return parse_body(resp).await;
                    }
                    if status.as_u16() >= 500 && attempt < GET_RETRY_MAX_ATTEMPTS {
                        tokio::time::sleep(get_retry_delay(attempt)).await;
                        continue;
                    }
                    let message = parse_error_message(resp).await;
                    return Err(map_status_error(status, message, path, true));
                }
                Err(err) => {
                    if attempt < GET_RETRY_MAX_ATTEMPTS {
                        tokio::time::sleep(get_retry_delay(attempt)).await;
                        continue;
                    }
                    return Err(Error::Http(err));
                }
            }
        }
    }

    pub(crate) async fn get_typed<T: DeserializeOwned>(
        &self,
        path: &str,
        query: &[(&str, String)],
    ) -> Result<T, Error> {
        let value = self.get_raw(path, query).await?;
        serde_json::from_value(value).map_err(|e| Error::Decode(e.to_string()))
    }

    /// Mutating request (POST/PUT/PATCH/DELETE). Auto-generates a fresh
    /// `X-Idempotency-Key` and is NEVER retried by this client.
    pub(crate) async fn mutate_raw(
        &self,
        method: Method,
        path: &str,
        body: Option<&Value>,
    ) -> Result<Value, Error> {
        let mut req = self.http.request(method.clone(), self.url(path));
        req = req.header("X-Idempotency-Key", Uuid::new_v4().to_string());
        if let Some(key) = &self.api_key {
            req = req.header("X-API-Key", key);
        }
        // Mirrors the reference client: every mutating call sends a JSON
        // body, defaulting to `{}` when the caller has nothing to add (e.g.
        // cancel_order, cancel_rental). DELETE only sends a body if one was
        // explicitly provided. Top-level `null`-valued keys (from unset
        // Option<T> fields) are stripped before sending — see
        // crate::util::strip_null_fields for why.
        if method != Method::DELETE {
            let body = body.cloned().unwrap_or_else(|| serde_json::json!({}));
            req = req.json(&crate::util::strip_null_fields(body));
        } else if let Some(b) = body {
            req = req.json(&crate::util::strip_null_fields(b.clone()));
        }

        let resp = req.send().await.map_err(Error::Http)?;
        let status = resp.status();
        if status.is_success() {
            return parse_body(resp).await;
        }
        let message = parse_error_message(resp).await;
        Err(map_status_error(status, message, path, false))
    }

    pub(crate) async fn mutate_typed<T: DeserializeOwned>(
        &self,
        method: Method,
        path: &str,
        body: Option<&Value>,
    ) -> Result<T, Error> {
        let value = self.mutate_raw(method, path, body).await?;
        serde_json::from_value(value).map_err(|e| Error::Decode(e.to_string()))
    }
}

async fn parse_body<T: DeserializeOwned>(resp: reqwest::Response) -> Result<T, Error> {
    let text = resp.text().await.map_err(Error::Http)?;
    if text.trim().is_empty() {
        return serde_json::from_value(Value::Null).map_err(|e| Error::Decode(e.to_string()));
    }
    serde_json::from_str(&text).map_err(|e| Error::Decode(format!("{e}: {text}")))
}

async fn parse_error_message(resp: reqwest::Response) -> String {
    match resp.json::<Value>().await {
        Ok(v) => v
            .get("message")
            .or_else(|| v.get("error"))
            .and_then(|m| m.as_str())
            .map(|s| s.to_string())
            .unwrap_or_else(|| v.to_string()),
        Err(_) => "unknown error".to_string(),
    }
}

fn map_status_error(status: StatusCode, message: String, path: &str, is_get: bool) -> Error {
    match status.as_u16() {
        401 => Error::BadKey(message),
        402 => Error::InsufficientBalance(message),
        403 => Error::Forbidden(message),
        404 => {
            // A 404 on a *creation* call (purchase / rental-create / proxy-
            // buy) means "no stock right now", not "route missing" — surface
            // that distinction so callers know to try another country/
            // service rather than double-check an id. Deliberately an exact
            // match, not a substring check: `/rentals/{id}/extend` and
            // `/rentals/{id}/cancel` also contain "/rentals" but a 404 there
            // means "that rental id doesn't exist", which is NotFound, not
            // NoNumbers.
            let is_creation_call = path == "/customer/purchase"
                || path == "/rentals"
                || path == "/rentals/provider"
                || path == "/proxies";
            if is_creation_call {
                Error::NoNumbers(message)
            } else {
                Error::NotFound(message)
            }
        }
        429 => Error::RateLimited(message),
        s if s >= 500 => {
            if is_get {
                Error::ServerErrorReadOnly { status: s, message }
            } else {
                Error::ServerErrorMutating { status: s, message }
            }
        }
        _ => Error::Api(message),
    }
}
