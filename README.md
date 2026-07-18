# virtualsms

Native async Rust client for the [VirtualSMS](https://virtualsms.io) REST API v1.

VirtualSMS provides on-demand SMS verification numbers, SIM rentals, and residential/mobile
proxies over a simple REST API. This crate is a first-party, idiomatic Rust client for that
API directly -  it is **not** a wrapper around any third-party or legacy client library.

- Async (Tokio), built on [`reqwest`](https://docs.rs/reqwest) + [`serde`](https://docs.rs/serde)
- Typed errors (`virtualsms::Error`) mapped from HTTP status codes -  no string-matching on
  error messages
- Built-in idempotency keys on every mutating call, and a bounded retry policy for
  transient failures on reads only (mutating calls are never auto-retried -  see
  [Errors](#errors) below)
- Covers activations/orders, rentals (Full Access + Platform tiers), proxies, account,
  browser sessions (beta), public tools, and webhooks -  46 methods total

## Install

```bash
cargo add virtualsms
```

## Quickstart

1. **Get an API key** at [virtualsms.io/dashboard](https://virtualsms.io/dashboard).
2. **Buy a number** for the service you need to verify.
3. **Wait for the code.**

```rust,no_run
use virtualsms::VirtualSms;

#[tokio::main]
async fn main() -> Result<(), virtualsms::Error> {
    let client = VirtualSms::new("YOUR_API_KEY");

    // Buy a number for WhatsApp verification in the UK.
    let order = client.create_order("wa", "GB").await?;
    println!("bought {}", order.phone_number);

    // Block until the SMS arrives (default timeout: 5 minutes).
    let sms = client.wait_for_sms(&order.order_id, None).await?;
    if sms.success {
        println!("code: {:?}", sms.code);
    } else {
        // Never raises on timeout -  returns a result you can retry or cancel.
        client.cancel_order(&order.order_id).await?;
    }

    Ok(())
}
```

More flows in [`examples/`](examples/): [`activation.rs`](examples/activation.rs) (SMS
verification), [`rental.rs`](examples/rental.rs) (SIM rentals), [`proxy.rs`](examples/proxy.rs)
(residential/mobile proxies).

## Errors

Every fallible call returns [`virtualsms::Error`](src/error.rs), with typed variants mapped
from HTTP status:

| Status | Variant | Notes |
|---|---|---|
| 401 | `BadKey` | Invalid or missing API key |
| 402 | `InsufficientBalance` | Top up your balance |
| 403 | `Forbidden` | Account not allowlisted for this operation |
| 404 (purchase/rental/proxy-buy) | `NoNumbers` | No stock for that combo right now -  try another country/service |
| 404 (other) | `NotFound` | Resource id not found |
| 429 | `RateLimited` | Never auto-retried -  back off yourself |
| 5xx on a read | `ServerErrorReadOnly` | Already retried up to 3× internally; safe to retry again |
| 5xx on a mutating call | `ServerErrorMutating` | **May have already succeeded server-side.** Verify with a read call (`list_orders`, `get_order`, `list_rentals`, etc.) before retrying -  never blindly retry a purchase/cancel/rotate |
| -  | `CooldownActive` | `cancel_order`/`swap_number` called during the 120s post-purchase cooldown; raised client-side before a network call |
| -  | `SessionsUnavailable` | Browser sessions are invite-only beta |

GET requests get a bounded retry (up to 3 attempts, exponential backoff) on network failure or
5xx. Mutating requests (POST/PUT/PATCH/DELETE) are **never** retried by this client and always
carry a fresh `X-Idempotency-Key`.

## Configuration

```rust
use std::time::Duration;
use virtualsms::{ClientOptions, VirtualSms};

// Default: base URL https://virtualsms.io/api/v1, 30s timeout.
let client = VirtualSms::new("YOUR_API_KEY");

// Override base URL / timeout (also respects the VIRTUALSMS_BASE_URL env var).
let client = VirtualSms::with_options(
    Some("YOUR_API_KEY".to_string()),
    ClientOptions { base_url: None, timeout: Some(Duration::from_secs(60)) },
);

// Public-only client (no API key) -  authenticated calls return Error::MissingApiKey.
let client = VirtualSms::anonymous();
```

## What this SDK does *not* do

- No `register`/`login` -  account creation is a web-only flow; this SDK is API-key-based.
- No raw `wss://.../ws/orders` subscription as a standalone method -  `wait_for_sms` polls
  internally (WebSocket racing is a possible v2.1 addition, not in this baseline).
- No `release_rental` (early release with a partial refund) -  gated server-side pending a
  pricing decision; not exposed here until it ships.
- No session-drive methods (`navigate`/`stop`/`viewer`) beyond
  `start_manual_registration_session` -  those are gated behind a separate beta flag.

## v1 → v2 breaking change

v2.0.0 is the first REST-v1-native major release. v1.x wrapped the legacy
`/stubs/handler_api.php` (sms-activate-compatible) dispatcher; v2 talks to `/api/v1/*` REST
endpoints directly and does not use the legacy dispatcher at all. If you're upgrading from
v1.x, expect breaking changes across every method signature.

## License

MIT
