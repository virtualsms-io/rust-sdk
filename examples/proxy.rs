//! Proxy flow: buy GB, rotate the exit IP, check usage, generate a
//! ready-to-use connection string.
//!
//! Run with: `VIRTUALSMS_API_KEY=... cargo run --example proxy`

use virtualsms::{BuyProxyParams, GenerateProxyEndpointParams, ProxyPoolType, VirtualSms};

#[tokio::main]
async fn main() -> Result<(), virtualsms::Error> {
    let api_key = std::env::var("VIRTUALSMS_API_KEY").expect("set VIRTUALSMS_API_KEY");
    let client = VirtualSms::new(api_key);

    // 1. Browse the catalog.
    let catalog = client.list_proxy_catalog().await?;
    for pool in &catalog {
        println!("{} — ${:.2}/GB", pool.label, pool.price_per_gb);
    }

    // 2. Buy 5GB of residential traffic.
    let purchase = client
        .buy_proxy(BuyProxyParams {
            pool_type: ProxyPoolType::Residential,
            gb: 5.0,
            country_code: Some("US".to_string()),
            idempotency_key: None,
        })
        .await?;
    println!(
        "bought proxy {} ({} GB remaining)",
        purchase.proxy_id, purchase.gb_remaining
    );

    // 3. Compose a connection string for a specific country.
    let endpoint = client
        .generate_proxy_endpoint(GenerateProxyEndpointParams {
            proxy_id: purchase.proxy_id.clone(),
            country_code: "US".to_string(),
            target_by: None,
            location_code: None,
            session: None,
            sticky_ttl_minutes: None,
            count: Some(1),
            protocol: None,
            format: None,
        })
        .await?;
    println!("connect: {}", endpoint.endpoints[0]);

    // 4. Rotate the exit IP when needed.
    let rotated = client.rotate_proxy(&purchase.proxy_id, None).await?;
    println!("rotated: {}", rotated.message);

    Ok(())
}
