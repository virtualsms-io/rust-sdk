//! Activations / Orders — buy a number, poll or wait for the code, cancel/swap/retry.

use crate::client::VirtualSms;
use crate::error::Error;
use crate::types::*;
use reqwest::Method;
use serde_json::json;

// Pull the most likely numeric verification code out of an SMS body.
// Heuristic: first 4-8 digit run wins ("SMS code: 666512", "Your code is 1234", ...).
fn extract_code(text: &str) -> Option<String> {
    let bytes: Vec<char> = text.chars().collect();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i].is_ascii_digit() {
            let start = i;
            while i < bytes.len() && bytes[i].is_ascii_digit() {
                i += 1;
            }
            let len = i - start;
            let boundary_ok_before = start == 0 || !bytes[start - 1].is_ascii_alphanumeric();
            let boundary_ok_after = i == bytes.len() || !bytes[i].is_ascii_alphanumeric();
            if (4..=8).contains(&len) && boundary_ok_before && boundary_ok_after {
                return Some(bytes[start..i].iter().collect());
            }
        } else {
            i += 1;
        }
    }
    None
}

fn messages_from_order(order: &Order) -> Vec<SmsMessage> {
    if let Some(messages) = &order.messages {
        if !messages.is_empty() {
            return messages.clone();
        }
    }
    if order.sms_text.is_some() || order.sms_code.is_some() {
        let content = order
            .sms_text
            .clone()
            .or_else(|| order.sms_code.clone())
            .unwrap_or_default();
        return vec![SmsMessage {
            content,
            sender: None,
            received_at: None,
        }];
    }
    Vec::new()
}

/// Returns `Some(payload)` if the cooldown for `action` ("cancel"/"swap") is
/// still in the future — saves a doomed round-trip to the backend, which
/// enforces the same cooldown itself.
fn cooldown_error(available_at: &Option<String>, action: &'static str) -> Option<Error> {
    let available_at = available_at.as_ref()?;
    let available = crate::util::parse_rfc3339(available_at)?;
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .ok()?
        .as_secs() as i64;
    let wait_seconds = crate::util::seconds_until(available, now)?;
    Some(Error::CooldownActive {
        action,
        wait_seconds,
        retry_at: available_at.clone(),
    })
}

impl VirtualSms {
    /// List all SMS-verification services (Telegram, WhatsApp, etc.). Public,
    /// no auth required.
    pub async fn list_services(&self) -> Result<Vec<Service>, Error> {
        let raw = self.get_raw("/customer/services", &[]).await?;
        let list = raw.get("services").cloned().unwrap_or(raw);
        let arr = list.as_array().cloned().unwrap_or_default();
        Ok(arr
            .into_iter()
            .map(|s| Service {
                code: s
                    .get("service_id")
                    .or_else(|| s.get("code"))
                    .and_then(|v| v.as_str())
                    .unwrap_or_default()
                    .to_string(),
                name: s
                    .get("service_name")
                    .or_else(|| s.get("name"))
                    .and_then(|v| v.as_str())
                    .unwrap_or_default()
                    .to_string(),
                icon: s
                    .get("icon")
                    .and_then(|v| v.as_str())
                    .map(|s| s.to_string()),
            })
            .collect())
    }

    /// List all available countries. Public, no auth required.
    pub async fn list_countries(&self) -> Result<Vec<Country>, Error> {
        let raw = self.get_raw("/customer/countries", &[]).await?;
        let list = raw.get("countries").cloned().unwrap_or(raw);
        let arr = list.as_array().cloned().unwrap_or_default();
        Ok(arr
            .into_iter()
            .map(|c| Country {
                iso: c
                    .get("country_id")
                    .or_else(|| c.get("iso"))
                    .and_then(|v| v.as_str())
                    .unwrap_or_default()
                    .to_string(),
                name: c
                    .get("country_name")
                    .or_else(|| c.get("name"))
                    .and_then(|v| v.as_str())
                    .unwrap_or_default()
                    .to_string(),
                flag: c
                    .get("flag")
                    .and_then(|v| v.as_str())
                    .map(|s| s.to_string()),
            })
            .collect())
    }

