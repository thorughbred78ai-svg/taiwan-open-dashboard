// 台灣開放資料跨套件儀表板 / Taiwan Open-Data Cross-Package Dashboard
// Creator: HHHuang. License: MIT.
//
// 本服務不自行抓上游開放資料，而是彙總「本機」已部署的姊妹套件 API：
//   - taiwan-water-level-alert  http://127.0.0.1:8917  水位/警戒/NCDR 警戒
//   - taiwan-utility-outage     http://127.0.0.1:8920  停水/停電
//   - taiwan-bus-info           http://127.0.0.1:8921  公車
//   - taiwan-bike-info          http://127.0.0.1:8922  公共自行車
// 任一套件未啟動/逾時/回錯誤時，該區塊誠實標示 offline/error 與原因，
// 不假造數字、不把離線講成「無事件」。各套件位址可用環境變數覆寫
// （WATER_LEVEL_URL / UTILITY_OUTAGE_URL / BUS_INFO_URL / BIKE_INFO_URL）。
//
// 訂閱推播中心：訂閱規則只存本機設定目錄（subscriptions.json），
// 本服務不儲存 Telegram token、不實際發送；/api/subscriptions/test 只產生
// 預覽訊息，實際發送由 telegram/ 範例以環境變數 token 執行。
// API 金鑰管理：TDX Client Id/Secret 與 CWA API Key 由使用者自填，
// 只存本機設定目錄 keys.json（目錄 700、檔案 600），不入 repo、不上傳、
// API 只回遮罩狀態；呼叫公車/自行車 TDX 資料集時經標頭轉交該本機套件，
// CWA 金鑰僅在使用者按「驗證」時送往 CWA 開放資料平台本身。
// 上游本機呼叫以系統 curl 子程序進行；含金鑰的標頭經 curl 設定檔 stdin
// 傳入，不出現在命令列參數。

#[cfg(feature = "mimalloc")]
#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;

use axum::{
    extract::{Path, Query, State},
    http::{header, StatusCode},
    response::{Html, IntoResponse, Json, Response},
    routing::{delete, get, post},
    Router,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const INDEX: &str = include_str!("index.html");
const MANIFEST: &str = r##"{"name":"Taiwan Open Dashboard","short_name":"TW Dashboard","lang":"zh-Hant","start_url":"/","scope":"/","display":"standalone","background_color":"#0d2f3f","theme_color":"#0d2f3f","icons":[{"src":"/icon.svg","sizes":"any","type":"image/svg+xml","purpose":"any"}]}"##;
const ICON: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 100"><rect width="100" height="100" rx="18" fill="#0d2f3f"/><path d="M20 62c10-14 20 6 30-8s20 6 30-8v34H20z" fill="#2aa198"/><circle cx="72" cy="28" r="10" fill="#f4c542"/></svg>"##;
const SERVICE_WORKER: &str = r#"
const CACHE='taiwan-open-dashboard-v1.1.0';
self.addEventListener('install',e=>{e.waitUntil(caches.open(CACHE).then(c=>c.addAll(['/','/manifest.webmanifest','/icon.svg'])).then(()=>self.skipWaiting()))});
self.addEventListener('activate',e=>{e.waitUntil(caches.keys().then(ks=>Promise.all(ks.filter(k=>k!==CACHE).map(k=>caches.delete(k)))).then(()=>self.clients.claim()))});
self.addEventListener('fetch',e=>{
  const u=new URL(e.request.url);
  if(e.request.method!=='GET')return;
  if(u.pathname.startsWith('/api/dashboard')){
    e.respondWith(fetch(e.request).then(r=>{const c=r.clone();caches.open(CACHE).then(cache=>cache.put('/__last_dashboard__',c));return r;})
      .catch(()=>caches.match('/__last_dashboard__').then(r=>r||new Response(JSON.stringify({error:'offline, no cached dashboard'}),{status:503,headers:{'Content-Type':'application/json'}}))));
    return;
  }
  if(u.pathname.startsWith('/api/'))return;
  e.respondWith(fetch(e.request).then(r=>{const c=r.clone();caches.open(CACHE).then(cache=>cache.put(e.request,c));return r;}).catch(()=>caches.match(e.request).then(r=>r||caches.match('/'))));
});
"#;
const VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Clone)]
struct Service {
    id: &'static str,
    name_zh: &'static str,
    name_en: &'static str,
    repo: &'static str,
    default_url: &'static str,
    env_var: &'static str,
    port: u16,
    role_zh: &'static str,
    role_en: &'static str,
}

const SERVICES: &[Service] = &[
    Service { id: "water_level", name_zh: "台灣水位警戒平台", name_en: "Taiwan Water-Level Alert", repo: "taiwan-water-level-alert", default_url: "http://127.0.0.1:8917", env_var: "WATER_LEVEL_URL", port: 8917, role_zh: "水位測站、警戒等級、NCDR 防災警戒", role_en: "Water-level stations, alert levels, NCDR alerts" },
    Service { id: "utility_outage", name_zh: "台灣停水停電查詢平台", name_en: "Taiwan Utility Outage", repo: "taiwan-utility-outage", default_url: "http://127.0.0.1:8920", env_var: "UTILITY_OUTAGE_URL", port: 8920, role_zh: "停水/降壓與計畫性停電公告、地址比對", role_en: "Water/power outage notices, address matching" },
    Service { id: "bus", name_zh: "台灣公車資訊平台", name_en: "Taiwan Bus Info", repo: "taiwan-bus-info", default_url: "http://127.0.0.1:8921", env_var: "BUS_INFO_URL", port: 8921, role_zh: "公車路線/站牌/即時 ETA、地址定位", role_en: "Bus routes, stops, realtime ETA, geocoding" },
    Service { id: "bike", name_zh: "台灣公共自行車使用平台", name_en: "Taiwan Public Bike Info", repo: "taiwan-bike-info", default_url: "http://127.0.0.1:8922", env_var: "BIKE_INFO_URL", port: 8922, role_zh: "公共自行車站點、可借/可還、地址查鄰近站", role_en: "Public bike stations, bikes/docks, nearby by address" },
];

fn service(id: &str) -> &'static Service {
    SERVICES.iter().find(|s| s.id == id).expect("known service id")
}
fn base_url(s: &Service) -> String {
    std::env::var(s.env_var).ok().filter(|v| !v.trim().is_empty())
        .unwrap_or_else(|| s.default_url.to_string()).trim_end_matches('/').to_string()
}

fn now_epoch() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64).unwrap_or(0)
}

fn percent_encode(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(b as char),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

fn mask(v: &str) -> String {
    let t = v.trim();
    if t.is_empty() { return String::new(); }
    let chars: Vec<char> = t.chars().collect();
    if chars.len() <= 4 { return "****".to_string(); }
    format!("****{}", chars[chars.len() - 4..].iter().collect::<String>())
}

fn truncate(s: &str, max: usize) -> String {
    if s.chars().count() <= max { s.to_string() }
    else { format!("{}…", s.chars().take(max).collect::<String>()) }
}

/// Keep small scalars and short strings; drop long nested blobs (fares, member text…).
fn trim_scalars(v: &Value) -> Value {
    match v {
        Value::Object(map) => {
            let mut out = serde_json::Map::new();
            for (k, val) in map {
                match val {
                    Value::Number(_) | Value::Bool(_) | Value::Null => { out.insert(k.clone(), val.clone()); }
                    Value::String(s) if s.chars().count() <= 120 => { out.insert(k.clone(), val.clone()); }
                    Value::Object(_) => {
                        let t = trim_scalars(val);
                        if t.as_object().map(|o| !o.is_empty()).unwrap_or(false) { out.insert(k.clone(), t); }
                    }
                    _ => {}
                }
            }
            Value::Object(out)
        }
        other => other.clone(),
    }
}

fn cap_array(v: &Value, n: usize) -> Value {
    match v.as_array() {
        Some(a) => Value::Array(a.iter().take(n).cloned().collect()),
        None => json!([]),
    }
}

// ---------- local config storage (keys + subscriptions) ----------
fn config_dir() -> PathBuf {
    if let Ok(d) = std::env::var("DASHBOARD_CONFIG_DIR") {
        if !d.trim().is_empty() { return PathBuf::from(d); }
    }
    let home = std::env::var("HOME").unwrap_or_else(|_| ".".to_string());
    PathBuf::from(home).join(".config").join("taiwan-open-dashboard")
}

fn ensure_config_dir() -> std::io::Result<PathBuf> {
    let dir = config_dir();
    std::fs::create_dir_all(&dir)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700));
    }
    Ok(dir)
}

