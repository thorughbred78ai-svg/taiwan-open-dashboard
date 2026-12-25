#!/usr/bin/env python3
"""Telegram bot example for taiwan-open-dashboard (stdlib only, zero dependencies).

Unified subscription centre example: one bot fronts the dashboard aggregate
(water level / alerts / outages / bus / bike) and the subscription rules
stored by the local dashboard service.

Commands:
  /start /help        show help
  /dashboard          cross-package aggregate summary
  /address <query>    one-click address lookup summary
  /services           package health
  /subscriptions      list subscription rules (masked)
  /subscribe <topic> <keyword>   add a rule (topic: water_level|alert|outage|bus|bike)
  /preview [id]       preview a subscription message (sends nothing extra)

Environment:
  TELEGRAM_BOT_TOKEN        required to run (never commit it)
  TELEGRAM_ALLOWED_CHAT_IDS optional comma-separated allowlist
  DASHBOARD_URL             default http://127.0.0.1:8925

Run:  TELEGRAM_BOT_TOKEN=... python3 telegram/bot.py
Dry-run tests (no token): python3 telegram/test_bot.py

Creator: HHHuang. License: MIT. Unofficial; official announcements prevail.
"""
import json
import os
import sys
import urllib.parse
import urllib.request

DASHBOARD_URL = os.environ.get("DASHBOARD_URL", "http://127.0.0.1:8925").rstrip("/")
TOPICS = ("water_level", "alert", "outage", "bus", "bike")


def api(path, method="GET", body=None, timeout=15):
    data = json.dumps(body).encode() if body is not None else None
    req = urllib.request.Request(
        DASHBOARD_URL + path, data=data, method=method,
        headers={"Content-Type": "application/json"})
    with urllib.request.urlopen(req, timeout=timeout) as resp:
        return json.loads(resp.read().decode("utf-8"))


def section_line(name, sec):
    status = sec.get("status", "?")
    if status != "ok":
        return f"{name}: {status} ({sec.get('error', '')})"
    return f"{name}: ok"


def format_dashboard(v):
    s = v.get("sections", {})
    lines = ["【台灣開放資料儀表板】跨套件彙總"]
    water = (s.get("water_level") or {}).get("data") or {}
    counts = water.get("counts") or {}
    lines.append(section_line("水位", s.get("water_level") or {})
                 + (f" 測站 {water.get('total')} 危險 {counts.get('danger')} 警戒 {counts.get('warning')}"
                    if water else ""))
    alerts = (s.get("alerts") or {}).get("data") or {}
    lines.append(section_line("NCDR警戒", s.get("alerts") or {})
                 + (f" 共 {alerts.get('total')} 則" if alerts else ""))
    outage = (s.get("utility_outage") or {}).get("data") or {}
    lines.append(section_line("停水停電", s.get("utility_outage") or {})
                 + (f" 影響 {outage.get('counties_affected')} 縣市" if outage else ""))
    lines.append(section_line("公車", s.get("bus") or {}))
    lines.append(section_line("自行車", s.get("bike") or {}))
    lines.append("offline/error 不代表無事件；官方公告為準。")
    return "\n".join(lines)


def format_address(v):
    s = v.get("sections", {})
    lines = [f"【地址一鍵查詢】{v.get('query', '')}"]
    outage = (s.get("utility_outage") or {}).get("data") or {}
    lines.append(section_line("停水停電", s.get("utility_outage") or {})
                 + (f" 比對 {outage.get('match_count')} 筆" if outage else ""))
    bike = (s.get("bike") or {}).get("data") or {}
    stations = bike.get("stations") or []
    lines.append(section_line("自行車", s.get("bike") or {})
                 + (f" 鄰近 {len(stations)} 站" if bike else ""))
    for st in stations[:3]:
        lines.append(f"  {st.get('name_zh', '')} 可借 {st.get('rent_bikes')} 可還 {st.get('return_docks')}")
    lines.append(section_line("公車", s.get("bus") or {}))
    lines.append(section_line("水位", s.get("water_level") or {}))
    return "\n".join(lines)


