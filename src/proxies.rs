//! Proxies — list the catalog, buy GB, rotate the exit IP, check usage,
//! set default targeting, test-dial, discover valid locations, and compose
//! ready-to-use connection strings.

use crate::client::VirtualSms;
use crate::error::Error;
use crate::types::*;
use reqwest::Method;
use serde_json::json;

// Fixed gateway ports. Rotating vs. sticky sessions are encoded entirely in
// the username's sessid/sessttl params, NOT by port selection. Mirrors the
// frontend's ProxyEndpointGenerator.
const PROXY_HTTP_PORT: u16 = 823;
const PROXY_SOCKS5_PORT: u16 = 824;

fn build_proxy_username(
    login: &str,
    country_code: &str,
    target_by: ProxyTargetBy,
    location_code: Option<&str>,
    sticky_index: Option<u32>,
    sticky_minutes: Option<u32>,
) -> String {
    let mut u = format!("{login}__cr.{}", country_code.to_lowercase());
    let loc = location_code.unwrap_or("").trim();
    if !loc.is_empty() && target_by != ProxyTargetBy::Country {
        match target_by {
            ProxyTargetBy::State => u.push_str(&format!(";state.{}", loc.to_lowercase())),
            ProxyTargetBy::City => u.push_str(&format!(";city.{}", loc.to_lowercase())),
            ProxyTargetBy::Zip => u.push_str(&format!(";zip.{loc}")),
            ProxyTargetBy::Asn => u.push_str(&format!(";asn.{loc}")),
            ProxyTargetBy::Country => {}
        }
    }
    if let Some(idx) = sticky_index {
        u.push_str(&format!(
            ";sessid.s{idx};sessttl.{}",
            sticky_minutes.unwrap_or(10)
        ));
    }
    u
}

fn build_proxy_endpoint_string(
    host: &str,
    port: u16,
    user: &str,
    pass: &str,
    format: ProxyEndpointFormat,
    protocol: ProxyProtocol,
) -> String {
    match format {
        ProxyEndpointFormat::HostPortUserPass => format!("{host}:{port}:{user}:{pass}"),
        ProxyEndpointFormat::UserPassAtHostPort => format!("{user}:{pass}@{host}:{port}"),
        ProxyEndpointFormat::Curl => {
            let scheme = if protocol == ProxyProtocol::Socks5 {
                "socks5h"
            } else {
                "http"
            };
            format!("curl -x \"{scheme}://{user}:{pass}@{host}:{port}\" https://api.ipify.org")
        }
    }
}

/// Pure composition of a [`ProxyEndpointResult`] from an already-fetched
/// [`ProxyListItem`] plus targeting params. No network call. Exposed
/// separately from [`VirtualSms::generate_proxy_endpoint`] so callers that
/// already have the proxy's credentials cached can skip the `list_proxies`
/// round-trip.
pub fn build_proxy_endpoint_result(
    proxy: &ProxyListItem,
    params: &GenerateProxyEndpointParams,
) -> ProxyEndpointResult {
    let target_by = params.target_by.unwrap_or(ProxyTargetBy::Country);
    let session = params.session.unwrap_or(ProxySession::Rotating);
    let protocol = params.protocol.unwrap_or(ProxyProtocol::Http);
    let format = params
        .format
        .unwrap_or(ProxyEndpointFormat::HostPortUserPass);
    let ttl = params.sticky_ttl_minutes.unwrap_or(10);
    let count = params.count.unwrap_or(1).clamp(1, 100);
    let port = if protocol == ProxyProtocol::Socks5 {
        PROXY_SOCKS5_PORT
    } else {
        PROXY_HTTP_PORT
    };

    let premium_2x = target_by != ProxyTargetBy::Country
        && params.location_code.as_deref().unwrap_or("").trim() != ""
        && proxy.pool_type != "residential_premium";

    let endpoints: Vec<String> = if session == ProxySession::Rotating {
        let user = build_proxy_username(
            &proxy.proxy_login,
            &params.country_code,
            target_by,
            params.location_code.as_deref(),
            None,
            None,
        );
        let ep = build_proxy_endpoint_string(
            &proxy.proxy_host,
            port,
            &user,
            &proxy.proxy_password,
            format,
            protocol,
        );
        vec![ep; count as usize]
    } else {
        (1..=count)
            .map(|i| {
                let user = build_proxy_username(
                    &proxy.proxy_login,
                    &params.country_code,
                    target_by,
                    params.location_code.as_deref(),
                    Some(i),
                    Some(ttl),
                );
                build_proxy_endpoint_string(
                    &proxy.proxy_host,
                    port,
                    &user,
                    &proxy.proxy_password,
                    format,
                    protocol,
                )
            })
            .collect()
    };

    ProxyEndpointResult {
        proxy_id: proxy.proxy_id.clone(),
        pool_type: proxy.pool_type.clone(),
        host: proxy.proxy_host.clone(),
        port,
        protocol: if protocol == ProxyProtocol::Socks5 {
            "SOCKS5".to_string()
        } else {
            "HTTP".to_string()
        },
        session: if session == ProxySession::Sticky {
            "sticky".to_string()
        } else {
            "rotating".to_string()
        },
        sticky_ttl_minutes: (session == ProxySession::Sticky).then_some(ttl),
        country_code: params.country_code.clone(),
        target_by: target_by.as_str().to_string(),
        location_code: params.location_code.clone(),
        premium_2x,
        endpoints,
    }
}

impl VirtualSms {
    /// List pool types, countries, and price/GB. Public, ~10min server
    /// cache, no auth required.
    pub async fn list_proxy_catalog(&self) -> Result<Vec<ProxyCatalogPoolType>, Error> {
        let raw = self.get_raw("/proxies/catalog", &[]).await?;
        let list = raw.get("pool_types").cloned().unwrap_or(raw);
        serde_json::from_value(list).map_err(|e| Error::Decode(e.to_string()))
    }