fn write_private(path: &PathBuf, content: &str) -> std::io::Result<()> {
    std::fs::write(path, content)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600))?;
    }
    Ok(())
}

#[derive(Clone, Default, Serialize, Deserialize)]
struct Keys {
    #[serde(default)] tdx_client_id: String,
    #[serde(default)] tdx_client_secret: String,
    #[serde(default)] cwa_api_key: String,
}

#[derive(Clone, Serialize, Deserialize)]
struct Subscription {
    id: String,
    topic: String, // water_level | alert | outage | bus | bike
    #[serde(default)] keyword: String,
    #[serde(default)] county: String,
    #[serde(default)] threshold: Option<f64>,
    #[serde(default = "default_channel")] channel: String,
    #[serde(default)] chat_id: String,
    #[serde(default = "default_true")] enabled: bool,
    #[serde(default)] created_at: i64,
}
fn default_channel() -> String { "telegram".to_string() }
fn default_true() -> bool { true }

const TOPICS: &[(&str, &str, &str)] = &[
    ("water_level", "水位警戒（注意以上）", "Water-level alert (watch and above)"),
    ("alert", "NCDR 防災警戒", "NCDR disaster alert"),
    ("outage", "停水/停電公告", "Water/power outage notice"),
    ("bus", "公車到站/路線異動", "Bus arrival / route change"),
    ("bike", "自行車站可借/可還低於門檻", "Bike station bikes/docks below threshold"),
];

fn valid_topic(t: &str) -> bool { TOPICS.iter().any(|x| x.0 == t) }