    /// Real per-country stock for a service, sourced from the catalog
    /// endpoint (`count > 0` == in stock). Public, no auth required.
    pub async fn get_catalog_countries(&self, service: &str) -> Result<Vec<CatalogCountry>, Error> {
        let raw = self
            .get_raw("/catalog/countries", &[("service", service.to_string())])
            .await?;
        let list = raw.get("countries").cloned().unwrap_or(raw);
        let arr = list.as_array().cloned().unwrap_or_default();
        Ok(arr
            .into_iter()
            .map(|c| CatalogCountry {
                iso: c
                    .get("id")
                    .or_else(|| c.get("iso"))
                    .or_else(|| c.get("country"))
                    .and_then(|v| v.as_str())
                    .unwrap_or_default()
                    .to_string(),
                name: c
                    .get("name")
                    .or_else(|| c.get("country_name"))
                    .and_then(|v| v.as_str())
                    .unwrap_or_default()
                    .to_string(),
                price_usd: c
                    .get("price")
                    .or_else(|| c.get("our_price"))
                    .or_else(|| c.get("price_usd"))
                    .and_then(|v| v.as_f64())
                    .unwrap_or(0.0),
                count: c.get("count").and_then(|v| v.as_i64()).unwrap_or(0),
            })
            .collect())
    }

    /// Check price + real stock for a service+country combo. Public, no auth
    /// required. `/price` alone carries no availability field: this method
    /// replicates the two-call fail-closed pattern (never reports
    /// `available: true` off `/price` alone).
    pub async fn get_price(&self, service: &str, country: &str) -> Result<Price, Error> {
        let raw = match self
            .get_raw(
                "/price",
                &[
                    ("service", service.to_string()),
                    ("country", country.to_string()),
                ],
            )
            .await
        {
            Ok(v) => v,
            Err(Error::NotFound(_)) => {
                return Ok(Price {
                    price_usd: 0.0,
                    currency: "USD".to_string(),
                    available: false,
                })
            }
            Err(e) => return Err(e),
        };

        let mut price = Price {
            price_usd: raw
                .get("price")
                .or_else(|| raw.get("price_usd"))
                .and_then(|v| v.as_f64())
                .unwrap_or(0.0),
            currency: raw
                .get("currency")
                .and_then(|v| v.as_str())
                .unwrap_or("USD")
                .to_string(),
            available: false,
        };

        // Fail closed on any catalog-lookup error — keep `available: false`.
        if let Ok(catalog) = self.get_catalog_countries(service).await {
            price.available = catalog
                .iter()
                .any(|c| c.iso.eq_ignore_ascii_case(country) && c.count > 0);
        }

        Ok(price)
    }

    /// Buy a virtual number for one-off SMS verification. Requires an API key.
    pub async fn create_order(&self, service: &str, country: &str) -> Result<Order, Error> {
        self.require_api_key()?;
        self.mutate_typed(
            Method::POST,
            "/customer/purchase",
            Some(&json!({ "service": service, "country": country })),
        )
        .await
    }

    /// Full order detail including any received SMS. Requires an API key.
    pub async fn get_order(&self, order_id: &str) -> Result<Order, Error> {
        self.require_api_key()?;
        self.get_typed(&format!("/customer/order/{order_id}"), &[])
            .await
    }

    /// Poll for SMS delivery on an order — a thin wrapper over `get_order`
    /// that normalizes `messages[]`/legacy `sms_code`/`sms_text` into one
    /// shape and extracts the numeric `code`.
    pub async fn get_sms(&self, order_id: &str) -> Result<GetSmsResult, Error> {
        let order = self.get_order(order_id).await?;
        let messages = messages_from_order(&order);
        let first_content = messages.first().map(|m| m.content.clone());
        let code = order
            .sms_code
            .clone()
            .or_else(|| first_content.as_deref().and_then(extract_code));

        Ok(GetSmsResult {
            status: order.status,
            phone_number: order.phone_number,
            messages: if messages.is_empty() {
                None
            } else {
                Some(messages)
            },
            sms_code: code.clone(),
            sms_text: first_content,
            code,
        })
    }

