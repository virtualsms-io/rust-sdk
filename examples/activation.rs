//! Basic SMS-verification activation flow: check price, buy a number,
//! wait for the code, cancel if unused.
//!
//! Run with: `VIRTUALSMS_API_KEY=... cargo run --example activation`

use virtualsms::VirtualSms;

#[tokio::main]
async fn main() -> Result<(), virtualsms::Error> {
    let api_key = std::env::var("VIRTUALSMS_API_KEY").expect("set VIRTUALSMS_API_KEY");
    let client = VirtualSms::new(api_key);

    // 1. Check price + real stock before buying.
    let price = client.get_price("wa", "GB").await?;
    if !price.available {
        println!("wa/GB is out of stock right now — try find_cheapest for alternatives.");
        let cheapest = client.find_cheapest("wa", Some(5)).await?;
        for opt in &cheapest.cheapest_options {
            println!(
                "  {} ({}) — ${:.2}",
                opt.country_name, opt.country, opt.price_usd
            );
        }
        return Ok(());
    }
    println!("wa/GB: ${:.2}", price.price_usd);

    // 2. Buy the number.
    let order = client.create_order("wa", "GB").await?;
    println!("bought {} (order {})", order.phone_number, order.order_id);

    // 3. Block until the code arrives, or 2 minutes elapse.
    let result = client.wait_for_sms(&order.order_id, Some(120)).await?;
    if result.success {
        println!("code: {:?}", result.code);
    } else {
        println!("no code yet — cancelling for a refund");
        let cancel = client.cancel_order(&order.order_id).await?;
        println!("cancelled: refunded={}", cancel.refunded);
    }

    Ok(())
}