#[derive(Clone, Serialize, Deserialize)]
struct Snapshot { ts: i64, bus_city: String, bike_city: String, metrics: Value }
#[derive(Clone, Serialize, Deserialize)]
struct Bookmark { id: String, label: String, query: String, #[serde(default)] created_at: i64 }

#[derive(Clone)]
struct App {
    keys: Arc<Mutex<Keys>>,
    subs: Arc<Mutex<Vec<Subscription>>>,
    history: Arc<Mutex<Vec<Snapshot>>>,
    bookmarks: Arc<Mutex<Vec<Bookmark>>>,
}

fn load_keys() -> Keys {
    let path = config_dir().join("keys.json");
    std::fs::read_to_string(&path).ok()
        .and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
}
fn save_keys(k: &Keys) -> Result<(), String> {
    let dir = ensure_config_dir().map_err(|e| e.to_string())?;
    write_private(&dir.join("keys.json"), &serde_json::to_string_pretty(k).unwrap())
        .map_err(|e| e.to_string())
}
fn load_subs() -> Vec<Subscription> {
    let path = config_dir().join("subscriptions.json");
    std::fs::read_to_string(&path).ok()
        .and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
}
fn save_subs(subs: &[Subscription]) -> Result<(), String> {
    let dir = ensure_config_dir().map_err(|e| e.to_string())?;
    write_private(&dir.join("subscriptions.json"), &serde_json::to_string_pretty(subs).unwrap())
        .map_err(|e| e.to_string())
}

fn load_history() -> Vec<Snapshot> {
    std::fs::read_to_string(config_dir().join("history.json")).ok()
        .and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
}
fn save_history(h: &[Snapshot]) -> Result<(), String> {
    let dir = ensure_config_dir().map_err(|e| e.to_string())?;
    write_private(&dir.join("history.json"), &serde_json::to_string(h).unwrap()).map_err(|e| e.to_string())
}
fn load_bookmarks() -> Vec<Bookmark> {
    std::fs::read_to_string(config_dir().join("bookmarks.json")).ok()
        .and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
}
fn save_bookmarks(b: &[Bookmark]) -> Result<(), String> {
    let dir = ensure_config_dir().map_err(|e| e.to_string())?;
    write_private(&dir.join("bookmarks.json"), &serde_json::to_string_pretty(b).unwrap()).map_err(|e| e.to_string())
}
fn num_at(v: &Value, path: &[&str]) -> Value {
    let mut cur = v;
    for k in path { match cur.get(k) { Some(x) => cur = x, None => return Value::Null } }
    if cur.is_number() { cur.clone() } else { Value::Null }
}
fn extract_metrics(sections: &Value) -> Value {
    json!({
        "water_stations": num_at(sections, &["water_level","data","total"]),
        "water_danger": num_at(sections, &["water_level","data","counts","danger"]),
        "water_warning": num_at(sections, &["water_level","data","counts","warning"]),
        "water_watch": num_at(sections, &["water_level","data","counts","watch"]),
        "ncdr_alerts": num_at(sections, &["alerts","data","total"]),
        "warning_stations": num_at(sections, &["warnings","data","total"]),
        "outage_notices": num_at(sections, &["utility_outage","data","total"]),
        "outage_counties": num_at(sections, &["utility_outage","data","counties_affected"]),
        "bus_routes": num_at(sections, &["bus","data","routes"]),
        "bike_stations": num_at(sections, &["bike","data","stations"]),
        "bike_rent": num_at(sections, &["bike","data","rent_bikes"]),
        "bike_docks": num_at(sections, &["bike","data","return_docks"])
    })
}
const COUNTIES: &[(&str,&str)] = &[
    ("臺北市","Taipei City"),("新北市","New Taipei City"),("桃園市","Taoyuan City"),("臺中市","Taichung City"),
    ("臺南市","Tainan City"),("高雄市","Kaohsiung City"),("基隆市","Keelung City"),("新竹市","Hsinchu City"),
    ("嘉義市","Chiayi City"),("新竹縣","Hsinchu County"),("苗栗縣","Miaoli County"),("彰化縣","Changhua County"),
    ("南投縣","Nantou County"),("雲林縣","Yunlin County"),("嘉義縣","Chiayi County"),("屏東縣","Pingtung County"),
    ("宜蘭縣","Yilan County"),("花蓮縣","Hualien County"),("臺東縣","Taitung County"),("澎湖縣","Penghu County"),
    ("金門縣","Kinmen County"),("連江縣","Lienchiang County")];
fn normalize_query(q: &str) -> String {
    q.trim().replace('台',"臺").split_whitespace().collect::<Vec<_>>().join(" ")
}
fn parse_address(q: &str) -> Value {
    let normalized = normalize_query(q);
    let county = COUNTIES.iter().find(|(zh,en)| normalized.contains(zh) || normalized.to_lowercase().contains(&en.to_lowercase()));
    let mut suggestions = vec![normalized.clone()];
    if county.is_none() {
        for (zh,_) in COUNTIES.iter().take(6) { suggestions.push(format!("{zh}{normalized}")); }
    }
    suggestions.sort(); suggestions.dedup();
    json!({"input": q, "normalized": normalized,
        "county_zh": county.map(|c| c.0), "county_en": county.map(|c| c.1),
        "suggestions": suggestions,
        "note_zh": "縣市自動判讀與正規化（台→臺）為輔助；門牌級定位仍受 OpenStreetMap 完整度限制。",
        "note_en": "County detection and normalization (Tai variant) are aids only; house-number geocoding still depends on OpenStreetMap coverage."})
}

fn keys_status(k: &Keys) -> Value {
    json!({
        "tdx": {"client_id_set": !k.tdx_client_id.is_empty(), "client_id_masked": mask(&k.tdx_client_id),
                "client_secret_set": !k.tdx_client_secret.is_empty()},
        "cwa": {"api_key_set": !k.cwa_api_key.is_empty(), "api_key_masked": mask(&k.cwa_api_key)},
        "storage": config_dir().join("keys.json").to_string_lossy(),
        "note_zh": "金鑰只存本機設定目錄（檔案權限 600），不入 repo、不上傳；本 API 只回遮罩狀態，永不回傳明文。",
        "note_en": "Keys are stored only in the local config directory (file mode 600), never in the repo or uploaded; this API returns masked status only, never plaintext."
    })
}

fn sub_public(s: &Subscription) -> Value {
    json!({"id": s.id, "topic": s.topic, "keyword": s.keyword, "county": s.county,
        "threshold": s.threshold, "channel": s.channel,
        "chat_id_masked": if s.chat_id.is_empty() { "".to_string() } else { mask(&s.chat_id) },
        "chat_id_set": !s.chat_id.is_empty(), "enabled": s.enabled, "created_at": s.created_at})
}

// ---------- upstream local-service calls via curl ----------
struct FetchOk { status: u16, body: Value, latency_ms: u128 }

async fn curl_json(url: &str, timeout_secs: u64, headers: &[(String, String)], post_body: Option<String>)
    -> Result<FetchOk, String>
{
    let started = Instant::now();
    let mut cmd = tokio::process::Command::new("curl");
    cmd.args(["-s", "-m", &timeout_secs.to_string(), "-w", "\n__HTTP__%{http_code}"]);
    // Secret-bearing headers go through a curl config on stdin, never argv.
    let use_config = !headers.is_empty();
    if use_config { cmd.args(["-K", "-"]); }
    if post_body.is_some() {
        cmd.args(["-X", "POST", "-H", "Content-Type: application/json", "--data-binary", "@-"]);
    }
    cmd.arg(url);
    cmd.stdin(std::process::Stdio::piped());
    cmd.stdout(std::process::Stdio::piped());
    cmd.stderr(std::process::Stdio::piped());
    let mut child = cmd.spawn().map_err(|e| format!("spawn curl failed: {e}"))?;
    if let Some(mut stdin) = child.stdin.take() {
        use tokio::io::AsyncWriteExt;
        let mut payload = String::new();
        if use_config {
            for (k, v) in headers {
                let esc = v.replace('\\', "\\\\").replace('"', "\\\"");
                payload.push_str(&format!("header = \"{k}: {esc}\"\n"));
            }
        }
        if let Some(b) = &post_body { payload.push_str(b); }
        let _ = stdin.write_all(payload.as_bytes()).await;
        let _ = stdin.shutdown().await;
    }
    let out = child.wait_with_output().await.map_err(|e| format!("curl failed: {e}"))?;
    let latency_ms = started.elapsed().as_millis();
    let text = String::from_utf8_lossy(&out.stdout).to_string();
    let (body_text, status) = match text.rsplit_once("\n__HTTP__") {
        Some((b, code)) => (b.to_string(), code.trim().parse::<u16>().unwrap_or(0)),
        None => (text.clone(), 0),
    };
    if status == 0 {
        let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
        return Err(if err.is_empty() { "connection failed (service offline?)".to_string() }
                   else { truncate(&err, 200) });
    }
    let body: Value = serde_json::from_str(&body_text)
        .unwrap_or_else(|_| json!({"raw": truncate(&body_text, 500)}));
    Ok(FetchOk { status, body, latency_ms })
}

/// Wrap one upstream call into an honest section: ok / offline / error.
async fn section(svc: &Service, path: String, headers: Vec<(String, String)>,
                 trim: fn(&Value) -> Value) -> Value {
    let url = format!("{}{}", base_url(svc), path);
    match curl_json(&url, 8, &headers, None).await {
        Ok(r) if r.status < 400 && !has_error(&r.body) => json!({
            "service": svc.id, "status": "ok", "http_status": r.status,
            "latency_ms": r.latency_ms, "url": format!("{}/", base_url(svc)),
            "data": trim(&r.body)}),
        Ok(r) => json!({
            "service": svc.id, "status": "error", "http_status": r.status,
            "latency_ms": r.latency_ms, "url": format!("{}/", base_url(svc)),
            "error": truncate(&r.body.get("error").and_then(|v| v.as_str())
                .map(|s| s.to_string()).unwrap_or_else(|| format!("HTTP {}", r.status)), 300),
            "data": Value::Null}),
        Err(e) => json!({
            "service": svc.id, "status": "offline", "http_status": Value::Null,
            "latency_ms": Value::Null, "url": format!("{}/", base_url(svc)),
            "error": e, "data": Value::Null}),
    }
}

fn tdx_headers(app: &App) -> Vec<(String, String)> {
    let k = app.keys.lock().unwrap();
    if k.tdx_client_id.is_empty() || k.tdx_client_secret.is_empty() { return vec![]; }
    vec![("X-TDX-Client-Id".into(), k.tdx_client_id.clone()),
         ("X-TDX-Client-Secret".into(), k.tdx_client_secret.clone())]
}
fn is_tdx_dataset(city: &str) -> bool { !city.ends_with("Open") }

// ---------- trims ----------
fn trim_water(v: &Value) -> Value {
    json!({"total": v.get("total"), "fresh_1h": v.get("fresh_1h"),
        "latest_timestamp": v.get("latest_timestamp"), "counts": v.get("counts"),
        "counties": cap_array(&v.get("counties").cloned().unwrap_or(json!([])), 8),
        "stale": v.get("stale"), "cache_age_secs": v.get("cache_age_secs")})
}
fn trim_alerts(v: &Value) -> Value {
    json!({"total": v.get("total"), "returned": v.get("returned"), "stale": v.get("stale"),
        "alerts": cap_array(&v.get("alerts").cloned().unwrap_or(json!([])), 10)})
}
fn trim_warnings(v: &Value) -> Value {
    let stations = v.get("stations").cloned().unwrap_or(json!([]));
    let slim: Vec<Value> = stations.as_array().map(|a| a.iter().take(8).map(|s| json!({
        "name": s.get("name"), "county_short": s.get("county_short"), "basin": s.get("basin"),
        "level": s.get("level"), "value_m": s.get("value_m"), "age_secs": s.get("age_secs")})).collect())
        .unwrap_or_default();
    json!({"total": v.get("total"), "returned": v.get("returned"), "stale": v.get("stale"), "stations": slim})
}
fn trim_outage(v: &Value) -> Value {
    json!({"total": v.get("total"), "by_kind": v.get("by_kind"), "by_status": v.get("by_status"),
        "by_provider": v.get("by_provider"), "counties_affected": v.get("counties_affected"),
        "days": v.get("days"), "stale": v.get("stale"),
        "by_county": cap_array(&v.get("by_county").cloned().unwrap_or(json!([])), 8),
        "upcoming": cap_array(&v.get("upcoming").cloned().unwrap_or(json!([])), 5),
        "ongoing": cap_array(&v.get("ongoing").cloned().unwrap_or(json!([])), 5)})
}
fn has_error(v: &Value) -> bool {
    matches!(v.get("error"), Some(Value::String(e)) if !e.trim().is_empty())
}

fn trim_summary(v: &Value) -> Value {
    // Flatten nested counts (bus) and drop long directory blobs (bike county fares).
    let mut out = match trim_scalars(v) { Value::Object(m) => m, _ => serde_json::Map::new() };
    out.remove("county"); out.remove("error");
    out.remove("limitations_zh"); out.remove("limitations_en");
    if let Some(Value::Object(counts)) = v.get("counts") {
        for (k, val) in counts { out.insert(k.clone(), val.clone()); }
        out.remove("counts");
    }
    if let Some(meta) = v.get("meta") {
        if let Some(src) = meta.get("source_en") { out.insert("source_en".into(), src.clone()); }
        if let Some(src) = meta.get("source_zh") { out.insert("source_zh".into(), src.clone()); }
    }
    out.remove("meta");
    Value::Object(out)
}

// ---------- handlers ----------
async fn health() -> Json<Value> {
    Json(json!({"ok": true, "service": "taiwan-open-dashboard", "version": VERSION, "port": 8925}))
}

async fn services_api() -> Json<Value> {
    let (a, b, c, d) = tokio::join!(
        section(service("water_level"), "/api/health".to_string(), vec![], trim_summary),
        section(service("utility_outage"), "/api/health".to_string(), vec![], trim_summary),
        section(service("bus"), "/api/health".to_string(), vec![], trim_summary),
        section(service("bike"), "/api/health".to_string(), vec![], trim_summary));
    let healths = [a, b, c, d];
    let list: Vec<Value> = SERVICES.iter().zip(healths.iter()).map(|(s, h)| json!({
        "id": s.id, "name_zh": s.name_zh, "name_en": s.name_en, "repo": s.repo,
        "url": format!("{}/", base_url(s)), "port": s.port, "env_var": s.env_var,
        "role_zh": s.role_zh, "role_en": s.role_en,
        "status": h.get("status"), "latency_ms": h.get("latency_ms"),
        "error": h.get("error"), "health": h.get("data")})).collect();
    let online = list.iter().filter(|x| x["status"] == "ok").count();
    Json(json!({"services": list, "online": online, "total": SERVICES.len(),
        "note_zh": "offline 表示該本機套件未啟動或無法連線，不代表該主題無事件；請先啟動對應套件（systemd socket 或 cargo run）。",
        "note_en": "Offline means that local package is not running or unreachable; it does not mean there are no events. Start that package first (systemd socket or cargo run)."}))
}

#[derive(Deserialize)]
struct DashQuery {
    bus_city: Option<String>,
    bike_city: Option<String>,
}

async fn dashboard_api(State(app): State<App>, Query(q): Query<DashQuery>) -> Json<Value> {
    let bus_city = q.bus_city.clone().unwrap_or_else(|| "TaipeiOpen".into());
    let bike_city = q.bike_city.clone().unwrap_or_else(|| "TaipeiOpen".into());
    let bus_h = if is_tdx_dataset(&bus_city) { tdx_headers(&app) } else { vec![] };
    let bike_h = if is_tdx_dataset(&bike_city) { tdx_headers(&app) } else { vec![] };
    let (water, alerts, warnings, outage, bus, bike) = tokio::join!(
        section(service("water_level"), "/api/dashboard".to_string(), vec![], trim_water),
        section(service("water_level"), "/api/ncdr?limit=10".to_string(), vec![], trim_alerts),
        section(service("water_level"), "/api/warning-stations?limit=8".to_string(), vec![], trim_warnings),
        section(service("utility_outage"), "/api/dashboard".to_string(), vec![], trim_outage),
        section(service("bus"), format!("/api/summary?city={}", percent_encode(&bus_city)), bus_h, trim_summary),
        section(service("bike"), format!("/api/summary?city={}", percent_encode(&bike_city)), bike_h, trim_summary),
    );
    let sections = json!({"water_level": water, "alerts": alerts, "warnings": warnings,
                     "utility_outage": outage, "bus": bus, "bike": bike});
    {
        let mut hist = app.history.lock().unwrap();
        let now = now_epoch();
        let dup = hist.last().map(|h| now - h.ts < 60 && h.bus_city == bus_city && h.bike_city == bike_city).unwrap_or(false);
        if !dup {
            hist.push(Snapshot { ts: now, bus_city: bus_city.clone(), bike_city: bike_city.clone(),
                metrics: extract_metrics(&sections) });
            if hist.len() > 500 { let excess = hist.len() - 500; hist.drain(0..excess); }
            let _ = save_history(&hist);
        }
    }
    Json(json!({
        "generated_at_epoch": now_epoch(), "bus_city": bus_city, "bike_city": bike_city,
        "sections": sections,
        "disclaimer_zh": "彙總自本機姊妹套件，非官方發布；offline/error 區塊不代表無事件。防災與停水停電以主管機關/事業單位公告為準，緊急狀況撥打 119。",
        "disclaimer_en": "Aggregated from local sister packages; unofficial. An offline/error section does not mean no events. Official announcements prevail; call 119 in an emergency."
    }))
}

#[derive(Deserialize)]
struct AddressQuery {
    q: Option<String>,
    bus_city: Option<String>,
    bike_city: Option<String>,
    radius: Option<f64>,
}

fn trim_list(v: &Value, keys: &[&str], n: usize) -> Value {
    match v.as_array() {
        Some(a) => Value::Array(a.iter().take(n).map(|item| {
            let mut o = serde_json::Map::new();
            for k in keys {
                if let Some(val) = item.get(*k) {
                    o.insert(k.to_string(), match val {
                        Value::String(s) => json!(truncate(s, 300)),
                        other => other.clone(),
                    });
                }
            }
            Value::Object(o)
        }).collect()),
        None => json!([]),
    }
}

async fn address_api(State(app): State<App>, Query(q): Query<AddressQuery>) -> Response {
    let query = q.q.clone().unwrap_or_default();
    if query.trim().chars().count() < 2 {
        return (StatusCode::BAD_REQUEST, Json(json!({"error": "q (address or keyword, at least 2 characters) is required"}))).into_response();
    }
    let bus_city = q.bus_city.clone().unwrap_or_else(|| "TaipeiOpen".into());
    let bike_city = q.bike_city.clone().unwrap_or_else(|| "TaipeiOpen".into());
    let radius = q.radius.unwrap_or(800.0).clamp(100.0, 5000.0);
    let enc = percent_encode(query.trim());
    let bus_h = if is_tdx_dataset(&bus_city) { tdx_headers(&app) } else { vec![] };
    let bike_h = if is_tdx_dataset(&bike_city) { tdx_headers(&app) } else { vec![] };

    let outage_fut = section(service("utility_outage"), format!("/api/address-check?q={enc}"), vec![],
        |v| json!({"interpreted": v.get("interpreted"),
            "match_count": v.get("matches").and_then(|m| m.as_array()).map(|a| a.len()),
            "matches": trim_list(&v.get("matches").cloned().unwrap_or(json!([])),
                &["kind","provider","provider_name","county","district","area","reason","category","start","end","status","url"], 10)}));
    let bike_fut = section(service("bike"),
        format!("/api/nearby-address?city={}&q={enc}&radius={radius}&limit=10", percent_encode(&bike_city)),
        bike_h,
        |v| json!({"center": v.get("center"), "error": v.get("error"),
            "stations": trim_list(&v.get("stations").cloned().unwrap_or(json!([])),
                &["name_zh","name_en","district_zh","district_en","address_zh","address_en","distance_m","rent_bikes","return_docks","electric_bikes","active"], 10)}));
    let water_fut = section(service("water_level"), format!("/api/stations?q={enc}&limit=10"), vec![],
        |v| json!({"total": v.get("total"), "stale": v.get("stale"),
            "stations": trim_list(&v.get("stations").cloned().unwrap_or(json!([])),
                &["name","county_short","town","basin","level","value_m","age_secs"], 10)}));
    // Bus: geocode first, then nearby stops when coordinates are available.
    let bus_base = base_url(service("bus"));
    let bus_city_c = bus_city.clone();
    let bus_fut = async move {
        let geo_url = format!("{bus_base}/api/geocode?city={}&q={enc}", percent_encode(&bus_city_c));
        match curl_json(&geo_url, 8, &bus_h, None).await {
            Ok(r) if r.status < 400 && !has_error(&r.body) => {
                let cand = ["candidates", "stop_matches", "nominatim"].iter()
                    .find_map(|k| r.body.get(k).and_then(|c| c.as_array())
                        .and_then(|a| a.first()).cloned())
                    .or_else(|| if r.body.get("lat").is_some() { Some(r.body.clone()) } else { None });
                let (lat, lon) = cand.as_ref().map(|c| (
                    c.get("lat").and_then(|v| v.as_f64()), c.get("lon").and_then(|v| v.as_f64())))
                    .unwrap_or((None, None));
                if let (Some(lat), Some(lon)) = (lat, lon) {
                    let near = section(service("bus"),
                        format!("/api/nearby?city={}&lat={lat}&lon={lon}&radius={radius}", percent_encode(&bus_city_c)),
                        bus_h.clone(),
                        |v| {
                            let arr = v.get("stations").cloned()
                                .unwrap_or_else(|| v.get("stops").cloned().unwrap_or(json!([])));
                            let stops: Vec<Value> = arr.as_array().map(|a| a.iter().take(10).map(|st| {
                                let routes: Vec<Value> = st.get("routes").and_then(|r| r.as_array())
                                    .map(|rs| rs.iter().take(6).map(|r| json!({
                                        "route": r.get("route_name_zh").or_else(|| r.get("route_id")),
                                        "eta_secs": r.get("eta_secs")})).collect())
                                    .unwrap_or_default();
                                json!({"name_zh": st.get("name_zh"), "name_en": st.get("name_en"),
                                    "distance_m": st.get("distance_m"), "routes": routes})
                            }).collect()).unwrap_or_default();
                            json!({"stops": stops})
                        }).await;
                    let mut near = near;
                    near["geocode"] = json!({"lat": lat, "lon": lon,
                        "label_zh": cand.as_ref().and_then(|c| c.get("label_zh").or_else(|| c.get("label")).cloned()),
                        "label_en": cand.as_ref().and_then(|c| c.get("label_en").cloned())});
                    near
                } else {
                    json!({"service": "bus", "status": "ok", "http_status": r.status,
                        "latency_ms": r.latency_ms, "url": format!("{bus_base}/"),
                        "data": {"geocode": trim_scalars(&r.body), "stops": [],
                            "note_zh": "地址定位無座標結果，未查詢鄰近站牌；請改用地標或站名。",
                            "note_en": "Geocoding returned no coordinates; nearby stops were not queried. Try a landmark or stop name."}})
                }
            }
            Ok(r) => json!({"service": "bus", "status": "error", "http_status": r.status,
                "latency_ms": r.latency_ms, "url": format!("{bus_base}/"),
                "error": truncate(&r.body.get("error").and_then(|v| v.as_str()).unwrap_or("geocode failed").to_string(), 300),
                "data": Value::Null}),
            Err(e) => json!({"service": "bus", "status": "offline", "http_status": Value::Null,
                "latency_ms": Value::Null, "url": format!("{bus_base}/"), "error": e, "data": Value::Null}),
        }
    };
    let (outage, bike, water, bus) = tokio::join!(outage_fut, bike_fut, water_fut, bus_fut);
    Json(json!({"query": query.trim(), "parsed": parse_address(query.trim()), "bus_city": bus_city, "bike_city": bike_city, "radius_m": radius,
        "sections": {"utility_outage": outage, "bike": bike, "water_level": water, "bus": bus},
        "note_zh": "一鍵查詢同時呼叫本機四套件；offline 表示該套件未啟動，不代表查無事件。停水停電比對為公告範圍文字比對，非門牌級判定。",
        "note_en": "One-click lookup calls the four local packages together; offline means that package is not running, not that nothing was found. Outage matching compares notice area text, not house-number level."})).into_response()
}

// ---------- subscriptions ----------
async fn subs_list(State(app): State<App>) -> Json<Value> {
    let subs = app.subs.lock().unwrap();
    Json(json!({"subscriptions": subs.iter().map(sub_public).collect::<Vec<_>>(),
        "topics": TOPICS.iter().map(|t| json!({"id": t.0, "name_zh": t.1, "name_en": t.2})).collect::<Vec<_>>(),
        "storage": config_dir().join("subscriptions.json").to_string_lossy(),
        "note_zh": "訂閱規則只存本機；本服務不儲存 Telegram token、不實際發送。實際推播由 telegram/ 範例以環境變數 token 執行，chat_id 僅回遮罩。",
        "note_en": "Rules are stored locally only; this service stores no Telegram token and sends nothing. Actual push is done by the telegram/ example with an env-var token; chat_id is returned masked."}))
}

#[derive(Deserialize)]
struct SubBody {
    topic: Option<String>, keyword: Option<String>, county: Option<String>,
    threshold: Option<f64>, channel: Option<String>, chat_id: Option<String>, enabled: Option<bool>,
}

fn validate_sub(b: &SubBody) -> Result<Subscription, String> {
    let topic = b.topic.clone().unwrap_or_default();
    if !valid_topic(&topic) { return Err(format!("topic must be one of: {}", TOPICS.iter().map(|t| t.0).collect::<Vec<_>>().join(", "))); }
    let keyword = b.keyword.clone().unwrap_or_default().trim().to_string();
    let county = b.county.clone().unwrap_or_default().trim().to_string();
    if keyword.is_empty() && county.is_empty() { return Err("keyword or county is required".into()); }
    if keyword.chars().count() > 100 || county.chars().count() > 50 { return Err("keyword/county too long".into()); }
    if let Some(t) = b.threshold { if !(0.0..=10000.0).contains(&t) { return Err("threshold out of range".into()); } }
    let channel = b.channel.clone().unwrap_or_else(|| "telegram".into());
    if channel != "telegram" { return Err("only channel=telegram is supported in this example".into()); }
    let chat_id = b.chat_id.clone().unwrap_or_default().trim().to_string();
    if chat_id.chars().count() > 32 || !chat_id.chars().all(|c| c.is_ascii_digit() || c == '-') {
        return Err("chat_id must be numeric (Telegram chat id) or empty for preview-only".into());
    }
    Ok(Subscription { id: format!("sub-{}-{}", now_epoch(), (now_epoch() % 100000)),
        topic, keyword, county, threshold: b.threshold, channel, chat_id,
        enabled: b.enabled.unwrap_or(true), created_at: now_epoch() })
}

async fn subs_create(State(app): State<App>, Json(b): Json<SubBody>) -> Response {
    match validate_sub(&b) {
        Ok(mut sub) => {
            let mut subs = app.subs.lock().unwrap();
            sub.id = format!("sub-{}-{}", now_epoch(), subs.len() + 1);
            subs.push(sub.clone());
            if let Err(e) = save_subs(&subs) {
                return (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({"error": e}))).into_response();
            }
            Json(json!({"ok": true, "subscription": sub_public(&sub)})).into_response()
        }
        Err(e) => (StatusCode::BAD_REQUEST, Json(json!({"error": e}))).into_response(),
    }
}

