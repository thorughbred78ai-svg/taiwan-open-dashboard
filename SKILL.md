---
name: taiwan-open-dashboard
description: 台灣開放資料跨套件儀表板（Rust axum, 127.0.0.1:8925）：彙總本機水位警戒(8917)/停水停電(8920)/公車(8921)/公共自行車(8922)/地震(8898)/水質(8903)/道安(8914)與NCDR警戒、CWA氣象圖層（金鑰自填）、地址一鍵查詢、排程Telegram訂閱推播與金鑰健康檢查、TDX/CWA金鑰本機管理（不入repo）。離線誠實標示。Use for a Taiwan open-data dashboard aggregating local water-level, outage, bus, bike, seismic, water-quality and road-safety packages plus CWA weather, one-click address lookup, scheduled Telegram subscription push, key health checks and local API-key management.
---

# 台灣開放資料跨套件儀表板 / Taiwan Open-Data Cross-Package Dashboard

創作者 Creator: HHHuang。授權 License: MIT。非官方；offline/error 區塊不代表無事件，官方公告為準。

## 啟動 / Run

```bash
cargo run --release   # http://127.0.0.1:8925
# 或 systemd socket activation（systemd/ 目錄），閒置 600 秒自動退出
# 彙總對象位址可用 WATER_LEVEL_URL / UTILITY_OUTAGE_URL / BUS_INFO_URL / BIKE_INFO_URL 覆寫
```

## 資料來源（2026-12-25 實測）/ Sources (verified 2026-12-25)

- 本機姊妹套件：taiwan-water-level-alert（8917，水位/警戒/NCDR）、
  taiwan-utility-outage（8920，停水停電）、taiwan-bus-info（8921，公車）、
  taiwan-bike-info（8922，公共自行車）、taiwan-seismic-design（8898，地震）、
  taiwan-water-quality（8903，水質計算，health 在 /health）、
  taiwan-road-safety（8914，道安）。實測七套件 health 皆 ok；CWA 氣象
  F-C0032-001 需使用者自填金鑰，無金鑰誠實顯示 not_set；
  公車 TDX 訪客模式回 429 時如實顯示 error。
- 本服務不自行抓上游開放資料、不假造數字；套件未啟動顯示 offline。
- 訂閱規則與 TDX/CWA 金鑰只存本機 `~/.config/taiwan-open-dashboard/`
  （檔案 600），不入 repo、不上傳；金鑰 API 只回遮罩。
- 網頁服務不儲存 Telegram token；排程推播由 push-subscriptions 子命令（timer 每 15 分鐘、環境變數 token、白名單/去重/靜默時段 22:00-07:00）實際發送，未設定 token 時未啟用。金鑰健康檢查 check-keys 每 6 小時、異常才通知。

## 常用 API / API

- `GET /api/services` 七套件註冊表＋health 探測
- `GET /api/dashboard?bus_city=TaipeiOpen&bike_city=TaipeiOpen&weather_county=桃園市` 跨套件彙總（含地震/水質/道安/CWA 氣象）
- `GET /api/address?q=桃園市政府&radius=800` 地址一鍵查詢
- `GET/POST/DELETE /api/subscriptions` 訂閱規則（寫入需使用者確認）
- `POST /api/subscriptions/test` 訊息預覽（不發送）
- `GET/POST/DELETE /api/keys`、`POST /api/keys/check` 金鑰管理（寫入需使用者確認）
- `GET /api/keys/health`、`GET /api/push/status` 排程狀態；CLI `check-keys` / `push-subscriptions`（--dry-run 可乾跑）
- `GET /api/sources` 來源與後續 8 項規劃
- `GET /api/export/dashboard.json`、`GET /api/export/subscriptions.csv`

完整文件見 docs/API.md；MCP 整合說明見 mcp/README.md。
