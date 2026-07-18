//! Rental flow: check availability, create a Full-Access rental, extend it,
//! then cancel within the refund window.
//!
//! Run with: `VIRTUALSMS_API_KEY=... cargo run --example rental`

use virtualsms::{CreateRentalParams, RentalTier, VirtualSms};

#[tokio::main]
async fn main() -> Result<(), virtualsms::Error> {
    let api_key = std::env::var("VIRTUALSMS_API_KEY").expect("set VIRTUALSMS_API_KEY");
    let client = VirtualSms::new(api_key);

    // 1. See what's available.
    let availability = client
        .rentals_available(Some("GB"), None, None, Some(RentalTier::FullAccess))
        .await?;
    println!("{} countries available", availability.total_available);

    // 2. Create a 24h Full-Access rental (any service, local SIM inventory).
    let rental = client
        .create_rental(CreateRentalParams {
            tier: RentalTier::FullAccess,
            country: "GB".to_string(),
            duration_hours: 24,
            service: None,
            auto_renew: Some(false),
        })
        .await?;
    println!("rented {} (id {})", rental.phone_number, rental.rental_id);

    // 3. Need more time? Extend it (charged at the current catalog price).
    let extended = client.extend_rental(&rental.rental_id, 24).await?;
    println!("extended: new expiry {:?}", extended.new_expires_at);

    // 4. Still within the 20-minute / zero-SMS refund window: cancel for a
    //    full refund instead.
    let cancelled = client.cancel_rental(&rental.rental_id).await?;
    println!("cancelled: refund=${:?}", cancelled.refund);

    Ok(())
}