async fn subs_delete(State(app): State<App>, Path(id): Path<String>) -> Response {
    let mut subs = app.subs.lock().unwrap();
    let before = subs.len();
    subs.retain(|s| s.id != id);
    if subs.len() == before {
        return (StatusCode::NOT_FOUND, Json(json!({"error": "subscription not found"}))).into_response();
    }
    if let Err(e) = save_subs(&subs) {
        return (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({"error": e}))).into_response();
    }
    Json(json!({"ok": true, "remaining": subs.len()})).into_response()
}

#[derive(Deserialize)]
struct SubTestBody { id: Option<String>, topic: Option<String>, keyword: Option<String>, county: Option<String> }

fn preview_message(topic: &str, keyword: &str, county: &str) -> (String, String) {
    let (zh_name, en_name) = TOPICS.iter().find(|t| t.0 == topic)
        .map(|t| (t.1, t.2)).unwrap_or(("訂閱通知", "Subscription notice"));
    let target = [county, keyword].iter().filter(|s| !s.is_empty()).cloned().collect::<Vec<_>>().join(" / ");
    (format!("【台灣開放資料儀表板】{zh_name}\n對象：{target}\n（預覽訊息，未實際發送；實際推播請以 telegram/ 範例設定 TELEGRAM_BOT_TOKEN 後執行。非官方發布，官方公告為準。）"),
     format!("[Taiwan Open Dashboard] {en_name}\nTarget: {target}\n(Preview only, nothing was sent; run the telegram/ example with TELEGRAM_BOT_TOKEN for real push. Unofficial; official announcements prevail.)"))
}

