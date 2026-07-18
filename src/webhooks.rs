//! Webhooks — subscribe to account events (order/rental/proxy lifecycle,
//! low-balance alerts) instead of polling. New in v2.0.0; not present in
//! the reference MCP client at all, sourced directly from the customer API
//! webhook routes. Same `X-API-Key` auth as every other authenticated call.

use crate::client::VirtualSms;
use crate::error::Error;
use crate::types::*;
use reqwest::Method;
use serde_json::json;

impl VirtualSms {
    /// List the account's webhook subscriptions (secrets never included).
    /// Requires an API key.
    pub async fn list_webhooks(&self) -> Result<ListWebhooksResult, Error> {
        self.require_api_key()?;
        self.get_typed("/customer/webhooks", &[]).await
    }

    /// Create a webhook subscription. `url` MUST be `https://` (no
    /// localhost/IP literals). `threshold` is required when `events`
    /// includes `"balance.low"`. Requires an API key.
    ///
    /// The signing secret is returned exactly once, on this call only —
    /// store it immediately, it cannot be retrieved again.
    pub async fn create_webhook(
        &self,
        params: CreateWebhookParams,
    ) -> Result<CreateWebhookResult, Error> {
        self.require_api_key()?;
        self.mutate_typed(
            Method::POST,
            "/customer/webhooks",
            Some(&json!({
                "url": params.url,
                "description": params.description,
                "events": params.events,
                "threshold": params.threshold,
            })),
        )
        .await
    }

    /// Get one webhook by id (no secret). Requires an API key.
    pub async fn get_webhook(&self, id: &str) -> Result<GetWebhookResult, Error> {
        self.require_api_key()?;
        self.get_typed(&format!("/customer/webhooks/{id}"), &[])
            .await
    }

    /// Partial update (url/description/events/threshold/active/paused). At
    /// least one field on `params` must be `Some`, or the backend returns a
    /// 400. Un-pausing (`paused: Some(false)` when previously `true`) resets
    /// `failure_count_consecutive` to 0 server-side. Requires an API key.
    pub async fn update_webhook(
        &self,
        id: &str,
        params: UpdateWebhookParams,
    ) -> Result<UpdateWebhookResult, Error> {
        self.require_api_key()?;
        self.mutate_typed(
            Method::PATCH,
            &format!("/customer/webhooks/{id}"),
            Some(&json!({
                "url": params.url,
                "description": params.description,
                "events": params.events,
                "threshold": params.threshold,
                "active": params.active,
                "paused": params.paused,
            })),
        )
        .await
    }

    /// Delete a webhook. Requires an API key.
    pub async fn delete_webhook(&self, id: &str) -> Result<DeleteWebhookResult, Error> {
        self.require_api_key()?;
        self.mutate_typed(Method::DELETE, &format!("/customer/webhooks/{id}"), None)
            .await
    }

    /// Fire a synthetic test event through the real delivery pipeline.
    /// Requires the webhook to be active and not paused (else a 400).
    /// Requires an API key.
    pub async fn test_webhook(&self, id: &str) -> Result<TestWebhookResult, Error> {
        self.require_api_key()?;
        self.mutate_typed(Method::POST, &format!("/customer/webhooks/{id}/test"), None)
            .await
    }

    /// List recent delivery attempts for a webhook. `limit` defaults to
    /// 100, max 500. Requires an API key.
    pub async fn list_webhook_deliveries(
        &self,
        id: &str,
        limit: Option<u32>,
        offset: Option<u32>,
    ) -> Result<ListWebhookDeliveriesResult, Error> {
        self.require_api_key()?;
        let mut query: Vec<(&str, String)> = Vec::new();
        if let Some(l) = limit {
            query.push(("limit", l.min(500).to_string()));
        }
        if let Some(o) = offset {
            query.push(("offset", o.to_string()));
        }
        self.get_typed(&format!("/customer/webhooks/{id}/deliveries"), &query)
            .await
    }
}
