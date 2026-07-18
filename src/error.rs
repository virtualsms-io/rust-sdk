use thiserror::Error as ThisError;

/// All errors returned by the VirtualSMS client.
///
/// HTTP status codes are mapped to typed variants so callers can `match` on
/// failure modes instead of parsing strings. Never auto-retry a mutating
/// call (`ServerErrorMutating`) — it may have already succeeded server-side.
#[derive(Debug, ThisError)]
pub enum Error {
    /// 401 — invalid or missing API key.
    #[error("invalid API key: {0} — get one at https://virtualsms.io")]
    BadKey(String),

    /// 402 — account balance too low for the requested purchase.
    #[error("insufficient balance: {0} — top up at https://virtualsms.io")]
    InsufficientBalance(String),

    /// 404 on a purchase / rental-create / proxy-buy call specifically — no
    /// stock for the requested service+country (or pool) combination right
    /// now. Distinguished from `NotFound` because the fix is "try another
    /// country/service", not "check the id you passed".
    #[error("no numbers/stock available: {0}")]
    NoNumbers(String),

    /// 404 — resource (order / rental / proxy / webhook id) not found.
    #[error("not found: {0}")]
    NotFound(String),

    /// 403 — account not allowlisted / forbidden for this operation.
    #[error("forbidden: {0}")]
    Forbidden(String),

    /// 429 — rate limit exceeded. This client never auto-retries a 429;
    /// fighting the server's own rate limiter is wrong.
    #[error("rate limited: {0}")]
    RateLimited(String),

    /// A mutating call (POST/PUT/PATCH/DELETE) returned 5xx. The operation
    /// may have completed server-side despite the error. DO NOT blindly
    /// retry — verify first with a read call (`list_orders`, `get_order`,
    /// `list_rentals`, `list_proxies`, etc.).
    #[error(
        "server error ({status}) on a request that may have changed state — \
         verify with a read call before retrying: {message}"
    )]
    ServerErrorMutating { status: u16, message: String },

    /// A read-only (GET/HEAD) call returned 5xx after the built-in bounded
    /// retry (up to 3 attempts) was exhausted. Safe to retry again.
    #[error("server error ({status}), safe to retry: {message}")]
    ServerErrorReadOnly { status: u16, message: String },

    /// Any other 4xx not covered by a more specific variant above.
    #[error("API error: {0}")]
    Api(String),

    /// A `cancel_order` / `swap_number` was attempted while still inside the
    /// post-purchase cooldown window. Raised client-side (no round-trip) when
    /// a fresh `get_order` shows `cancel_available_at` / `swap_available_at`
    /// still in the future.
    #[error("{action} cooldown active, retry in {wait_seconds}s (available at {retry_at})")]
    CooldownActive {
        action: &'static str,
        wait_seconds: u64,
        retry_at: String,
    },

    /// This call requires an API key but the client was built without one
    /// (e.g. via [`crate::VirtualSms::anonymous`]).
    #[error("this operation requires an API key — construct VirtualSms::new(api_key)")]
    MissingApiKey,

    /// A `start_manual_registration_session` call hit the invite-only beta
    /// gate (403/404/503 signals from the backend feature flag).
    #[error("Cloud browser sessions are in invite-only beta and are not enabled for this account yet. Join https://t.me/VirtualSMS_io for beta access.")]
    SessionsUnavailable,

    /// Underlying transport/network failure (timeout, DNS, connection reset).
    #[error(transparent)]
    Http(#[from] reqwest::Error),

    /// The response body did not match the shape this method expected.
    #[error("unexpected response shape: {0}")]
    Decode(String),
}