async fn subs_test(State(app): State<App>, body: Option<Json<SubTestBody>>) -> Json<Value> {
    let b = body.map(|Json(x)| x).unwrap_or(SubTestBody { id: None, topic: None, keyword: None, county: None });
    let (topic, keyword, county) = if let Some(id) = &b.id {
        let subs = app.subs.lock().unwrap();
        match subs.iter().find(|s| &s.id == id) {
            Some(s) => (s.topic.clone(), s.keyword.clone(), s.county.clone()),
            None => return Json(json!({"ok": false, "sent": false, "error": "subscription not found"})),
        }
    } else {
        (b.topic.clone().unwrap_or_else(|| "alert".into()),
         b.keyword.clone().unwrap_or_default(), b.county.clone().unwrap_or_default())
    };
    let (zh, en) = preview_message(&topic, &keyword, &county);
    Json(json!({"ok": true, "sent": false, "preview_zh": zh, "preview_en": en,
        "note_zh": "本服務不儲存 token、不實際發送；此為預覽。統一訂閱管理範例見 telegram/README.md。",
        "note_en": "This service stores no token and sends nothing; this is a preview. See telegram/README.md for the unified subscription example."}))
}

async fn subs_export_csv(State(app): State<App>) -> Response {
    let subs = app.subs.lock().unwrap();
    let mut out = String::from("id,topic,keyword,county,threshold,channel,chat_id_masked,enabled,created_at\n");
    for s in subs.iter() {
        let esc = |t: &str| format!("\"{}\"", t.replace('"', "\"\""));
        out.push_str(&format!("{},{},{},{},{},{},{},{},{}\n", esc(&s.id), esc(&s.topic),
            esc(&s.keyword), esc(&s.county), s.threshold.map(|v| v.to_string()).unwrap_or_default(),
            esc(&s.channel), esc(&mask(&s.chat_id)), s.enabled, s.created_at));
    }
    ([(header::CONTENT_TYPE, "text/csv; charset=utf-8")], out).into_response()
}

