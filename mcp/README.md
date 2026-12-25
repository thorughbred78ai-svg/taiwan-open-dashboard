# MCP 整合說明 / MCP Integration

本專案未內建 MCP server；其 HTTP API 可直接由 MCP client 以工具形式包裝。
This project does not bundle an MCP server; its HTTP API can be wrapped as MCP tools directly.

建議工具對照 / Suggested tool mapping（base `http://127.0.0.1:8925`）：

| MCP tool | HTTP | 說明 / Description |
|---|---|---|
| `dashboard_services` | `GET /api/services` | 七套件註冊表與 health / Registry and health of the seven packages |
| `dashboard_aggregate` | `GET /api/dashboard?bus_city=&bike_city=` | 跨套件彙總 / Cross-package aggregate |
| `dashboard_address` | `GET /api/address?q=&radius=` | 地址一鍵查詢 / One-click address lookup |
| `dashboard_sources` | `GET /api/sources` | 來源與規劃 / Sources and roadmap |
| `dashboard_subscriptions` | `GET /api/subscriptions` | 訂閱規則（遮罩）/ Subscription rules (masked) |
| `dashboard_subscription_preview` | `POST /api/subscriptions/test` | 訊息預覽（不發送）/ Preview only, sends nothing |
| `dashboard_keys_status` | `GET /api/keys` | 金鑰遮罩狀態 / Masked key status |
| `dashboard_keys_health` | `GET /api/keys/health` | 排程金鑰健康檢查狀態 / Scheduled key-health status |
| `dashboard_push_status` | `GET /api/push/status` | 排程推播狀態 / Scheduled push status |

寫入工具（新增/刪除訂閱、儲存/清除金鑰）調用前必須取得使用者確認；
金鑰明文永不經 MCP 回傳。引用彙總數字時須標示資料時間、來源套件與非官方，
offline/error 區塊不得講成「無事件」。
Write tools (subscription or key changes) require user confirmation first;
key plaintext is never returned. Quote aggregates with their timestamp,
source package and an unofficial label; never present an offline/error
section as "no events".
