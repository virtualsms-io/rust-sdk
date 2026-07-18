//! Manual registration sessions — start a country-matched cloud browser
//! session the caller drives manually via `viewer_url`. Beta, invite-only.
//!
//! Only `start_manual_registration_session` is in scope for v2.0.0: the
//! session-*drive* endpoints (navigate/stop/viewer) are gated behind a
//! separate server-side flag and out of scope for this SDK pass.

use crate::client::VirtualSms;
use crate::error::Error;
use crate::types::*;
use reqwest::Method;
use serde_json::json;

impl VirtualSms {
    /// Start a country-matched cloud browser session the caller drives
    /// manually via the returned `viewer_url`. Requires an API key.
    ///
    /// On a beta-gate signal (403 not-allowlisted / 404 endpoint missing /
    /// 503 feature flag off) this returns [`Error::SessionsUnavailable`]
    /// with a clean invite-only message instead of a raw HTTP error. Any
    /// other failure (401/402/5xx) keeps its own error variant.
    pub async fn start_manual_registration_session(
        &self,
        params: StartSessionParams,
    ) -> Result<BrowserSessionResult, Error> {
        self.require_api_key()?;
        let with_proxy = params.with_proxy.unwrap_or(params.country.is_some());
        let body = json!({
            "serviceName": params.service_name,
            "country": params.country,
            "deviceMode": params.device_mode,
            "withProxy": with_proxy,
            "targetUrl": params.target_url,
            "orderId": params.order_id,
            "mode": params.mode.unwrap_or_else(|| "fresh".to_string()),
        });

        match self
            .mutate_raw(Method::POST, "/browser-sessions/start", Some(&body))
            .await
        {
            Ok(raw) => {
                let session = raw.get("session").cloned().unwrap_or(raw);
                serde_json::from_value(session).map_err(|e| Error::Decode(e.to_string()))
            }
            Err(Error::NotFound(_)) | Err(Error::Forbidden(_)) => Err(Error::SessionsUnavailable),
            Err(Error::ServerErrorMutating { status: 503, .. }) => Err(Error::SessionsUnavailable),
            Err(e) => Err(e),
        }
    }
}