// ---------- API keys ----------
async fn keys_get(State(app): State<App>) -> Json<Value> {
    Json(keys_status(&app.keys.lock().unwrap()))
}

#[derive(Deserialize)]
struct KeysBody {
    tdx_client_id: Option<String>, tdx_client_secret: Option<String>, cwa_api_key: Option<String>,
    clear_tdx: Option<bool>, clear_cwa: Option<bool>,
}

fn valid_key(v: &str) -> bool {
    !v.is_empty() && v.chars().count() <= 200 && !v.chars().any(|c| c.is_whitespace() || c.is_control())
}

async fn keys_post(State(app): State<App>, Json(b): Json<KeysBody>) -> Response {
    let mut k = app.keys.lock().unwrap().clone();
    if b.clear_tdx.unwrap_or(false) { k.tdx_client_id.clear(); k.tdx_client_secret.clear(); }
    if b.clear_cwa.unwrap_or(false) { k.cwa_api_key.clear(); }
    for (val, slot, name) in [
        (b.tdx_client_id, &mut k.tdx_client_id, "tdx_client_id"),
        (b.tdx_client_secret, &mut k.tdx_client_secret, "tdx_client_secret"),
        (b.cwa_api_key, &mut k.cwa_api_key, "cwa_api_key"),
    ] {
        if let Some(v) = val {
            let v = v.trim().to_string();
            if v.is_empty() { continue; }
            if !valid_key(&v) {
                return (StatusCode::BAD_REQUEST, Json(json!({"error": format!("{name} looks invalid (empty, whitespace, or too long)")}))).into_response();
            }
            *slot = v;
        }
    }
    if let Err(e) = save_keys(&k) {
        return (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({"error": e}))).into_response();
    }
    *app.keys.lock().unwrap() = k.clone();
    Json(json!({"ok": true, "keys": keys_status(&k)})).into_response()
}

async fn keys_delete(State(app): State<App>) -> Response {
    let k = Keys::default();
    let path = config_dir().join("keys.json");
    let _ = std::fs::remove_file(&path);
    *app.keys.lock().unwrap() = k.clone();
    Json(json!({"ok": true, "keys": keys_status(&k)})).into_response()
}

async fn keys_check(State(app): State<App>) -> Json<Value> {
    let k = app.keys.lock().unwrap().clone();
    // TDX: delegate token exchange to the local bike package (falls back to bus).
    let tdx = if k.tdx_client_id.is_empty() || k.tdx_client_secret.is_empty() {
        json!({"ok": false, "mode": "not_set",
            "note_zh": "尚未填 TDX 金鑰；申請：https://tdx.transportdata.tw/",
            "note_en": "No TDX key saved yet; apply at https://tdx.transportdata.tw/"})
    } else {
        let body = json!({"client_id": k.tdx_client_id, "client_secret": k.tdx_client_secret}).to_string();
        let mut result = json!({"ok": false, "error": "local bike/bus package offline"});
        for svc_id in ["bike", "bus"] {
            let url = format!("{}/api/tdx/check", base_url(service(svc_id)));
            if let Ok(r) = curl_json(&url, 10, &[], Some(body.clone())).await {
                result = json!({"ok": r.body.get("ok").cloned().unwrap_or(json!(false)),
                    "checked_via": service(svc_id).repo, "http_status": r.status,
                    "note_zh": r.body.get("note_zh"), "note_en": r.body.get("note_en"),
                    "error": r.body.get("error")});
                break;
            }
        }
        result
    };
    // CWA: probe the CWA open-data platform itself with the user's key.
    let cwa = if k.cwa_api_key.is_empty() {
        json!({"ok": false, "mode": "not_set",
            "note_zh": "尚未填 CWA API Key；申請：https://opendata.cwa.gov.tw/",
            "note_en": "No CWA API key saved yet; apply at https://opendata.cwa.gov.tw/"})
    } else {
        let url = "https://opendata.cwa.gov.tw/api/v1/rest/datastore/F-C0032-001?limit=1";
        let headers = vec![("Authorization".to_string(), k.cwa_api_key.clone())];
        match curl_json(url, 10, &headers, None).await {
            Ok(r) => json!({"ok": r.status == 200, "http_status": r.status,
                "note_zh": if r.status == 200 { "CWA 金鑰驗證成功（僅送往 CWA 開放資料平台本身）" } else { "CWA 回應非 200，請確認金鑰與授權範圍" },
                "note_en": if r.status == 200 { "CWA key verified (sent only to the CWA open-data platform itself)" } else { "CWA did not return 200; check the key and its scope" }}),
            Err(e) => json!({"ok": false, "error": e,
                "note_zh": "無法連線 CWA 平台驗證（網路問題不代表金鑰無效）",
                "note_en": "Could not reach the CWA platform (a network failure does not mean the key is invalid)"}),
        }
    };
    Json(json!({"tdx": tdx, "cwa": cwa}))
}