    /// Block until an SMS arrives on `order_id` or `timeout_seconds` elapses.
    /// Defaults: `timeout_seconds` 300 (5 min), poll interval 5s. Never
    /// raises on timeout — returns a result with `success: false` carrying
    /// `order_id`/`phone_number` so the caller can retry or cancel.
    ///
    /// WebSocket delivery is not implemented in this v2.0.0 baseline
    /// (polling-only is an acceptable baseline per the SDK spec; WS support
    /// can land as a v2.1 addition). `delivery_method` is always
    /// `Instant` or `Polling` here.
    pub async fn wait_for_sms(
        &self,
        order_id: &str,
        timeout_seconds: Option<u64>,
    ) -> Result<WaitForSmsResult, Error> {
        let timeout_seconds = timeout_seconds.unwrap_or(300);
        let poll_interval = std::time::Duration::from_secs(5);
        let start = std::time::Instant::now();
        let timeout = std::time::Duration::from_secs(timeout_seconds);

        let initial = self.get_order(order_id).await?;
        let phone_number = initial.phone_number.clone();

        let build_success = |order: &Order, method: DeliveryMethod, start: std::time::Instant| {
            let messages = messages_from_order(order);
            let first_content = messages
                .first()
                .map(|m| m.content.clone())
                .unwrap_or_default();
            let code = extract_code(&first_content);
            WaitForSmsResult {
                success: true,
                order_id: order_id.to_string(),
                phone_number: phone_number.clone(),
                status: Some("sms_received".to_string()),
                messages: Some(messages),
                code,
                delivery_method: Some(method),
                elapsed_seconds: Some(start.elapsed().as_secs()),
                error: None,
            }
        };

        // Short-circuit: SMS already delivered before this call.
        if !messages_from_order(&initial).is_empty() {
            return Ok(build_success(&initial, DeliveryMethod::Instant, start));
        }

        loop {
            let elapsed = start.elapsed();
            if elapsed >= timeout {
                break;
            }

            let order = self.get_order(order_id).await?;
            if !messages_from_order(&order).is_empty() {
                return Ok(build_success(&order, DeliveryMethod::Polling, start));
            }
            if order.status == "cancelled" || order.status == "failed" {
                return Err(Error::Api(format!(
                    "order {order_id} was {} before SMS arrived",
                    order.status
                )));
            }

            let remaining = timeout.saturating_sub(start.elapsed());
            if remaining.is_zero() {
                break;
            }
            tokio::time::sleep(poll_interval.min(remaining)).await;
        }

        Ok(WaitForSmsResult {
            success: false,
            order_id: order_id.to_string(),
            phone_number,
            status: None,
            messages: None,
            code: None,
            delivery_method: None,
            elapsed_seconds: Some(start.elapsed().as_secs()),
            error: Some("timeout".to_string()),
        })
    }

    /// Cancel + refund an order (before any SMS received). Pre-checks
    /// `cancel_available_at` from a fresh `get_order` and short-circuits
    /// with [`Error::CooldownActive`] if still in the future (120s cooldown
    /// post-purchase) — saves a round-trip. Requires an API key.
    pub async fn cancel_order(&self, order_id: &str) -> Result<CancelResult, Error> {
        self.require_api_key()?;
        if let Ok(order) = self.get_order(order_id).await {
            if let Some(err) = cooldown_error(&order.cancel_available_at, "cancel") {
                return Err(err);
            }
        }
        self.mutate_typed(Method::POST, &format!("/customer/cancel/{order_id}"), None)
            .await
    }

    /// Get a new number for the same service/country, no extra charge. Same
    /// cooldown pre-check pattern as `cancel_order`. Requires an API key.
    pub async fn swap_number(&self, order_id: &str) -> Result<Order, Error> {
        self.require_api_key()?;
        if let Ok(order) = self.get_order(order_id).await {
            if let Some(err) = cooldown_error(&order.swap_available_at, "swap") {
                return Err(err);
            }
        }
        self.mutate_typed(Method::POST, &format!("/customer/swap/{order_id}"), None)
            .await
    }

    /// Ask the provider to resend the SMS to the SAME number (not a new
    /// number — see `swap_number` for that). Requires an API key.
    pub async fn retry_order(&self, order_id: &str) -> Result<RetryOrderResult, Error> {
        self.require_api_key()?;
        self.mutate_typed(Method::POST, &format!("/orders/{order_id}/retry"), None)
            .await
    }