def handle_command(text, chat_id=None):
    """Return reply text for a command. Pure apart from dashboard API calls."""
    parts = (text or "").strip().split(maxsplit=2)
    if not parts:
        return "請輸入指令，/help 查看說明。"
    cmd = parts[0].split("@")[0].lower()
    arg = parts[1] if len(parts) > 1 else ""
    rest = parts[2] if len(parts) > 2 else ""
    try:
        if cmd in ("/start", "/help"):
            return ("台灣開放資料儀表板 Bot（範例）\n"
                    "/dashboard 跨套件彙總\n/address <地址或關鍵字> 一鍵查詢\n"
                    "/services 套件健康\n/subscriptions 我的訂閱\n"
                    "/subscribe <主題> <關鍵字> 新增訂閱（主題: "
                    + "|".join(TOPICS) + "）\n/preview [id] 預覽訂閱訊息")
        if cmd == "/dashboard":
            return format_dashboard(api("/api/dashboard"))
        if cmd == "/address":
            q = (arg + " " + rest).strip()
            if len(q) < 2:
                return "用法：/address <地址或關鍵字>"
            return format_address(api("/api/address?q=" + urllib.parse.quote(q)))
        if cmd == "/services":
            v = api("/api/services")
            return "\n".join(f"{s['name_zh']} ({s['port']}): {s['status']}"
                             for s in v.get("services", []))
        if cmd == "/subscriptions":
            v = api("/api/subscriptions")
            subs = v.get("subscriptions", [])
            if not subs:
                return "尚無訂閱規則。用 /subscribe <主題> <關鍵字> 新增。"
            return "\n".join(
                f"{s['id']} {s['topic']} {s.get('county', '')} {s.get('keyword', '')} "
                f"chat={s.get('chat_id_masked') or '-'} {'啟用' if s['enabled'] else '停用'}"
                for s in subs)
        if cmd == "/subscribe":
            topic, keyword = arg, rest.strip()
            if topic not in TOPICS or not keyword:
                return "用法：/subscribe <" + "|".join(TOPICS) + "> <關鍵字>"
            body = {"topic": topic, "keyword": keyword, "channel": "telegram",
                    "chat_id": str(chat_id) if chat_id else ""}
            v = api("/api/subscriptions", method="POST", body=body)
            return "已新增訂閱 " + v["subscription"]["id"] if v.get("ok") else "失敗：" + str(v.get("error"))
        if cmd == "/preview":
            body = {"id": arg} if arg else {}
            v = api("/api/subscriptions/test", method="POST", body=body)
            return v.get("preview_zh", "預覽失敗") if v.get("ok") else "失敗：" + str(v.get("error"))
        return "未知指令，/help 查看說明。"
    except Exception as e:  # dashboard offline etc.: report honestly
        return f"查詢失敗（儀表板服務可能未啟動）：{e}"


def telegram(method, token, payload):
    req = urllib.request.Request(
        f"https://api.telegram.org/bot{token}/{method}",
        data=json.dumps(payload).encode(),
        headers={"Content-Type": "application/json"})
    with urllib.request.urlopen(req, timeout=35) as resp:
        return json.loads(resp.read().decode("utf-8"))


def main():
    token = os.environ.get("TELEGRAM_BOT_TOKEN", "")
    if not token:
        print("TELEGRAM_BOT_TOKEN is not set; refusing to start.", file=sys.stderr)
        return 2
    allowed = {x.strip() for x in os.environ.get("TELEGRAM_ALLOWED_CHAT_IDS", "").split(",") if x.strip()}
    offset = None
    print("taiwan-open-dashboard telegram example polling (Ctrl-C to stop)")
    while True:
        payload = {"timeout": 30}
        if offset is not None:
            payload["offset"] = offset
        updates = telegram("getUpdates", token, payload).get("result", [])
        for upd in updates:
            offset = upd["update_id"] + 1
            msg = upd.get("message") or {}
            chat_id = (msg.get("chat") or {}).get("id")
            text = msg.get("text") or ""
            if chat_id is None or not text:
                continue
            if allowed and str(chat_id) not in allowed:
                continue
            reply = handle_command(text, chat_id)
            telegram("sendMessage", token, {"chat_id": chat_id, "text": reply})


if __name__ == "__main__":
    raise SystemExit(main())