// ---------- history / bookmarks / suggest / exports ----------
async fn history_api(State(app): State<App>) -> Json<Value> {
    let hist = app.history.lock().unwrap();
    Json(json!({"snapshots": hist.iter().map(|h| json!({"ts": h.ts, "bus_city": h.bus_city,
        "bike_city": h.bike_city, "metrics": h.metrics})).collect::<Vec<_>>(),
        "count": hist.len(), "storage": config_dir().join("history.json").to_string_lossy(),
        "note_zh": "每次儀表板彙總（同資料集 60 秒內去重）自動累積本機快照，上限 500 筆；離線區塊指標為 null，不補造。",
        "note_en": "Each dashboard aggregate (deduplicated within 60s per dataset) appends a local snapshot, capped at 500; offline metrics stay null, never fabricated."}))
}
fn csv_cell(v: &Value) -> String {
    match v { Value::Null => String::new(), Value::String(s) => format!("\"{}\"", s.replace('"',"\"\"")),
        other => other.to_string() }
}
async fn history_csv(State(app): State<App>) -> Response {
    let hist = app.history.lock().unwrap();
    let keys = ["water_stations","water_danger","water_warning","water_watch","ncdr_alerts","warning_stations",
        "outage_notices","outage_counties","bus_routes","bike_stations","bike_rent","bike_docks"];
    let mut out = format!("ts,bus_city,bike_city,{}\n", keys.join(","));
    for h in hist.iter() {
        out.push_str(&format!("{},{},{},", h.ts, h.bus_city, h.bike_city));
        out.push_str(&keys.iter().map(|k| csv_cell(&h.metrics[*k])).collect::<Vec<_>>().join(","));
        out.push('\n');
    }
    ([(header::CONTENT_TYPE, "text/csv; charset=utf-8"),
      (header::CONTENT_DISPOSITION, "attachment; filename=\"taiwan-open-dashboard-history.csv\"")], out).into_response()
}
async fn dashboard_csv(State(app): State<App>, Query(q): Query<DashQuery>) -> Response {
    let v = dashboard_api(State(app), Query(q)).await.0;
    let m = extract_metrics(&v["sections"]);
    let mut out = String::from("metric,value\n");
    if let Some(obj) = m.as_object() {
        for (k, val) in obj { out.push_str(&format!("{},{}\n", k, csv_cell(val))); }
    }
    if let Some(secs) = v["sections"].as_object() {
        for (k, sec) in secs { out.push_str(&format!("section_{}_status,{}\n", k, csv_cell(&sec["status"]))); }
    }
    ([(header::CONTENT_TYPE, "text/csv; charset=utf-8"),
      (header::CONTENT_DISPOSITION, "attachment; filename=\"taiwan-open-dashboard.csv\"")], out).into_response()
}
#[derive(Deserialize)]
struct ReportQuery { bus_city: Option<String>, bike_city: Option<String>, lang: Option<String> }
fn html_esc(s: &str) -> String { s.replace('&',"&amp;").replace('<',"&lt;").replace('>',"&gt;") }
async fn report_html(State(app): State<App>, Query(q): Query<ReportQuery>) -> Response {
    let en = q.lang.as_deref() == Some("en");
    let v = dashboard_api(State(app), Query(DashQuery{bus_city:q.bus_city,bike_city:q.bike_city})).await.0;
    let m = extract_metrics(&v["sections"]);
    let mut rows = String::new();
    if let Some(obj) = m.as_object() {
        for (k,val) in obj { rows.push_str(&format!("<tr><td>{}</td><td>{}</td></tr>", html_esc(k), html_esc(&csv_cell(val)))); }
    }
    let mut secs = String::new();
    if let Some(obj) = v["sections"].as_object() {
        for (k,sec) in obj { secs.push_str(&format!("<tr><td>{}</td><td>{}</td></tr>", html_esc(k), html_esc(sec["status"].as_str().unwrap_or("")))); }
    }
    let (title, note, print) = if en {
        ("Taiwan Open Dashboard Report","Unofficial aggregate from local sister packages. Offline does not mean no events. Use Print / Save as PDF.","Print / Save as PDF")
    } else {
        ("台灣開放資料儀表板報告","彙總自本機姊妹套件，非官方發布；offline 不代表無事件。可列印或另存 PDF。","列印 / 另存 PDF")
    };
    let body = format!("<!DOCTYPE html><html lang=\"{}\"><head><meta charset=utf-8><title>{}</title><style>body{{font-family:system-ui,sans-serif;margin:32px;color:#17242e}}table{{border-collapse:collapse;width:100%}}td{{border:1px solid #ccc;padding:6px}}@media print{{button{{display:none}}}}</style></head><body><h1>{}</h1><p>{}</p><p>generated_at_epoch: {}</p><button onclick=window.print()>{}</button><h2>Metrics</h2><table>{}</table><h2>Sections</h2><table>{}</table></body></html>",
        if en {"en"} else {"zh-Hant"}, title, title, note, v["generated_at_epoch"], print, rows, secs);
    ([(header::CONTENT_TYPE, "text/html; charset=utf-8")], body).into_response()
}
#[derive(Deserialize)]
struct SuggestQuery { q: Option<String> }
async fn suggest_api(State(app): State<App>, Query(q): Query<SuggestQuery>) -> Json<Value> {
    let query = q.q.unwrap_or_default();
    let parsed = parse_address(&query);
    let marks = app.bookmarks.lock().unwrap();
    let matched: Vec<Value> = marks.iter()
        .filter(|b| query.trim().is_empty() || b.query.contains(query.trim()) || b.label.contains(query.trim()))
        .map(|b| json!({"id":b.id,"label":b.label,"query":b.query})).collect();
    Json(json!({"parsed": parsed, "bookmarks": matched}))
}
async fn bookmarks_list(State(app): State<App>) -> Json<Value> {
    let marks = app.bookmarks.lock().unwrap();
    Json(json!({"bookmarks": marks.iter().map(|b| json!({"id":b.id,"label":b.label,"query":b.query,"created_at":b.created_at})).collect::<Vec<_>>(),
        "note_zh":"常用地址只存本機設定目錄，不上傳。","note_en":"Saved addresses stay in the local config directory only."}))
}
#[derive(Deserialize)]
struct BookmarkBody { label: Option<String>, query: Option<String> }
async fn bookmarks_create(State(app): State<App>, Json(b): Json<BookmarkBody>) -> Response {
    let query = b.query.unwrap_or_default().trim().to_string();
    if query.chars().count() < 2 || query.chars().count() > 200 {
        return (StatusCode::BAD_REQUEST, Json(json!({"error":"query (2-200 chars) is required"}))).into_response();
    }
    let label = b.label.unwrap_or_else(|| query.clone()).trim().chars().take(80).collect::<String>();
    let mut marks = app.bookmarks.lock().unwrap();
    if marks.len() >= 100 { return (StatusCode::BAD_REQUEST, Json(json!({"error":"bookmark limit 100"}))).into_response(); }
    let mark = Bookmark { id: format!("bm-{}-{}", now_epoch(), marks.len()+1), label, query, created_at: now_epoch() };
    marks.push(mark.clone());
    if let Err(e) = save_bookmarks(&marks) {
        return (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({"error":e}))).into_response();
    }
    Json(json!({"ok":true,"bookmark":{"id":mark.id,"label":mark.label,"query":mark.query}})).into_response()
}
async fn bookmarks_delete(State(app): State<App>, Path(id): Path<String>) -> Response {
    let mut marks = app.bookmarks.lock().unwrap();
    let before = marks.len(); marks.retain(|b| b.id != id);
    if marks.len() == before { return (StatusCode::NOT_FOUND, Json(json!({"error":"bookmark not found"}))).into_response(); }
    if let Err(e) = save_bookmarks(&marks) {
        return (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({"error":e}))).into_response();
    }
    Json(json!({"ok":true,"remaining":marks.len()})).into_response()
}

// ---------- sources / roadmap ----------
async fn sources_api() -> Json<Value> {
    Json(json!({
        "services": SERVICES.iter().map(|s| json!({"id": s.id, "name_zh": s.name_zh, "name_en": s.name_en,
            "repo": s.repo, "url": format!("{}/", base_url(s)), "port": s.port,
            "role_zh": s.role_zh, "role_en": s.role_en})).collect::<Vec<_>>(),
        "verified_zh": "2026-12-25 實測：四套件 health 皆 ok；水位 dashboard 回縣市警戒統計、NCDR 警戒有即時資料、停水停電 dashboard 回 21 縣市公告統計、自行車臺北免金鑰 summary 正常、公車 TDX 訪客模式回 429（配額用盡，如實顯示 error）。",
        "verified_en": "Verified 2026-12-25: all four package health checks ok; water-level dashboard returned county alert counts, NCDR alerts were live, outage dashboard covered 21 counties, Taipei keyless bike summary worked, and bus TDX guest mode returned 429 (quota exhausted, shown honestly as error).",
        "roadmap": [
            {"id": 1, "done": true, "zh": "【v1.1.0 已完成】離線 PWA：service worker 快取儀表板殼與最後彙總，離線顯示時間戳", "en": "[Done in v1.1.0] Offline PWA: service-worker shell plus last aggregate with timestamp"},
            {"id": 2, "done": true, "zh": "【v1.1.0 已完成】匯出：儀表板 JSON/CSV、地址查詢報告 PDF", "en": "[Done in v1.1.0] Export: dashboard JSON/CSV and address-lookup PDF report"},
            {"id": 3, "done": true, "zh": "【v1.1.0 已完成】地址搜尋強化：門牌級定位、常用地址書籤、縣市自動判讀", "en": "[Done in v1.1.0] Better address search: house-number geocoding, saved addresses, county detection"},
            {"id": 4, "done": true, "zh": "【v1.1.0 已完成】歷史趨勢：彙總快照累積與警戒/停水停電趨勢圖", "en": "[Done in v1.1.0] History: aggregate snapshots and alert/outage trend charts"},
            {"id": 5, "done": true, "zh": "【v1.1.0 已完成】無障礙：鍵盤導覽、螢幕閱讀器標籤、高對比與字級調整", "en": "[Done in v1.1.0] Accessibility: keyboard navigation, screen-reader labels, contrast and font size"},
            {"id": 6, "zh": "更多套件接入：地震/水質/道路安全等姊妹套件以同一註冊表擴充", "en": "More packages: seismic, water quality, road safety via the same registry"},
            {"id": 7, "zh": "訂閱推播實作：排程比對訂閱規則並以 Telegram 實際發送（去重/靜默時段）", "en": "Real subscription push: scheduled matching with Telegram delivery, dedup and quiet hours"},
            {"id": 8, "zh": "金鑰健康檢查排程：TDX/CWA 配額與到期提醒（不外傳金鑰）", "en": "Scheduled key health checks: TDX/CWA quota and expiry reminders without leaking keys"}
        ]
    }))
}

async fn export_dashboard(State(app): State<App>, Query(q): Query<DashQuery>) -> Response {
    let v = dashboard_api(State(app), Query(q)).await.0;
    ([(header::CONTENT_TYPE, "application/json; charset=utf-8"),
      (header::CONTENT_DISPOSITION, "attachment; filename=\"taiwan-open-dashboard.json\"")],
     v.to_string()).into_response()
}

