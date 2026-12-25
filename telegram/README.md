# Telegram Bot 範例 / Telegram Bot Example

統一訂閱推播中心範例：一個 Bot 彙總儀表板（水位/警戒/停水停電/公車/自行車）
並管理訂閱規則。Python 標準函式庫、零相依。
Unified subscription-centre example: one bot fronts the dashboard aggregate
and manages subscription rules. Python standard library only.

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
- `TELEGRAM_ALLOWED_CHAT_IDS` 白名單限制可使用者；未設定則任何人可用（不建議）。
- `DASHBOARD_URL` 可覆寫儀表板位址（預設 `http://127.0.0.1:8925`）。
- 訂閱規則存於儀表板本機設定目錄；排程比對與主動推播為後續規劃第 7 項，
  本範例目前以指令查詢與預覽為主，不宣稱已排程推播。
- 非官方發布；offline/error 不代表無事件，官方公告為準。
