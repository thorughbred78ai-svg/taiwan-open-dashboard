# API 文件 / API Reference — taiwan-open-dashboard

台灣開放資料跨套件儀表板 · Creator: HHHuang · MIT · Base URL: `http://127.0.0.1:8925`

本服務彙總本機姊妹套件 API，不自行抓上游開放資料。任一套件離線/錯誤時，
該區塊回 `status:"offline"|"error"` 與原因，`data:null`，不假造數字。
寫入端點（訂閱、金鑰）僅供本機使用，AI agent 調用前需使用者確認。

This service aggregates local sister-package APIs and does not fetch upstream
open data itself. An offline/error package yields `status:"offline"|"error"`
with a reason and `data:null`; nothing is fabricated. Write endpoints
(subscriptions, keys) are local-only; an AI agent must get user confirmation
before calling them.

## 彙總對象 / Aggregated packages

| id | 套件 Package | 預設位址 Default | 覆寫環境變數 Env override |
|---|---|---|---|
| `water_level` | taiwan-water-level-alert | `http://127.0.0.1:8917` | `WATER_LEVEL_URL` |
| `utility_outage` | taiwan-utility-outage | `http://127.0.0.1:8920` | `UTILITY_OUTAGE_URL` |
| `bus` | taiwan-bus-info | `http://127.0.0.1:8921` | `BUS_INFO_URL` |
| `bike` | taiwan-bike-info | `http://127.0.0.1:8922` | `BIKE_INFO_URL` |

區塊物件 / Section object：`{service,status:"ok|offline|error",http_status,latency_ms,url,data,error?}`

## 端點 / Endpoints

| 方法 Method | 路徑 Path | 說明 Description | 輸入 Input | 輸出 Output |
|---|---|---|---|---|
| GET | `/` | 雙語儀表板 Bilingual dashboard | - | HTML |
| GET | `/api/health` | 健康檢查 | - | `{ok,service,version,port}` |
| GET | `/api/services` | 四套件註冊表＋即時 health 探測 | - | `{services[],online,total,note_*}` |
| GET | `/api/dashboard` | 跨套件彙總（水位/警戒/NCDR/停水停電/公車/自行車） | `bus_city=TaipeiOpen,bike_city=TaipeiOpen` | `{generated_at_epoch,sections{water_level,alerts,warnings,utility_outage,bus,bike},disclaimer_*}` |
| GET | `/api/address` | 地址一鍵查詢（四套件並行） | `q`（必填 ≥2 字）, `bus_city,bike_city,radius=800` | `{query,sections{utility_outage,bike,bus,water_level},note_*}` |
| GET | `/api/sources` | 來源、實測紀錄與後續 8 項規劃 | - | `{services,verified_*,roadmap[8]}` |
| GET | `/api/subscriptions` | 訂閱規則清單（chat_id 遮罩）＋主題 | - | `{subscriptions[],topics[],storage,note_*}` |
| POST | `/api/subscriptions` | **寫入** 新增訂閱規則（本機儲存） | `{topic,keyword?,county?,threshold?,channel:"telegram",chat_id?,enabled?}` | `{ok,subscription}` |
| DELETE | `/api/subscriptions/{id}` | **寫入** 刪除訂閱規則 | - | `{ok,remaining}` |
| POST | `/api/subscriptions/test` | 訂閱訊息預覽（**不實際發送**） | `{id}` 或 `{topic,keyword,county}` | `{ok,sent:false,preview_zh,preview_en}` |
| GET | `/api/export/subscriptions.csv` | 訂閱 CSV（遮罩） | - | `text/csv` |
| GET | `/api/export/dashboard.json` | 儀表板彙總 JSON 匯出 | 同 `/api/dashboard` | JSON 附件 |
| GET | `/api/keys` | 金鑰狀態（**只回遮罩**） | - | `{tdx{client_id_set,client_id_masked,client_secret_set},cwa{api_key_set,api_key_masked},storage,note_*}` |
| POST | `/api/keys` | **寫入** 儲存使用者自填金鑰至本機（600） | `{tdx_client_id?,tdx_client_secret?,cwa_api_key?,clear_tdx?,clear_cwa?}` | `{ok,keys}`（遮罩） |
| DELETE | `/api/keys` | **寫入** 清除全部金鑰 | - | `{ok,keys}` |
| POST | `/api/keys/check` | 驗證金鑰（TDX 經本機公車/自行車套件換 token；CWA 送往 CWA 平台本身） | - | `{tdx{ok,...},cwa{ok,...}}` |

## 訂閱主題 / Subscription topics

`water_level`（水位警戒）、`alert`（NCDR 防災警戒）、`outage`（停水/停電）、
`bus`（公車）、`bike`（自行車站低於門檻）。規則存
`~/.config/taiwan-open-dashboard/subscriptions.json`（`DASHBOARD_CONFIG_DIR` 可覆寫）；
本服務不儲存 Telegram token、不實際發送，實際推播見 `telegram/` 範例。

## 金鑰處理 / Key handling

- TDX Client Id/Secret、CWA API Key 由使用者自填，存
  `~/.config/taiwan-open-dashboard/keys.json`（目錄 700、檔案 600），
  不入 repo、不上傳；API 永不回傳明文，只回遮罩（末 4 碼）。
- 查詢 TDX 資料集（`bus_city`/`bike_city` 非 `*Open`）時，TDX 金鑰經
  `X-TDX-Client-Id`/`X-TDX-Client-Secret` 標頭轉交本機公車/自行車套件；
  標頭經 curl 設定檔 stdin 傳入，不出現在命令列。
- CWA 金鑰僅在使用者按驗證時送往 `opendata.cwa.gov.tw` 本身。
- 申請金鑰：TDX <https://tdx.transportdata.tw/>、CWA <https://opendata.cwa.gov.tw/>。

## v1.1.0

- `GET /manifest.webmanifest`, `GET /sw.js`, `GET /icon.svg` — PWA offline shell.
- `GET /api/history` — local aggregate snapshots (cap 500); `GET /api/export/history.csv`.
- `GET /api/export/dashboard.csv`, `GET /api/export/report.html?lang=zh|en` — printable report (save as PDF).
- `GET /api/address/suggest?q=` — normalization, county detection, suggestions.
- `GET/POST /api/bookmarks`, `DELETE /api/bookmarks/{id}` — saved addresses, local only.