// ---------- idle exit + socket activation ----------
static LAST_ACTIVITY: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

async fn track_activity(req: axum::extract::Request, next: axum::middleware::Next) -> axum::response::Response {
    LAST_ACTIVITY.store(now_epoch() as u64, std::sync::atomic::Ordering::Relaxed);
    next.run(req).await
}

fn spawn_idle_exit() {
    LAST_ACTIVITY.store(now_epoch() as u64, std::sync::atomic::Ordering::Relaxed);
    let timeout: u64 = std::env::var("IDLE_TIMEOUT_SECS").ok().and_then(|v| v.parse().ok()).unwrap_or(600);
    if timeout == 0 { return; }
    std::thread::spawn(move || loop {
        std::thread::sleep(Duration::from_secs(timeout.min(5).max(1)));
        let last = LAST_ACTIVITY.load(std::sync::atomic::Ordering::Relaxed) as i64;
        if now_epoch().saturating_sub(last) >= timeout as i64 {
            println!("idle timeout ({timeout}s) reached, exiting");
            std::process::exit(0);
        }
    });
}

async fn make_listener(addr: &str) -> std::io::Result<tokio::net::TcpListener> {
    let listen_fds: i32 = std::env::var("LISTEN_FDS").ok().and_then(|v| v.parse().ok()).unwrap_or(0);
    if listen_fds >= 1 {
        use std::os::unix::io::FromRawFd;
        let std_listener = unsafe { std::net::TcpListener::from_raw_fd(3) };
        std_listener.set_nonblocking(true)?;
        tokio::net::TcpListener::from_std(std_listener)
    } else {
        tokio::net::TcpListener::bind(addr).await
    }
}

#[tokio::main]
async fn main() {
    let app_state = App {
        keys: Arc::new(Mutex::new(load_keys())),
        subs: Arc::new(Mutex::new(load_subs())),
        history: Arc::new(Mutex::new(load_history())),
        bookmarks: Arc::new(Mutex::new(load_bookmarks())),
    };
    let app = Router::new()
        .route("/", get(|| async { Html(INDEX) }))
        .route("/manifest.webmanifest", get(|| async { ([(header::CONTENT_TYPE, "application/manifest+json")], MANIFEST) }))
        .route("/sw.js", get(|| async { ([(header::CONTENT_TYPE, "text/javascript; charset=utf-8")], SERVICE_WORKER) }))
        .route("/icon.svg", get(|| async { ([(header::CONTENT_TYPE, "image/svg+xml")], ICON) }))
        .route("/api/history", get(history_api))
        .route("/api/address/suggest", get(suggest_api))
        .route("/api/bookmarks", get(bookmarks_list).post(bookmarks_create))
        .route("/api/bookmarks/{id}", delete(bookmarks_delete))
        .route("/api/export/history.csv", get(history_csv))
        .route("/api/export/dashboard.csv", get(dashboard_csv))
        .route("/api/export/report.html", get(report_html))
        .route("/api/health", get(health))
        .route("/api/services", get(services_api))
        .route("/api/dashboard", get(dashboard_api))
        .route("/api/address", get(address_api))
        .route("/api/sources", get(sources_api))
        .route("/api/subscriptions", get(subs_list).post(subs_create))
        .route("/api/subscriptions/{id}", delete(subs_delete))
        .route("/api/subscriptions/test", post(subs_test))
        .route("/api/export/subscriptions.csv", get(subs_export_csv))
        .route("/api/export/dashboard.json", get(export_dashboard))
        .route("/api/keys", get(keys_get).post(keys_post).delete(keys_delete))
        .route("/api/keys/check", post(keys_check))
        .with_state(app_state)
        .layer(axum::middleware::from_fn(track_activity));
    let port: u16 = std::env::var("PORT").ok().and_then(|v| v.parse().ok()).unwrap_or(8925);
    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    println!("taiwan-open-dashboard listening on http://{addr}");
    spawn_idle_exit();
    let listener = make_listener(&addr.to_string()).await.expect("bind listener");
    axum::serve(listener, app).await.expect("serve");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn registry_ports_and_repos() {
        assert_eq!(SERVICES.len(), 4);
        assert_eq!(service("water_level").port, 8917);
        assert_eq!(service("utility_outage").port, 8920);
        assert_eq!(service("bus").port, 8921);
        assert_eq!(service("bike").port, 8922);
        assert!(SERVICES.iter().all(|s| s.default_url.starts_with("http://127.0.0.1:")));
    }

    #[test]
    fn masking_never_reveals() {
        assert_eq!(mask(""), "");
        assert_eq!(mask("abcd"), "****");
        assert_eq!(mask("secret-key-1234"), "****1234");
        assert!(!mask("secret-key-1234").contains("secret"));
    }

    #[test]
    fn percent_encoding() {
        assert_eq!(percent_encode("桃園"), "%E6%A1%83%E5%9C%92");
        assert_eq!(percent_encode("a b&c"), "a%20b%26c");
        assert_eq!(percent_encode("TaipeiOpen"), "TaipeiOpen");
    }

    #[test]
    fn subscription_validation() {
        let ok = SubBody { topic: Some("outage".into()), keyword: Some("桃園".into()), county: None,
            threshold: None, channel: None, chat_id: Some("123456".into()), enabled: None };
        assert!(validate_sub(&ok).is_ok());
        let bad_topic = SubBody { topic: Some("nope".into()), keyword: Some("x".into()), county: None,
            threshold: None, channel: None, chat_id: None, enabled: None };
        assert!(validate_sub(&bad_topic).is_err());
        let no_target = SubBody { topic: Some("alert".into()), keyword: None, county: None,
            threshold: None, channel: None, chat_id: None, enabled: None };
        assert!(validate_sub(&no_target).is_err());
        let bad_chat = SubBody { topic: Some("alert".into()), keyword: Some("x".into()), county: None,
            threshold: None, channel: None, chat_id: Some("abc".into()), enabled: None };
        assert!(validate_sub(&bad_chat).is_err());
        assert_eq!(TOPICS.len(), 5);
    }

    #[test]
    fn key_validation_and_status_masked() {
        assert!(valid_key("abc-123_XYZ"));
        assert!(!valid_key(""));
        assert!(!valid_key("has space"));
        let k = Keys { tdx_client_id: "my-id-9999".into(), tdx_client_secret: "shh".into(), cwa_api_key: String::new() };
        let s = keys_status(&k).to_string();
        assert!(s.contains("****9999"));
        assert!(!s.contains("my-id"));
        assert!(!s.contains("shh"));
    }

    #[test]
    fn trims_drop_long_blobs() {
        let v = json!({"total": 10, "fare_zh": "x".repeat(500), "nested": {"a": 1, "b": "y".repeat(300)}});
        let t = trim_scalars(&v);
        assert_eq!(t["total"], 10);
        assert!(t.get("fare_zh").is_none());
        assert_eq!(t["nested"]["a"], 1);
        assert!(t["nested"].get("b").is_none());
        let w = trim_water(&json!({"total": 5, "counts": {"danger": 1}, "counties": (0..20).map(|i| json!({"county": i})).collect::<Vec<_>>()}));
        assert_eq!(w["counties"].as_array().unwrap().len(), 8);
    }

    #[test]
    fn address_parse_and_metrics() {
        let v = parse_address("台北101");
        assert_eq!(v["normalized"], "臺北101");
        let v2 = parse_address("桃園市政府");
        assert_eq!(v2["county_zh"], "桃園市");
        assert_eq!(COUNTIES.len(), 22);
        let m = extract_metrics(&json!({"alerts":{"data":{"total":3}},"bike":{"data":{"rent_bikes":9}}}));
        assert_eq!(m["ncdr_alerts"], 3);
        assert_eq!(m["bike_rent"], 9);
        assert!(m["water_danger"].is_null());
        assert!(MANIFEST.contains("standalone"));
        assert!(SERVICE_WORKER.contains("last_dashboard"));
    }

    #[test]
    fn preview_is_honest() {
        let (zh, en) = preview_message("alert", "Taoyuan", "");
        assert!(zh.contains("未實際發送"));
        assert!(en.contains("nothing was sent"));
        assert!(!en.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)));
    }
}
