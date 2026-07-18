//! Smoke test — minimum bar: `get_balance` + `list_services` + `get_price`
//! succeed against a real (or throwaway) API key. Skips gracefully instead
//! of failing CI when `VIRTUALSMS_API_KEY` is not set, so this repo's tests
//! run in forks/PRs without secrets.

use virtualsms::VirtualSms;

fn client_or_skip() -> Option<VirtualSms> {
    match std::env::var("VIRTUALSMS_API_KEY") {
        Ok(key) if !key.trim().is_empty() => Some(VirtualSms::new(key)),
        _ => {
            eprintln!("VIRTUALSMS_API_KEY not set — skipping live smoke test");
            None
        }
    }
}

#[tokio::test]
async fn smoke_get_balance() {
    let Some(client) = client_or_skip() else {
        return;
    };
    let balance = client
        .get_balance()
        .await
        .expect("get_balance should succeed");
    assert!(balance.balance_usd >= 0.0);
}

#[tokio::test]
async fn smoke_list_services() {
    // Requires a valid key against the live API (not anonymous access
    // despite the endpoint name), so this skips like the other live tests.
    let Some(client) = client_or_skip() else {
        return;
    };
    let services = client
        .list_services()
        .await
        .expect("list_services should succeed");
    assert!(
        !services.is_empty(),
        "expected at least one service in the catalog"
    );
}

#[tokio::test]
async fn smoke_get_price() {
    // Requires a valid key against the live API (not anonymous access
    // despite the endpoint name), so this skips like the other live tests.
    // Uses a near-universally-stocked combo; tolerate out-of-stock without
    // failing the smoke test (stock fluctuates), just verify the call itself works.
    let Some(client) = client_or_skip() else {
        return;
    };
    let price = client
        .get_price("wa", "GB")
        .await
        .expect("get_price should succeed");
    assert!(price.price_usd >= 0.0);
}
