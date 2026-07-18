//! Small internal helpers shared across method modules.

/// Minimal RFC3339 → unix-seconds parser so this crate doesn't need a
/// `chrono` dependency for the couple of client-side date comparisons it
/// does (cooldown pre-checks, `order_history`/`get_stats` window filters).
/// Timezone offsets in the timestamp are ignored (UTC assumed) — acceptable
/// for "roughly N seconds/days" windowing, not used for anything billed.
/// Returns `None` on any parse failure rather than panicking.
pub(crate) fn parse_rfc3339(s: &str) -> Option<i64> {
    let s = s.trim();
    let (date_part, time_part) = s.split_once('T')?;
    let mut ymd = date_part.split('-');
    let year: i64 = ymd.next()?.parse().ok()?;
    let month: i64 = ymd.next()?.parse().ok()?;
    let day: i64 = ymd.next()?.parse().ok()?;

    let time_core = time_part
        .trim_end_matches('Z')
        .split(['+', '-'])
        .next()
        .unwrap_or(time_part);
    let mut hms = time_core.split(':');
    let hour: i64 = hms.next()?.parse().ok()?;
    let minute: i64 = hms.next()?.parse().ok()?;
    let second: i64 = hms
        .next()
        .and_then(|s| s.split('.').next())
        .and_then(|s| s.parse().ok())
        .unwrap_or(0);

    // Days-from-civil algorithm (Howard Hinnant), UTC only.
    let y = if month <= 2 { year - 1 } else { year };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let mp = (month + 9) % 12;
    let doy = (153 * mp + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days_since_epoch = era * 146097 + doe - 719468;

    Some(days_since_epoch * 86400 + hour * 3600 + minute * 60 + second)
}

/// Returns the number of whole seconds until `now`, given a future unix
/// timestamp `available` and the current unix timestamp `now`. `None` if
/// `available` is not in the future.
pub(crate) fn seconds_until(available: i64, now: i64) -> Option<u64> {
    if now >= available {
        None
    } else {
        Some((available - now) as u64)
    }
}

/// Removes top-level object keys whose value is JSON `null`.
///
/// Every request body in this crate is built with `serde_json::json!()` from
/// `Option<T>` fields, which serializes `None` as an explicit `null` — but
/// the reference client (and most JSON APIs) treats an *absent* key as "not
/// requested" and an explicit `null` as "clear this field". Sending explicit
/// nulls for every unset optional field would silently turn a partial update
/// (e.g. `update_webhook` pausing a webhook) into a full overwrite. This
/// mirrors `JSON.stringify`'s behavior of dropping `undefined` properties,
/// applied at the one place every mutating request body passes through.
pub(crate) fn strip_null_fields(value: serde_json::Value) -> serde_json::Value {
    match value {
        serde_json::Value::Object(map) => {
            serde_json::Value::Object(map.into_iter().filter(|(_, v)| !v.is_null()).collect())
        }
        other => other,
    }
}
