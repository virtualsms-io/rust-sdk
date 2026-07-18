//! Rentals — two tiers, both refund-identical (full refund within 20 minutes
//! of purchase, before the first SMS): `full_access` (local SIM inventory,
//! any service) and `platform` (global supplier network, one service per
//! number, 24/72/168h durations only). The supplier is never named — see
//! [`RentalTier::Platform`].

use crate::client::VirtualSms;
use crate::error::Error;
use crate::types::*;
use reqwest::Method;
use serde_json::json;
use std::collections::HashMap;
use std::sync::OnceLock;

// Internal ISO-3166 alpha-2 → platform-network numeric country ID map.
// Required only by the platform-tier create call (the backend's create
// endpoint takes a numeric ID; every other rentals endpoint resolves
// country_code server-side). Ported verbatim from the reference MCP client.
// Not every ISO code the platform lists is rental-capable; an unmapped code
// means that country isn't available for platform-tier rentals.
fn platform_tier_country_ids() -> &'static HashMap<&'static str, i64> {
    static MAP: OnceLock<HashMap<&'static str, i64>> = OnceLock::new();
    MAP.get_or_init(|| {
        HashMap::from([
            ("RU", 0),
            ("UA", 1),
            ("KZ", 2),
            ("CN", 3),
            ("PH", 4),
            ("MM", 5),
            ("ID", 6),
            ("MY", 7),
            ("KE", 8),
            ("TZ", 9),
            ("VN", 10),
            ("KG", 11),
            ("IL", 13),
            ("HK", 14),
            ("PL", 15),
            ("GB", 16),
            ("MG", 17),
            ("CD", 18),
            ("NG", 19),
            ("MO", 20),
            ("EG", 21),
            ("IN", 22),
            ("IE", 23),
            ("KH", 24),
            ("LA", 25),
            ("HT", 26),
            ("CI", 27),
            ("GM", 28),
            ("RS", 29),
            ("YE", 30),
            ("ZA", 31),
            ("RO", 32),
            ("CO", 33),
            ("EE", 34),
            ("AZ", 35),
            ("CA", 36),
            ("MA", 37),
            ("GH", 38),
            ("AR", 39),
            ("UZ", 40),
            ("CM", 41),
            ("TD", 42),
            ("DE", 43),
            ("LT", 44),
            ("HR", 45),
            ("SE", 46),
            ("IQ", 47),
            ("NL", 48),
            ("LV", 49),
            ("AT", 50),
            ("BY", 51),
            ("TH", 52),
            ("SA", 53),
            ("MX", 54),
            ("TW", 55),
            ("ES", 56),
            ("IR", 57),
            ("DZ", 58),
            ("SI", 59),
            ("BD", 60),
            ("SN", 61),
            ("TR", 62),
            ("CZ", 63),
            ("LK", 64),
            ("PE", 65),
            ("PK", 66),
            ("NZ", 67),
            ("GN", 68),
            ("ML", 69),
            ("VE", 70),
            ("ET", 71),
            ("MN", 72),
            ("BR", 73),
            ("AF", 74),
            ("UG", 75),
            ("AO", 76),
            ("CY", 77),
            ("FR", 78),
            ("PG", 79),
            ("MZ", 80),
            ("NP", 81),
            ("BE", 82),
            ("BG", 83),
            ("HU", 84),
            ("MD", 85),
            ("IT", 86),
            ("PY", 87),
            ("HN", 88),
            ("TN", 89),
            ("NI", 90),
            ("TL", 91),
            ("BO", 92),
            ("CR", 93),
            ("GT", 94),
            ("AE", 95),
            ("ZW", 96),
            ("PR", 97),
            ("SD", 98),
            ("TG", 99),
            ("KW", 100),
            ("SV", 101),
            ("LY", 102),
            ("JM", 103),
            ("TT", 104),
            ("EC", 105),
            ("SZ", 106),
            ("OM", 107),
            ("BA", 108),
            ("DO", 109),
            ("SY", 110),
            ("QA", 111),
            ("PA", 112),
            ("CU", 113),
            ("MR", 114),
            ("SL", 115),
            ("JO", 116),
            ("PT", 117),
            ("BB", 118),
            ("BI", 119),
            ("BJ", 120),
            ("BN", 121),
            ("BS", 122),
            ("BW", 123),
            ("CF", 125),
            ("GD", 127),
            ("GE", 128),
            ("GR", 129),
            ("GW", 130),
            ("GY", 131),
            ("IS", 132),
            ("KM", 133),
            ("KN", 134),
            ("LR", 135),
            ("LS", 136),
            ("MW", 137),
            ("NA", 138),
            ("NE", 139),
            ("RW", 140),
            ("SK", 141),
            ("SR", 142),
            ("TJ", 143),
            ("MC", 144),
            ("BH", 145),
            ("RE", 146),
            ("ZM", 147),
            ("US", 187),
        ])
    })
}

