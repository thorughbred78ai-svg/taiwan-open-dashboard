# Telegram Bot 範例 / Telegram Bot Example

統一訂閱推播中心：一個 Bot 彙總儀表板並管理訂閱規則（Python 標準函式庫、零相依）；
排程主動推播由主 binary 的 `push-subscriptions` 子命令執行（見下）。
Unified subscription centre: one bot fronts the dashboard aggregate and manages
rules; scheduled proactive push runs as the main binary's `push-subscriptions`.

## 指令 / Commands

- `/dashboard` 跨套件彙總
- `/address <地址或關鍵字>` 一鍵查詢
- `/services` 套件健康
- `/subscriptions` 我的訂閱（遮罩）
- `/subscribe <主題> <關鍵字>` 新增訂閱（主題：`water_level|alert|outage|bus|bike`）
- `/preview [id]` 預覽訂閱訊息（不額外發送）

## 執行 / Run

```bash
# 先啟動儀表板服務（127.0.0.1:8925），再設定 token（勿寫入 repo）
TELEGRAM_BOT_TOKEN=... TELEGRAM_ALLOWED_CHAT_IDS=123456789 \
  python3 telegram/bot.py
# 免 token 乾跑測試 / dry-run tests without a token:
python3 telegram/test_bot.py
```

- Token 只經環境變數 `TELEGRAM_BOT_TOKEN` 注入，不入 repo、不寫入訂閱檔。
- `TELEGRAM_ALLOWED_CHAT_IDS` 白名單限制可使用者；排程推播未設白名單時拒絕發送（Bot 指令範例未設定則任何人可用，不建議）。
- `DASHBOARD_URL` 可覆寫儀表板位址（預設 `http://127.0.0.1:8925`）。
- 訂閱規則存於儀表板本機設定目錄。排程主動推播（v1.2.0）：systemd timer
  每 15 分鐘喚醒 `taiwan-open-dashboard push-subscriptions` 比對規則並實際
  發送，跑完即退零常駐；白名單 `TELEGRAM_ALLOWED_CHAT_IDS`、去重（本機
  push-state.json）、靜默時段 `DASHBOARD_QUIET_HOURS`（預設 22:00-07:00）。
  設定：複製 `systemd/telegram.env.example` 至
  `~/.config/taiwan-open-dashboard/telegram.env`（chmod 600）填 token/白名單，
  再啟用 `systemd/` 的 push/key-health timer。未設定 token 時未啟用、不假發送。
  金鑰健康檢查 `check-keys` 每 6 小時、異常才通知（去重）。
- 非官方發布；offline/error 不代表無事件，官方公告為準。
