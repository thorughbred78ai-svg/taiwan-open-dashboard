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
| `seismic` | taiwan-seismic-design | `http://127.0.0.1:8898` | `SEISMIC_URL` |
| `water_quality` | taiwan-water-quality（health 在 `/health`） | `http://127.0.0.1:8903` | `WATER_QUALITY_URL` |
| `road_safety` | taiwan-road-safety | `http://127.0.0.1:8914` | `ROAD_SAFETY_URL` |

區塊物件 / Section object：`{service,status:"ok|offline|error",http_status,latency_ms,url,data,error?}`

## 端點 / Endpoints

| 方法 Method | 路徑 Path | 說明 Description | 輸入 Input | 輸出 Output |
|---|---|---|---|---|
| GET | `/` | 雙語儀表板 Bilingual dashboard | - | HTML |
| GET | `/api/health` | 健康檢查 | - | `{ok,service,version,port}` |
| GET | `/api/services` | 七套件註冊表＋即時 health 探測 | - | `{services[],online,total,note_*}` |
| GET | `/api/dashboard` | 跨套件彙總（水位/警戒/NCDR/停水停電/公車/自行車/地震/水質/道安/CWA 氣象） | `bus_city,bike_city,weather_county=桃園市` | `{generated_at_epoch,sections{water_level,alerts,warnings,utility_outage,bus,bike,seismic,water_quality,road_safety,weather},disclaimer_*}`；weather 無金鑰 `status:"not_set"` |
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
| GET | `/api/keys/health` | 排程金鑰健康檢查最後狀態 | - | `{last_check,note_*}` |
| GET | `/api/push/status` | 排程訂閱推播狀態（最後報告/靜默時段） | - | `{last_run_epoch,last_report,quiet_hours,note_*}` |

## 訂閱主題 / Subscription topics

`water_level`（水位警戒）、`alert`（NCDR 防災警戒）、`outage`（停水/停電）、
`bus`（公車）、`bike`（自行車站低於門檻）。規則存
`~/.config/taiwan-open-dashboard/subscriptions.json`（`DASHBOARD_CONFIG_DIR` 可覆寫）；
網頁服務不儲存 Telegram token；實際推播由 `push-subscriptions` 子命令（systemd timer 每 15 分鐘喚醒、跑完即退）以環境變數 token 執行：白名單 `TELEGRAM_ALLOWED_CHAT_IDS`、去重狀態本機 `push-state.json`、靜默時段 `DASHBOARD_QUIET_HOURS`（預設 `22:00-07:00`）。未設定 token 時回報未啟用、不發送。

## 金鑰處理 / Key handling

- TDX Client Id/Secret、CWA API Key 由使用者自填，存
  `~/.config/taiwan-open-dashboard/keys.json`（目錄 700、檔案 600），
  不入 repo、不上傳；API 永不回傳明文，只回遮罩（末 4 碼）。
- 查詢 TDX 資料集（`bus_city`/`bike_city` 非 `*Open`）時，TDX 金鑰經
  `X-TDX-Client-Id`/`X-TDX-Client-Secret` 標頭轉交本機公車/自行車套件；
  標頭經 curl 設定檔 stdin 傳入，不出現在命令列。
- CWA 金鑰僅送往 `opendata.cwa.gov.tw` 本身（驗證、氣象圖層 F-C0032-001、排程健康檢查）；無金鑰時氣象區塊 `not_set`。
- 排程子命令：`check-keys [--dry-run]`（timer 每 6 小時，異常才通知去重）、`push-subscriptions [--dry-run] [--ignore-quiet-hours]`（timer 每 15 分鐘）；systemd 範例與 `telegram.env.example` 在 `systemd/`，實際 env 檔放 `~/.config/taiwan-open-dashboard/telegram.env`（600，不入 repo）。
- 申請金鑰：TDX <https://tdx.transportdata.tw/>、CWA <https://opendata.cwa.gov.tw/>。

## v1.1.0

- `GET /manifest.webmanifest`, `GET /sw.js`, `GET /icon.svg` — PWA offline shell.
- `GET /api/history` — local aggregate snapshots (cap 500); `GET /api/export/history.csv`.
- `GET /api/export/dashboard.csv`, `GET /api/export/report.html?lang=zh|en` — printable report (save as PDF).
- `GET /api/address/suggest?q=` — normalization, county detection, suggestions.
- `GET/POST /api/bookmarks`, `DELETE /api/bookmarks/{id}` — saved addresses, local only.

## v1.2.0

- Registry expanded to 7 packages (seismic 8898, water-quality 8903 via `/health`, road-safety 8914); dashboard sections `seismic`, `water_quality`, `road_safety`, `weather` (CWA F-C0032-001, `weather_county` param, honest `not_set` without a user key).
- `GET /api/keys/health`, `GET /api/push/status`; CLI subcommands `check-keys` and `push-subscriptions` (timer-woken, run-and-exit, whitelist/dedup/quiet hours; disabled without `TELEGRAM_BOT_TOKEN`).

## 日夜主題／六語／本機 AI（批次 B）/ Theme, six languages, local AI

- Primer+Linear 日間／夜間切換（hh-theme-v1，附加 CSS/JS，不改原操作；地圖圖磚/canvas/狀態色維持原色，深色非全頁）。
- 六語 UI（繁中/English/日本語/한국어/Français/Deutsch，`?lang=ja|ko|fr|de`）：部分翻譯，僅主要文案，未譯處維持繁中/英文並於 UI 標示。
- 本機 AI：摘要/分類/問答/異常偵測/報告草稿，Ollama qwen 優先、信心<0.80或複雜才升級雲端（機密永不升級、無雲端金鑰 cannot_judge、高風險人工確認、負載與 90°C 溫度降載/延後、啟停閘門）。詳見 [docs/AI.md](docs/AI.md)。
- 證據：`GET /api/evidence`，未記錄逐筆來源為 cannot_judge，不代表安全。
- 離線行為見上方離線小節；主題/六語/AI 卡為本機附加資源，AI 推論需本機 Ollama，雲端升級需操作者自備金鑰（mode 600，勿入 repo）。
- 截圖缺口：`docs/screenshot.png` 為改版前畫面（未含日夜切換與 AI 卡），待實機重拍，未偽造新圖。
