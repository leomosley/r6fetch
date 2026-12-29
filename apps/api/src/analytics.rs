use serde::Deserialize;
use serde_json::json;
use worker::{
    Date, Env, Error, Headers, Method, Request, RequestInit, Result, js_sys, wasm_bindgen::JsValue,
};

use crate::client::timed_fetch;

const GRAPHQL_URL: &str = "https://api.cloudflare.com/client/v4/graphql";
const CACHE_KEY: &str = "people:v1";
const RETENTION_DAYS: u64 = 364;
const DAY_MS: u64 = 86_400_000;
const ROUNDING_STEP: u64 = 100;
const PEOPLE_QUERY: &str = "query($zone:string!,$since:Date!){viewer{zones(filter:{zoneTag:$zone}){httpRequests1dGroups(limit:1,filter:{date_geq:$since}){uniq{uniques}}}}}";

pub const PEOPLE_TTL_SECONDS: u64 = 3_600;

#[derive(Deserialize)]
struct AnalyticsResponse {
    data: Option<AnalyticsData>,
}

#[derive(Deserialize)]
struct AnalyticsData {
    viewer: Viewer,
}

#[derive(Deserialize)]
struct Viewer {
    zones: Vec<Zone>,
}

#[derive(Deserialize)]
struct Zone {
    #[serde(rename = "httpRequests1dGroups")]
    groups: Vec<RequestGroup>,
}

#[derive(Deserialize)]
struct RequestGroup {
    uniq: UniqueCounts,
}

#[derive(Deserialize)]
struct UniqueCounts {
    uniques: u64,
}

fn unique_visitors(response: AnalyticsResponse) -> Option<u64> {
    let zone = response.data?.viewer.zones.into_iter().next()?;
    let group = zone.groups.into_iter().next()?;
    Some(group.uniq.uniques)
}

fn retention_start() -> String {
    let since_ms = Date::now()
        .as_millis()
        .saturating_sub(RETENTION_DAYS * DAY_MS);
    let since = js_sys::Date::new(&JsValue::from_f64(since_ms as f64));
    String::from(since.to_iso_string())
        .chars()
        .take_while(|character| *character != 'T')
        .collect()
}

fn people_request(token: &str, zone: &str) -> Result<Request> {
    let headers = Headers::new();
    headers.set("Authorization", &format!("Bearer {token}"))?;
    headers.set("Content-Type", "application/json")?;
    let body = json!({
        "query": PEOPLE_QUERY,
        "variables": { "zone": zone, "since": retention_start() },
    });
    let mut init = RequestInit::new();
    init.with_method(Method::Post)
        .with_headers(headers)
        .with_body(Some(JsValue::from_str(&body.to_string())));
    Request::new_with_init(GRAPHQL_URL, &init)
}

async fn fetch_people(env: &Env) -> Result<u64> {
    let token = env.secret("CF_ANALYTICS_TOKEN")?.to_string();
    let zone = env.secret("CF_ZONE_ID")?.to_string();
    let mut response = timed_fetch(people_request(&token, &zone)?).await?;
    if response.status_code() != 200 {
        return Err(Error::RustError(format!(
            "analytics responded with {}",
            response.status_code()
        )));
    }
    unique_visitors(response.json().await?)
        .ok_or_else(|| Error::RustError("analytics response had no visitor count".into()))
}

pub async fn people_rounded_up(env: &Env) -> Result<u64> {
    let cache = env.kv("CACHE")?;
    if let Ok(Some(cached)) = cache.get(CACHE_KEY).text().await
        && let Ok(people) = cached.parse()
    {
        return Ok(people);
    }
    let people = fetch_people(env).await?.next_multiple_of(ROUNDING_STEP);
    if let Err(error) = cache
        .put(CACHE_KEY, people.to_string())?
        .expiration_ttl(PEOPLE_TTL_SECONDS)
        .execute()
        .await
    {
        worker::console_error!("failed to cache people count: {error}");
    }
    Ok(people)
}
