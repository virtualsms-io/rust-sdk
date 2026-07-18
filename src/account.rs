//! Account — balance, profile, transaction history, aggregated usage stats.

use crate::client::VirtualSms;
use crate::error::Error;
use crate::types::*;
use std::collections::HashMap;

fn topn(rec: &HashMap<String, i64>, n: usize) -> Vec<KeyCount> {
    let mut entries: Vec<(&String, &i64)> = rec.iter().collect();
    entries.sort_by(|a, b| b.1.cmp(a.1));
    entries
        .into_iter()
        .take(n)
        .map(|(k, v)| KeyCount {
            key: k.clone(),
            count: *v,
        })
        .collect()
}

impl VirtualSms {
    /// Check account balance. Requires an API key.
    pub async fn get_balance(&self) -> Result<Balance, Error> {
        self.require_api_key()?;
        self.get_typed("/customer/balance", &[]).await
    }

    /// Full account profile. Requires an API key.
    pub async fn get_profile(&self) -> Result<Profile, Error> {
        self.require_api_key()?;
        self.get_typed("/customer/profile", &[]).await
    }

    /// Paginated transaction history. Requires an API key.
    pub async fn get_transactions(
        &self,
        params: GetTransactionsParams,
    ) -> Result<TransactionsPage, Error> {
        self.require_api_key()?;
        let mut query: Vec<(&str, String)> = Vec::new();
        if let Some(t) = params.kind {
            query.push(("type", t));
        }
        if let Some(f) = params.from {
            query.push(("from", f));
        }
        if let Some(t) = params.to {
            query.push(("to", t));
        }
        if let Some(l) = params.limit {
            query.push(("limit", l.to_string()));
        }
        if let Some(o) = params.offset {
            query.push(("offset", o.to_string()));
        }
        self.get_typed("/customer/transactions", &query).await
    }

    /// Aggregated usage stats over a lookback window (default 30 days).
    /// Client-side: calls `get_balance` + `list_orders` and aggregates
    /// locally (status/service/country breakdowns, spend excluding
    /// cancelled orders, success rate over terminal-state orders only).
    /// Requires an API key.
    pub async fn get_stats(&self, since_days: Option<u32>) -> Result<StatsResult, Error> {
        self.require_api_key()?;
        let since_days = since_days.unwrap_or(30);
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs() as i64;
        let cutoff = now - (since_days as i64) * 86400;

        let (balance, orders) = tokio::try_join!(self.get_balance(), self.list_orders(None))?;

        let in_window: Vec<&Order> = orders
            .iter()
            .filter(|o| {
                o.created_at
                    .as_deref()
                    .and_then(crate::util::parse_rfc3339)
                    .map(|ts| ts >= cutoff)
                    .unwrap_or(false)
            })
            .collect();

        let mut by_status: HashMap<String, i64> = HashMap::new();
        let mut by_service: HashMap<String, i64> = HashMap::new();
        let mut by_country: HashMap<String, i64> = HashMap::new();
        let mut total_spend = 0.0;
        let mut successful = 0i64;
        let mut terminal = 0i64;

        for o in &in_window {
            *by_status.entry(o.status.clone()).or_insert(0) += 1;
            if let Some(s) = &o.service {
                *by_service.entry(s.clone()).or_insert(0) += 1;
            }
            if let Some(c) = &o.country {
                *by_country.entry(c.clone()).or_insert(0) += 1;
            }
            if o.status != "cancelled" {
                if let Some(p) = o.price {
                    total_spend += p;
                }
            }
            if ["completed", "sms_received", "expired", "cancelled"].contains(&o.status.as_str()) {
                terminal += 1;
                if o.status == "completed" || o.status == "sms_received" {
                    successful += 1;
                }
            }
        }

        Ok(StatsResult {
            window_days: since_days,
            balance_usd: balance.balance_usd,
            total_orders: in_window.len() as i64,
            successful_orders: successful,
            success_rate: if terminal > 0 {
                Some((successful as f64 / terminal as f64 * 1000.0).round() / 10.0)
            } else {
                None
            },
            total_spend_usd: (total_spend * 100.0).round() / 100.0,
            status_breakdown: by_status,
            top_services: topn(&by_service, 5),
            top_countries: topn(&by_country, 5),
            note: if orders.len() >= 50 {
                Some(
                    "Server caps order history at 50 rows. Stats may undercount if your activity exceeds 50 orders in the window."
                        .to_string(),
                )
            } else {
                None
            },
        })
    }
}
