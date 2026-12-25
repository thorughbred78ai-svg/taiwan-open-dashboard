# 台灣開放資料跨套件儀表板（taiwan-open-dashboard）

[繁體中文](#繁體中文) | [English](#english)

## 繁體中文

[![License: MIT](https://img.shields.io/badge/License-MIT-yellow.svg)](LICENSE) [![Release](https://img.shields.io/github/v/release/thorughbred78ai-svg/taiwan-open-dashboard)](https://github.com/thorughbred78ai-svg/taiwan-open-dashboard/releases) [![Rust](https://img.shields.io/badge/Rust-axum-orange?logo=rust&logoColor=white)](https://www.rust-lang.org/) [![Taiwan Open Data](https://img.shields.io/badge/Taiwan-Open%20Data-1e8449)](https://github.com/thorughbred78ai-svg/taiwan-open-dashboard)

![主畫面截圖 Screenshot](docs/screenshot.png)

**一行啟動 / Quick start：** `git clone https://github.com/thorughbred78ai-svg/taiwan-open-dashboard.git && cd taiwan-open-dashboard && cargo run --release`，然後開啟 <http://127.0.0.1:8925>。預編譯 binary（Linux x86_64）見 [Releases](https://github.com/thorughbred78ai-svg/taiwan-open-dashboard/releases)。

創作者：HHHuang。授權：MIT（見 LICENSE）。無 header logo、無內建金鑰、無個人資料。

> **非官方發布。** 本儀表板彙總本機姊妹套件，offline/error 區塊不代表無事件；防災、停水停電、公車與自行車資訊以主管機關/營運單位公告為準，緊急狀況撥打 119。程式/AI 輸出須經專業判斷，不得作為行政處分之唯一依據。

Rust axum 單一服務（綁 `127.0.0.1:8925`、前端內嵌、mimalloc、systemd socket activation＋600 秒閒置退出），把已部署的台灣開放資料套件彙總成一個儀表板：水位警戒、NCDR 防災警戒、停水/停電、公車、公共自行車；地址一鍵同時查詢四套件；統一 Telegram 訂閱管理範例；TDX/CWA API 金鑰由使用者自填、只存本機不入 repo。本服務不自行抓上游開放資料、不假造數字：套件未啟動誠實顯示 offline，上游錯誤（如 TDX 訪客配額 429）誠實顯示 error 與原因。

## 彙總對象（2026-12-25 實測）

| 套件 | 本機位址 | 彙總內容 | 實測 |
|---|---|---|---|
| [taiwan-water-level-alert](https://github.com/thorughbred78ai-svg/taiwan-water-level-alert) | `127.0.0.1:8917` | 水位測站/警戒等級統計、警戒測站、NCDR 即時警戒 | health ok；dashboard 回縣市警戒統計；NCDR 有即時警戒 |
| [taiwan-utility-outage](https://github.com/thorughbred78ai-svg/taiwan-utility-outage) | `127.0.0.1:8920` | 停水/降壓/計畫性停電公告統計、地址比對 | health ok；dashboard 涵蓋 21 縣市 |
| [taiwan-bus-info](https://github.com/thorughbred78ai-svg/taiwan-bus-info) | `127.0.0.1:8921` | 公車路線/站牌/ETA 彙總、地址定位＋鄰近站牌 | health ok；TDX 訪客模式回 429（配額用盡，如實顯示）；臺北/新北/桃園開放資料免金鑰 |
| [taiwan-bike-info](https://github.com/thorughbred78ai-svg/taiwan-bike-info) | `127.0.0.1:8922` | 公共自行車站點/可借/可還、地址查鄰近站 | health ok；臺北免金鑰 summary 正常（營運站點約 1,818） |

各套件位址可用環境變數覆寫：`WATER_LEVEL_URL`、`UTILITY_OUTAGE_URL`、`BUS_INFO_URL`、`BIKE_INFO_URL`。姊妹套件未啟動時該區塊顯示 offline 並附開啟連結，不把離線講成無事件。

## 功能

- **跨套件儀表板**：水位（測站總數、新鮮度、危險/警戒/注意/無法判讀、縣市排行）、NCDR 警戒清單、警戒測站、停水停電（公告數、影響縣市、停水/停電拆分、縣市排行）、公車與自行車彙總（資料集可切換臺北/新北/桃園免金鑰或 TDX 縣市）；每區塊標示狀態、延遲與套件連結；儀表板 JSON 匯出。
- **地址一鍵查詢**：輸入地址/地標/關鍵字，並行呼叫四套件——停水停電公告比對、鄰近自行車站（距離/可借/可還）、公車地址定位＋鄰近站牌、水位測站關鍵字；各區塊獨立標示 ok/offline/error。
- **訂閱推播中心（範例）**：統一訂閱規則管理（主題：水位警戒/NCDR 警戒/停水停電/公車/自行車低於門檻；關鍵字/縣市/門檻/chat_id），規則只存本機、chat_id 回傳遮罩、CSV 匯出（遮罩）、訊息預覽。本服務不儲存 Telegram token、不實際發送；實際推播由 [telegram/](telegram/) 範例以環境變數 token 執行（指令查詢＋訂閱管理，附白名單與乾跑測試）。
- **API 金鑰管理**：TDX Client Id/Secret 與 CWA API Key 使用者自填，只存本機 `~/.config/taiwan-open-dashboard/keys.json`（目錄 700、檔案 600），不入 repo、不上傳，API 只回遮罩狀態；一鍵驗證（TDX 經本機公車/自行車套件換 token、CWA 送往 CWA 平台本身）；查詢 TDX 資料集時金鑰自動經標頭轉交本機套件。
- **雙語介面**：繁體中文/English（英文介面無中文殘留；上游中文原文在英文介面誠實標示省略）。

## 限制

- 彙總品質取決於姊妹套件是否啟動與其上游資料；本儀表板不快取、不補造，離線即標示離線。
- 停水停電地址比對為公告範圍文字比對，非門牌級判定；查無不代表無停水停電。
- 公車/自行車 TDX 資料集需使用者自填 TDX 金鑰（訪客配額極低）；免金鑰資料集僅臺北/新北/桃園開放資料（依各套件範圍）。
- 訂閱目前為規則管理＋預覽＋Bot 指令範例；排程比對主動推播尚未實作（後續規劃第 7 項），不宣稱已推播。
- CWA 金鑰目前僅儲存與驗證，尚未串接氣象圖層（後續規劃擴充）。
- 本機服務（127.0.0.1），無帳號與雲端同步；金鑰與訂閱請勿存於共用電腦。

## 後續 8 項規劃

1. 離線 PWA：service worker 快取儀表板殼與最後彙總，離線顯示時間戳。
2. 匯出：儀表板 CSV、地址查詢報告 PDF（JSON 已提供）。
3. 地址搜尋強化：門牌級定位、常用地址書籤、縣市自動判讀。
4. 歷史趨勢：彙總快照累積與警戒/停水停電趨勢圖。
5. 無障礙：鍵盤導覽、螢幕閱讀器標籤、高對比與字級調整。
6. 更多套件接入：地震/水質/道路安全等姊妹套件以同一註冊表擴充；CWA 氣象圖層。
7. 訂閱推播實作：排程比對訂閱規則並以 Telegram 實際發送（去重/靜默時段）。
8. 金鑰健康檢查排程：TDX/CWA 配額與到期提醒（不外傳金鑰）。

## Telegram Bot 範例

[telegram/](telegram/) 附 Python 標準函式庫（零相依）Bot：`/dashboard`、`/address`、`/services`、`/subscriptions`、`/subscribe`、`/preview`。Token 只經環境變數 `TELEGRAM_BOT_TOKEN` 注入、不入 repo，並以 `TELEGRAM_ALLOWED_CHAT_IDS` 白名單限制；附免 token 乾跑測試。詳見 [telegram/README.md](telegram/README.md)。

## 開發

```bash
cargo test            # 7 個單元測試（註冊表、遮罩、編碼、訂閱/金鑰驗證、彙總裁切、預覽）
python3 telegram/test_bot.py   # Telegram 乾跑測試（mock，不連網）
cargo build --release
PORT=8925 IDLE_TIMEOUT_SECS=0 ./target/release/taiwan-open-dashboard
# systemd socket activation 範例見 systemd/
```

文件：[docs/API.md](docs/API.md)、[SKILL.md](SKILL.md)、[mcp/README.md](mcp/README.md)、[examples/](examples/)、[telegram/README.md](telegram/README.md)。

---

## English

[![License: MIT](https://img.shields.io/badge/License-MIT-yellow.svg)](LICENSE) [![Release](https://img.shields.io/github/v/release/thorughbred78ai-svg/taiwan-open-dashboard)](https://github.com/thorughbred78ai-svg/taiwan-open-dashboard/releases) [![Rust](https://img.shields.io/badge/Rust-axum-orange?logo=rust&logoColor=white)](https://www.rust-lang.org/)

![Screenshot](docs/screenshot.png)

**Quick start:** `git clone https://github.com/thorughbred78ai-svg/taiwan-open-dashboard.git && cd taiwan-open-dashboard && cargo run --release`, then open <http://127.0.0.1:8925>. A prebuilt Linux x86_64 binary is on [Releases](https://github.com/thorughbred78ai-svg/taiwan-open-dashboard/releases).

Creator: HHHuang. License: MIT. No header logo, no bundled keys, no personal data.

> **Unofficial.** This dashboard aggregates local sister packages; an offline/error section does not mean there are no events. Disaster, outage, bus and bike information follows official announcements; call 119 in an emergency.

A single Rust axum service (binds `127.0.0.1:8925`, embedded frontend, mimalloc, systemd socket activation with 600-second idle exit) that aggregates deployed Taiwan open-data packages into one dashboard: water-level alerts, NCDR disaster alerts, water/power outages, buses and public bikes; one-click address lookup across all four packages; a unified Telegram subscription example; and user-supplied TDX/CWA API keys stored locally only, never in the repo. It does not fetch upstream open data itself and fabricates nothing: a package that is not running is shown as offline, and upstream errors (such as TDX guest-quota 429) are shown as error with the reason.

### Aggregated packages (verified 2026-12-25)

- **taiwan-water-level-alert** (`127.0.0.1:8917`): station/alert-level counts, alert stations, live NCDR alerts. Health ok; county alert counts and live NCDR alerts returned.
- **taiwan-utility-outage** (`127.0.0.1:8920`): outage notice counts and address matching. Health ok; dashboard covered 21 counties.
- **taiwan-bus-info** (`127.0.0.1:8921`): route/stop/ETA summary, geocoding plus nearby stops. Health ok; TDX guest mode returned 429 (quota exhausted, shown honestly); Taipei/New Taipei/Taoyuan open data are keyless.
- **taiwan-bike-info** (`127.0.0.1:8922`): bike stations, bikes/docks, nearby by address. Health ok; Taipei keyless summary worked (about 1,818 active stations).

Package URLs can be overridden with `WATER_LEVEL_URL`, `UTILITY_OUTAGE_URL`, `BUS_INFO_URL` and `BIKE_INFO_URL`.

### Features and limits

Cross-package dashboard with per-section status, latency and package links, plus JSON export; one-click address lookup calling all four packages in parallel; subscription rule management (water level / NCDR alert / outage / bus / bike-below-threshold) stored locally with masked chat_id, masked CSV export and message preview — this service stores no Telegram token and sends nothing, real push is the [telegram/](telegram/) example driven by an env-var token; TDX/CWA key management stored only in `~/.config/taiwan-open-dashboard/keys.json` (directory 700, file 600), masked status only, one-click verification, and automatic header forwarding to the local bus/bike packages for TDX datasets; bilingual UI with no Chinese residue in English mode (Chinese upstream text is labelled as omitted).

Limits: quality depends on the sister packages running and their upstreams; outage address matching compares notice area text, not house numbers; TDX datasets need a user-supplied TDX key; subscriptions are rule management plus preview and bot commands — scheduled push is roadmap item 7 and is not claimed as done; the CWA key is stored and verified but no weather layer is wired yet; local service only, no accounts or cloud sync.

Roadmap: (1) offline PWA, (2) CSV/PDF export, (3) better address search, (4) history trends, (5) accessibility, (6) more packages and a CWA weather layer, (7) scheduled subscription push, (8) scheduled key health checks.

See [docs/API.md](docs/API.md), [SKILL.md](SKILL.md), [mcp/README.md](mcp/README.md), [examples/](examples/) and [telegram/README.md](telegram/README.md). Run `cargo test` (7 unit tests), `python3 telegram/test_bot.py` and `cargo build --release`; systemd socket-activation examples are in `systemd/`.

## v1.1.0 第二批 / Batch 2

- 離線 PWA：`manifest.webmanifest` + service worker 快取儀表板殼與最後彙總，離線顯示快取時間戳；可加入主畫面。
- 匯出報告：儀表板 JSON/CSV、歷史 CSV、地址查詢 JSON、可列印報告（另存 PDF）。
- 地址搜尋強化：正規化（台→臺）、22 縣市自動判讀、搜尋建議、常用地址書籤（本機儲存）。
- 歷史趨勢：彙總快照自動累積（上限 500 筆）、趨勢圖與表格、CSV 匯出；離線指標為 null 不補造。
- 無障礙大字版：字級三段、高對比、跳到主要內容、焦點框、Alt+1..6 切換分頁、ARIA 標籤。
- Offline PWA (manifest + service worker caching the shell and last aggregate with timestamp), exports (dashboard JSON/CSV, history CSV, address JSON, printable report / save as PDF), better address search (normalization, 22-county detection, suggestions, local bookmarks), history snapshots with trend chart, and accessibility (three font sizes, high contrast, skip link, focus ring, Alt+1..6 tabs, ARIA labels).
