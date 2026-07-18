//! # virtualsms
//!
//! Native async Rust client for the [VirtualSMS](https://virtualsms.io) REST API v1.
//!
//! VirtualSMS provides on-demand SMS verification numbers, SIM rentals, and
//! residential/mobile proxies over a simple REST API. This crate is a
//! first-party, idiomatic Rust client for that API directly — it is not a
//! wrapper around any third-party or legacy client library.
//!
//! ```no_run
//! use virtualsms::VirtualSms;
//!
//! #[tokio::main]
//! async fn main() -> Result<(), virtualsms::Error> {
//!     let client = VirtualSms::new("YOUR_API_KEY");
//!
//!     let balance = client.get_balance().await?;
//!     println!("balance: ${:.2}", balance.balance_usd);
//!
//!     let order = client.create_order("wa", "GB").await?;
//!     println!("bought {}", order.phone_number);
//!
//!     let sms = client.wait_for_sms(&order.order_id, Some(120)).await?;
//!     if sms.success {
//!         println!("code: {:?}", sms.code);
//!     }
//!
//!     Ok(())
//! }
//! ```
//!
//! ## Errors
//!
//! Every fallible call returns [`Error`], with typed variants mapped from
//! HTTP status codes (see [`Error`] docs). Never blindly retry a mutating
//! call after [`Error::ServerErrorMutating`] — the purchase/cancel/rotate
//! may have already gone through server-side; verify with a read call first.
//!
//! ## Modules
//!
//! Methods are grouped by domain onto the single [`VirtualSms`] client:
//! activations/orders, rentals, proxies, account, browser sessions, public
//! tools, and webhooks. All types live in [`mod@types`].

mod account;
mod client;
mod error;
mod orders;
mod proxies;
mod rentals;
mod session;
mod tools;
mod util;
mod webhooks;

pub mod types;

pub use client::{ClientOptions, VirtualSms};
pub use error::Error;
pub use proxies::build_proxy_endpoint_result;
pub use types::*;

/// Convenience alias for `std::result::Result<T, Error>`.
pub type Result<T> = std::result::Result<T, Error>;
