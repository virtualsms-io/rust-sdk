//! Request/response types for every VirtualSMS SDK method.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

// ─── Catalog ───────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Service {
    pub code: String,
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Country {
    pub iso: String,
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub flag: Option<String>,
}

/// `/api/v1/price` response. Note this endpoint carries NO real availability
/// field — `get_price` fills `available` in from a second catalog call. See
/// [`crate::VirtualSms::get_price`].
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Price {
    pub price_usd: f64,
    pub currency: String,
    pub available: bool,
}

/// One row of `/api/v1/catalog/countries?service=`. `count` is the real
/// per-country stock signal (`count > 0` == in stock).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CatalogCountry {
    pub iso: String,
    pub name: String,
    pub price_usd: f64,
    pub count: i64,
}

// ─── Account ───────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Balance {
    // The live API returns this field as `balance`; every other SDK
    // (PHP/Ruby/Swift/.NET) already falls back to that name. Accept both
    // so deserialization matches the real response shape.
    #[serde(alias = "balance")]
    pub balance_usd: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Profile {
    pub id: String,
    pub email: String,
    pub telegram_linked: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub telegram_username: Option<String>,
    pub balance_usd: f64,
    pub total_spent_usd: f64,
    pub total_credits_usd: f64,
    pub total_orders: i64,
    pub active_api_keys: i64,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Transaction {
    pub id: String,
    pub amount: f64,
    #[serde(rename = "type")]
    pub kind: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub order_id: Option<String>,
    pub balance_before: f64,
    pub balance_after: f64,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TransactionsPage {
    pub count: i64,
    pub limit: i64,
    pub offset: i64,
    pub transactions: Vec<Transaction>,
}

/// Query params for [`crate::VirtualSms::get_transactions`]. All optional.
#[derive(Debug, Clone, Default)]
pub struct GetTransactionsParams {
    pub kind: Option<String>, // "deposit" | "purchase" | "refund" | "admin_credit"
    pub from: Option<String>, // RFC3339 or YYYY-MM-DD
    pub to: Option<String>,
    pub limit: Option<u32>, // 1-200, default 50
    pub offset: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KeyCount {
    pub key: String,
    pub count: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StatsResult {
    pub window_days: u32,
    pub balance_usd: f64,
    pub total_orders: i64,
    pub successful_orders: i64,
    pub success_rate: Option<f64>,
    pub total_spend_usd: f64,
    pub status_breakdown: HashMap<String, i64>,
    pub top_services: Vec<KeyCount>,
    pub top_countries: Vec<KeyCount>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

// ─── Orders ────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SmsMessage {
    pub content: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sender: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub received_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Order {
    pub order_id: String,
    pub phone_number: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub service: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub country: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub price: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub created_at: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub expires_at: Option<String>,
    #[serde(default)]
    pub status: String,
    // Legacy fields, kept for backward compat with older API responses.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sms_code: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sms_text: Option<String>,
    // Canonical SMS payload: one entry per inbound message.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub messages: Option<Vec<SmsMessage>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sms_received: Option<bool>,
    // RFC3339 wallclock timestamps for when cancel/swap become available
    // (120s post-purchase cooldown). Used to pre-check client-side before a
    // cancel/swap round-trip.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cancel_available_at: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub swap_available_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CancelResult {
    pub success: bool,
    pub refunded: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RetryOrderResult {
    pub success: bool,
    pub order_id: String,
    pub message: String,
}

/// Result of [`crate::VirtualSms::get_sms`] — a thin, normalized wrapper
/// over `get_order`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GetSmsResult {
    pub status: String,
    pub phone_number: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub messages: Option<Vec<SmsMessage>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub code: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sms_code: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sms_text: Option<String>,
}

/// How the SMS was delivered to [`crate::VirtualSms::wait_for_sms`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DeliveryMethod {
    Instant,
    Websocket,
    Polling,
}

/// Result of [`crate::VirtualSms::wait_for_sms`]. On timeout, `success` is
/// `false` and `messages`/`code`/`delivery_method` are `None` — this is
/// returned, never raised, so the caller can retry or cancel.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WaitForSmsResult {
    pub success: bool,
    pub order_id: String,
    pub phone_number: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub status: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub messages: Option<Vec<SmsMessage>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub code: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub delivery_method: Option<DeliveryMethod>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub elapsed_seconds: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OrderHistoryFilters {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub status: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub service: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub country: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub since_days: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OrderHistoryResult {
    pub count: usize,
    pub total_matched: usize,
    pub filters: OrderHistoryFilters,
    pub orders: Vec<Order>,
}

/// Params for [`crate::VirtualSms::order_history`]. `limit` defaults to 20,
/// hard-capped at 50.
#[derive(Debug, Clone, Default)]
pub struct OrderHistoryParams {
    pub status: Option<String>,
    pub service: Option<String>,
    pub country: Option<String>,
    pub since_days: Option<u32>,
    pub limit: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CancelledOrder {
    pub order_id: String,
    pub refunded: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CancelFailure {
    pub order_id: String,
    pub error: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CancelAllOrdersResult {
    pub cancelled: usize,
    pub failed: usize,
    pub total_active: usize,
    pub cancelled_orders: Vec<CancelledOrder>,
    pub failures: Vec<CancelFailure>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ServiceMatch {
    pub code: String,
    pub name: String,
    pub match_score: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SearchServicesResult {
    pub query: String,
    pub matches: Vec<ServiceMatch>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tip: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CheapestOption {
    pub country: String,
    pub country_name: String,
    pub price_usd: f64,
    pub stock: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FindCheapestResult {
    pub service: String,
    pub cheapest_options: Vec<CheapestOption>,
    pub total_available_countries: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
}

// ─── Rentals ───────────────────────────────────────────────────────────────
//
// Two tiers, reflected generically (no supplier names):
//   FullAccess — local SIM inventory, any service.
//   Platform   — sourced via our global supplier network, one service per
//                number, 24/72/168h durations only.
// Refunds are NOT a tier differentiator: both get a full refund within 20
// minutes of purchase and before the first SMS.

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RentalTier {
    FullAccess,
    Platform,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RentalPricingTier {
    pub rental_type: String,
    pub duration_hours: u32,
    pub duration_label: String,
    pub base_price: f64,
    pub country_code: String,
    pub service_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RentalDurationPrice {
    pub duration_hours: u32,
    pub duration_label: String,
    pub price: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RentalAvailabilityCountry {
    pub country_code: String,
    pub country_name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub flag: Option<String>,
    pub available_count: i64,
    #[serde(default)]
    pub pricing: HashMap<String, Vec<RentalDurationPrice>>,
    // Populated only for the platform tier (provider=network).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub service_count: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub popular_services: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub min_price_per_day: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RentalFullAccessCountry {
    pub country_code: String,
    pub country_name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub flag: Option<String>,
    pub available_count: i64,
    /// duration_hours (as string key) -> price
    #[serde(default)]
    pub pricing: HashMap<String, f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RentalAvailabilityResult {
    #[serde(default)]
    pub countries: Vec<RentalAvailabilityCountry>,
    pub total_available: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub full_access_countries: Option<Vec<RentalFullAccessCountry>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub provider: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RentalCatalogService {
    pub service_id: String,
    pub service_name: String,
    pub physical_count: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub our_price: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub base_price: Option<f64>,
    pub popular: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub icon_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RentalPriceResult {
    pub price: f64,
    pub duration_hours: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Rental {
    pub id: String,
    pub phone_number: String,
    pub rental_type: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub service_id: Option<String>,
    pub duration_hours: u32,
    pub started_at: String,
    pub expires_at: String,
    pub price: f64,
    pub auto_renew: bool,
    pub status: String,
    pub sms_received: i64,
    pub sms_forwarded: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_sms_at: Option<String>,
    pub provider: String,
}

/// Params for [`crate::VirtualSms::create_rental`].
#[derive(Debug, Clone)]
pub struct CreateRentalParams {
    pub tier: RentalTier,
    /// Full-Access: ISO country code. Platform: ISO country code, resolved
    /// internally to the numeric platform-network id.
    pub country: String,
    pub duration_hours: u32,
    /// Required for `RentalTier::Platform`; optional (full-catalog access)
    /// for `RentalTier::FullAccess` when omitted.
    pub service: Option<String>,
    /// Full-Access only; defaults to `false`.
    pub auto_renew: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateRentalResult {
    pub success: bool,
    pub rental_id: String,
    pub phone_number: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rental_type: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub service: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub duration: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub price: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub started_at: Option<String>,
    pub expires_at: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub auto_renew: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub status: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub retail_cost: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub currency: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RentalActionResult {
    pub success: bool,
    pub rental_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub status: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub refund: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub new_expires_at: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub price: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hours_used: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
}

// ─── Proxies ───────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProxyPoolType {
    Residential,
    ResidentialPremium,
    Mobile,
    Datacenter,
}

impl ProxyPoolType {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            ProxyPoolType::Residential => "residential",
            ProxyPoolType::ResidentialPremium => "residential_premium",
            ProxyPoolType::Mobile => "mobile",
            ProxyPoolType::Datacenter => "datacenter",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum ProxyProtocol {
    Http,
    Socks5,
}

impl ProxyProtocol {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            ProxyProtocol::Http => "http",
            ProxyProtocol::Socks5 => "socks5",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProxySession {
    Rotating,
    Sticky,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProxyTargetBy {
    Country,
    State,
    City,
    Zip,
    Asn,
}

impl ProxyTargetBy {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            ProxyTargetBy::Country => "country",
            ProxyTargetBy::State => "state",
            ProxyTargetBy::City => "city",
            ProxyTargetBy::Zip => "zip",
            ProxyTargetBy::Asn => "asn",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProxyEndpointFormat {
    HostPortUserPass,
    UserPassAtHostPort,
    Curl,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum UsageHistoryRange {
    #[serde(rename = "7d")]
    SevenDays,
    #[serde(rename = "30d")]
    ThirtyDays,
}

impl UsageHistoryRange {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            UsageHistoryRange::SevenDays => "7d",
            UsageHistoryRange::ThirtyDays => "30d",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProxyCatalogCountry {
    pub code: String,
    pub name: String,
    pub available: bool,
    pub ip_count: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProxyCatalogPoolType {
    pub id: String,
    pub label: String,
    pub price_per_gb: f64,
    #[serde(default)]
    pub countries: Vec<ProxyCatalogCountry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProxyListItem {
    pub proxy_id: String,
    pub pool_type: String,
    pub country_code: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub country_name: Option<String>,
    pub gb_total: f64,
    pub gb_used: f64,
    pub gb_remaining: f64,
    pub proxy_host: String,
    pub proxy_port: u16,
    pub proxy_login: String,
    pub proxy_password: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub updated_at: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub created_at: Option<String>,
}

/// Params for [`crate::VirtualSms::buy_proxy`].
#[derive(Debug, Clone)]
pub struct BuyProxyParams {
    pub pool_type: ProxyPoolType,
    pub gb: f64,
    /// Soft preference only — not a hard filter server-side.
    pub country_code: Option<String>,
    pub idempotency_key: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProxyPurchaseResult {
    pub proxy_id: String,
    pub pool_type: String,
    pub gb_added: f64,
    pub gb_remaining: f64,
    pub country_code: String,
    pub proxy_login: String,
    pub proxy_password: String,
    pub proxy_host: String,
    pub proxy_port: u16,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub proxy_port_socks: Option<u16>,
    pub price: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub balance: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProxyRotateResult {
    pub rotated: bool,
    pub port: u16,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProxyUsage {
    pub gb_used: f64,
    pub gb_remaining: f64,
    pub requests: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub updated_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProxyUsageHistoryPoint {
    pub date: String,
    pub gb: f64,
    pub requests: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProxyUsageHistoryTotals {
    pub gb: f64,
    pub requests: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProxyUsageHistoryResult {
    #[serde(default)]
    pub series: Vec<ProxyUsageHistoryPoint>,
    pub totals: ProxyUsageHistoryTotals,
}

/// Params for [`crate::VirtualSms::set_proxy_targeting`]. Country-only is
/// free; `cities`/`asns` bill the customer's own funded GB at 2x on
/// non-premium pools (free on `residential_premium`).
#[derive(Debug, Clone)]
pub struct SetProxyTargetingParams {
    pub country_code: String,
    pub cities: Option<Vec<String>>,
    pub asns: Option<Vec<u32>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProxyTargetingResult {
    pub ok: bool,
    pub country_code: String,
    pub premium_2x: bool,
}

/// Params for [`crate::VirtualSms::test_proxy`].
#[derive(Debug, Clone)]
pub struct TestProxyParams {
    pub country: String,
    pub session: Option<ProxySession>,
    pub protocol: Option<ProxyProtocol>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProxyTestResult {
    pub ok: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub exit_ip: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub country_code: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub country_name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub city: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub region: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub isp: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub asn: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub latency_ms: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProxyLocationItem {
    pub code: String,
    pub name: String,
    pub count: i64,
}

/// Params for [`crate::VirtualSms::generate_proxy_endpoint`] — a pure,
/// client-side computation (no network call beyond looking up the proxy's
/// own credentials via `list_proxies`).
#[derive(Debug, Clone)]
pub struct GenerateProxyEndpointParams {
    pub proxy_id: String,
    pub country_code: String,
    pub target_by: Option<ProxyTargetBy>,
    /// Required if `target_by` is not `Country`.
    pub location_code: Option<String>,
    pub session: Option<ProxySession>,
    pub sticky_ttl_minutes: Option<u32>,
    /// Default 1, max 100.
    pub count: Option<u32>,
    pub protocol: Option<ProxyProtocol>,
    pub format: Option<ProxyEndpointFormat>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProxyEndpointResult {
    pub proxy_id: String,
    pub pool_type: String,
    pub host: String,
    pub port: u16,
    pub protocol: String,
    pub session: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sticky_ttl_minutes: Option<u32>,
    pub country_code: String,
    pub target_by: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub location_code: Option<String>,
    pub premium_2x: bool,
    pub endpoints: Vec<String>,
}

// ─── Browser sessions ──────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BrowserSessionTimelineEntry {
    pub at: String,
    pub event: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
}

/// Params for [`crate::VirtualSms::start_manual_registration_session`].
/// Beta, invite-only feature.
#[derive(Debug, Clone, Default)]
pub struct StartSessionParams {
    pub service_name: Option<String>,
    pub country: Option<String>,
    pub device_mode: Option<String>, // "desktop" | "mobile"
    /// Defaults to `true` if `country` is set.
    pub with_proxy: Option<bool>,
    pub target_url: Option<String>,
    pub order_id: Option<String>,
    pub mode: Option<String>, // "attach" | "fresh", default "fresh"
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BrowserSessionResult {
    pub id: String,
    pub status: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub service_name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub country_code: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub device_mode: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub with_proxy: Option<bool>,
    // Only our own proxied viewer link — never a raw upstream debug URL.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub viewer_url: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub target_url: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub order_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub phone_number: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub timeline: Option<Vec<BrowserSessionTimelineEntry>>,
}

// ─── Number check ──────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NumberCheckResult {
    pub valid: bool,
    pub e164: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub national: Option<String>,
    pub country_code: String,
    pub country_name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub country_prefix: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub location: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub carrier: Option<String>,
    pub line_type: String,
    pub spam_risk: String,
    pub cached: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
}

// ─── Webhooks ──────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WebhookEndpoint {
    pub id: String,
    pub url: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    pub events: Vec<String>,
    pub active: bool,
    pub paused: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub threshold: Option<f64>,
    pub failure_count_consecutive: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_delivered_at: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_error_at: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_error_code: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

/// Returned only from [`crate::VirtualSms::create_webhook`] — the signing
/// secret is shown exactly once. Store it immediately; it cannot be
/// retrieved again.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WebhookEndpointWithSecret {
    #[serde(flatten)]
    pub webhook: WebhookEndpoint,
    pub secret: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ListWebhooksResult {
    pub success: bool,
    pub webhooks: Vec<WebhookEndpoint>,
    pub count: i64,
}

/// Params for [`crate::VirtualSms::create_webhook`]. `url` MUST be
/// `https://` (no localhost/IP literals). `threshold` is required when
/// `events` includes `"balance.low"` (0 < n <= 99999.99, 2dp).
#[derive(Debug, Clone)]
pub struct CreateWebhookParams {
    pub url: String,
    pub description: Option<String>,
    pub events: Vec<String>,
    pub threshold: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateWebhookResult {
    pub success: bool,
    pub webhook: WebhookEndpointWithSecret,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GetWebhookResult {
    pub success: bool,
    pub webhook: WebhookEndpoint,
}

/// Params for [`crate::VirtualSms::update_webhook`]. At least one field must
/// be `Some`. Un-pausing (`paused: Some(false)` when previously `true`)
/// resets `failure_count_consecutive` to 0 server-side.
#[derive(Debug, Clone, Default)]
pub struct UpdateWebhookParams {
    pub url: Option<String>,
    pub description: Option<String>,
    pub events: Option<Vec<String>>,
    pub threshold: Option<f64>,
    pub active: Option<bool>,
    pub paused: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateWebhookResult {
    pub success: bool,
    pub webhook: WebhookEndpoint,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeleteWebhookResult {
    pub success: bool,
    pub id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TestWebhookResult {
    pub success: bool,
    pub message: String,
    pub delivery_id: String,
    pub event_id: String,
    pub event_type: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WebhookDelivery {
    pub id: String,
    pub event_id: String,
    pub event_type: String,
    pub attempt: i64,
    pub status: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub response_status: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub response_body: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub scheduled_for: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub delivered_at: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error_message: Option<String>,
    pub created_at: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub payload: Option<serde_json::Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ListWebhookDeliveriesResult {
    pub success: bool,
    pub deliveries: Vec<WebhookDelivery>,
    pub count: i64,
    pub limit: i64,
    pub offset: i64,
}
