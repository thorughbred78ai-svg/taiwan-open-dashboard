#!/usr/bin/env bash
# taiwan-open-dashboard API examples (local service on 127.0.0.1:8925)
set -u
BASE="${DASHBOARD_URL:-http://127.0.0.1:8925}"

echo "== health =="
curl -s "$BASE/api/health"; echo
echo "== services =="
curl -s "$BASE/api/services" | head -c 800; echo
echo "== dashboard (Taipei keyless datasets) =="
curl -s "$BASE/api/dashboard?bus_city=TaipeiOpen&bike_city=TaipeiOpen" | head -c 1200; echo
echo "== address one-click =="
curl -s -G "$BASE/api/address" --data-urlencode "q=桃園市政府" | head -c 1200; echo
echo "== subscriptions (masked) =="
curl -s "$BASE/api/subscriptions"; echo
echo "== subscription preview (sends nothing) =="
curl -s -X POST "$BASE/api/subscriptions/test" -H 'Content-Type: application/json' \
  -d '{"topic":"alert","keyword":"桃園"}'; echo
echo "== push status / key health (scheduled, run-and-exit) =="
curl -s "$BASE/api/push/status"; echo
curl -s "$BASE/api/keys/health"; echo
echo "== keys status (masked only) =="
curl -s "$BASE/api/keys"; echo