    /// List orders, optionally filtered by status. Requires an API key. A
    /// 404 on this endpoint is swallowed to an empty list (older deployments
    /// may not have it yet).
    pub async fn list_orders(&self, status: Option<&str>) -> Result<Vec<Order>, Error> {
        self.require_api_key()?;
        let query: Vec<(&str, String)> = status
            .map(|s| vec![("status", s.to_string())])
            .unwrap_or_default();
        match self.get_raw("/customer/orders", &query).await {
            Ok(raw) => {
                let list = raw.get("orders").cloned().unwrap_or(raw);
                let arr = list.as_array().cloned().unwrap_or_default();
                Ok(arr
                    .into_iter()
                    .map(|o| Order {
                        order_id: o
                            .get("order_id")
                            .or_else(|| o.get("id"))
                            .and_then(|v| v.as_str())
                            .unwrap_or_default()
                            .to_string(),
                        phone_number: o
                            .get("phone_number")
                            .and_then(|v| v.as_str())
                            .unwrap_or_default()
                            .to_string(),
                        service: o
                            .get("service_id")
                            .or_else(|| o.get("service"))
                            .and_then(|v| v.as_str())
                            .map(|s| s.to_string()),
                        country: o
                            .get("country_id")
                            .or_else(|| o.get("country"))
                            .and_then(|v| v.as_str())
                            .map(|s| s.to_string()),
                        price: o
                            .get("price_charged")
                            .or_else(|| o.get("price"))
                            .and_then(|v| v.as_f64()),
                        created_at: o
                            .get("created_at")
                            .and_then(|v| v.as_str())
                            .map(|s| s.to_string()),
                        expires_at: o
                            .get("expires_at")
                            .and_then(|v| v.as_str())
                            .map(|s| s.to_string()),
                        status: o
                            .get("status")
                            .and_then(|v| v.as_str())
                            .unwrap_or_default()
                            .to_string(),
                        sms_code: o
                            .get("sms_code")
                            .and_then(|v| v.as_str())
                            .map(|s| s.to_string()),
                        sms_text: o
                            .get("sms_text")
                            .and_then(|v| v.as_str())
                            .map(|s| s.to_string()),
                        messages: None,
                        sms_received: None,
                        cancel_available_at: o
                            .get("cancel_available_at")
                            .and_then(|v| v.as_str())
                            .map(|s| s.to_string()),
                        swap_available_at: o
                            .get("swap_available_at")
                            .and_then(|v| v.as_str())
                            .map(|s| s.to_string()),
                    })
                    .collect())
            }
            Err(Error::NotFound(_)) => Ok(Vec::new()),
            Err(e) => Err(e),
        }
    }

    /// Order history with client-side filtering (service/country/since_days)
    /// and a server-cap-aware `limit` (default 20, hard cap 50). Requires
    /// an API key.
    pub async fn order_history(
        &self,
        params: OrderHistoryParams,
    ) -> Result<OrderHistoryResult, Error> {
        let limit = params.limit.unwrap_or(20).min(50) as usize;
        let orders = self.list_orders(params.status.as_deref()).await?;

        let cutoff_ms = params.since_days.map(|days| {
            let now = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs() as i64;
            now - (days as i64) * 86400
        });

        let service_filter = params.service.as_deref().map(|s| s.to_lowercase());
        let country_filter = params.country.as_deref().map(|s| s.to_uppercase());

        let filtered: Vec<Order> = orders
            .into_iter()
            .filter(|o| {
                if let Some(cutoff) = cutoff_ms {
                    match o.created_at.as_deref().and_then(crate::util::parse_rfc3339) {
                        Some(ts) if ts >= cutoff => {}
                        _ => return false,
                    }
                }
                if let Some(sf) = &service_filter {
                    if o.service.as_deref().unwrap_or("").to_lowercase() != *sf {
                        return false;
                    }
                }
                if let Some(cf) = &country_filter {
                    if o.country.as_deref().unwrap_or("").to_uppercase() != *cf {
                        return false;
                    }
                }
                true
            })
            .collect();

        let total_matched = filtered.len();
        let capped: Vec<Order> = filtered.into_iter().take(limit).collect();

        Ok(OrderHistoryResult {
            count: capped.len(),
            total_matched,
            filters: OrderHistoryFilters {
                status: params.status,
                service: params.service,
                country: params.country,
                since_days: params.since_days,
            },
            orders: capped,
        })
    }

    /// Bulk-cancel every active order (statuses: waiting/pending/sms_received/
    /// created). Gathers with partial failure — never aborts on the first
    /// error. Requires an API key.
    pub async fn cancel_all_orders(&self) -> Result<CancelAllOrdersResult, Error> {
        const ACTIVE_STATUSES: [&str; 4] = ["waiting", "pending", "sms_received", "created"];
        let orders = self.list_orders(None).await?;
        let active: Vec<Order> = orders
            .into_iter()
            .filter(|o| ACTIVE_STATUSES.contains(&o.status.as_str()))
            .collect();

        if active.is_empty() {
            return Ok(CancelAllOrdersResult {
                cancelled: 0,
                failed: 0,
                total_active: 0,
                cancelled_orders: Vec::new(),
                failures: Vec::new(),
            });
        }

        let mut cancelled_orders = Vec::new();
        let mut failures = Vec::new();
        // Gather-with-partial-failure: every cancel attempt runs regardless
        // of whether an earlier one failed.
        for order in &active {
            match self.cancel_order(&order.order_id).await {
                Ok(result) => cancelled_orders.push(CancelledOrder {
                    order_id: order.order_id.clone(),
                    refunded: result.refunded,
                }),
                Err(err) => failures.push(CancelFailure {
                    order_id: order.order_id.clone(),
                    error: err.to_string(),
                }),
            }
        }

        Ok(CancelAllOrdersResult {
            cancelled: cancelled_orders.len(),
            failed: failures.len(),
            total_active: active.len(),
            cancelled_orders,
            failures,
        })
    }