impl VirtualSms {
    /// Raw Full-Access pricing catalog dump — not authoritative for what's
    /// purchasable *today* (use `rentals_available` for that). Public, no
    /// auth required.
    pub async fn rentals_pricing(&self) -> Result<Vec<RentalPricingTier>, Error> {
        self.get_typed("/rentals/pricing", &[]).await
    }

    /// List country availability + pricing per tier. Public, no auth
    /// required.
    pub async fn rentals_available(
        &self,
        country: Option<&str>,
        service: Option<&str>,
        r#type: Option<&str>, // "service" | "full"
        tier: Option<RentalTier>,
    ) -> Result<RentalAvailabilityResult, Error> {
        let mut query: Vec<(&str, String)> = Vec::new();
        if let Some(c) = country {
            query.push(("country", c.to_string()));
        }
        if let Some(s) = service {
            query.push(("service", s.to_string()));
        }
        if let Some(t) = r#type {
            query.push(("type", t.to_string()));
        }
        // "platform" tier maps to the backend's opaque provider=network token.
        if tier == Some(RentalTier::Platform) {
            query.push(("provider", "network".to_string()));
        }
        self.get_typed("/rentals/available", &query).await
    }

    /// List platform-tier services available in a country with stock +
    /// retail price. Explicit field allowlist — never forwards an internal
    /// supplier-code field the backend may include. Public, no auth
    /// required.
    pub async fn rentals_services(
        &self,
        country_code: &str,
        duration_hours: Option<u32>,
    ) -> Result<Vec<RentalCatalogService>, Error> {
        let mut query = vec![("country_code", country_code.to_string())];
        if let Some(d) = duration_hours {
            query.push(("duration", d.to_string()));
        }
        let raw = self.get_raw("/rentals/services", &query).await?;
        let arr = raw.as_array().cloned().unwrap_or_default();
        Ok(arr
            .into_iter()
            .map(|s| RentalCatalogService {
                service_id: s
                    .get("service_id")
                    .and_then(|v| v.as_str())
                    .unwrap_or_default()
                    .to_string(),
                service_name: s
                    .get("service_name")
                    .and_then(|v| v.as_str())
                    .unwrap_or_default()
                    .to_string(),
                physical_count: s
                    .get("physical_count")
                    .and_then(|v| v.as_i64())
                    .unwrap_or(0),
                our_price: s.get("our_price").and_then(|v| v.as_f64()),
                base_price: s.get("base_price").and_then(|v| v.as_f64()),
                popular: s.get("popular").and_then(|v| v.as_bool()).unwrap_or(false),
                icon_url: s
                    .get("icon_url")
                    .and_then(|v| v.as_str())
                    .map(|s| s.to_string()),
            })
            .collect())
    }

    /// Get the catalog price for a (service, country, duration) platform-tier
    /// combo. Public, no auth required.
    pub async fn rentals_price(
        &self,
        service: &str,
        country_code: &str,
        duration_hours: u32,
    ) -> Result<RentalPriceResult, Error> {
        self.get_typed(
            "/rentals/price",
            &[
                ("service", service.to_string()),
                ("country_code", country_code.to_string()),
                ("duration", duration_hours.to_string()),
            ],
        )
        .await
    }

    /// Create a rental (either tier). Requires an API key.
    ///
    /// - `RentalTier::FullAccess` → local SIM inventory, any service.
    /// - `RentalTier::Platform` → sourced via our global supplier network,
    ///   locked to one service, 20-minute refund window. `service` is
    ///   required for this tier; `country` must resolve via the internal
    ///   ISO→numeric-id table (see `rentals_available` with
    ///   `tier: Platform` to discover supported countries).
    pub async fn create_rental(
        &self,
        params: CreateRentalParams,
    ) -> Result<CreateRentalResult, Error> {
        self.require_api_key()?;
        match params.tier {
            RentalTier::FullAccess => {
                self.mutate_typed(
                    Method::POST,
                    "/rentals",
                    Some(&json!({
                        "country": params.country,
                        "rental_type": if params.service.is_some() { "service" } else { "full" },
                        "duration_hours": params.duration_hours,
                        "service": params.service,
                        "auto_renew": params.auto_renew.unwrap_or(false),
                    })),
                )
                .await
            }
            RentalTier::Platform => {
                let service = params.service.ok_or_else(|| {
                    Error::Api("platform-tier rentals require `service`".to_string())
                })?;
                let country_id = platform_tier_country_ids()
                    .get(params.country.to_uppercase().as_str())
                    .copied()
                    .ok_or_else(|| {
                        Error::Api(format!(
                            "platform-tier rentals are not available for country_code \"{}\". \
                             Use rentals_available with tier=Platform to see supported countries.",
                            params.country
                        ))
                    })?;

                let raw = self
                    .mutate_raw(
                        Method::POST,
                        "/rentals/provider",
                        Some(&json!({
                            "service": service,
                            "country": country_id,
                            "duration_hours": params.duration_hours,
                            "provider": "network",
                        })),
                    )
                    .await?;

                Ok(CreateRentalResult {
                    success: raw.get("success").and_then(|v| v.as_bool()).unwrap_or(true),
                    rental_id: raw
                        .get("rental_id")
                        .and_then(|v| v.as_str())
                        .unwrap_or_default()
                        .to_string(),
                    phone_number: raw
                        .get("phone_number")
                        .and_then(|v| v.as_str())
                        .unwrap_or_default()
                        .to_string(),
                    rental_type: None,
                    service: None,
                    duration: None,
                    price: None,
                    started_at: None,
                    expires_at: raw
                        .get("expires_at")
                        .and_then(|v| v.as_str())
                        .unwrap_or_default()
                        .to_string(),
                    auto_renew: None,
                    status: Some("active".to_string()),
                    retail_cost: raw.get("retail_cost").and_then(|v| v.as_f64()),
                    currency: raw
                        .get("currency")
                        .and_then(|v| v.as_str())
                        .map(|s| s.to_string()),
                })
            }
        }
    }

    /// List rentals, optionally filtered by status (defaults to "active"
    /// server-side if omitted). Requires an API key.
    pub async fn list_rentals(&self, status: Option<&str>) -> Result<Vec<Rental>, Error> {
        self.require_api_key()?;
        let query: Vec<(&str, String)> = status
            .map(|s| vec![("status", s.to_string())])
            .unwrap_or_default();
        self.get_typed("/rentals", &query).await
    }

    /// Get one rental by id. No dedicated GET-by-id backend route exists —
    /// this is `list_rentals("all")` then a client-side find, by design.
    /// Requires an API key.
    pub async fn get_rental(&self, rental_id: &str) -> Result<Option<Rental>, Error> {
        let all = self.list_rentals(Some("all")).await?;
        Ok(all.into_iter().find(|r| r.id == rental_id))
    }

    /// Extend an active rental, charged at the current catalog price.
    /// Requires an API key.
    pub async fn extend_rental(
        &self,
        rental_id: &str,
        duration_hours: u32,
    ) -> Result<RentalActionResult, Error> {
        self.require_api_key()?;
        self.mutate_typed(
            Method::POST,
            &format!("/rentals/{rental_id}/extend"),
            Some(&json!({ "duration_hours": duration_hours })),
        )
        .await
    }

    /// Full refund: only eligible within 20 minutes of purchase and before
    /// any SMS received — either tier. Requires an API key.
    pub async fn cancel_rental(&self, rental_id: &str) -> Result<RentalActionResult, Error> {
        self.require_api_key()?;
        self.mutate_typed(Method::POST, &format!("/rentals/{rental_id}/cancel"), None)
            .await
    }
}