    /// List owned proxies with credentials. Requires an API key.
    pub async fn list_proxies(&self) -> Result<Vec<ProxyListItem>, Error> {
        self.require_api_key()?;
        self.get_typed("/proxies", &[]).await
    }

    /// Purchase proxy traffic (GB) for a pool type. Requires an API key.
    /// `country_code` is a soft preference only, not a hard filter.
    pub async fn buy_proxy(&self, params: BuyProxyParams) -> Result<ProxyPurchaseResult, Error> {
        self.require_api_key()?;
        self.mutate_typed(
            Method::POST,
            "/proxies",
            Some(&json!({
                "pool_type": params.pool_type.as_str(),
                "gb": params.gb,
                "country_code": params.country_code,
                "idempotency_key": params.idempotency_key,
            })),
        )
        .await
    }

    /// Get a fresh exit IP for an existing proxy. Requires an API key.
    pub async fn rotate_proxy(
        &self,
        proxy_id: &str,
        port: Option<u16>,
    ) -> Result<ProxyRotateResult, Error> {
        self.require_api_key()?;
        let body = port.map(|p| json!({ "port": p }));
        self.mutate_typed(
            Method::POST,
            &format!("/proxies/{proxy_id}/rotate"),
            body.as_ref(),
        )
        .await
    }

    /// Cached GB used/remaining (refreshed ~5min, no upstream call).
    /// Requires an API key.
    pub async fn get_proxy_usage(&self, proxy_id: &str) -> Result<ProxyUsage, Error> {
        self.require_api_key()?;
        self.get_typed(&format!("/proxies/{proxy_id}/usage"), &[])
            .await
    }

    /// Per-day GB/requests series, 7d or 30d (default 7d). Requires an API
    /// key.
    pub async fn get_proxy_usage_history(
        &self,
        proxy_id: &str,
        range: Option<UsageHistoryRange>,
    ) -> Result<ProxyUsageHistoryResult, Error> {
        self.require_api_key()?;
        let query: Vec<(&str, String)> = range
            .map(|r| vec![("range", r.as_str().to_string())])
            .unwrap_or_default();
        self.get_typed(&format!("/proxies/{proxy_id}/usage-history"), &query)
            .await
    }

    /// Persist default geo-targeting on a proxy sub-user. Country-only is
    /// free; `cities`/`asns` bill 2x GB on non-premium pools (free on
    /// `residential_premium`). Requires an API key.
    pub async fn set_proxy_targeting(
        &self,
        proxy_id: &str,
        params: SetProxyTargetingParams,
    ) -> Result<ProxyTargetingResult, Error> {
        self.require_api_key()?;
        self.mutate_typed(
            Method::POST,
            &format!("/proxies/{proxy_id}/targeting"),
            Some(&json!({
                "country_code": params.country_code,
                "cities": params.cities,
                "asns": params.asns,
            })),
        )
        .await
    }

    /// Dial out through the proxy, reporting exit IP/country/city/ISP/
    /// latency. Rate-limited to ~1 call per 20s per proxy. Requires an API
    /// key.
    pub async fn test_proxy(
        &self,
        proxy_id: &str,
        params: TestProxyParams,
    ) -> Result<ProxyTestResult, Error> {
        self.require_api_key()?;
        self.mutate_typed(
            Method::POST,
            &format!("/proxies/{proxy_id}/test"),
            Some(&json!({
                "country": params.country,
                "session": params.session.map(|s| if s == ProxySession::Sticky { "sticky" } else { "rotating" }),
                "protocol": params.protocol.map(|p| p.as_str()),
            })),
        )
        .await
    }

    /// Discover valid cities/states/asns/zips for a pool_type+country. NOT
    /// available for `ProxyPoolType::ResidentialPremium`. Public, 6h server
    /// cache, no auth required.
    pub async fn list_proxy_locations(
        &self,
        pool_type: ProxyPoolType,
        country: &str,
        kind: &str, // "cities" | "states" | "asns" | "zipcodes"
    ) -> Result<Vec<ProxyLocationItem>, Error> {
        let raw = self
            .get_raw(
                "/proxies/locations",
                &[
                    ("pool_type", pool_type.as_str().to_string()),
                    ("country", country.to_string()),
                    ("kind", kind.to_string()),
                ],
            )
            .await?;
        let items = raw.get("items").cloned().unwrap_or(serde_json::json!([]));
        serde_json::from_value(items).map_err(|e| Error::Decode(e.to_string()))
    }

    /// Compose a ready-to-use connection string. No backend call, no
    /// purchase — looks up the proxy's own credentials via `list_proxies()`
    /// then delegates to [`build_proxy_endpoint_result`]. Requires an API
    /// key (to look up owned proxies).
    ///
    /// This must stay byte-identical to the frontend's
    /// `ProxyEndpointGenerator.tsx` logic — it is a shared client-side
    /// contract, not a backend call, so drift here silently breaks
    /// connection strings.
    pub async fn generate_proxy_endpoint(
        &self,
        params: GenerateProxyEndpointParams,
    ) -> Result<ProxyEndpointResult, Error> {
        self.require_api_key()?;
        let proxies = self.list_proxies().await?;
        let proxy = proxies
            .into_iter()
            .find(|p| p.proxy_id == params.proxy_id)
            .ok_or_else(|| {
                Error::NotFound(format!(
                    "proxy {} does not exist on this account",
                    params.proxy_id
                ))
            })?;
        Ok(build_proxy_endpoint_result(&proxy, &params))
    }
}