    /// Find the right service code using natural language ("uber", "binance",
    /// "steam"). Client-side fuzzy match over `list_services()` — no
    /// dedicated backend search route. Public, no auth required.
    pub async fn search_services(&self, query: &str) -> Result<SearchServicesResult, Error> {
        let services = self.list_services().await?;
        let query_lower = query.to_lowercase();
        let query_trimmed = query_lower.trim();

        let mut scored: Vec<ServiceMatch> = services
            .iter()
            .map(|s| {
                let name = s.name.to_lowercase();
                let code = s.code.to_lowercase();

                let score = if code == query_trimmed || name == query_trimmed {
                    1.0
                } else if code.starts_with(query_trimmed) || name.starts_with(query_trimmed) {
                    0.9
                } else if code.contains(query_trimmed) || name.contains(query_trimmed) {
                    0.7
                } else {
                    let query_tokens: Vec<&str> = query_trimmed.split_whitespace().collect();
                    let name_tokens: Vec<&str> =
                        name.split(|c| c == ' ' || c == '_' || c == '-').collect();
                    let matches = query_tokens
                        .iter()
                        .filter(|qt| {
                            name_tokens
                                .iter()
                                .any(|nt| nt.contains(*qt) || qt.contains(nt))
                        })
                        .count();
                    if matches > 0 {
                        (matches as f64 / query_tokens.len().max(name_tokens.len()) as f64) * 0.6
                    } else {
                        0.0
                    }
                };

                ServiceMatch {
                    code: s.code.clone(),
                    name: s.name.clone(),
                    match_score: (score * 100.0).round() / 100.0,
                }
            })
            .filter(|m| m.match_score >= 0.5)
            .collect();

        scored.sort_by(|a, b| b.match_score.partial_cmp(&a.match_score).unwrap());
        scored.truncate(5);

        if scored.is_empty() {
            Ok(SearchServicesResult {
                query: query.to_string(),
                matches: Vec::new(),
                message: Some("No matching services found".to_string()),
                tip: Some("Try list_services to browse all available services.".to_string()),
            })
        } else {
            Ok(SearchServicesResult {
                query: query.to_string(),
                matches: scored,
                message: None,
                tip: Some(
                    "Use the \"code\" field as the service parameter in other methods.".to_string(),
                ),
            })
        }
    }

    /// Find the cheapest in-stock countries for a service, sorted by price.
    /// Sourced from the catalog's real per-country `count` (same source
    /// `get_price` uses) — NOT a fan-out over `/price` per country. Public,
    /// no auth required.
    pub async fn find_cheapest(
        &self,
        service: &str,
        limit: Option<usize>,
    ) -> Result<FindCheapestResult, Error> {
        let limit = limit.unwrap_or(5);
        let catalog = self.get_catalog_countries(service).await?;

        let mut results: Vec<CheapestOption> = catalog
            .into_iter()
            .filter(|c| c.count > 0)
            .map(|c| CheapestOption {
                country: c.iso,
                country_name: c.name,
                price_usd: c.price_usd,
                stock: true,
            })
            .collect();

        results.sort_by(|a, b| a.price_usd.partial_cmp(&b.price_usd).unwrap());
        let total_available_countries = results.len();
        let top: Vec<CheapestOption> = results.into_iter().take(limit).collect();

        if top.is_empty() {
            Ok(FindCheapestResult {
                service: service.to_string(),
                cheapest_options: Vec::new(),
                total_available_countries: 0,
                message: Some(format!(
                    "No countries available for service \"{service}\". Use search_services to verify the service code, or list_services to see all available services."
                )),
            })
        } else {
            Ok(FindCheapestResult {
                service: service.to_string(),
                cheapest_options: top,
                total_available_countries,
                message: None,
            })
        }
    }
}
