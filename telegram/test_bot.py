#!/usr/bin/env python3
"""Dry-run tests for telegram/bot.py: no token, no network (mocked API)."""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import bot  # noqa: E402

CALLS = []


def fake_api(path, method="GET", body=None, timeout=15):
    CALLS.append((path, method, body))
    if path.startswith("/api/dashboard"):
        return {"sections": {
            "water_level": {"status": "ok", "data": {"total": 100, "counts": {"danger": 1, "warning": 2}}},
            "alerts": {"status": "ok", "data": {"total": 3}},
            "utility_outage": {"status": "offline", "error": "connection failed", "data": None},
            "bus": {"status": "error", "error": "upstream HTTP 429", "data": None},
            "bike": {"status": "ok", "data": {}}}}
    if path.startswith("/api/address"):
        return {"query": "桃園", "sections": {
            "utility_outage": {"status": "ok", "data": {"match_count": 5}},
            "bike": {"status": "ok", "data": {"stations": [
                {"name_zh": "測試站", "rent_bikes": 7, "return_docks": 3}]}},
            "bus": {"status": "offline", "error": "x", "data": None},
            "water_level": {"status": "ok", "data": {}}}}
    if path == "/api/subscriptions" and method == "POST":
        assert body["topic"] in bot.TOPICS and body["chat_id"] == "12345"
        return {"ok": True, "subscription": {"id": "sub-test-1"}}
    if path == "/api/subscriptions":
        return {"subscriptions": [{"id": "sub-test-1", "topic": "alert", "county": "",
                                   "keyword": "桃園", "chat_id_masked": "****2345", "enabled": True}]}
    if path == "/api/subscriptions/test":
        return {"ok": True, "sent": False, "preview_zh": "預覽（未實際發送）"}
    raise AssertionError(path)


bot.api = fake_api


def main():
    assert "dashboard" in bot.handle_command("/help")
    out = bot.handle_command("/dashboard")
    assert "危險 1" in out and "offline" in out and "429" in out, out
    out = bot.handle_command("/address 桃園市政府")
    assert "比對 5 筆" in out and "測試站" in out, out
    assert "用法" in bot.handle_command("/address")
    out = bot.handle_command("/subscribe alert 桃園", chat_id=12345)
    assert "sub-test-1" in out, out
    assert "用法" in bot.handle_command("/subscribe nope x")
    out = bot.handle_command("/subscriptions")
    assert "****2345" in out and "12345" not in out, out
    out = bot.handle_command("/preview sub-test-1")
    assert "未實際發送" in out, out
    assert "未知指令" in bot.handle_command("/nope")
    print(f"telegram dry-run tests passed ({len(CALLS)} mocked API calls)")


if __name__ == "__main__":
    main()
